//! Temperature and fan of the processor, from a program that reads them and is running already, or from our own helper if somebody has
//! set it up (`birdbar-sensors.exe`, a Windows service). Of the two programs of others nothing is started or installed.
use crate::util::reg_text;
use smooth_core::helper::{self, driver, Cpu, Trouble};
use smooth_core::release::Version;
use smooth_core::sensors::{core_temp, hwinfo, hwinfo_size, programs, Sensors, CORE_TEMP_SIZE, HWINFO_HEAD};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows::core::{w, Owned, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_DOES_NOT_EXIST};
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::Services::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};

/// Where the temperature comes from, or why there is none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Source {
    /// Nobody has asked.
    #[default]
    Unasked,
    /// HWiNFO or Core Temp.
    Program,
    Helper,
    /// The helper is starting, or about to read.
    Waiting,
    NotSetUp,
    /// The helper that is installed speaks another language than this BirdBar.
    Outdated,
    Trouble(Trouble),
}

/// How long the helper has to appear after it was started, and how long to leave it alone when it did not.
const PATIENCE: Duration = Duration::from_secs(8);
const AGAIN: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Reader {
    /// When the helper was started last.
    started: Option<Instant>,
}
impl Reader {
    pub fn processor(&mut self) -> (Sensors, Source) {
        let other = programs(from_hwinfo(), || core_temp(&shared(w!("CoreTempMappingObjectEx"), CORE_TEMP_SIZE)?));
        if other.temperature.is_some() {
            return (other, Source::Program);
        }
        let (temperature, source) = self.helper();
        (Sensors { temperature, ..other }, source)
    }
    fn helper(&mut self) -> (Option<f32>, Source) {
        let Some((head, slot)) = look(helper::MEMORY) else { return (None, self.start()) };
        if head != 0 && head != helper::HEAD {
            return (None, Source::Outdated);
        }
        wake(helper::WAKE);
        // Someone may have kept the memory open after the service ended.
        let Some(r) = helper::fresh((head, slot), second()) else { return (None, self.start()) };
        self.started = None;
        match r {
            Ok(t) => (Some(t), Source::Helper),
            Err(t) => (None, Source::Trouble(t)),
        }
    }
    /// It ends by itself when nobody wants anything for a while.
    fn start(&mut self) -> Source {
        let s = match service(SERVICE_START) {
            Ok(Some(s)) => s,
            Ok(None) => return never().map_or(Source::NotSetUp, Source::Trouble),
            Err(_) => return Source::Trouble(Trouble::Silent),
        };
        match self.started.map(|t| t.elapsed()) {
            Some(t) if t < PATIENCE => return Source::Waiting,
            Some(t) if t < AGAIN => return Source::Trouble(Trouble::Silent),
            _ => self.started = Some(Instant::now()),
        }
        match unsafe { StartServiceW(*s, None) } {
            Err(e) if e.code() != ERROR_SERVICE_ALREADY_RUNNING.to_hresult() => Source::Trouble(Trouble::Silent),
            _ => Source::Waiting,
        }
    }
}

/// Why it can never work on this computer, so that nobody is asked to install something for nothing. Automatic checks run in a virtual
/// machine and want to see the setup all the same.
fn never() -> Option<Trouble> {
    Cpu::this().way().err().filter(|t| *t != Trouble::Virtual || std::env::var_os("BIRDBAR_TEST").is_none())
}

/// Our service, or `None` if it is not installed.
fn service(rights: u32) -> Result<Option<Owned<SC_HANDLE>>> {
    unsafe {
        let all = Owned::new(OpenSCManagerW(None, None, SC_MANAGER_CONNECT)?);
        match OpenServiceW(*all, &HSTRING::from(helper::SERVICE), rights) {
            Ok(s) => Ok(Some(Owned::new(s))),
            Err(e) if e.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => Ok(None),
            Err(e) => Err(e),
        }
    }
}
pub fn installed() -> bool {
    !matches!(service(SERVICE_QUERY_STATUS), Ok(None))
}

/// The version of PawnIO that is installed. Only administrators can write there.
pub fn driver_version() -> Option<Version> {
    let v = reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO", "DisplayVersion")?;
    // It has four numbers.
    Version::parse(&v.split('.').take(3).collect::<Vec<_>>().join("."))
}
pub fn driver_ready() -> bool {
    driver_version().is_some_and(|v| v >= driver::NEEDED)
}

/// The clock of both sides: seconds since Windows started. Nobody can set it.
pub fn second() -> u32 {
    (unsafe { GetTickCount64() } / 1000) as u32
}
/// What the helper shares at the moment: which kind it is, and its last reading. Not held on to, or it would stay there after its end.
pub fn look(name: &str) -> Option<(u64, u64)> {
    unsafe {
        let h = Owned::new(OpenFileMappingW(FILE_MAP_READ.0, false, &HSTRING::from(name)).ok()?);
        let view = MapViewOfFile(*h, FILE_MAP_READ, 0, 0, 2 * size_of::<u64>());
        if view.Value.is_null() {
            return None;
        }
        // SAFETY: two aligned numbers of 8 bytes, which the processor reads whole.
        let at = |i| AtomicU64::from_ptr(view.Value.cast::<u64>().add(i)).load(Ordering::Relaxed);
        let both = (at(0), at(1));
        let _ = UnmapViewOfFile(view);
        Some(both)
    }
}
/// Ask the helper for a reading.
pub fn wake(name: &str) {
    unsafe {
        if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(name)) {
            let _ = SetEvent(e);
            let _ = CloseHandle(e);
        }
    }
}

fn from_hwinfo() -> Option<Sensors> {
    let name = w!(r"Global\HWiNFO_SENS_SM2");
    let size = hwinfo_size(&shared(name, HWINFO_HEAD)?)?;
    hwinfo(&shared(name, size)?, crate::util::now())
}

/// A copy of what another program shares. Held on to, it would stay there after that program has ended.
fn shared(name: PCWSTR, bytes: usize) -> Option<Vec<u8>> {
    unsafe {
        let h = OpenFileMappingW(FILE_MAP_READ.0, false, name).ok()?;
        // Fails if there is less than that.
        let view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, bytes);
        let _ = CloseHandle(h);
        if view.Value.is_null() {
            return None;
        }
        let mut copy = vec![0u8; bytes];
        std::ptr::copy_nonoverlapping(view.Value.cast(), copy.as_mut_ptr(), bytes);
        let _ = UnmapViewOfFile(view);
        Some(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_runs_under_that_name() {
        assert_eq!(look(r"Local\BirdBarSensors-nobody"), None);
        wake(r"Local\BirdBarSensorsWake-nobody");
    }
}
