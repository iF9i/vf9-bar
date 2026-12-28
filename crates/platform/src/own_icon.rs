//! Our own icon in the notification area of Windows, for when the main screen keeps its taskbar.
//!
//! It has a thread to itself: Explorer may take its time to answer, and an open menu holds up the thread it belongs to.
use crate::util::{hwnd, id};
use crate::Post;
use smooth_core::i18n::{rtl, tr};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Settings,
    Quit,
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
        dark_menus();
        add(h);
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
unsafe fn add(h: HWND) {
    unsafe {
        let mut n = about(h);
        n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        n.uCallbackMessage = CALLBACK;
        for (to, from) in n.szTip.iter_mut().zip(smooth_core::APP.encode_utf16()) {
            *to = from;
        }
        // The icon of the program is the first one in it.
        if let Ok(hi) = GetModuleHandleW(None) {
            let (w, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            n.hIcon = LoadImageW(Some(hi.into()), PCWSTR(1 as _), IMAGE_ICON, w, h, LR_SHARED).map(|i| HICON(i.0)).unwrap_or_default();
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

/// Without this the menu is white while Windows is dark. The function has a number instead of a name; without it nothing changes.
unsafe fn dark_menus() {
    const SET_PREFERRED_APP_MODE: usize = 135;
    const ALLOW_DARK: i32 = 1;
    unsafe {
        let Ok(l) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        if let Some(f) = GetProcAddress(l, PCSTR(SET_PREFERRED_APP_MODE as _)) {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            set(ALLOW_DARK);
        }
    }
}

unsafe fn menu(h: HWND, x: i32, y: i32) -> Option<Choice> {
    unsafe {
        let m = CreatePopupMenu().ok()?;
        let _ = AppendMenuW(m, MF_STRING, 1, &HSTRING::from(tr("Settings")));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(m, MF_STRING, 2, &HSTRING::from(tr("Quit")));
        let _ = SetMenuDefaultItem(m, 1, 0);
        // Otherwise a click elsewhere does not close it.
        let _ = SetForegroundWindow(h);
        let way = if rtl() { TPM_LAYOUTRTL } else { Default::default() };
        let chosen = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | way).0, x, y, h, None);
        let _ = DestroyMenu(m);
        match chosen.0 {
            1 => Some(Choice::Settings),
            2 => Some(Choice::Quit),
            _ => None,
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            CALLBACK => {
                let choice = match l.0 as u32 & 0xffff {
                    NIN_SELECT | NIN_KEYSELECT => Some(Choice::Settings),
                    WM_CONTEXTMENU => menu(h, w.0 as i16 as i32, (w.0 >> 16) as i16 as i32),
                    _ => None,
                };
                if let Some(c) = choice {
                    POST.with_borrow(|p| p.iter().for_each(|p| p(c)));
                }
            }
            WM_TIMER => add(h),
            WM_CLOSE => {
                let _ = Shell_NotifyIconW(NIM_DELETE, &about(h));
                let _ = DestroyWindow(h);
            }
            WM_DESTROY => PostQuitMessage(0),
            _ if m == RegisterWindowMessageW(w!("TaskbarCreated")) => add(h),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
