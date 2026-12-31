//! `--check`: what there is, in words. It changes nothing, and an administrator sees more of it than others.
use crate::setup::{self, Folder, RIGHTS};
use crate::thermometer::{self, Thermometer};
use crate::{access, Failure, Step};
use smooth_core::helper::{self, Cpu, Outcome, Reading};
use smooth_platform::sensors::{look, second};
use std::path::Path;
use windows::core::{Owned, Result, HSTRING};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::Authorization::{SE_KERNEL_OBJECT, SE_SERVICE};
use windows::Win32::Security::DACL_SECURITY_INFORMATION;
use windows::Win32::Storage::FileSystem::READ_CONTROL;
use windows::Win32::System::Memory::OpenFileMappingW;
use windows::Win32::System::Services::*;
use windows::Win32::System::Threading::{OpenEventW, SYNCHRONIZATION_ACCESS_RIGHTS};

pub fn run(setup: Option<&Path>) -> Step {
    if let Some(p) = setup {
        setup::genuine(p).map_err(|e| Failure(Outcome::Mismatch, e))?;
        println!("the setup of PawnIO as it was published, with a valid signature");
        return Ok(());
    }
    let cpu = Cpu::this();
    println!("program        vf9bar-sensors {}, format {}", env!("CARGO_PKG_VERSION"), helper::FORMAT);
    println!("administrator  {}", if setup::administrator() { "yes" } else { "no" });
    println!("processor      {}, family {:X}h, model {:X}h: {}", cpu.name, cpu.family, cpu.model, cpu.way().map_or_else(|t| format!("no temperature ({t:?})"), |w| format!("{w:?}")));
    println!("PawnIO         {}", thermometer::driver());
    println!("read directly  {}", Thermometer::new(&cpu).map(|t| t.read()).map_or_else(|t| words(Err(t)), |r| r.map_or("busy".into(), words)));
    println!("folder         {}", folder().unwrap_or_else(|e| e.message()));
    println!("service        {}", service().unwrap_or_else(|e| e.message()));
    println!("shared         {}", shared());
    for (what, list) in [
        ("memory", unsafe { OpenFileMappingW(READ_CONTROL.0, false, &HSTRING::from(helper::MEMORY)) }),
        ("event", unsafe { OpenEventW(SYNCHRONIZATION_ACCESS_RIGHTS(READ_CONTROL.0), false, &HSTRING::from(helper::WAKE)) }),
    ] {
        println!("rights         {what}: {}", list.and_then(|h| kernel_object(unsafe { Owned::new(h) })).unwrap_or_else(|e| e.message()));
    }
    Ok(())
}
fn words(r: Reading) -> String {
    r.map_or_else(|t| format!("nothing ({t:?})"), |t| format!("{t:.1} degrees"))
}
fn kernel_object(h: Owned<HANDLE>) -> Result<String> {
    access::of(*h, SE_KERNEL_OBJECT, DACL_SECURITY_INFORMATION)
}
fn folder() -> Result<String> {
    let path = setup::place()?;
    let f = Folder::open(&path)?;
    let own = std::env::current_exe().and_then(std::fs::read).unwrap_or_default();
    let (service, old, new) = f.programs(0)?;
    let there = match std::fs::read(path.join(if service.is_some() { old } else { new })) {
        Ok(b) if b == own => "this same program",
        Ok(_) => "another version of this program",
        Err(_) => "no program",
    };
    let right = if f.access()? == access::Access::new(access::FOLDER)?.text(RIGHTS)? { "as they should be" } else { "NOT as they should be" };
    Ok(format!("{}: {there}, rights {right}: {}", path.display(), f.access()?))
}
fn service() -> Result<String> {
    unsafe {
        let all = Owned::new(OpenSCManagerW(None, None, SC_MANAGER_CONNECT)?);
        let name = HSTRING::from(helper::SERVICE);
        let s = Owned::new(OpenServiceW(*all, &name, SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG)?);
        let mut now = SERVICE_STATUS::default();
        QueryServiceStatus(*s, &mut now)?;
        let (start, account, path) = setup::configuration(*s)?;
        let rights = OpenServiceW(*all, &name, READ_CONTROL.0).and_then(|h| access::of(HANDLE(Owned::new(h).0), SE_SERVICE, DACL_SECURITY_INFORMATION)).unwrap_or_else(|e| e.message());
        Ok(format!(
            "{}, starts {}, as {}: {}\n               rights: {rights}",
            if now.dwCurrentState == SERVICE_STOPPED { "at rest" } else { "running" },
            if start == SERVICE_DEMAND_START { "when asked" } else { "NOT when asked" },
            account,
            path,
        ))
    }
}
fn shared() -> String {
    match look(helper::MEMORY) {
        None => "nothing".into(),
        Some((helper::HEAD, slot)) => helper::unpack(slot).map_or("no reading yet".into(), |(at, r)| format!("{}, {} s ago", words(r), second().wrapping_sub(at))),
        Some((head, _)) => format!("format {}", head >> 32),
    }
}
