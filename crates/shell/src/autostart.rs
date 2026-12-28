//! Starting with Windows. It belongs to the current user and can be undone here or in Task Manager.
use smooth_core::APP;
use smooth_platform::util;
use windows::core::{w, Error, Result, HSTRING};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::WindowsAndMessaging::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

pub fn is_on() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
pub fn set(on: bool) -> Result<()> {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        let exe = std::env::current_exe().unwrap_or_default();
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe.display()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

/// The interface could not be started.
pub fn failed(e: &Error) {
    if std::env::var_os("VF9BAR_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("VF9 Bar"), MB_OK | MB_ICONERROR);
    }
}
