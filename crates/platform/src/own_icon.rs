//! VF9 Bar's logo in the program, the Start menu and the notification area of Windows.
//!
//! The tray icon has a thread to itself: Explorer may take its time to answer.
use crate::util::{hwnd, id};
use crate::Post;
use smooth_core::config::Logo;
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, AtomicU16, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The numbers in shell/build.rs. Windows keeps them in shortcuts.
const fn number(logo: Logo) -> u16 {
    match logo {
        Logo::Clear => 101,
        Logo::Dark => 102,
        Logo::Blue => 103,
        Logo::Aurora => 104,
        Logo::Bird => 105,
        Logo::Light => 106,
    }
}

fn resource(kind: PCWSTR, id: u16) -> Option<&'static [u8]> {
    unsafe {
        let found = FindResourceW(None, PCWSTR(id as _), kind);
        if found.is_invalid() {
            return None;
        }
        let size = SizeofResource(None, found) as usize;
        if size == 0 || size > 1 << 20 {
            return None;
        }
        let bytes = LockResource(LoadResource(None, found).ok()?);
        // The program file stays loaded for the life of the process.
        (!bytes.is_null()).then(|| std::slice::from_raw_parts(bytes.cast(), size))
    }
}

/// In a group, zero means 256 pixels. Each entry ends in a resource number instead of a file offset.
fn largest(group: &[u8]) -> Option<(u16, usize)> {
    let [0, 0, 1, 0, lo, hi, entries @ ..] = group else { return None };
    let count = u16::from_le_bytes([*lo, *hi]) as usize;
    let (entries, _) = entries.as_chunks::<14>();
    let entry = entries.get(..count)?.iter().find(|e| e[..2] == [0, 0])?;
    let size = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
    let id = u16::from_le_bytes([entry[12], entry[13]]);
    (id != 0 && size != 0).then_some((id, size))
}

pub fn picture(logo: Logo) -> Option<crate::image::Pixels> {
    let (id, size) = largest(resource(RT_GROUP_ICON, number(logo))?)?;
    let png = resource(RT_ICON, id)?;
    if png.len() != size || !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    crate::image::decode(png, 160).ok()
}

static ICON: AtomicU16 = AtomicU16::new(number(Logo::Clear));
const CHANGED: u32 = WM_APP + 2;

pub fn choose(logo: Logo) {
    ICON.store(number(logo), Relaxed);
    let h = WINDOW.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd(h)), CHANGED, WPARAM(0), LPARAM(0));
        }
    }
    crate::util::thread("Start shortcut", || {
        // Several quick choices must leave the last one in the file.
        static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = WRITING.lock().unwrap();
        crate::apps::shortcut_icon(ICON.load(Relaxed));
    });
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Settings,
    /// The menu is wanted, at this point of the desktop.
    Menu(i32, i32),
}

const CALLBACK: u32 = WM_APP + 1;
/// Enter or Space on the icon.
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;
static WINDOW: AtomicIsize = AtomicIsize::new(0);
thread_local! {
    static POST: RefCell<Option<Post<Choice>>> = const { RefCell::new(None) };
}

pub fn start(post: Post<Choice>) {
    if WINDOW.load(Relaxed) != 0 {
        return;
    }
    let (made, ready) = std::sync::mpsc::channel();
    crate::util::thread("own icon", move || unsafe {
        POST.set(Some(post));
        let window = window();
        WINDOW.store(window.as_ref().map_or(0, |h| id(*h)), Relaxed);
        let _ = made.send(());
        let Ok(h) = window else { return };
        show(h, false);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        WINDOW.store(0, Relaxed);
    });
    // Only until there is a window, so that `stop` finds it.
    let _ = ready.recv();
}
pub fn stop() {
    let h = WINDOW.load(Relaxed);
    if h == 0 {
        return;
    }
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    // Left behind, it would stay there until the pointer touches it.
    for _ in 0..100 {
        if WINDOW.load(Relaxed) == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// Never shown, but not a message window either: those do not hear that there is a new taskbar.
unsafe fn window() -> Result<HWND> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let name = w!("VF9BarIcon");
        // It is there already the second time.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: name, ..Default::default() });
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name, &HSTRING::from(smooth_core::APP), WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None)
    }
}

fn about(h: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() }
}
unsafe fn show(h: HWND, changed: bool) {
    unsafe {
        let mut n = about(h);
        n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        n.uCallbackMessage = CALLBACK;
        for (to, from) in n.szTip.iter_mut().zip(smooth_core::APP.encode_utf16()) {
            *to = from;
        }
        if let Ok(hi) = GetModuleHandleW(None) {
            let (w, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            n.hIcon = LoadImageW(Some(hi.into()), PCWSTR(ICON.load(Relaxed) as _), IMAGE_ICON, w, h, LR_SHARED).map(|i| HICON(i.0)).unwrap_or_default();
        }
        if changed && Shell_NotifyIconW(NIM_MODIFY, &n).as_bool() {
            return;
        }
        // A change of scale is told like a new taskbar, but the old icon is still there, and in the old size.
        let _ = Shell_NotifyIconW(NIM_DELETE, &n);
        if Shell_NotifyIconW(NIM_ADD, &n).as_bool() {
            let _ = KillTimer(Some(h), 1);
            n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &n);
        } else {
            // Right after signing in Explorer may not be ready yet.
            SetTimer(Some(h), 1, 3000, None);
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            CALLBACK => {
                let choice = match l.0 as u32 & 0xffff {
                    NIN_SELECT | NIN_KEYSELECT => Some(Choice::Settings),
                    WM_CONTEXTMENU => {
                        // We may only take the keyboard as long as the click counts as ours.
                        let _ = SetForegroundWindow(h);
                        Some(Choice::Menu(w.0 as i16 as i32, (w.0 >> 16) as i16 as i32))
                    }
                    _ => None,
                };
                if let Some(c) = choice {
                    POST.with_borrow(|p| p.iter().for_each(|p| p(c)));
                }
            }
            CHANGED => show(h, true),
            WM_TIMER => show(h, false),
            WM_CLOSE => {
                let _ = Shell_NotifyIconW(NIM_DELETE, &about(h));
                let _ = DestroyWindow(h);
            }
            WM_DESTROY => PostQuitMessage(0),
            _ if m == RegisterWindowMessageW(w!("TaskbarCreated")) => show(h, false),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_big_picture_has_its_own_resource_number() {
        let mut group = vec![0, 0, 1, 0, 2, 0];
        group.extend([16, 16, 0, 0, 1, 0, 32, 0, 90, 0, 0, 0, 1, 0]);
        group.extend([0, 0, 0, 0, 1, 0, 32, 0, 4, 3, 2, 0, 6, 5]);
        assert_eq!(largest(&group), Some((0x506, 0x20304)));
        for n in 0..group.len() {
            assert_eq!(largest(&group[..n]), None);
        }
        group[4] = 1;
        assert_eq!(largest(&group), None);
        group[4] = 2;
        group[28..32].fill(0);
        assert_eq!(largest(&group), None);
    }
}
