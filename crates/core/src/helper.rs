//! The temperature of the processor without another monitoring program: what BirdBar and its helper (`birdbar-sensors.exe`, a
//! Windows service) have to agree on, and what the registers of processors say.
//!
//! The registers are described in AMD's Processor Programming References for the families 17h to 1Ah (SMN `THM_TCON_CUR_TMP`) and
//! in Intel's Software Developer's Manual, volumes 3B and 4 (`IA32_PACKAGE_THERM_STATUS`,
//! `MSR_TEMPERATURE_TARGET`). What AMD adds to some old models is from the driver `k10temp` of Linux.
use crate::sensors::celsius;

/// The program, next to BirdBar and in the folder of its own.
pub const EXE: &str = "birdbar-sensors.exe";
/// The name of the service.
pub const SERVICE: &str = "BirdBarSensors";
/// The memory it shares: `HEAD`, then what `pack` makes. Everybody at the computer may read it.
pub const MEMORY: &str = r"Global\BirdBarSensors";
/// The event that asks it for a reading. That is all it can be asked.
pub const WAKE: &str = r"Global\BirdBarSensorsWake";
/// How the memory is laid out. A helper with another number has to be replaced, which takes an administrator, so it only changes when it must.
pub const FORMAT: u32 = 1;
const MARK: u32 = u32::from_le_bytes(*b"BBSe");
pub const HEAD: u64 = (FORMAT as u64) << 32 | MARK as u64;
/// Seconds after which a reading is too old to be shown.
pub const FRESH: u32 = 10;

/// The driver that reads the registers. Everything about its setup is pinned: this one file, from this one place.
pub mod driver {
    use crate::release::Version;
    /// FACEIT has blocked older ones.
    pub const NEEDED: Version = Version(2, 2, 0);
    pub const URL: &str = "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe";
    pub const SIZE: u64 = 3_410_960;
    pub const SUM: &str = "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032";
    pub const SITE: &str = "https://pawnio.eu";
}

/// Why there is no temperature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Trouble {
    /// PawnIO is not there, or is too old.
    Driver = 1,
    /// It is there, and Windows or another program keeps it from running.
    Blocked,
    /// This kind of processor does not tell.
    Processor,
    /// A virtual machine has no sensors.
    Virtual,
    /// The registers hold nothing that could be a temperature.
    Reading,
    /// The helper does not start. It cannot say so itself, so only BirdBar uses this one.
    Silent,
}
impl Trouble {
    pub const ALL: [Trouble; 6] = [Trouble::Driver, Trouble::Blocked, Trouble::Processor, Trouble::Virtual, Trouble::Reading, Trouble::Silent];
}

/// What the elevated step ends with, as the exit code of its process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Outcome {
    Done = 0,
    /// Called with something it does not know.
    Usage = 2,
    NotAdministrator = 10,
    /// Its folder is not what it should be, or could not be made.
    Folder,
    /// A file could not be copied there.
    Copy,
    /// The setup of PawnIO is not there.
    Missing,
    /// It is not the published one.
    Mismatch,
    /// It ran and failed.
    Driver,
    /// Windows or another program keeps the driver from running.
    Blocked,
    /// The service could not be put in place or does not run.
    Service,
    /// Everything is there, and Windows has to start anew before the driver runs.
    Restart,
    /// Something of ours could not be taken away.
    Left,
}
impl Outcome {
    pub const ALL: [Outcome; 12] = [
        Outcome::Done,
        Outcome::Usage,
        Outcome::NotAdministrator,
        Outcome::Folder,
        Outcome::Copy,
        Outcome::Missing,
        Outcome::Mismatch,
        Outcome::Driver,
        Outcome::Blocked,
        Outcome::Service,
        Outcome::Restart,
        Outcome::Left,
    ];
    pub fn of(code: u32) -> Option<Outcome> {
        Outcome::ALL.into_iter().find(|o| *o as u32 == code)
    }
}

pub type Reading = Result<f32, Trouble>;

/// A reading and its time in one number, so that nobody can see half of a new one: the second since Windows started, what is wrong, and
/// hundredths of a degree.
pub fn pack(second: u32, r: Reading) -> u64 {
    let low = match r {
        Ok(t) => (t * 100.0).round() as u16 as u64,
        Err(t) => (t as u64) << 16,
    };
    (second as u64) << 32 | low
}
/// `None` while nothing has been read. Whatever stands there, only a temperature that can be one comes out.
pub fn unpack(slot: u64) -> Option<(u32, Reading)> {
    let (second, trouble, value) = ((slot >> 32) as u32, (slot >> 16) as u16, slot as u16);
    (slot != 0).then(|| {
        let r = match trouble {
            0 => celsius(value as f64 / 100.0).ok_or(Trouble::Reading),
            n => Err(Trouble::ALL.into_iter().find(|t| *t as u16 == n).unwrap_or(Trouble::Reading)),
        };
        (second, r)
    })
}

/// A mapping may outlive the process that wrote it.
pub fn fresh((head, slot): (u64, u64), now: u32) -> Option<Reading> {
    if head != HEAD {
        return None;
    }
    unpack(slot).filter(|(at, _)| now.wrapping_sub(*at) <= FRESH).map(|r| r.1)
}

/// Which registers a processor has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Amd,
    Intel,
}
/// What a processor says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cpu {
    pub maker: String,
    pub family: u32,
    pub model: u32,
    pub name: String,
    /// Intel: it has a digital sensor for the package.
    pub sensor: bool,
    pub guest: bool,
}
impl Cpu {
    /// The one this runs on.
    #[cfg(target_arch = "x86_64")]
    pub fn this() -> Cpu {
        Cpu::of(|leaf| {
            let r = std::arch::x86_64::__cpuid(leaf);
            [r.eax, r.ebx, r.ecx, r.edx]
        })
    }
    #[cfg(not(target_arch = "x86_64"))]
    pub fn this() -> Cpu {
        Cpu::default()
    }
    fn of(cpuid: impl Fn(u32) -> [u32; 4]) -> Cpu {
        let text = |parts: &[u32]| String::from_utf8_lossy(&parts.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).trim_matches(['\0', ' ']).to_string();
        let [most, b, c, d] = cpuid(0);
        let [version, _, features, _] = cpuid(1);
        let (family, model) = (version >> 8 & 15, version >> 4 & 15);
        // With virtualisation-based security Windows itself runs on a hypervisor. It is the partition that may make others.
        let hosted = || {
            let [_, b, c, d] = cpuid(0x4000_0000);
            text(&[b, c, d]) == "Microsoft Hv" && cpuid(0x4000_0003)[1] & 1 == 1
        };
        Cpu {
            maker: text(&[b, d, c]),
            family: family + if family == 15 { version >> 20 & 0xFF } else { 0 },
            model: model | if matches!(family, 6 | 15) { (version >> 16 & 15) << 4 } else { 0 },
            name: if cpuid(0x8000_0000)[0] >= 0x8000_0004 { text(&[0x8000_0002, 0x8000_0003, 0x8000_0004].map(&cpuid).concat()) } else { String::new() },
            sensor: most >= 6 && cpuid(6)[0] & 0x41 == 0x41,
            guest: features >> 31 == 1 && !hosted(),
        }
    }
    /// How to read its temperature, or why that cannot be done.
    pub fn way(&self) -> Result<Way, Trouble> {
        match self.maker.as_str() {
            _ if self.guest => Err(Trouble::Virtual),
            "AuthenticAMD" if (0x17..=0x1A).contains(&self.family) => Ok(Way::Amd),
            "GenuineIntel" if self.sensor => Ok(Way::Intel),
            _ => Err(Trouble::Processor),
        }
    }
}

/// The address of `THM_TCON_CUR_TMP`.
pub const AMD_CURRENT: u64 = 0x0005_9800;
/// Eighths of a degree in the upper 11 bits. The range begins at -49 degrees if bit 19 says so, or bits 16 and 17 together.
pub fn amd(register: u32, name: &str) -> Reading {
    let low = register >> 19 & 1 == 1 || register >> 16 & 3 == 3;
    celsius((register >> 21) as f64 / 8.0 - if low { 49.0 } else { 0.0 } - ahead(name)).ok_or(Trouble::Reading)
}
/// Some early models report more than there is, to have their fans start sooner.
fn ahead(name: &str) -> f64 {
    let is = |models: &[&str]| models.iter().any(|m| name.contains(m));
    if is(&["Ryzen Threadripper 19", "Ryzen Threadripper 29"]) {
        27.0
    } else if is(&["Ryzen 5 1600X", "Ryzen 7 1700X", "Ryzen 7 1800X"]) {
        20.0
    } else if is(&["Ryzen 7 2700X"]) {
        10.0
    } else {
        0.0
    }
}

/// `MSR_TEMPERATURE_TARGET`: at how many degrees the processor slows itself down.
pub const INTEL_LIMIT: u64 = 0x1A2;
/// `IA32_PACKAGE_THERM_STATUS`: how many degrees below that the whole processor is.
pub const INTEL_PACKAGE: u64 = 0x1B1;
pub fn intel(limit: u64, status: u64) -> Reading {
    let (limit, below, valid) = ((limit >> 16 & 0xFF) as f64, (status >> 16 & 0x7F) as f64, status >> 31 & 1 == 1);
    let known = valid && (50.0..=125.0).contains(&limit);
    known.then_some(limit - below).and_then(celsius).ok_or(Trouble::Reading)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A processor made of its answers; whatever is not listed is 0.
    fn cpu(answers: &[(u32, [u32; 4])]) -> Cpu {
        Cpu::of(|leaf| answers.iter().find(|a| a.0 == leaf).map_or([0; 4], |a| a.1))
    }
    fn words(s: &str) -> [u32; 4] {
        let mut b = [0u8; 16];
        b[..s.len()].copy_from_slice(s.as_bytes());
        std::array::from_fn(|i| u32::from_le_bytes(b[i * 4..][..4].try_into().unwrap()))
    }
    /// The maker stands in the registers b, d and c.
    fn maker(most: u32, s: &str) -> (u32, [u32; 4]) {
        let [b, d, c, _] = words(s);
        (0, [most, b, c, d])
    }
    fn hypervisor(s: &str, rights: u32) -> [(u32, [u32; 4]); 2] {
        let [b, c, d, _] = words(s);
        [(0x4000_0000, [0x4000_000B, b, c, d]), (0x4000_0003, [0, rights, 0, 0])]
    }
    /// A register of AMD with this many eighths of a degree and these switches.
    fn current(eighths: u32, switches: u32) -> u32 {
        eighths << 21 | switches
    }

    #[test]
    fn knows_processors() {
        let ryzen = [
            maker(16, "AuthenticAMD"),
            (1, [0x00B4_0F40, 0, 0, 0]),
            (0x8000_0000, [0x8000_0028, 0, 0, 0]),
            (0x8000_0002, words("AMD Ryzen 9 9950")),
            (0x8000_0003, words("X3D 16-Core Proc")),
            (0x8000_0004, words("essor         ")),
        ];
        let c = cpu(&ryzen);
        assert_eq!((c.maker.as_str(), c.family, c.model, c.name.as_str()), ("AuthenticAMD", 26, 0x44, "AMD Ryzen 9 9950X3D 16-Core Processor"));
        assert_eq!(c.way(), Ok(Way::Amd));
        let intel = [maker(27, "GenuineIntel"), (1, [0x000B_0671, 0, 0, 0]), (6, [0x77, 0, 0, 0])];
        let c = cpu(&intel);
        assert_eq!((c.family, c.model, c.name.as_str(), c.way()), (6, 0xB7, "", Ok(Way::Intel)));
        // A digital sensor in each core, but none for the package.
        assert_eq!(cpu(&[maker(6, "GenuineIntel"), (6, [1, 0, 0, 0])]).way(), Err(Trouble::Processor));
        // No digital sensor, too old, and somebody else's.
        assert_eq!(cpu(&intel[..2]).way(), Err(Trouble::Processor));
        assert_eq!(cpu(&[maker(6, "AuthenticAMD"), (1, [0x0060_0F20, 0, 0, 0])]).way(), Err(Trouble::Processor));
        assert_eq!(cpu(&[maker(16, "CentaurHauls"), (6, [1, 0, 0, 0])]).way(), Err(Trouble::Processor));
        assert_eq!(Cpu::default().way(), Err(Trouble::Processor));
    }
    #[test]
    fn a_guest_is_not_the_host() {
        let on = |h: &[(u32, [u32; 4])]| cpu(&[&[maker(16, "AuthenticAMD"), (1, [0x00B4_0F40, 0, 1 << 31, 0])], h].concat()).way();
        // Windows with memory integrity switched on, and Windows Sandbox.
        assert_eq!(on(&hypervisor("Microsoft Hv", 0x2BFF)), Ok(Way::Amd));
        assert_eq!(on(&hypervisor("Microsoft Hv", 0x2E70)), Err(Trouble::Virtual));
        assert_eq!(on(&hypervisor("VMwareVMware", 1)), Err(Trouble::Virtual));
        assert_eq!(on(&[]), Err(Trouble::Virtual));
    }
    #[test]
    fn amd_registers() {
        const X3D: &str = "AMD Ryzen 9 9950X3D 16-Core Processor";
        // 61.625 degrees, in the range that begins at -49 and in the plain one.
        assert_eq!(amd(current(885, 1 << 19), X3D), Ok(61.625));
        assert_eq!(amd(current(885, 3 << 16), X3D), Ok(61.625));
        assert_eq!(amd(current(493, 0), X3D), Ok(61.625));
        // Only one of the two bits means nothing, and neither do the others.
        assert_eq!(amd(current(493, 1 << 16), X3D), Ok(61.625));
        assert_eq!(amd(current(493, 1 << 17 | 0xFFFF | 1 << 18 | 1 << 20), X3D), Ok(61.625));
        assert_eq!(amd(current(640, 0), "AMD Ryzen 7 1800X Eight-Core Processor"), Ok(60.0));
        assert_eq!(amd(current(640, 0), "AMD Ryzen 7 2700X Eight-Core Processor"), Ok(70.0));
        assert_eq!(amd(current(640, 0), "AMD Ryzen Threadripper 2990WX 32-Core Processor"), Ok(53.0));
        assert_eq!(amd(current(640, 0), "AMD Ryzen 7 2700 Eight-Core Processor"), Ok(80.0));
        // Nothing there, everything set, colder than any room and hotter than any processor.
        for bad in [0, u32::MAX, 1 << 19, current(100, 1 << 19), current(1100, 0)] {
            assert_eq!(amd(bad, X3D), Err(Trouble::Reading), "{bad:#x}");
        }
    }
    #[test]
    fn intel_registers() {
        let status = |below: u64| 1 << 31 | below << 16 | 0x0800;
        assert_eq!(intel(100 << 16, status(43)), Ok(57.0));
        // Other bits of the first one are the offset for the fans and the like.
        assert_eq!(intel(0x0564_1400, status(0)), Ok(100.0));
        assert_eq!(intel(115 << 16, status(127)), Err(Trouble::Reading));
        assert_eq!(intel(100 << 16, 43 << 16), Err(Trouble::Reading), "not valid");
        for limit in [0, 20, 200, 255] {
            assert_eq!(intel(limit << 16, status(10)), Err(Trouble::Reading), "{limit}");
        }
        assert_eq!(intel(u64::MAX, u64::MAX), Err(Trouble::Reading));
    }
    #[test]
    fn there_and_back() {
        assert_eq!(unpack(0), None);
        for t in [1.0, 61.63, 125.0] {
            assert_eq!(unpack(pack(77, Ok(t))), Some((77, Ok(t))));
        }
        for t in Trouble::ALL {
            assert_eq!(unpack(pack(u32::MAX, Err(t))), Some((u32::MAX, Err(t))));
        }
        // Somebody else's bytes.
        assert_eq!(unpack(1 << 32 | 60_000), Some((1, Err(Trouble::Reading))));
        assert_eq!(unpack(1 << 32), Some((1, Err(Trouble::Reading))));
        assert_eq!(unpack(u64::MAX), Some((u32::MAX, Err(Trouble::Reading))));
        assert_eq!((HEAD as u32, HEAD >> 32), (MARK, FORMAT as u64));
    }
    #[test]
    fn an_old_reading_is_none() {
        let slot = pack(100, Ok(61.5));
        assert_eq!((fresh((HEAD, slot), 100), fresh((HEAD, slot), 110)), (Some(Ok(61.5)), Some(Ok(61.5))));
        assert_eq!(fresh((0, slot), 100), None);
        assert_eq!(fresh((HEAD + 1, slot), 100), None);
        assert_eq!(fresh((HEAD, pack(u32::MAX, Ok(61.5))), 1), Some(Ok(61.5)));
        // Later, and from a time that has not come.
        assert_eq!((fresh((HEAD, slot), 111), fresh((HEAD, slot), 99), fresh((HEAD, 0), 5)), (None, None, None));
        assert_eq!(fresh((HEAD, pack(100, Err(Trouble::Blocked))), 101), Some(Err(Trouble::Blocked)));
    }
    #[test]
    fn outcomes_have_their_codes() {
        for o in Outcome::ALL {
            assert_eq!(Outcome::of(o as u32), Some(o));
        }
        // What Windows ends a program with that crashed or was stopped.
        assert_eq!([1, 0xC000_0005, u32::MAX].map(Outcome::of), [None; 3]);
    }
}
