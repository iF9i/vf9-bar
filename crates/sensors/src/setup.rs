//! Putting the helper in place and taking it away again, as administrator.
//!
//! It is started from the folder of the user, so everything that comes from there may have been touched: this program is held open while
//! it is copied, the setup of PawnIO is checked where no user can write any more, and no variable of the user is believed.
use crate::access::{self, Access};
use crate::thermometer::Driver;
use crate::{Failure, Step};
use smooth_core::helper::{self, driver, Outcome};
use smooth_platform::sensors::{driver_ready, driver_version, look, second, wake};
use smooth_platform::util::{sha256, take};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::{Owned, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::SE_FILE_OBJECT;
use windows::Win32::Security::WinTrust::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Services::*;
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken, QueryFullProcessImageNameW, CREATE_NO_WINDOW, PROCESS_NAME_NATIVE};
use windows::Win32::UI::Shell::{FOLDERID_ProgramData, FOLDERID_ProgramFiles, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

/// An update goes beside the running copy. The next update uses its place.
const OTHER: &str = "vf9bar-sensors-2.exe";
const SETUP: &str = "PawnIO_setup.exe";
/// What its own help says about them: "Install PawnIO" and "Run in silent mode (no UI, even on error)".
const SILENT: [&str; 2] = ["-install", "-silent"];
/// "Restart Windows", as setups say it.
const RESTART: i32 = 3010;

/// Who a file belongs to, and who may do what with it.
pub const RIGHTS: OBJECT_SECURITY_INFORMATION = OBJECT_SECURITY_INFORMATION(OWNER_SECURITY_INFORMATION.0 | DACL_SECURITY_INFORMATION.0);

/// What went wrong, with the step it belongs to.
fn at<E: std::fmt::Display>(o: Outcome, step: &str) -> impl FnOnce(E) -> Failure + '_ {
    move |e| Failure(o, format!("{step}: {e}"))
}
/// Try for a while: a process that has just ended may still have its file open.
fn patiently<T, E>(time: Duration, mut f: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    let from = Instant::now();
    loop {
        match f() {
            Err(_) if from.elapsed() < time => std::thread::sleep(Duration::from_millis(100)),
            r => return r,
        }
    }
}

pub fn administrator() -> bool {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() {
            return false;
        }
        let t = Owned::new(t);
        let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0);
        GetTokenInformation(*t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok() && e.TokenIsElevated != 0
    }
}
fn only_administrators() -> Step {
    if administrator() {
        Ok(())
    } else {
        Err(Failure(Outcome::NotAdministrator, "this needs an administrator".into()))
    }
}

/// From Windows itself. A variable of that name can be changed by the user.
fn known(id: &windows::core::GUID) -> windows::core::Result<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.map(|p| take(p).into())
}
pub fn place() -> windows::core::Result<PathBuf> {
    Ok(known(&FOLDERID_ProgramFiles)?.join("VF9 Bar Sensors"))
}
/// The variables a program needs, and none of the user's.
fn variables() -> windows::core::Result<Vec<(&'static str, PathBuf)>> {
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemWindowsDirectoryW(Some(&mut b)) } as usize;
    let windows = PathBuf::from(String::from_utf16_lossy(&b[..n.min(b.len())]));
    let drive = windows.components().next().map(|c| c.as_os_str().into()).unwrap_or_default();
    let temp = windows.join("Temp");
    Ok(vec![
        ("SystemDrive", drive),
        ("PATH", windows.join("System32")),
        ("TEMP", temp.clone()),
        ("TMP", temp),
        ("ProgramFiles", known(&FOLDERID_ProgramFiles)?),
        ("ProgramData", known(&FOLDERID_ProgramData)?),
        ("windir", windows.clone()),
        ("SystemRoot", windows),
    ])
}

/// A folder that is really one, held open so that nothing else can take its place.
pub struct Folder {
    path: PathBuf,
    hold: Owned<HANDLE>,
}
impl Folder {
    /// The one that is there. One that leads somewhere else is refused.
    pub fn open(path: &Path) -> windows::core::Result<Folder> {
        unsafe {
            let how = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
            let hold = Owned::new(CreateFileW(&HSTRING::from(path), (READ_CONTROL | FILE_LIST_DIRECTORY).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, how, None)?);
            let mut i = BY_HANDLE_FILE_INFORMATION::default();
            GetFileInformationByHandle(*hold, &mut i)?;
            if i.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                return Err(ERROR_REPARSE_TAG_INVALID.into());
            }
            if i.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
                return Err(ERROR_DIRECTORY.into());
            }
            Ok(Folder { path: path.into(), hold })
        }
    }
    /// Make it. One that is there already will do if it has exactly these rights: then nobody else can have put anything into it.
    fn claim(path: &Path, list: &str) -> windows::core::Result<Folder> {
        let access = Access::new(list)?;
        let made = unsafe { CreateDirectoryW(&HSTRING::from(path), Some(&access.attributes())) };
        match made {
            Err(e) if e.code() != ERROR_ALREADY_EXISTS.to_hresult() => return Err(e),
            _ => {}
        }
        let f = Folder::open(path)?;
        if f.access()? != access.text(RIGHTS)? {
            return Err(ERROR_INVALID_SECURITY_DESCR.into());
        }
        Ok(f)
    }
    pub fn access(&self) -> windows::core::Result<String> {
        access::of(*self.hold, SE_FILE_OBJECT, RIGHTS)
    }
    /// Another setup must not choose the same spare file while this one is testing it.
    fn lock(&mut self) -> windows::core::Result<()> {
        let how = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
        let path = HSTRING::from(self.path.as_path());
        self.hold = unsafe { Owned::new(CreateFileW(&path, (READ_CONTROL | FILE_LIST_DIRECTORY | FILE_ADD_FILE).0, FILE_SHARE_READ, None, OPEN_EXISTING, how, None)?) };
        Ok(())
    }
    pub fn programs(&self, rights: u32) -> windows::core::Result<(Option<Owned<SC_HANDLE>>, &'static str, &'static str)> {
        let Some(s) = service(SERVICE_QUERY_CONFIG | rights)? else { return Ok((None, OTHER, helper::EXE)) };
        let (_, _, path) = configuration(*s)?;
        let (old, new) = copies(&self.path, &path)?;
        Ok((Some(s), old, new))
    }
    /// A new file with these bytes. Not the old one with other bytes: that one could have another name elsewhere.
    fn put(&self, name: &str, bytes: &[u8], list: &str) -> std::io::Result<PathBuf> {
        let path = self.path.join(name);
        patiently(Duration::from_secs(8), || gone(std::fs::remove_file(&path)))?;
        let access = Access::new(list)?;
        let wide = HSTRING::from(path.as_path());
        let mut f = unsafe {
            let h = CreateFileW(&wide, GENERIC_WRITE.0, Default::default(), Some(&access.attributes()), CREATE_NEW, FILE_ATTRIBUTE_NORMAL, None)?;
            File::from(OwnedHandle::from_raw_handle(h.0))
        };
        if let Err(e) = f.write_all(bytes).and_then(|()| f.sync_all()) {
            drop(f);
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        Ok(path)
    }
}
fn gone(r: std::io::Result<()>) -> std::io::Result<()> {
    r.or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
}

/// A file that nobody can change or replace until it is closed.
fn hold(path: &Path) -> std::io::Result<File> {
    // A path may lead to another program instead of a disk. That one must not act in our name.
    let f = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).security_qos_flags(SECURITY_ANONYMOUS.0).open(path)?;
    if unsafe { GetFileType(HANDLE(f.as_raw_handle())) } != FILE_TYPE_DISK {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    Ok(f)
}
fn bytes(f: &mut File, most: u64) -> std::io::Result<Vec<u8>> {
    let mut b = vec![];
    f.take(most).read_to_end(&mut b)?;
    Ok(b)
}
/// Ask Windows where the running image is. Neither the launch path nor a drive letter has to point there any more.
fn image() -> std::io::Result<PathBuf> {
    let mut name = vec![0; 32768];
    let mut n = name.len() as u32;
    unsafe { QueryFullProcessImageNameW(GetCurrentProcess(), PROCESS_NAME_NATIVE, PWSTR(name.as_mut_ptr()), &mut n)? };
    Ok(native_path(&name[..n as usize]))
}
fn native_path(name: &[u16]) -> PathBuf {
    let mut path = std::ffi::OsString::from(r"\\?\GLOBALROOT");
    path.push(std::ffi::OsString::from_wide(name));
    path.into()
}
fn own_program() -> std::io::Result<Vec<u8>> {
    let path = image()?;
    let mut file = hold(&path)?;
    // Also reject a junction substituted on the way to the file.
    let mut name = vec![0; 32768];
    let n = unsafe { GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), &mut name, VOLUME_NAME_NT) } as usize;
    if n == 0 || n >= name.len() || path != native_path(&name[..n]) || image()? != path {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    bytes(&mut file, u64::MAX)
}
/// Never put bytes from a file chosen by the caller on disk before checking them.
fn published(f: &mut File) -> Result<Vec<u8>, String> {
    let b = bytes(f, driver::SIZE + 1).map_err(|e| e.to_string())?;
    let sum = sha256(&b);
    if b.len() as u64 != driver::SIZE || sum != driver::SUM {
        return Err(format!("not the published file ({} bytes, SHA-256 {sum})", b.len()));
    }
    Ok(b)
}
/// Whether this file is, to the last byte, the setup of PawnIO that was published, and Windows accepts its signature.
pub fn genuine(path: &Path) -> std::result::Result<File, String> {
    let mut f = hold(path).map_err(|e| e.to_string())?;
    published(&mut f)?;
    f.rewind().map_err(|e| e.to_string())?;
    signed(path, &f).map_err(|e| format!("its signature is not valid ({:#x})", e.0))?;
    Ok(f)
}
fn signed(path: &Path, f: &File) -> Result<(), HRESULT> {
    let wide = HSTRING::from(path);
    let mut file = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(wide.as_ptr()), hFile: HANDLE(f.as_raw_handle()), ..Default::default() };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut how = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    unsafe {
        let r = WinVerifyTrust(HWND(INVALID_HANDLE_VALUE.0), &mut how, &mut data as *mut _ as _);
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND(INVALID_HANDLE_VALUE.0), &mut how, &mut data as *mut _ as _);
        if r == 0 {
            Ok(())
        } else {
            Err(HRESULT(r))
        }
    }
}

/// PawnIO, from the setup the user has fetched. `true`: Windows has to start anew first.
fn bring_driver(folder: &Folder, download: Option<&Path>) -> Step<bool> {
    if driver_ready() {
        return Ok(false);
    }
    let from = download.ok_or_else(|| Failure(Outcome::Missing, format!("PawnIO {} is not installed, and its setup was not given", driver::NEEDED)))?;
    let b = published(&mut hold(from).map_err(at(Outcome::Missing, SETUP))?).map_err(at(Outcome::Mismatch, SETUP))?;
    let path = folder.put(SETUP, &b, access::SETUP).map_err(at(Outcome::Copy, SETUP))?;
    let done = genuine(&path).map_err(at(Outcome::Mismatch, SETUP)).and_then(|_held| run_setup(&path, &folder.path).map_err(at(Outcome::Driver, SETUP)));
    let _ = patiently(Duration::from_secs(8), || std::fs::remove_file(&path));
    match done? {
        Some(code @ (0 | RESTART)) if driver_ready() => Ok(code == RESTART),
        code => {
            let now = driver_version().map_or("nothing".into(), |v| v.to_string());
            Err(Failure(Outcome::Driver, format!("the setup of PawnIO ended with {code:?}, installed is {now}")))
        }
    }
}
/// `None`: it does not come to an end. It is left to it, as it may be in the middle of installing the driver.
fn run_setup(path: &Path, folder: &Path) -> std::io::Result<Option<i32>> {
    let mut p = Command::new(path).args(SILENT).current_dir(folder).env_clear().envs(variables()?).creation_flags(CREATE_NO_WINDOW.0).spawn()?;
    let from = Instant::now();
    while from.elapsed() < Duration::from_secs(180) {
        if let Some(s) = p.try_wait()? {
            return Ok(s.code());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(None)
}

fn services(rights: u32) -> windows::core::Result<Owned<SC_HANDLE>> {
    unsafe { Ok(Owned::new(OpenSCManagerW(None, None, rights)?)) }
}
/// Our service, if it is there.
fn service(rights: u32) -> windows::core::Result<Option<Owned<SC_HANDLE>>> {
    match unsafe { OpenServiceW(*services(SC_MANAGER_CONNECT)?, &HSTRING::from(helper::SERVICE), rights) } {
        Ok(s) => Ok(Some(unsafe { Owned::new(s) })),
        Err(e) if e.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => Ok(None),
        Err(e) => Err(e),
    }
}
/// Take the service away, if there is one. First it is struck off the list, so that no VF9 Bar can start it again while it stops.
fn take_away() -> windows::core::Result<()> {
    let Some(s) = service(DELETE.0 | SERVICE_STOP | SERVICE_QUERY_STATUS)? else { return Ok(()) };
    unregister(*s)
}
fn unregister(s: SC_HANDLE) -> windows::core::Result<()> {
    unsafe {
        match DeleteService(s) {
            Err(e) if e.code() != ERROR_SERVICE_MARKED_FOR_DELETE.to_hresult() => return Err(e),
            _ => {}
        }
    }
    stop(s)
}
fn status(s: SC_HANDLE) -> windows::core::Result<SERVICE_STATUS_CURRENT_STATE> {
    let mut now = SERVICE_STATUS::default();
    unsafe { QueryServiceStatus(s, &mut now)? };
    Ok(now.dwCurrentState)
}
fn stop(s: SC_HANDLE) -> windows::core::Result<()> {
    patiently(Duration::from_secs(15), || {
        if status(s)? == SERVICE_STOPPED {
            return Ok(());
        }
        // One that is just starting does not listen yet.
        let _ = unsafe { ControlService(s, SERVICE_CONTROL_STOP, &mut SERVICE_STATUS::default()) };
        Err(ERROR_SERVICE_REQUEST_TIMEOUT.into())
    })
}
/// In quotes, or Windows would try `C:\Program.exe` first.
fn command(exe: &Path) -> HSTRING {
    HSTRING::from(format!("\"{}\"", exe.display()))
}
fn register(exe: &Path) -> windows::core::Result<Owned<SC_HANDLE>> {
    let (name, shown, command) = (HSTRING::from(helper::SERVICE), HSTRING::from("VF9 Bar temperature helper"), command(exe));
    let none = PCWSTR::null();
    unsafe {
        let all = services(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)?;
        // Without an account it is that of Windows itself.
        Ok(Owned::new(CreateServiceW(*all, &name, &shown, SERVICE_ALL_ACCESS, SERVICE_WIN32_OWN_PROCESS, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL, &command, none, None, none, none, none)?))
    }
}
fn configure(s: SC_HANDLE) -> windows::core::Result<()> {
    unsafe {
        let mut text: Vec<u16> = "Reads the temperature of the processor for VF9 Bar, while VF9 Bar shows it.\0".encode_utf16().collect();
        ChangeServiceConfig2W(s, SERVICE_CONFIG_DESCRIPTION, Some(&SERVICE_DESCRIPTIONW { lpDescription: PWSTR(text.as_mut_ptr()) } as *const _ as _))?;
        // Windows takes every other privilege out of its process.
        let mut few: Vec<u16> = "SeChangeNotifyPrivilege\0SeCreateGlobalPrivilege\0\0".encode_utf16().collect();
        ChangeServiceConfig2W(s, SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO, Some(&SERVICE_REQUIRED_PRIVILEGES_INFOW { pmszRequiredPrivileges: PWSTR(few.as_mut_ptr()) } as *const _ as _))?;
        SetServiceObjectSecurity(s, DACL_SECURITY_INFORMATION, Access::new(access::SERVICE)?.descriptor())
    }
}

/// Only the path changes. The account, privileges and who may start it stay as they were.
fn point_to(s: SC_HANDLE, path: &Path) -> windows::core::Result<()> {
    let none = PCWSTR::null();
    let same = SERVICE_NO_CHANGE;
    unsafe { ChangeServiceConfigW(s, ENUM_SERVICE_TYPE(same), SERVICE_START_TYPE(same), SERVICE_ERROR(same), &command(path), none, None, none, none, none, none) }
}

pub fn configuration(s: SC_HANDLE) -> windows::core::Result<(SERVICE_START_TYPE, String, String)> {
    // The largest configuration Windows allows, aligned for the pointers in it.
    let mut b = vec![0u64; 1024];
    let c = b.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    unsafe {
        QueryServiceConfigW(s, Some(c), 8192, &mut 0)?;
        let c = &*c;
        Ok((c.dwStartType, c.lpServiceStartName.to_string()?, c.lpBinaryPathName.to_string()?))
    }
}
/// Never overwrite a file if we cannot tell which one Windows will start.
fn copies(folder: &Path, current: &str) -> windows::core::Result<(&'static str, &'static str)> {
    for (old, new) in [(helper::EXE, OTHER), (OTHER, helper::EXE)] {
        if command(&folder.join(old)) == current {
            return Ok((old, new));
        }
    }
    Err(ERROR_INVALID_NAME.into())
}

/// A reader may have kept the last answer of the old service, even a recent one.
fn start(s: SC_HANDLE) -> windows::core::Result<()> {
    let before = look(helper::MEMORY);
    unsafe { StartServiceW(s, None)? };
    patiently(Duration::from_secs(15), || {
        if status(s)? == SERVICE_RUNNING {
            wake(helper::WAKE);
            let now = look(helper::MEMORY);
            if now != before && now.and_then(|b| helper::fresh(b, second())).is_some() {
                return Ok(());
            }
        }
        Err(ERROR_SERVICE_REQUEST_TIMEOUT.into())
    })
}

pub fn install(download: Option<&Path>) -> Step {
    only_administrators()?;
    let own = own_program().map_err(at(Outcome::Copy, "this program"))?;
    let mut folder = place().and_then(|p| Folder::claim(&p, access::FOLDER)).map_err(at(Outcome::Folder, "the folder"))?;
    folder.lock().map_err(at(Outcome::Copy, "another setup"))?;
    let rights = SERVICE_CHANGE_CONFIG | SERVICE_QUERY_STATUS | SERVICE_STOP | SERVICE_START;
    let (existing, old, new) = folder.programs(rights).map_err(at(Outcome::Service, "the service path"))?;
    let there = existing.is_some();
    let done = fill(&folder, existing, (old, new), &own, download);
    if !there && done.as_ref().is_err_and(|f| f.0 != Outcome::Restart) {
        // Nothing was there before, and half of it is of no use to anybody.
        let _ = clear(folder);
    }
    done
}
fn fill(folder: &Folder, existing: Option<Owned<SC_HANDLE>>, (old, new): (&str, &str), own: &[u8], download: Option<&Path>) -> Step {
    let mut restart = bring_driver(folder, download)?;
    if !restart {
        // The device takes a moment to appear. An upgrade may need a restart even after setup has ended.
        let device = patiently(Duration::from_secs(8), Driver::open).map_err(at(Outcome::Blocked, "PawnIO"))?;
        restart = device.version().map_err(at(Outcome::Blocked, "PawnIO"))? < driver::NEEDED;
    }
    let exe = folder.put(new, own, access::FILE).map_err(at(Outcome::Copy, new))?;
    if !std::fs::read(&exe).is_ok_and(|b| b == own) {
        let _ = std::fs::remove_file(&exe);
        return Err(Failure(Outcome::Copy, "the service copy does not match".into()));
    }
    if let Some(s) = existing {
        let old = folder.path.join(old);
        update(*s, &old, &exe).map_err(at(Outcome::Service, "updating the service"))?;
        let _ = std::fs::remove_file(old);
    } else {
        let s = register(&exe)
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&exe);
            })
            .map_err(at(Outcome::Service, "the service"))?;
        if let Err(e) = configure(*s).and_then(|()| start(*s)) {
            unregister(*s).map_err(at(Outcome::Service, "removing the new service"))?;
            return Err(at(Outcome::Service, "the service")(e));
        }
    }
    if restart {
        return Err(Failure(Outcome::Restart, "Windows has to restart before the driver runs".into()));
    }
    Ok(())
}

fn update(s: SC_HANDLE, old: &Path, new: &Path) -> windows::core::Result<()> {
    let discard = |_: &windows::core::Error| {
        let _ = std::fs::remove_file(new);
    };
    let running = status(s).inspect_err(discard)? != SERVICE_STOPPED;
    point_to(s, new).inspect_err(discard)?;
    if let Err(e) = stop(s).and_then(|()| start(s)) {
        // Restore the path first, even if stopping the new process takes time.
        point_to(s, old)?;
        stop(s)?;
        if running {
            unsafe { StartServiceW(s, None)? };
        }
        let _ = std::fs::remove_file(new);
        return Err(e);
    }
    Ok(())
}

/// Only what is ours. If somebody has put something else in there, that stays, and so does the folder. The copy in there cannot delete itself:
/// it is for the one next to VF9 Bar to do.
fn clear(folder: Folder) -> std::io::Result<()> {
    for name in [SETUP, helper::EXE, OTHER] {
        patiently(Duration::from_secs(8), || gone(std::fs::remove_file(folder.path.join(name))))?;
    }
    let path = folder.path.clone();
    drop(folder);
    std::fs::remove_dir(path)
}
/// Take away what is ours. PawnIO stays: other programs may use it.
pub fn remove() -> Step {
    only_administrators()?;
    match place().and_then(|p| Folder::open(&p)) {
        Ok(mut f) => {
            f.lock().map_err(at(Outcome::Left, "another setup"))?;
            take_away().map_err(at(Outcome::Left, "the service"))?;
            clear(f).map_err(at(Outcome::Left, "the folder"))
        }
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => take_away().map_err(at(Outcome::Left, "the service")),
        Err(e) => Err(at(Outcome::Left, "the folder")(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for one test, which goes with it.
    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Temp {
            let p = std::env::temp_dir().join(format!("vf9bar-sensors-{name}-{}", std::process::id()));
            std::fs::create_dir(&p).unwrap();
            Temp(p)
        }
        /// The real list, in the name of whoever runs the test: only an administrator can give something to the administrators.
        fn list(&self) -> String {
            access::of(*Folder::open(&self.0).unwrap().hold, SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION).unwrap() + access::FOLDER.strip_prefix("O:BAG:BA").unwrap()
        }
        /// The same, and the user of the test may write there.
        fn open(&self) -> String {
            self.list() + "(A;OICI;FA;;;WD)"
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_folder_has_exactly_its_rights() {
        let t = Temp::new("folder");
        let (path, list) = (t.0.join("a"), t.list());
        let f = Folder::claim(&path, &list).unwrap();
        assert_eq!(f.access().unwrap(), list);
        // While it is held, nothing else can take its place.
        assert!(std::fs::rename(&path, t.0.join("b")).is_err() && std::fs::remove_dir(&path).is_err());
        drop(f);
        assert!(Folder::claim(&path, &list).is_ok(), "the same one again");
        // Made by somebody else, who may have left something in it.
        std::fs::create_dir(t.0.join("theirs")).unwrap();
        assert!(Folder::claim(&t.0.join("theirs"), &list).is_err());
        assert!(Folder::claim(&path, &t.open()).is_err());
        std::fs::write(t.0.join("file"), b"x").unwrap();
        assert!(Folder::claim(&t.0.join("file"), &list).is_err());
    }
    #[test]
    fn a_folder_that_leads_elsewhere_is_refused() {
        let t = Temp::new("link");
        let (real, link) = (t.0.join("real"), t.0.join("link"));
        drop(Folder::claim(&real, &t.list()).unwrap());
        let made = Command::new("cmd").args(["/c", "mklink", "/J"]).args([&link, &real]).output().unwrap();
        assert!(made.status.success(), "{made:?}");
        assert!(Folder::open(&real).is_ok());
        assert_eq!(Folder::open(&link).err().unwrap().code(), ERROR_REPARSE_TAG_INVALID.to_hresult());
        assert_eq!(Folder::claim(&link, &t.list()).err().unwrap().code(), ERROR_REPARSE_TAG_INVALID.to_hresult());
        // Only the link goes, before the rest is cleaned up.
        std::fs::remove_dir(&link).unwrap();
    }
    #[test]
    fn a_new_file_never_writes_into_an_old_one() {
        let t = Temp::new("put");
        let f = Folder::claim(&t.0.join("a"), &t.open()).unwrap();
        let path = f.put("x", b"first", "D:P(A;;FA;;;WD)").unwrap();
        // The same file under another name.
        let other = t.0.join("other");
        std::fs::hard_link(&path, &other).unwrap();
        assert_eq!(f.put("x", b"second", "D:P(A;;FA;;;WD)").unwrap(), path);
        assert_eq!((std::fs::read(&path).unwrap(), std::fs::read(&other).unwrap()), (b"second".to_vec(), b"first".to_vec()));
        let list = access::of(HANDLE(File::open(&path).unwrap().as_raw_handle()), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION);
        assert_eq!(list.unwrap(), "D:P(A;;FA;;;WD)", "its own rights, not those of the folder");
    }
    #[test]
    fn only_what_is_ours_is_cleared_away() {
        let t = Temp::new("clear");
        let path = t.0.join("a");
        let make = || Folder::claim(&path, &t.open()).unwrap();
        let f = make();
        f.put(helper::EXE, b"x", "D:P(A;;FA;;;WD)").unwrap();
        clear(f).unwrap();
        assert!(!path.exists());
        let f = make();
        std::fs::write(path.join("theirs"), b"x").unwrap();
        assert!(clear(f).is_err() && path.join("theirs").exists());
    }
    #[test]
    fn a_held_file_stays_what_it_is() {
        let t = Temp::new("hold");
        let p = t.0.join("x");
        std::fs::write(&p, b"same").unwrap();
        let mut f = hold(&p).unwrap();
        assert!(std::fs::write(&p, b"other").is_err() && std::fs::rename(&p, t.0.join("y")).is_err() && std::fs::remove_file(&p).is_err());
        assert_eq!(bytes(&mut f, 3).unwrap(), b"sam");
        assert!(hold(&t.0).is_err() && hold(Path::new(r"\\.\NUL")).is_err());
    }
    #[test]
    fn the_held_image_is_this_program() {
        assert_eq!(own_program().unwrap(), std::fs::read(std::env::current_exe().unwrap()).unwrap());
    }
    #[test]
    fn an_update_leaves_the_registered_copy_alone() {
        let t = Temp::new("copies");
        let mut f = Folder::claim(&t.0.join("a"), &t.open()).unwrap();
        f.lock().unwrap();
        assert!(Folder::open(&f.path).unwrap().lock().is_err());
        for (old, new) in [(helper::EXE, OTHER), (OTHER, helper::EXE)] {
            let path = f.put(old, b"old", "D:P(A;;FA;;;WD)").unwrap();
            let held = hold(&path).unwrap();
            let pair = copies(&f.path, &command(&path).to_string()).unwrap();
            assert_eq!(pair, (old, new));
            f.put(pair.1, b"new", "D:P(A;;FA;;;WD)").unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), b"old");
            drop(held);
        }
        assert!(copies(&f.path, "unrecognised").is_err());
        clear(f).unwrap();
    }
    #[test]
    fn only_the_published_setup_is_genuine() {
        let t = Temp::new("genuine");
        let p = t.0.join(SETUP);
        assert!(genuine(&p).is_err());
        for wrong in [vec![], b"MZ".to_vec(), vec![0; driver::SIZE as usize], vec![0; driver::SIZE as usize + 1]] {
            std::fs::write(&p, wrong).unwrap();
            assert!(genuine(&p).unwrap_err().starts_with("not the published file"));
        }
    }
    #[test]
    fn signatures() {
        let kernel = Path::new(r"C:\Windows\System32\ntoskrnl.exe");
        assert_eq!(signed(kernel, &hold(kernel).unwrap()), Ok(()));
        // Nobody has signed this test.
        let own = std::env::current_exe().unwrap();
        assert_eq!(signed(&own, &hold(&own).unwrap()), Err(TRUST_E_NOSIGNATURE));
    }
    #[test]
    fn nothing_of_the_user_in_the_variables() {
        let v = variables().unwrap();
        let get = |k| v.iter().find(|x| x.0 == k).unwrap().1.clone();
        assert!(get("SystemRoot").join("System32").is_dir() && get("ProgramFiles").is_dir());
        assert_eq!(get("ProgramFiles").join("VF9 Bar Sensors"), place().unwrap());
        assert_eq!(get("windir"), get("SystemRoot"));
        assert!(get("SystemRoot").starts_with(format!("{}\\", get("SystemDrive").display())));
    }
    #[test]
    fn the_path_of_the_service_is_quoted() {
        assert_eq!(command(Path::new(r"C:\Program Files\VF9 Bar Sensors\vf9bar-sensors.exe")), r#""C:\Program Files\VF9 Bar Sensors\vf9bar-sensors.exe""#);
    }
}
