//! `vf9bar-sensors.exe`: the temperature of the processor for VF9 Bar.
//!
//! The registers it stands in can only be read with a driver, and only an administrator may talk to one. VF9 Bar itself must never be
//! one. So this small program does it, as a Windows service with the rights of Windows: it reads one register, and shares one number.
//! It has no commands. Whoever is signed in can start it and can say "a reading, please", and that is all.
//!
//! The same file puts itself in place and takes itself away again (`setup.rs`).
mod access;
mod check;
mod service;
mod setup;
mod thermometer;

use smooth_core::helper::Outcome;
use std::path::Path;
use std::process::ExitCode;
use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};

/// What went wrong: the code VF9 Bar makes a sentence of, and the details for whoever looks closer.
#[derive(Debug)]
pub struct Failure(pub Outcome, pub String);
pub type Step<T = ()> = Result<T, Failure>;

const HELP: &str = "vf9bar-sensors [option]
  (nothing)         only Windows starts it like this, as a service
  --check [file]    show what is there and change nothing; file: is this the setup of PawnIO as it was published?
  --install [file]  as administrator: put the service in place; file: the setup of PawnIO, needed if that is not installed
  --remove          as administrator: take the service away again; PawnIO stays
  --version";

fn main() -> ExitCode {
    // What is loaded later comes from Windows, too. For the rest see build.rs.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let file = args.get(1).map(Path::new);
    let done = match (args.first().map(|a| a.to_string_lossy()).as_deref(), args.len()) {
        (None, _) => service::run(),
        (Some("--check"), 1 | 2) => check::run(file),
        (Some("--install"), 1 | 2) => setup::install(file),
        (Some("--remove"), 1) => setup::remove(),
        (Some("--version"), 1) => {
            println!("vf9bar-sensors {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        (Some("--help" | "-h" | "/?"), _) => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(Failure(Outcome::Usage, format!("unknown option\n{HELP}"))),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure(o, why)) => {
            eprintln!("vf9bar-sensors: {why}");
            ExitCode::from(o as u8)
        }
    }
}
