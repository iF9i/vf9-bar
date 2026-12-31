//! The virtual desktops. Windows writes down for everybody which there are and which one is shown. To change something there
//! are only its shortcuts.
use crate::keys::shortcut;
use crate::{util, Post};
use std::sync::Arc;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_D, VK_F4, VK_LCONTROL, VK_LEFT, VK_LWIN, VK_RIGHT, VK_TAB};

use smooth_core::desks::{current, session_key, sort_out, PLACE};
pub use smooth_core::desks::{Desk, Desks};

fn read(session: Option<&str>) -> Desks {
    let bytes = |name| util::reg_bytes(HKEY_CURRENT_USER, PLACE, name).unwrap_or_default();
    let name = |id: &str| util::reg_text(HKEY_CURRENT_USER, &format!(r"{PLACE}\Desktops\{id}"), "Name").unwrap_or_default().trim().into();
    let ids = bytes("VirtualDesktopIDs");
    let local = session.and_then(|key| util::reg_bytes(HKEY_CURRENT_USER, key, "CurrentVirtualDesktop")).unwrap_or_default();
    sort_out(&ids, current(&ids, &bytes("CurrentVirtualDesktop"), &local, util::win11()), name)
}

struct Event(HANDLE);
unsafe impl Send for Event {}
unsafe impl Sync for Event {}
impl Event {
    fn new() -> Option<Event> {
        unsafe { CreateEventW(None, false, false, None) }.ok().map(Event)
    }
}
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
/// Reports the desktops as long as it is kept.
pub struct Watch(Arc<Event>);
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(self.0 .0);
        }
    }
}
/// Tells at once which there are, and again after every change. Sleeps in between.
pub fn watch(post: Post<Desks>) -> Option<Watch> {
    let stop = Arc::new(Event::new()?);
    let watch = Watch(stop.clone());
    util::thread("desks", move || unsafe {
        let mut id = 0;
        let session = windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(std::process::id(), &mut id).ok().map(|_| session_key(id));
        let mut keys = vec![];
        let arm = |key, event| RegNotifyChangeKeyValue(key, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(event), true).is_ok();
        let mut handles = vec![stop.0];
        for path in std::iter::once(PLACE).chain(session.as_deref()) {
            let Some(changed) = Event::new() else { break };
            let mut key = HKEY::default();
            // The session may not have a VirtualDesktops subkey until a second desktop is made.
            let open = |p: &str, k| RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(p), None, KEY_NOTIFY, k).is_ok();
            if !open(path, &mut key) && (path == PLACE || !open(path.rsplit_once('\\').unwrap().0, &mut key)) {
                continue;
            }
            if !arm(key, changed.0) {
                let _ = RegCloseKey(key);
                continue;
            }
            handles.push(changed.0);
            keys.push((key, changed));
        }
        let mut last = None;
        // Each notification is one-shot. Re-arm only the key that woke us before reading again.
        while !keys.is_empty() {
            let now = read(session.as_deref());
            if last.as_ref() != Some(&now) {
                last = Some(now.clone());
                post(now);
            }
            let event = WaitForMultipleObjects(&handles, false, INFINITE);
            let index = event.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            if index == 0 || index >= handles.len() {
                break;
            }
            let (key, changed) = &keys[index - 1];
            if !arm(*key, changed.0) {
                let _ = RegCloseKey(*key);
                keys.remove(index - 1);
                handles.remove(index);
            }
        }
        for (key, _) in keys {
            let _ = RegCloseKey(key);
        }
    });
    Some(watch)
}

/// So many further to the right, or to the left if it is less than 0. `false` if Windows does not take it.
pub fn go(by: isize) -> bool {
    let step = move || shortcut(&[VK_LCONTROL, VK_LWIN], if by > 0 { VK_RIGHT } else { VK_LEFT });
    if by == 0 || !step() {
        return by == 0;
    }
    if by.abs() > 1 {
        util::thread("desk", move || {
            for _ in 1..by.abs() {
                // One after the other, so that Windows gets to see each of them.
                std::thread::sleep(Duration::from_millis(30));
                step();
            }
        });
    }
    true
}
pub fn add() -> bool {
    shortcut(&[VK_LCONTROL, VK_LWIN], VK_D)
}
/// Close the one that is shown. Its windows move to the one next to it.
pub fn close() -> bool {
    shortcut(&[VK_LCONTROL, VK_LWIN], VK_F4)
}
pub fn task_view() -> bool {
    shortcut(&[VK_LWIN], VK_TAB)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watching_ends_when_nobody_cares() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let w = watch(Arc::new(move |d: Desks| _ = tx.lock().unwrap().send(d))).unwrap();
        assert!(!rx.recv_timeout(Duration::from_secs(5)).unwrap().all.is_empty());
        drop(w);
        let end = loop {
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(_) => {}
                Err(e) => break e,
            }
        };
        assert_eq!(end, std::sync::mpsc::RecvTimeoutError::Disconnected);
    }
}
