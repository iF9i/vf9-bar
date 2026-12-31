//! Who may do what with the things of the helper: all of it is written down here, in the language Windows has for it (SDDL).
//!
//! SY is Windows itself, BA the administrators, BU all users, IU whoever is signed in at the computer, WD everybody. `D:P` is a list that
//! takes nothing over from the folder or the object above. Whoever owns a thing may change its list, so files belong to the administrators.
use windows::core::{Owned, Result, HSTRING, PWSTR};
use windows::Win32::Foundation::{LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;

/// Its folder: only administrators change anything in it, everybody may look and run.
pub const FOLDER: &str = "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
pub const FILE: &str = "O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200a9;;;BU)";
/// The setup is only for the administrator who runs it.
pub const SETUP: &str = "O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)";
/// Whoever is signed in may read the memory (`SECTION_MAP_READ`)…
pub const MEMORY: &str = "D:P(A;;GA;;;SY)(A;;LC;;;IU)";
/// …and set the event (`EVENT_MODIFY_STATE`), which carries nothing but "somebody wants a reading".
pub const WAKE: &str = "D:P(A;;GA;;;SY)(A;;DC;;;IU)";
/// Whoever is signed in may see the service (`QUERY_CONFIG`, `QUERY_STATUS`) and start it (`START`). Not stop, not change.
pub const SERVICE: &str = "D:P(A;;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;SY)(A;;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;BA)(A;;CCLCRP;;;IU)";
/// The lock that monitoring programs take turns with. It belongs to nobody, so whoever makes it lets everybody take it.
pub const TURNS: &str = "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x100001;;;WD)";

/// One of these lists the way Windows wants it.
pub struct Access(PSECURITY_DESCRIPTOR);
impl Access {
    pub fn new(list: &str) -> Result<Access> {
        let mut d = PSECURITY_DESCRIPTOR::default();
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(list), SDDL_REVISION_1, &mut d, None)? };
        Ok(Access(d))
    }
    /// For making something that has it from the first moment on.
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: self.0 .0, bInheritHandle: false.into() }
    }
    pub fn descriptor(&self) -> PSECURITY_DESCRIPTOR {
        self.0
    }
    /// The way Windows writes it.
    pub fn text(&self, parts: OBJECT_SECURITY_INFORMATION) -> Result<String> {
        text(self.0, parts)
    }
}
impl Drop for Access {
    fn drop(&mut self) {
        unsafe { LocalFree(Some(HLOCAL(self.0 .0))) };
    }
}

/// The list something has, read back from Windows.
pub fn of(thing: HANDLE, kind: SE_OBJECT_TYPE, parts: OBJECT_SECURITY_INFORMATION) -> Result<String> {
    unsafe {
        let mut d = PSECURITY_DESCRIPTOR::default();
        GetSecurityInfo(thing, kind, parts, None, None, None, None, Some(&mut d)).ok()?;
        let _d = Owned::new(HLOCAL(d.0));
        text(d, parts)
    }
}
fn text(d: PSECURITY_DESCRIPTOR, parts: OBJECT_SECURITY_INFORMATION) -> Result<String> {
    unsafe {
        let mut s = PWSTR::null();
        ConvertSecurityDescriptorToStringSecurityDescriptorW(d, SDDL_REVISION_1, parts, &mut s, None)?;
        let _s = Owned::new(HLOCAL(s.0.cast()));
        // `AI` only says that a program was here that knows how to pass rights on.
        Ok(s.to_string().unwrap_or_default().replacen("D:PAI(", "D:P(", 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The rights of each kind of user, as numbers.
    fn rights(list: &str) -> Vec<(String, u32)> {
        let a = Access::new(list).unwrap();
        let (mut present, mut defaulted, mut acl) = (false.into(), false.into(), std::ptr::null_mut());
        unsafe {
            GetSecurityDescriptorDacl(a.descriptor(), &mut present, &mut acl, &mut defaulted).unwrap();
            assert!(present.as_bool() && !acl.is_null(), "without a list everybody may do everything");
            (0..(*acl).AceCount as u32)
                .map(|i| {
                    let mut ace = std::ptr::null_mut();
                    GetAce(acl, i, &mut ace).unwrap();
                    let ace = &*ace.cast::<ACCESS_ALLOWED_ACE>();
                    assert_eq!(ace.Header.AceType, 0, "only what is allowed is listed");
                    let mut s = PWSTR::null();
                    ConvertSidToStringSidW(PSID(&ace.SidStart as *const u32 as _), &mut s).unwrap();
                    let _s = Owned::new(HLOCAL(s.0.cast()));
                    (s.to_string().unwrap(), ace.Mask)
                })
                .collect()
        }
    }
    const SYSTEM: &str = "S-1-5-18";
    const ADMINISTRATORS: &str = "S-1-5-32-544";
    const USERS: &str = "S-1-5-32-545";
    const SIGNED_IN: &str = "S-1-5-4";
    const EVERYBODY: &str = "S-1-1-0";

    #[test]
    fn what_ordinary_users_may_do() {
        let ordinary = |list| rights(list).into_iter().filter(|r| r.0 != SYSTEM && r.0 != ADMINISTRATORS).collect::<Vec<_>>();
        let is = |who: &str, mask: u32| vec![(who.to_string(), mask)];
        assert_eq!(ordinary(MEMORY), is(SIGNED_IN, 0x4), "SECTION_MAP_READ");
        assert_eq!(ordinary(WAKE), is(SIGNED_IN, 0x2), "EVENT_MODIFY_STATE");
        assert_eq!(ordinary(SERVICE), is(SIGNED_IN, 0x1 | 0x4 | 0x10), "QUERY_CONFIG, QUERY_STATUS, START");
        assert_eq!(ordinary(TURNS), is(EVERYBODY, 0x10_0001), "SYNCHRONIZE, MUTEX_MODIFY_STATE");
        assert!(ordinary(SETUP).is_empty());
        // FILE_GENERIC_READ and FILE_GENERIC_EXECUTE: nothing that writes, deletes or changes rights.
        for list in [FOLDER, FILE] {
            assert_eq!(ordinary(list), is(USERS, 0x12_0089 | 0x12_00A0));
        }
    }
    #[test]
    fn files_belong_to_the_administrators() {
        for list in [FOLDER, FILE, SETUP] {
            assert!(list.starts_with("O:BAG:BAD:P"), "{list}");
        }
    }
}
