//! Updating. The setup of the new version is fetched and checked here and does the rest: it closes this copy, takes its place and
//! starts the new one. If it cannot, it starts this one again, which then says so. Nothing happens without a click.
use crate::jobs::{Link, Msg};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Release, LARGEST, REPO};
use smooth_platform::util::{data_dir, sha256, thread};
use smooth_platform::web;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    data_dir().join("update.json")
}
fn folder() -> PathBuf {
    data_dir().join("update")
}
/// Once nobody needs it any more.
pub fn clean() {
    let _ = std::fs::remove_dir_all(folder());
}
/// Whether the setup has put this copy here. One that was only downloaded has no setup to replace it.
pub fn installed() -> bool {
    std::env::current_exe().is_ok_and(|e| e.with_file_name("unins000.exe").exists())
}

pub fn look(link: &Link) {
    if !release::LOOKS {
        return;
    }
    let link = link.clone();
    thread("update", move || {
        link.send(Msg::Release(match web::get(&format!("https://api.github.com/repos/{REPO}/releases/latest")) {
            Ok(t) => release::read(&t).map_or(Answer::Nothing, Answer::Newest),
            Err(e) if web::missing(&e) => Answer::Nothing,
            Err(_) => Answer::Silence,
        }));
    });
}

/// Fetch the setup, and hand it over when it is exactly what was published.
pub fn fetch(link: &Link, r: Release) {
    let link = link.clone();
    thread("update", move || {
        let done = bytes(&link, &r).and_then(|b| keep(&folder(), &b, &r));
        link.send(Msg::Updated(done));
    });
}
fn bytes(link: &Link, r: &Release) -> Result<Vec<u8>, String> {
    download(&r.url, r.size, |v| link.send(Msg::Fetched(v))).map_err(|e| e.message())
}
/// `told` hears how much of it is there, 0–1, about fifty times.
pub fn download(url: &str, size: u64, told: impl Fn(f32)) -> windows::core::Result<Vec<u8>> {
    let mut last = 0;
    let part = |n: usize| {
        let p = (n as u64 * 100 / size.max(1)).min(100);
        if p >= last + 2 {
            last = p;
            told(p as f32 / 100.0);
        }
    };
    web::fetch(url, LARGEST as usize, part)
}
fn keep(folder: &Path, bytes: &[u8], r: &Release) -> Result<PathBuf, String> {
    save(folder, &format!("VF9Bar-Setup-{}.exe", r.version), bytes, r.size, &r.sum)
}
/// Nothing reaches the disk that is not exactly what was published.
pub fn save(folder: &Path, name: &str, bytes: &[u8], size: u64, sum: &str) -> Result<PathBuf, String> {
    if bytes.len() as u64 != size || sha256(bytes) != sum {
        return Err(tr("The download is not the published file").into());
    }
    let file = folder.join(name);
    let write = || {
        std::fs::create_dir_all(folder)?;
        std::fs::write(&file, bytes)
    };
    write().map_err(|e| e.to_string())?;
    Ok(file)
}

/// Start the setup. It asks this copy to end once it is ready.
pub fn install(setup: &Path) -> Result<(), String> {
    Command::new(setup).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/UPDATE=1"]).spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whatever is not exactly what was published never gets as far as the disk.
    #[test]
    fn only_what_was_published_is_kept() {
        let dir = std::env::temp_dir().join(format!("vf9bar-update-{}", std::process::id()));
        let r = |size, sum: String| Release { version: release::Version(9, 8, 7), size, sum, ..Default::default() };
        for wrong in [r(4, sha256(b"setup")), r(5, sha256(b"other"))] {
            assert!(keep(&dir, b"setup", &wrong).is_err() && !dir.exists());
        }
        let file = keep(&dir, b"setup", &r(5, sha256(b"setup"))).unwrap();
        assert_eq!((file.file_name().unwrap().to_str(), std::fs::read(&file).unwrap()), (Some("VF9Bar-Setup-9.8.7.exe"), b"setup".to_vec()));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
