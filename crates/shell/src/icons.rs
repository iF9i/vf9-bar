//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image, web, wins};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Covers of playlists, by their address.
pub const COVER: &str = "cover:";
const COVER_BYTES: usize = 4 << 20;

/// A pin can name the program file, its Start entry or a shortcut on the taskbar.
pub fn own(apps: &[(&str, &str)], shortcuts: &[smooth_core::tasks::Shortcut]) -> Vec<String> {
    let Ok(exe) = std::env::current_exe() else { return vec![] };
    let exe = exe.to_string_lossy();
    let mut keys = vec![exe.to_string()];
    for &(id, target) in apps {
        if target.eq_ignore_ascii_case(&exe) {
            keys.push(id.into());
        }
    }
    for s in shortcuts.iter().filter(|s| s.program.eq_ignore_ascii_case(&exe)) {
        keys.push(s.id.clone());
        if !s.file.is_empty() {
            keys.push(s.file.clone());
        }
    }
    keys
}

/// Before the id of an app: its icon without the tile behind it.
pub const MARK: &str = "mark:";
/// Before that: for light glass, where white cannot be seen.
pub const INK: &str = "ink:";

/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix(INK) {
        return load(p, window).map(image::inked);
    }
    if let Some(p) = key.strip_prefix(MARK) {
        let whole = load(p, window)?;
        return Some(image::off_tile(&whole).unwrap_or(whole));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if let Some(u) = key.strip_prefix(COVER) {
        let picture = smooth_core::music::is_cover(u).then(|| web::fetch(u, COVER_BYTES, |_| {}).ok())?;
        return image::decode(&picture?, 96).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    // Without an icon in the program Windows would only give a blank one.
    let own = window.filter(|_| ext == "exe" && !apps::has_icon(key)).and_then(wins::icon);
    own.or_else(|| apps::icon(key, SIZE.load(Relaxed))).or_else(|| apps::sender_icon(key)).or_else(|| window.and_then(wins::icon))
}
