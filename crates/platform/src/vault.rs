//! What was copied is sealed on the disk, with the key Windows keeps for this user.
use crate::util::data_dir;
use smooth_core::{stash::Stash, store};
use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

/// In front of everything sealed. Whatever comes without it is read as it is.
const MARK: &[u8] = b"VF9 Bar sealed 1\n";

/// Not in a folder somebody chose: that may be on a stick, and another computer does not have the key.
pub fn seal(plain: Vec<u8>) -> Vec<u8> {
    let sealed = std::env::var_os("VF9BAR_HOME").is_none().then(|| crypt(&plain, true)).flatten();
    sealed.map_or(plain, |s| [MARK, &s].concat())
}
/// An error if it was sealed by another user, or on another computer.
pub fn unseal(b: Vec<u8>) -> Result<Vec<u8>> {
    match b.strip_prefix(MARK) {
        Some(s) => crypt(s, false).ok_or(Error::from(ErrorKind::InvalidData)),
        None => Ok(b),
    }
}
fn crypt(b: &[u8], seal: bool) -> Option<Vec<u8>> {
    unsafe {
        let from = CRYPT_INTEGER_BLOB { cbData: b.len().try_into().ok()?, pbData: b.as_ptr() as _ };
        let mut to = CRYPT_INTEGER_BLOB::default();
        if seal { CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) }
            .ok()?;
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}

/// Up to 1.5 the list was protected just like its pictures, but without a header.
/// Keep the old file until the whole list is safely in place, including any newer copies.
pub fn load_stash(path: &Path) -> Stash {
    let mut current: Stash = store::load_with(path, unseal);
    let old = path.with_extension("dat");
    let Some(bytes) = std::fs::read(&old).ok().and_then(|b| crypt(&b, false)) else { return current };
    if let Ok(plain) = current.merged(&bytes) {
        let sealed = seal(plain);
        if (sealed.starts_with(MARK) || std::env::var_os("VF9BAR_HOME").is_some()) && store::write_atomic(path, &sealed).is_ok() {
            let _ = std::fs::remove_file(old);
        }
    }
    current
}

pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    unseal(std::fs::read(path)?)
}
/// Is this one of the pictures that were copied?
pub fn ours(path: &str) -> bool {
    Path::new(path).starts_with(data_dir().join("stash"))
}
/// Before another program gets to see a file. One of ours becomes an ordinary picture then, and stays one:
/// nobody knows how long the other program comes back to it.
pub fn lend(path: &str) {
    if ours(path) {
        open_up(Path::new(path));
    }
}
fn open_up(path: &Path) {
    if let Some(plain) = std::fs::read(path).ok().filter(|b| b.starts_with(MARK)).and_then(|b| unseal(b).ok()) {
        let _ = smooth_core::store::write_atomic(path, &plain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_vf9bar_15_list_and_its_pictures_survive_an_update() {
        use smooth_core::stash::StashKind;
        let dir = std::env::temp_dir().join(format!("vf9bar-migration-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let (old, path, picture) = (dir.join("stash.dat"), dir.join("stash.json"), dir.join("image.png"));
        let list = r#"{"items":[{"id":5,"pinned":true,"at":7,"kind":{"Image":"image.png"},"picture":{"w":10,"h":20,"bytes":3,"shot":true}},{"id":4,"at":6,"pinned":true,"kind":{"Text":"كلمة السر 123"}}],"next":5}"#;
        let sealed = crypt(list.as_bytes(), true).unwrap();
        std::fs::write(&picture, [MARK, &crypt(b"PNG", true).unwrap()].concat()).unwrap();
        std::fs::write(&path, seal(br#"{"items":[{"id":4,"at":8,"kind":{"Text":"new"}}]}"#.to_vec())).unwrap();
        std::fs::write(&old, b"damaged").unwrap();
        assert_eq!(load_stash(&path).items.len(), 1);
        assert_eq!(std::fs::read(&old).unwrap(), b"damaged");
        std::fs::write(&old, sealed).unwrap();
        assert_eq!(load_stash(&path).items.len(), 3);
        assert!(!old.exists() && std::fs::read(&path).unwrap().starts_with(MARK));
        let s = load_stash(&path);
        assert_eq!(s.items[1].kind, StashKind::Image("image.png".into()));
        assert!(s.items[1].picture.unwrap().shot && s.items[1].pinned && s.items[2].pinned);
        assert_eq!(s.items[2].line(), "كلمة السر 123");
        assert_eq!(read(&picture).unwrap(), b"PNG");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn only_what_is_sealed_is_opened() {
        let sealed = seal(b"a secret".to_vec());
        assert!(sealed.starts_with(MARK) && !sealed.windows(6).any(|w| w == b"secret"));
        assert_eq!(unseal(sealed.clone()).unwrap(), b"a secret");
        assert_eq!(unseal(b"[]".to_vec()).unwrap(), b"[]");
        assert!(unseal(sealed[..sealed.len() - 4].to_vec()).is_err());
        let file = std::env::temp_dir().join(format!("smooth-vault-{}", std::process::id()));
        std::fs::write(&file, &sealed).unwrap();
        assert_eq!(read(&file).unwrap(), b"a secret");
        open_up(&file);
        assert_eq!(std::fs::read(&file).unwrap(), b"a secret");
        let _ = std::fs::remove_file(file);
    }
}
