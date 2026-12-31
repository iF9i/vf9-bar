//! Reading the temperature through PawnIO. This is all the helper ever asks the driver for: one register of AMD, two of Intel, all of
//! them written down in `smooth_core::helper`. What the driver runs are two modules signed by its author, `res/*.bin`.
use crate::access::{self, Access};
use smooth_core::helper::{self, Cpu, Reading, Trouble, Way};
use smooth_core::release::Version;
use smooth_platform::sensors::{driver_ready, driver_version};
use windows::core::{w, Owned, Result, HRESULT};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateMutexExW, ReleaseMutex, WaitForSingleObject, MUTEX_MODIFY_STATE, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::System::IO::DeviceIoControl;

const AMD: &[u8] = include_bytes!("../res/AMDFamily17.bin");
const INTEL: &[u8] = include_bytes!("../res/IntelMSR.bin");

/// `CTL_CODE(41394, n, METHOD_BUFFERED, FILE_ANY_ACCESS)`, from `pawnio_um.h`.
const fn control(n: u32) -> u32 {
    41394 << 16 | n << 2
}
const LOAD: u32 = control(0x821);
const EXECUTE: u32 = control(0x841);
const VERSION: u32 = control(0x861);
/// The name of a function stands in this many bytes, in front of its input.
const NAME: usize = 32;

/// PawnIO, open. It lets in only Windows itself and administrators.
pub struct Driver(Owned<HANDLE>);
impl Driver {
    pub fn open() -> Result<Driver> {
        // By the name the driver gave it. The shorter `\\.\PawnIO` goes through a list where others can write.
        let h = unsafe { CreateFileW(w!(r"\\.\GLOBALROOT\Device\PawnIO"), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None)? };
        Ok(Driver(unsafe { Owned::new(h) }))
    }
    pub fn version(&self) -> Result<Version> {
        let mut v = [0; 4];
        self.ask(VERSION, &[], &mut v)?;
        let v = u32::from_le_bytes(v);
        Ok(Version(v >> 16, v >> 8 & 0xFF, v & 0xFF))
    }
    /// The same number of bytes as there is room for, or an error.
    fn ask(&self, what: u32, input: &[u8], output: &mut [u8]) -> Result<()> {
        let mut n = 0;
        let (i, o) = ((!input.is_empty()).then(|| input.as_ptr().cast()), (!output.is_empty()).then(|| output.as_mut_ptr().cast()));
        unsafe { DeviceIoControl(*self.0, what, i, input.len() as u32, o, output.len() as u32, Some(&mut n), None)? };
        if n as usize != output.len() {
            return Err(ERROR_BAD_LENGTH.into());
        }
        Ok(())
    }
    /// Ask the module that was loaded for one register.
    fn register(&self, function: &str, address: u64) -> Result<u64> {
        let mut out = [0; 8];
        self.ask(EXECUTE, &question(function, address), &mut out)?;
        Ok(u64::from_le_bytes(out))
    }
}
fn question(function: &str, address: u64) -> [u8; NAME + 8] {
    let mut b = [0; NAME + 8];
    b[..function.len()].copy_from_slice(function.as_bytes());
    b[NAME..].copy_from_slice(&address.to_le_bytes());
    b
}

/// Monitoring programs take turns with the two registers that lead to all others of an AMD processor.
struct Turns(Owned<HANDLE>);
impl Turns {
    fn new() -> Result<Turns> {
        let access = Access::new(access::TURNS)?;
        let h = unsafe { CreateMutexExW(Some(&access.attributes()), w!(r"Global\Access_PCI"), 0, (SYNCHRONIZATION_SYNCHRONIZE | MUTEX_MODIFY_STATE).0)? };
        Ok(Turns(unsafe { Owned::new(h) }))
    }
    /// `None` when another program does not let go of them in time.
    fn take<T>(&self, read: impl FnOnce() -> T) -> Option<T> {
        unsafe {
            // Abandoned: the last one ended in the middle of it. The registers are none the worse for that.
            if !matches!(WaitForSingleObject(*self.0, 100), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                return None;
            }
            let t = read();
            let _ = ReleaseMutex(*self.0);
            Some(t)
        }
    }
}

enum Kind {
    Amd(Turns, String),
    Intel,
}
pub struct Thermometer(Driver, Kind);
impl Thermometer {
    pub fn new(cpu: &Cpu) -> std::result::Result<Thermometer, Trouble> {
        let way = cpu.way()?;
        if !driver_ready() {
            return Err(Trouble::Driver);
        }
        let driver = Driver::open().map_err(|_| Trouble::Blocked)?;
        // An upgrade may leave the old driver running until Windows restarts.
        if driver.version().map_err(|_| Trouble::Blocked)? < helper::driver::NEEDED {
            return Err(Trouble::Driver);
        }
        driver.ask(LOAD, if way == Way::Amd { AMD } else { INTEL }, &mut []).map_err(|e| refused(e.code()))?;
        let kind = match way {
            Way::Amd => Kind::Amd(Turns::new().map_err(|_| Trouble::Reading)?, cpu.name.clone()),
            Way::Intel => Kind::Intel,
        };
        Ok(Thermometer(driver, kind))
    }
    /// `None` while another program is reading.
    pub fn read(&self) -> Option<Reading> {
        Some(match &self.1 {
            Kind::Amd(turns, name) => turns.take(|| self.0.register("ioctl_read_smn", helper::AMD_CURRENT))?.map_or(Err(Trouble::Reading), |r| helper::amd(r as u32, name)),
            Kind::Intel => self.intel(),
        })
    }
    fn intel(&self) -> Reading {
        let msr = |a| self.0.register("ioctl_read_msr", a);
        let limit = msr(helper::INTEL_LIMIT).map_err(|_| Trouble::Reading)?;
        // The core this runs on may be much cooler than the rest.
        let package = msr(helper::INTEL_PACKAGE).map_err(|_| Trouble::Processor)?;
        helper::intel(limit, package).map_err(|_| Trouble::Processor)
    }
}
/// Why the driver did not take a module.
fn refused(code: HRESULT) -> Trouble {
    if code == ERROR_NOT_SUPPORTED.to_hresult() {
        Trouble::Processor
    } else {
        Trouble::Blocked
    }
}

/// What there is of PawnIO, in words.
pub fn driver() -> String {
    match (driver_version(), Driver::open().and_then(|d| d.version())) {
        (None, Err(_)) => "not installed".into(),
        (v, d) => format!("{} installed, {}", v.map_or("nothing".into(), |v| v.to_string()), d.map_or_else(|e| format!("does not open: {}", e.message()), |v| format!("{v} running"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::util::sha256;
    /// They are from the release 0.2.12 of namazso/PawnIO.Modules, as they came.
    #[test]
    fn the_modules_are_the_signed_ones() {
        assert_eq!((AMD.len(), sha256(AMD).as_str()), (10652, "dae74615761b78bdf064dfb3e136252ddcc6fc727d88f14738d0e5800d427a91"));
        assert_eq!((INTEL.len(), sha256(INTEL).as_str()), (5452, "30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12"));
    }
    #[test]
    fn questions_look_like_those_of_pawniolib() {
        assert_eq!((LOAD, EXECUTE, VERSION), (0xA1B2_2084, 0xA1B2_2104, 0xA1B2_2184));
        let q = question("ioctl_read_smn", helper::AMD_CURRENT);
        assert_eq!((&q[..15], &q[15..32], &q[32..]), (&b"ioctl_read_smn\0"[..], &[0; 17][..], &[0, 0x98, 5, 0, 0, 0, 0, 0][..]));
        assert_eq!(question("ioctl_read_msr", helper::INTEL_PACKAGE)[32..], [0xB1, 1, 0, 0, 0, 0, 0, 0]);
    }
    #[test]
    fn a_module_that_does_not_fit_is_not_a_blocked_driver() {
        assert_eq!(refused(ERROR_NOT_SUPPORTED.to_hresult()), Trouble::Processor);
        assert_eq!(refused(ERROR_INVALID_PARAMETER.to_hresult()), Trouble::Blocked);
    }
}
