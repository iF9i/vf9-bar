//! The batteries of wireless devices: those behind a receiver of Logitech, and those Windows knows from Bluetooth.
//! Devices are only asked, never set, and nothing stays open between two looks.
use crate::{net, Post};
use smooth_core::batteries::{once, Device};
use smooth_core::hidpp::{answer, Answer, Link, Wire};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

/// Every number is a wish to look now, and comes back with the answer to it. A device that sleeps takes a while, so this has a thread of its own.
pub fn start(post: Post<(u64, Vec<Device>)>) -> Sender<u64> {
    let (tx, rx) = channel::<u64>();
    crate::util::thread("batteries", move || {
        let mut links = Links::default();
        while let Ok(first) = rx.recv() {
            let wish = rx.try_iter().last().unwrap_or(first);
            post((wish, look(&mut links)));
        }
    });
    tx
}

/// What was learnt about each connection, so that a level takes a single question the next time.
pub type Links = BTreeMap<String, Link>;

pub fn look(links: &mut Links) -> Vec<Device> {
    let ports = ports();
    links.retain(|key, _| ports.contains_key(key));
    let mut all = vec![];
    for (key, port) in &ports {
        if let Some(mut wires) = Wires::open(port) {
            all.extend(links.entry(key.clone()).or_default().read(&mut wires, key));
        }
    }
    all.extend(net::paired().into_iter().filter(|b| b.connected).filter_map(|b| {
        let id = format!("bluetooth:{}", if b.id.is_empty() { &b.name } else { &b.id });
        Some(Device { id, level: b.battery?, name: b.name, kind: b.kind, ..Default::default() })
    }));
    once(all)
}

/// The two ends of one connection. Windows sorts short and long messages apart.
#[derive(Default)]
struct Port {
    short: Option<String>,
    long: Option<String>,
}

/// Those of Logitech that are here, by what both ends have in common.
fn ports() -> BTreeMap<String, Port> {
    let mut all: BTreeMap<String, Port> = BTreeMap::new();
    for path in interfaces() {
        let p = path.to_lowercase();
        // Over Bluetooth, Windows knows the level itself.
        if !p.contains("vid_046d") || p.contains("{00001812-") || p.contains("{00001124-") {
            continue;
        }
        let end = match shape(&path) {
            Some((0xFF00, 1, 7) | (0xFF43, 0x0301, 7)) => |p: &mut Port, s| p.short = Some(s),
            Some((0xFF00, 2, 20) | (0xFF43, 0x0202 | 0x0302, 20)) => |p: &mut Port, s| p.long = Some(s),
            _ => continue,
        };
        end(all.entry(key(&p)).or_default(), path);
    }
    all.retain(|_, p| p.long.is_some());
    all
}
/// `\\?\hid#vid_046d&pid_c54d&mi_02&col01#8&2a2b3c4d&0&0000#{…}` without what differs between the ends: `&col01` and the last number.
fn key(path: &str) -> String {
    let mut parts = path.split('#').skip(1);
    let (what, place) = (parts.next().unwrap_or(path), parts.next().unwrap_or(""));
    format!("{}#{}", what.split("&col").next().unwrap_or(what), place.rsplit_once('&').map_or(place, |p| p.0))
}

fn interfaces() -> Vec<String> {
    unsafe {
        let mut n = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &GUID_DEVINTERFACE_HID, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        // Something may be plugged in at this moment.
        let mut b = vec![0u16; n as usize + 1024];
        if CM_Get_Device_Interface_ListW(&GUID_DEVINTERFACE_HID, None, &mut b, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

fn open(path: &str, access: GENERIC_ACCESS_RIGHTS) -> Option<Owned<HANDLE>> {
    unsafe { CreateFileW(&HSTRING::from(path), access.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok().map(|h| Owned::new(h)) }
}
/// What it is for, and how long the messages to it are.
fn shape(path: &str) -> Option<(u16, u16, u16)> {
    let h = open(path, GENERIC_ACCESS_RIGHTS(0))?;
    let (mut data, mut caps) = (PHIDP_PREPARSED_DATA::default(), HIDP_CAPS::default());
    unsafe {
        if !HidD_GetPreparsedData(*h, &mut data) {
            return None;
        }
        let known = HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS;
        HidD_FreePreparsedData(data);
        known.then_some((caps.UsagePage, caps.Usage, caps.OutputReportByteLength))
    }
}

struct Wires {
    long: Pipe,
    short: Option<Pipe>,
}
impl Wires {
    fn open(p: &Port) -> Option<Wires> {
        Some(Wires { long: Pipe::open(p.long.as_ref()?)?, short: p.short.as_ref().and_then(|s| Pipe::open(s)) })
    }
}
impl Wire for Wires {
    fn ask(&mut self, question: &[u8], patience: Duration) -> Answer {
        // Hear the answer, whichever end it comes to, before asking.
        self.long.listen();
        if let Some(s) = &mut self.short {
            s.listen();
        }
        let to = if question.len() == 7 { self.short.as_ref() } else { Some(&self.long) };
        if !to.is_some_and(|p| p.write(question)) {
            return Answer::Silence;
        }
        let until = Instant::now() + patience;
        loop {
            // Others may keep the ends busy without an end.
            if Instant::now() >= until {
                return Answer::Silence;
            }
            let ends: Vec<HANDLE> = [Some(&self.long), self.short.as_ref()].into_iter().flatten().filter(|p| p.listening).map(|p| *p.heard).collect();
            let left = until.saturating_duration_since(Instant::now()).as_millis() as u32;
            if ends.is_empty() || unsafe { WaitForMultipleObjects(&ends, false, left) }.0 >= ends.len() as u32 {
                return Answer::Silence;
            }
            for end in [Some(&mut self.long), self.short.as_mut()].into_iter().flatten() {
                if let Some(a) = end.hear().and_then(|r| answer(question, &r)) {
                    return a;
                }
            }
        }
    }
}

/// How long a driver may take to give up what it was doing.
const CANCEL: u32 = 1000;

/// One end. While it listens, Windows writes into `report` and `state`, so those stay where they are.
struct Pipe {
    file: Owned<HANDLE>,
    heard: Owned<HANDLE>,
    state: Box<OVERLAPPED>,
    report: Box<[u8; 64]>,
    listening: bool,
}
impl Pipe {
    fn open(path: &str) -> Option<Pipe> {
        let file = open(path, GENERIC_READ | GENERIC_WRITE)?;
        let heard = unsafe { Owned::new(CreateEventW(None, true, false, None).ok()?) };
        Some(Pipe { file, heard, state: Default::default(), report: Box::new([0; 64]), listening: false })
    }
    fn listen(&mut self) {
        if self.listening {
            return;
        }
        *self.state = OVERLAPPED { hEvent: *self.heard, ..Default::default() };
        // A read that is done at once sets the event as well.
        let r = unsafe { ReadFile(*self.file, Some(&mut self.report[..]), None, Some(&mut *self.state)) };
        self.listening = r.is_ok() || r.is_err_and(|e| e.code() == ERROR_IO_PENDING.to_hresult());
    }
    /// What has arrived, if anything; then it goes on listening.
    fn hear(&mut self) -> Option<Vec<u8>> {
        if !self.listening || unsafe { WaitForSingleObject(*self.heard, 0) } != WAIT_OBJECT_0 {
            return None;
        }
        let mut n = 0;
        let r = unsafe { GetOverlappedResult(*self.file, &*self.state, &mut n, false) };
        self.listening = false;
        r.ok()?;
        let report = self.report[..n as usize].to_vec();
        self.listen();
        Some(report)
    }
    fn write(&self, message: &[u8]) -> bool {
        unsafe {
            let Ok(done) = CreateEventW(None, true, false, None).map(|e| Owned::new(e)) else { return false };
            let (mut state, message, mut n) = (Box::new(OVERLAPPED { hEvent: *done, ..Default::default() }), message.to_vec(), 0);
            if let Err(e) = WriteFile(*self.file, Some(&message), None, Some(&mut *state)) {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return false;
                }
            }
            if WaitForSingleObject(*done, 500) != WAIT_OBJECT_0 && !give_up(&self.file, &state, &done) {
                // The driver still reads from there. Better a few bytes lost than taken away from it.
                Box::leak(state);
                message.leak();
                return false;
            }
            GetOverlappedResult(*self.file, &*state, &mut n, false).is_ok() && n as usize == message.len()
        }
    }
}
/// Ask the driver to stop. `false`: it does not.
unsafe fn give_up(file: &Owned<HANDLE>, state: &OVERLAPPED, done: &Owned<HANDLE>) -> bool {
    unsafe {
        let _ = CancelIoEx(**file, Some(state));
        WaitForSingleObject(**done, CANCEL) == WAIT_OBJECT_0
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        if self.listening && !unsafe { give_up(&self.file, &self.state, &self.heard) } {
            Box::leak(std::mem::take(&mut self.state));
            Box::leak(std::mem::replace(&mut self.report, Box::new([0; 64])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_ends_of_a_receiver_belong_together() {
        let end = |col, last| key(&format!(r"\\?\hid#vid_046d&pid_c54d&mi_02&col0{col}#8&2a2b3c4d&0&000{last}#{{4d1e55b2-f16f-11cf-88cb-001111000030}}"));
        assert_eq!(end(1, 0), "vid_046d&pid_c54d&mi_02#8&2a2b3c4d&0");
        assert_eq!(end(1, 0), end(2, 1));
        assert_ne!(end(1, 0), key(r"\\?\hid#vid_046d&pid_c54d&mi_02&col01#8&99999999&0&0000#{x}"));
        assert_eq!(key("odd"), "odd#");
    }
}
