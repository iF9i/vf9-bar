//! Starting with Windows, including a copy that moved.
use smooth_core::APP;
use smooth_platform::util;
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// Whether what stands there still starts something.
fn starts(entry: &str) -> bool {
    let there = |p: &str| Path::new(p).is_file();
    there(&smooth_core::removal::split(entry, there).0)
}
pub fn is_on() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some_and(|e| starts(&e))
}
/// The copy that was to start with Windows is gone or lies elsewhere now: then it is this one. Another copy that is
/// still there was chosen, and stays.
pub fn mend() {
    if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some_and(|e| !starts(&e)) {
        let _ = util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe().display()));
    }
}
pub fn set(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe().display()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::starts;
    #[test]
    fn notices_that_the_copy_to_start_is_gone() {
        let here = std::env::current_exe().unwrap().display().to_string();
        assert!(starts(&format!("\"{here}\"")) && starts(&here) && starts(&format!("\"{here}\" --later")));
        for gone in [format!("\"{here}.gone.exe\""), String::new(), r#""C:\Nowhere\vf9bar.exe"#.into()] {
            assert!(!starts(&gone), "{gone}");
        }
    }
}
