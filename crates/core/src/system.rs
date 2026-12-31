//! Differences between the Windows shells that VF9 Bar supports.

pub fn win10(build: u32) -> bool {
    (19041..22000).contains(&build)
}

/// The disk page was added after the last Windows 10 servicing branch.
pub fn disk_management(build: u32, target: &str) -> bool {
    win10(build) && target == "ms-settings:disksandvolumes"
}

/// GETSTATE omits ALWAYSONTOP since Windows 7. Only AUTOHIDE (bit 0) can be compared.
pub fn taskbar_restored(wanted: u32, actual: u32) -> bool {
    wanted & 1 == actual & 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_windows_10_needs_the_disk_snap_in() {
        for build in [19041, 19042, 19043, 19044, 19045, 22000, 26100] {
            assert_eq!(disk_management(build, "ms-settings:disksandvolumes"), build < 22000);
            assert!(!disk_management(build, "ms-settings:storagesense"));
        }
        assert!(!win10(0));
    }

    #[test]
    fn taskbar_readback_ignores_only_the_old_always_on_top_flag() {
        assert!(taskbar_restored(2, 0));
        assert!(taskbar_restored(3, 1));
        assert!(!taskbar_restored(0, 1));
        assert!(!taskbar_restored(1, 0));
    }
}
