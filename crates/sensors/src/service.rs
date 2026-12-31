//! The service. It waits for its event, reads one register, writes one number, and waits again. Nothing it does depends on anything
//! somebody else has written: the event has no content, and what it is started with is not looked at.
use crate::access::{self, Access};
use crate::thermometer::Thermometer;
use crate::{Failure, Step};
use smooth_core::helper::{self, Cpu, Outcome, Reading};
use smooth_platform::sensors::second;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::time::Duration;
use windows::core::{Error, Owned, Result, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Services::*;
use windows::Win32::System::Threading::*;

/// It looks no more often than this, however often it is asked.
const PAUSE: Duration = Duration::from_secs(1);
/// When nobody has asked for this long, the driver is let go of…
const REST: Duration = Duration::from_secs(30);
/// …and after this long the service ends.
const END: Duration = Duration::from_secs(10 * 60);

/// What it shares: the memory, which only it can write, and the event others set.
struct Board {
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    wake: Owned<HANDLE>,
    _memory: Owned<HANDLE>,
}
impl Board {
    /// Fails if something of that name is there already: it would not have the rights it should have.
    fn new(memory: &str, wake: &str) -> Result<Board> {
        // Windows says so in the last error, next to a handle that is valid.
        let ours = |h: HANDLE| unsafe {
            let there = GetLastError() == ERROR_ALREADY_EXISTS;
            let h = Owned::new(h);
            if there {
                Err(Error::from(ERROR_ALREADY_EXISTS))
            } else {
                Ok(h)
            }
        };
        let size = 2 * size_of::<u64>();
        unsafe {
            let access = Access::new(access::WAKE)?;
            let wake = ours(CreateEventW(Some(&access.attributes()), false, false, &HSTRING::from(wake))?)?;
            let access = Access::new(access::MEMORY)?;
            let memory = ours(CreateFileMappingW(INVALID_HANDLE_VALUE, Some(&access.attributes()), PAGE_READWRITE, 0, size as u32, &HSTRING::from(memory))?)?;
            let view = MapViewOfFile(*memory, FILE_MAP_WRITE, 0, 0, size);
            if view.Value.is_null() {
                return Err(Error::from_thread());
            }
            let b = Board { view, wake, _memory: memory };
            b.put(0, helper::HEAD);
            Ok(b)
        }
    }
    fn put(&self, at: usize, v: u64) {
        // SAFETY: the view has two of these numbers, it is aligned to a page, and it lives as long as `self`.
        unsafe { AtomicU64::from_ptr(self.view.Value.cast::<u64>().add(at)) }.store(v, Ordering::Relaxed);
    }
    fn publish(&self, r: Reading) {
        self.put(1, helper::pack(second(), r));
    }
}
impl Drop for Board {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(self.view);
        }
    }
}

/// Which of them was set, or `None` when the time is up.
fn wait(for_: &[HANDLE], time: Duration) -> Option<usize> {
    let r = unsafe { WaitForMultipleObjects(for_, false, time.as_millis() as u32) };
    Some(r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize).filter(|i| *i < for_.len())
}
fn serve(board: &Board, stop: HANDLE) {
    let cpu = Cpu::this();
    let mut thermometer = None;
    let both = [stop, *board.wake];
    loop {
        // Being started means that somebody wants a reading.
        match thermometer.take().map_or_else(|| Thermometer::new(&cpu), Ok) {
            Ok(t) => {
                if let Some(r) = t.read() {
                    board.publish(r);
                }
                thermometer = Some(t);
            }
            Err(t) => board.publish(Err(t)),
        }
        if wait(&both[..1], PAUSE).is_some() {
            return;
        }
        match wait(&both, REST) {
            Some(1) => continue,
            Some(_) => return,
            None => thermometer = None,
        }
        if wait(&both, END - REST) != Some(1) {
            return;
        }
    }
}

static STOP: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn control(what: u32, _: u32, _: *mut core::ffi::c_void, _: *mut core::ffi::c_void) -> u32 {
    match what {
        SERVICE_CONTROL_STOP => {
            let _ = SetEvent(HANDLE(STOP.load(Ordering::SeqCst) as _));
            NO_ERROR.0
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR.0,
        _ => ERROR_CALL_NOT_IMPLEMENTED.0,
    }
}
/// Whoever starts it can hand over words. They are not looked at.
unsafe extern "system" fn main(_: u32, _: *mut PWSTR) {
    let Ok(stop) = CreateEventW(None, true, false, PCWSTR::null()) else { return };
    STOP.store(stop.0 as isize, Ordering::SeqCst);
    let Ok(status) = RegisterServiceCtrlHandlerExW(&HSTRING::from(helper::SERVICE), Some(control), None) else { return };
    let tell = |state, accepts, code: WIN32_ERROR| {
        let s = SERVICE_STATUS { dwServiceType: SERVICE_WIN32_OWN_PROCESS, dwCurrentState: state, dwControlsAccepted: accepts, dwWin32ExitCode: code.0, ..Default::default() };
        let _ = SetServiceStatus(status, &s);
    };
    let ended = match Board::new(helper::MEMORY, helper::WAKE) {
        Ok(board) => {
            tell(SERVICE_RUNNING, SERVICE_ACCEPT_STOP, NO_ERROR);
            serve(&board, stop);
            NO_ERROR
        }
        Err(e) => WIN32_ERROR::from_error(&e).unwrap_or(ERROR_GEN_FAILURE),
    };
    tell(SERVICE_STOPPED, 0, ended);
}

/// Only Windows' own list of services can start it like this.
pub fn run() -> Step {
    let mut name: Vec<u16> = helper::SERVICE.encode_utf16().chain([0]).collect();
    let table = [SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(name.as_mut_ptr()), lpServiceProc: Some(main) }, Default::default()];
    unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) }.map_err(|e| {
        let why = if e.code() == ERROR_FAILED_SERVICE_CONTROLLER_CONNECT.to_hresult() { "this is a Windows service of VF9 Bar and starts by itself when it is needed".into() } else { e.message() };
        Failure(Outcome::Usage, why)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::helper::Trouble;
    use smooth_platform::sensors::{look, wake};
    use windows::Win32::Security::Authorization::SE_KERNEL_OBJECT;
    use windows::Win32::Security::DACL_SECURITY_INFORMATION;

    /// `Local\` instead of `Global\`, for which a test has no right.
    fn names(test: &str) -> (String, String) {
        (format!(r"Local\VF9BarSensors-{test}-{}", std::process::id()), format!(r"Local\VF9BarSensorsWake-{test}-{}", std::process::id()))
    }
    #[test]
    fn what_is_shared_can_be_read_and_not_written() {
        let (memory, event) = names("rights");
        let b = Board::new(&memory, &event).unwrap();
        let list = |h| access::of(h, SE_KERNEL_OBJECT, DACL_SECURITY_INFORMATION).unwrap();
        // Read back from Windows: "GA" has become the rights of the kind of thing it is.
        assert_eq!(list(*b._memory), "D:P(A;;CCDCLCSWRPSDRCWDWO;;;SY)(A;;LC;;;IU)");
        assert_eq!(list(*b.wake), "D:P(A;;CCDCSDRCWDWOSY;;;SY)(A;;DC;;;IU)".replace("CCDCSDRCWDWOSY", "0x1f0003"));
        unsafe {
            // Whoever runs this test is not Windows itself, administrator or not.
            for rights in [FILE_MAP_WRITE.0, FILE_MAP_ALL_ACCESS.0, FILE_MAP_EXECUTE.0] {
                assert!(OpenFileMappingW(rights, false, &HSTRING::from(&memory)).is_err(), "{rights:#x}");
            }
            for rights in [EVENT_ALL_ACCESS, SYNCHRONIZATION_SYNCHRONIZE] {
                assert!(OpenEventW(rights, false, &HSTRING::from(&event)).is_err(), "{rights:?}");
            }
        }
    }
    #[test]
    fn a_reading_gets_across() {
        use windows::Win32::Security::{IsTokenRestricted, SetKernelObjectSecurity, TOKEN_QUERY};
        let (memory, event) = names("reading");
        let b = Board::new(&memory, &event).unwrap();
        // Not signed in at the computer, as some build machines are: then nothing can be read, and that is right.
        let Some(seen) = look(&memory) else { return };
        assert_eq!(seen, (helper::HEAD, 0));
        b.publish(Ok(61.63));
        assert_eq!(helper::unpack(look(&memory).unwrap().1).unwrap().1, Ok(61.63));
        b.publish(Err(Trouble::Virtual));
        assert_eq!(helper::unpack(look(&memory).unwrap().1).unwrap().1, Err(Trouble::Virtual));
        assert_eq!(wait(&[*b.wake], Duration::ZERO), None);
        // A write-restricted test process can read as an interactive user but cannot signal as one.
        // Give the owner of this local event just that right. The service's list is tested separately.
        unsafe {
            match OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(&event)) {
                Ok(h) => drop(Owned::new(h)),
                Err(e) => {
                    assert_eq!(e.code(), ERROR_ACCESS_DENIED.to_hresult());
                    let mut token = HANDLE::default();
                    OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).unwrap();
                    let token = Owned::new(token);
                    IsTokenRestricted(*token).unwrap();
                    let list = Access::new(&format!("{}(A;;DC;;;OW)", access::WAKE)).unwrap();
                    SetKernelObjectSecurity(*b.wake, DACL_SECURITY_INFORMATION, list.descriptor()).unwrap();
                }
            }
        }
        wake(&event);
        wake(&event);
        // Two calls before it looks are one.
        assert_eq!((wait(&[*b.wake], Duration::ZERO), wait(&[*b.wake], Duration::ZERO)), (Some(0), None));
        drop(b);
        assert_eq!(look(&memory), None);
    }
    /// Somebody who was there first may have kept rights for himself.
    #[test]
    fn a_name_that_is_taken_is_not_used() {
        let (memory, event) = names("taken");
        let first = Board::new(&memory, &event).unwrap();
        assert!(Board::new(&memory, &event).is_err());
        assert!(Board::new(&memory, &format!("{event}2")).is_err());
        assert!(Board::new(&format!("{memory}2"), &event).is_err());
        drop(first);
        assert!(Board::new(&memory, &event).is_ok());
    }
    #[test]
    fn it_stops_when_it_is_told_to() {
        let (memory, event) = names("stop");
        let b = Board::new(&memory, &event).unwrap();
        let stop = unsafe { Owned::new(CreateEventW(None, true, true, PCWSTR::null()).unwrap()) };
        let from = std::time::Instant::now();
        serve(&b, *stop);
        assert!(from.elapsed() < PAUSE);
        // Without a driver, or without the rights to it, it says why there is nothing.
        if let Some((_, slot)) = look(&memory) {
            assert!(helper::unpack(slot).unwrap().1.is_err());
        }
    }
}
