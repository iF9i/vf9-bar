//! Getting the temperature of the processor when no other program reads it. The setup of the PawnIO driver is fetched and checked here, and
//! `vf9bar-sensors.exe` puts itself in place. Only that step is done as administrator, and Windows asks about it first.
use crate::jobs::{Link, Msg};
use crate::update::{download, save};
use smooth_core::helper::{driver, Outcome, Trouble, EXE};
use smooth_core::i18n::tr;
use smooth_platform::sensors::driver_ready;
use smooth_platform::util::{data_dir, elevated, thread, Elevated};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use windows::Win32::Foundation::ERROR_CANCELLED;

pub enum News {
    /// So much of the driver's setup has arrived, 0–1.
    Fetched(f32),
    /// It is up to Windows now.
    Asking,
    /// In place, or what went wrong. With a word for the user either way.
    Added(Result<&'static str, String>),
    Removed(Result<(), String>),
}

/// `owner`: the window it was asked for in. Windows brings its question to the front for that one.
pub fn add(link: &Link, owner: isize) {
    let link = link.clone();
    thread("helper", move || {
        let done = ready().and_then(|()| fetch(&link)).and_then(|setup| {
            link.send(Msg::Helper(News::Asking));
            let Some(path) = setup else { return run("--install", owner) };
            let done = run(&format!("--install \"{}\"", path.display()), owner);
            discard(&path);
            done
        });
        link.send(Msg::Helper(News::Added(done)));
    });
}
pub fn remove(link: &Link, owner: isize) {
    let link = link.clone();
    thread("helper", move || {
        let done = ready().and_then(|()| run("--remove", owner).map(drop));
        link.send(Msg::Helper(News::Removed(done)));
    });
}

/// A portable data folder may hold somebody else's files too.
fn discard(path: &Path) {
    let _ = std::fs::remove_file(path);
    if let Some(folder) = path.parent() {
        let _ = std::fs::remove_dir(folder);
    }
}

/// The setup of the driver, or nothing if that is installed.
fn fetch(link: &Link) -> Result<Option<PathBuf>, String> {
    if driver_ready() {
        return Ok(None);
    }
    // Whoever is asked for an administrator next looks from another folder.
    let folder = std::path::absolute(data_dir().join("helper")).map_err(|e| e.to_string())?;
    let b = download(driver::URL, driver::SIZE, |v| link.send(Msg::Helper(News::Fetched(v)))).map_err(|_| tr("Could not download PawnIO. Check your internet connection."))?;
    save(&folder, "PawnIO_setup.exe", &b, driver::SIZE, driver::SUM).map(Some)
}
/// Keep the handle after a timeout. A new attempt must not race the old one, even over the download.
static PENDING: Mutex<Option<Elevated>> = Mutex::new(None);
fn ready() -> Result<(), String> {
    let mut pending = PENDING.lock().unwrap();
    if let Some(p) = pending.as_ref() {
        if p.wait(0).map_err(|e| e.message())?.is_none() {
            return Err(tr("The helper is still running. Try again later.").into());
        }
        *pending = None;
    }
    Ok(())
}
fn run(args: &str, owner: isize) -> Result<&'static str, String> {
    let exe = std::env::current_exe().map(|e| e.with_file_name(EXE)).ok().filter(|e| e.exists());
    let exe = exe.ok_or(tr("The helper is missing. Install VF9 Bar with its setup."))?;
    let p = match elevated(&exe.to_string_lossy(), args, owner) {
        Ok(p) => p,
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Err(tr("Nothing changed. Windows needs your permission.").into()),
        Err(e) => return Err(e.message()),
    };
    // PawnIO alone may take three minutes.
    let error = match p.wait(300_000) {
        Ok(Some(code)) => return ended(Outcome::of(code)).map_err(String::from),
        Ok(None) => tr("The helper took too long. Try again later.").into(),
        Err(e) => e.message(),
    };
    *PENDING.lock().unwrap() = Some(p);
    Err(error)
}
/// `None`: it was stopped in the middle, by a program that looks for viruses for example.
fn ended(o: Option<Outcome>) -> Result<&'static str, &'static str> {
    Err(match o {
        Some(Outcome::Done) => return Ok(tr("It is in the Processor panel now")),
        Some(Outcome::Restart) => return Ok(tr("Restart Windows once, then it appears")),
        Some(Outcome::NotAdministrator) => tr("Windows did not allow it"),
        Some(Outcome::Mismatch) => tr("The download is not the published file"),
        Some(Outcome::Driver) => tr("The PawnIO setup failed. Uninstall any older PawnIO first."),
        Some(Outcome::Blocked) => trouble(Trouble::Blocked),
        Some(Outcome::Service) => trouble(Trouble::Silent),
        Some(Outcome::Folder) => tr("The folder “VF9 Bar Sensors” in Program Files was changed. Delete it and try again."),
        Some(Outcome::Left) => tr("Part of the helper is still in use. Restart Windows and try again."),
        Some(Outcome::Usage | Outcome::Copy | Outcome::Missing) | None => tr("The helper was stopped before it was in place"),
    })
}
/// Why there is no temperature, in a sentence.
pub fn trouble(t: Trouble) -> &'static str {
    match t {
        Trouble::Driver => tr("The PawnIO driver is missing or too old"),
        Trouble::Blocked => tr("Memory integrity or an anti-cheat blocks PawnIO"),
        Trouble::Processor => tr("VF9 Bar cannot read the temperature of this processor"),
        Trouble::Virtual => tr("A virtual machine has no temperature sensors"),
        Trouble::Reading => tr("The processor gives no valid temperature"),
        Trouble::Silent => tr("The helper does not start"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::i18n::known;
    #[test]
    fn only_the_download_goes() {
        let dir = std::env::temp_dir().join(format!("vf9bar-helper-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let (file, other) = (dir.join("PawnIO_setup.exe"), dir.join("other"));
        std::fs::write(&file, b"setup").unwrap();
        std::fs::write(&other, b"keep").unwrap();
        discard(&file);
        assert!(!file.exists() && other.exists());
        std::fs::remove_file(other).unwrap();
        std::fs::write(&file, b"setup").unwrap();
        discard(&file);
        assert!(!dir.exists());
    }
    #[test]
    #[ignore = "fetches the setup of PawnIO from the internet"]
    fn the_pinned_setup_can_be_fetched() {
        let b = download(driver::URL, driver::SIZE, |_| {}).unwrap();
        assert_eq!((b.len() as u64, smooth_platform::util::sha256(&b).as_str()), (driver::SIZE, driver::SUM));
    }
    #[test]
    fn every_end_has_a_sentence_in_every_language() {
        for t in Trouble::ALL {
            assert!(known(trouble(t)), "{t:?}");
        }
        for o in Outcome::ALL.map(Some).into_iter().chain([None]) {
            let good = matches!(o, Some(Outcome::Done | Outcome::Restart));
            let r = ended(o);
            assert!(r.is_ok() == good && known(r.unwrap_or_else(|e| e)), "{o:?}");
        }
    }
}
