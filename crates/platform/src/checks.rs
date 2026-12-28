//! A look at the computer itself, for `core/pc_alerts.rs` to judge. Everything is only read, and nothing here needs an administrator.
//! It takes a moment, so it belongs on a thread of its own.
use crate::util::{reg_changed, text};
use crate::{drives, power, stats};
use smooth_core::config::PcAlerts;
use smooth_core::hardware::{self, Mode, Ram};
use smooth_core::pc_alerts::{Crashes, Drive, Found, Restart, Scope, Screen, Space};
use windows::core::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::ERROR_NO_MORE_ITEMS;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::EventLog::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};

/// Only what is switched on is looked at.
pub fn look(scope: Scope, by: &PcAlerts) -> Found {
    let all = scope == Scope::All;
    Found {
        drives: if by.drives { drives(all) } else { vec![] },
        system: (all && by.space).then(system).flatten(),
        screens: if all && by.refresh_rate { screens() } else { vec![] },
        memory: (all && by.memory).then(memory).flatten(),
        blue_screens: (all && by.blue_screens).then(blue_screens).flatten(),
        restart: (all && by.restart).then(restart),
        // Those have a thread of their own.
        batteries: vec![],
    }
}

/// The drives that have letters. One with several is asked once.
pub fn drives(health: bool) -> Vec<Drive> {
    let mut found: Vec<(u32, Vec<char>)> = vec![];
    for letter in stats::fixed() {
        for n in drives::under(letter) {
            match found.iter_mut().find(|f| f.0 == n) {
                Some(f) => f.1.push(letter),
                None => found.push((n, vec![letter])),
            }
        }
    }
    let ask = |(n, letters)| {
        let heat = drives::heat(n);
        let trouble = health.then(|| drives::trouble(n)).flatten();
        // Leave a sleeping drive alone even when asking for its name.
        let id = if heat.is_some() || trouble.is_some() { drives::id(n) } else { n.to_string() };
        Drive { id, letters, heat, trouble }
    };
    found.into_iter().map(ask).collect()
}

/// The drive Windows is on.
pub fn system() -> Option<Space> {
    let letter = std::env::var("SystemDrive").ok()?.chars().next()?;
    let (mut free, mut total) = (0, 0);
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(format!("{letter}:\\")), None, Some(&mut total), Some(&mut free)).ok()? };
    Some(Space { letter, free, total })
}

/// The memory, unless this is a laptop.
pub fn memory() -> Option<Ram> {
    const RSMB: FIRMWARE_TABLE_PROVIDER = FIRMWARE_TABLE_PROVIDER(u32::from_be_bytes(*b"RSMB"));
    if power::battery().is_some() {
        return None;
    }
    unsafe {
        let mut b = vec![0; GetSystemFirmwareTable(RSMB, 0, None) as usize];
        let n = GetSystemFirmwareTable(RSMB, 0, Some(&mut b)) as usize;
        b.truncate(n);
        hardware::ram(&b)
    }
}

/// How fast each screen runs, and could. Those that cannot be judged now are left out: on battery Windows itself slows screens down, a game may
/// have asked for another rate, a dynamic one changes by the moment, and a duplicated screen has to do what the other one can.
pub fn screens() -> Vec<Screen> {
    /// `DISPLAYCONFIG_PATH_BOOST_REFRESH_RATE`: the rate is dynamic.
    const DYNAMIC: u32 = 0x10;
    if power::battery().is_some_and(|b| !b.plugged) || unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 {
        return vec![];
    }
    // Windows 10 knows no dynamic rates, nor the question.
    let paths = power::paths(QDC_VIRTUAL_REFRESH_RATE_AWARE).or_else(|| power::paths(Default::default())).unwrap_or_default();
    let source = |p: &DISPLAYCONFIG_PATH_INFO| (p.sourceInfo.adapterId.LowPart, p.sourceInfo.adapterId.HighPart, p.sourceInfo.id);
    let alone = |p: &DISPLAYCONFIG_PATH_INFO| paths.iter().filter(|q| source(q) == source(p)).count() == 1;
    let real = |p: &DISPLAYCONFIG_PATH_INFO| p.targetInfo.outputTechnology != DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL;
    paths.iter().filter(|p| p.flags & DYNAMIC == 0 && alone(p) && real(p)).filter_map(screen).collect()
}
fn screen(p: &DISPLAYCONFIG_PATH_INFO) -> Option<Screen> {
    let device = HSTRING::from(power::source_name(p)?);
    // Without "raw" modes: only what Windows itself offers for this screen.
    let mode = |n| unsafe {
        let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        EnumDisplaySettingsExW(&device, n, &mut m, Default::default()).as_bool().then_some(Mode {
            w: m.dmPelsWidth,
            h: m.dmPelsHeight,
            hz: m.dmDisplayFrequency,
            interlaced: m.Anonymous2.dmDisplayFlags & DM_INTERLACED.0 != 0,
        })
    };
    let now = mode(ENUM_CURRENT_SETTINGS)?;
    // Something else is set to come back: this is a game's doing.
    if mode(ENUM_REGISTRY_SETTINGS).is_some_and(|m| m != now) {
        return None;
    }
    let all: Vec<Mode> = (0..10_000).map_while(|n| mode(ENUM_DISPLAY_SETTINGS_MODE(n))).collect();
    let best = hardware::faster(now, &all)?;
    let header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
        adapterId: p.targetInfo.adapterId,
        id: p.targetInfo.id,
    };
    let mut t = DISPLAYCONFIG_TARGET_DEVICE_NAME { header, ..Default::default() };
    if unsafe { DisplayConfigGetDeviceInfo(&mut t.header) } != 0 {
        return None;
    }
    // Short, and it does not tell what it is made of.
    let id = text(&t.monitorDevicePath).bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    Some(Screen { id: format!("{id:016x}"), name: text(&t.monitorFriendlyDeviceName).trim().into(), hz: now.hz, best })
}

/// Blue screens of the last 30 days, from the event log.
pub fn blue_screens() -> Option<Crashes> {
    events(w!("*[System[Provider[@Name='Microsoft-Windows-WER-SystemErrorReporting'] and (EventID=1001) and TimeCreated[timediff(@SystemTime) <= 2592000000]]]"))
}
fn events(query: PCWSTR) -> Option<Crashes> {
    unsafe {
        let all = Events(EvtQuery(None, w!("System"), query, EvtQueryChannelPath.0 | EvtQueryReverseDirection.0).ok()?);
        let mut c = Crashes::default();
        // The newest comes first. More than this many make no difference.
        while c.count < 500 {
            let (mut one, mut n) = ([0isize; 1], 0);
            match EvtNext(all.0, &mut one, 1000, 0, &mut n) {
                Ok(()) => {}
                Err(e) if e.code() == ERROR_NO_MORE_ITEMS.to_hresult() => break,
                Err(_) => return None,
            }
            let e = Events(EVT_HANDLE(one[0]));
            if c.count == 0 {
                c.last = hardware::event_time(&xml(&e)?)?;
            }
            c.count += 1;
        }
        Some(c)
    }
}
struct Events(EVT_HANDLE);
impl Drop for Events {
    fn drop(&mut self) {
        unsafe {
            let _ = EvtClose(self.0);
        }
    }
}
fn xml(e: &Events) -> Option<String> {
    let (mut b, mut n, mut k) = (vec![0u16; 8192], 0, 0);
    unsafe { EvtRender(None, e.0, EvtRenderEventXml.0, size_of_val(&b[..]) as u32, Some(b.as_mut_ptr() as _), &mut n, &mut k).ok()? };
    b.truncate(n as usize / 2);
    Some(text(&b))
}

/// Whether Windows waits for a restart. The key was there at least since it was last changed.
pub fn restart() -> Restart {
    let keys = [r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending", r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired"];
    keys.iter().filter_map(|k| reg_changed(HKEY_LOCAL_MACHINE, k)).min().map_or(Restart::None, Restart::Waiting)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every start of Windows leaves one of these, so the way to them can be tried on a computer that never crashed.
    #[test]
    fn events_are_counted_and_the_last_has_a_time() {
        let c = events(w!("*[System[Provider[@Name='EventLog'] and (EventID=6005)]]")).unwrap();
        assert!(c.count == 0 || (1_500_000_000..=crate::util::now()).contains(&c.last), "{c:?}");
        assert_eq!(events(w!("*[System[Provider[@Name='Nobody']]]")), Some(Crashes::default()));
    }
}
