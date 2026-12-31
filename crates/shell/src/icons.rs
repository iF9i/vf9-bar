//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image, vault, web, wins};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Are they seen on a light ground? Some apps have another picture for it.
pub static LIGHT: AtomicBool = AtomicBool::new(false);

/// Do full squares get round corners?
pub static ROUND: AtomicBool = AtomicBool::new(false);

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
/// Windows can give Antigravity a generic shortcut icon. The desktop app ships its own.
pub const ANTIGRAVITY: &str = "service:antigravity";

/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    // Windows cannot look into the pictures that were copied.
    let ours = |p, max| vault::ours(p).then(|| image::decode(&vault::read(p).ok()?, max).ok()).flatten();
    if let Some(p) = key.strip_prefix("preview:") {
        return ours(p, 256).or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix(BIG) {
        let big = crate::jobs::BIG;
        return ours(p, big).or_else(|| image::load(p, big).ok()).or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix(INK) {
        return load(p, window).map(image::inked);
    }
    if key == ANTIGRAVITY {
        let local = std::env::var_os("LOCALAPPDATA").map(|p| std::path::PathBuf::from(p).join("Programs"));
        let system = std::env::var_os("ProgramFiles").map(std::path::PathBuf::from);
        return local.into_iter().chain(system).find_map(|dir| {
            let path = dir.join(r"Antigravity\resources\app.asar.unpacked\icon.ico");
            image::load(path.to_str()?, SIZE.load(Relaxed) as u32).ok()
        });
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
    let round = |p| if ROUND.load(Relaxed) { image::round_off(p) } else { p };
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, SIZE.load(Relaxed).max(96) as u32).ok().map(round);
    }
    // Without an icon in the program Windows would only give a blank one.
    let own = window.filter(|_| matches!(ext.as_str(), "exe" | "lnk") && !apps::has_icon(key)).and_then(wins::icon);
    let app = || apps::icon(key, SIZE.load(Relaxed), LIGHT.load(Relaxed));
    own.or_else(app).or_else(|| apps::sender_icon(key)).or_else(|| window.and_then(wins::icon)).map(round)
}
