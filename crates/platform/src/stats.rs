//! Processor, graphics card, memory, disks, network traffic. Read only while something shows them.
use crate::drives::{self, ask};
use crate::gpu::{Gpu, Meter};
use crate::pdh::{Counter, Query};
use smooth_core::hardware::Heat;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
    /// Of the hottest drive it is on.
    pub heat: Option<Heat>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Processor {
    pub name: String,
    pub mhz: Option<u32>,
    pub sensors: smooth_core::sensors::Sensors,
    /// Where they come from, or why they do not.
    pub source: crate::sensors::Source,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    pub processor: Processor,
    pub gpu: Option<Gpu>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    /// Of the processor or the graphics card, 0–1.
    pub load: f32,
    pub memory: u64,
}
/// What a list of programs is sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Top {
    Memory,
    Processor,
    Gpu,
}
/// The hungriest programs, for each way to sort them that is on show.
pub type Tops = HashMap<Top, Vec<Process>>;
/// What is on show besides the loads that cost nothing to read.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ask {
    pub disks: bool,
    pub disk_activity: bool,
    /// Temperatures of the drives.
    pub disk_heat: bool,
    /// Temperature and fan of the processor.
    pub sensors: bool,
    /// Its name and how fast it runs.
    pub clock: bool,
    pub gpu: bool,
    pub top_memory: bool,
    pub top_processor: bool,
    pub top_gpu: bool,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant)>,
    /// Idle time and clock of each drive, by its number.
    drives: HashMap<u32, (i64, i64)>,
    /// How warm they were, by letter, and when.
    heat: Option<(Instant, HashMap<char, Heat>)>,
    /// `(creation_time, kernel + user)` per PID for `top()`.
    per_process: HashMap<u32, (u64, u64)>,
    process_total: u64,
    top_at: Option<Instant>,
    clock: Option<Clock>,
    sensors: crate::sensors::Reader,
    gpu: Option<Meter>,
}

/// How fast the processor runs, as Task Manager has it: its usual speed times what Windows says it makes of it.
struct Clock {
    name: String,
    usual: u32,
    query: Query,
    performance: Counter,
}
impl Clock {
    fn new() -> Option<Self> {
        const KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
        const ROOT: windows::Win32::System::Registry::HKEY = windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
        let query = Query::new()?;
        let performance = query.add(w!(r"\Processor Information(_Total)\% Processor Performance"))?;
        query.read();
        let name = crate::util::reg_text(ROOT, KEY, "ProcessorNameString").unwrap_or_default();
        Some(Clock { name: smooth_core::sensors::short_name(&name), usual: crate::util::reg_u32(ROOT, KEY, "~MHz")?, query, performance })
    }
    fn read(&self) -> Processor {
        self.query.read();
        let mhz = self.performance.value().map(|p| (self.usual as f64 * p / 100.0) as u32).filter(|m| *m > 0);
        Processor { name: self.name.clone(), mhz, ..Default::default() }
    }
}

/// Keep `slot` filled for as long as it is needed.
fn needed<T>(slot: &mut Option<T>, wanted: bool, make: fn() -> Option<T>) -> Option<&mut T> {
    match (wanted, slot.is_some()) {
        (false, _) => *slot = None,
        (true, false) => *slot = make(),
        _ => {}
    }
    slot.as_mut()
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    pub fn sample(&mut self, ask: Ask) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let mut list = if ask.disks { disks() } else { vec![] };
        if ask.disk_activity && !list.is_empty() {
            self.activity(&mut list);
        } else {
            self.drives.clear();
        }
        if ask.disk_heat {
            self.heat(&mut list);
        } else {
            self.heat = None;
        }
        let mut processor = needed(&mut self.clock, ask.clock, Clock::new).map(|c| c.read()).unwrap_or_default();
        if ask.sensors {
            (processor.sensors, processor.source) = self.sensors.processor();
        }
        let gpu = needed(&mut self.gpu, ask.gpu, Meter::new).and_then(|g| g.sample());
        Stats { cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 }, processor, gpu, mem_used: m.ullTotalPhys - m.ullAvailPhys, mem_total: m.ullTotalPhys, disks: list, down, up }
    }

    /// A drive takes its time to answer, up to a third of a second, and warms up slowly. So it is not asked every time.
    fn heat(&mut self, disks: &mut [Disk]) {
        const AGAIN: Duration = Duration::from_secs(10);
        if self.heat.as_ref().is_none_or(|h| h.0.elapsed() >= AGAIN) {
            let mut seen = HashMap::new();
            let mut of = |letter| {
                let all = drives::under(letter).into_iter().filter_map(|n| *seen.entry(n).or_insert_with(|| drives::heat(n)));
                all.max_by(|a: &Heat, b| a.now.total_cmp(&b.now))
            };
            let all = disks.iter().filter_map(|d| Some((d.letter, of(d.letter)?))).collect();
            self.heat = Some((Instant::now(), all));
        }
        let all = self.heat.as_ref().map(|h| &h.1);
        disks.iter_mut().for_each(|d| d.heat = all.and_then(|h| h.get(&d.letter)).copied());
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = std::collections::HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_times(n)) else { continue };
            seen.insert(n, now);
            d.busy = self.drives.get(&n).map_or(0.0, |was| busy(*was, now));
        }
        self.drives = seen;
    }

    /// Drop cached per-process timings so reopening the widget starts fresh.
    fn clear_top(&mut self) {
        self.per_process.clear();
        self.process_total = 0;
        self.top_at = None;
    }

    /// The hungriest programs, processes of one program added together. One look serves every list.
    pub fn tops(&mut self, n: usize, ask: Ask) -> Tops {
        let mut out = Tops::new();
        if ask.top_gpu {
            out.insert(Top::Gpu, self.gpu.as_ref().map_or(vec![], |g| g.top(n)));
        }
        if !ask.top_memory && !ask.top_processor {
            self.clear_top();
            return out;
        }
        let mut all = self.processes();
        if ask.top_memory {
            all.sort_by_key(|p| std::cmp::Reverse(p.memory));
            out.insert(Top::Memory, all.iter().take(n).cloned().collect());
        }
        if ask.top_processor {
            all.sort_by(|a, b| b.load.total_cmp(&a.load).then(b.memory.cmp(&a.memory)));
            all.truncate(n);
            out.insert(Top::Processor, all);
        }
        out
    }
    fn processes(&mut self) -> Vec<Process> {
        let now = Instant::now();
        // When the widget was closed (e.g. with no stats island on the bar), old deltas are stale.
        if self.top_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.clear_top();
        }
        let mut by_exe: HashMap<String, (f32, u64)> = HashMap::new();
        let mut seen = HashMap::with_capacity(self.per_process.len());
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        let mut buf = [0u16; 1024];
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![] };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let mut c = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
                    let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let mut len = buf.len() as u32;
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let (created, used) = (ft(a), ft(k) + ft(u));
                    let cpu = process_cpu(self.per_process.get(&pid).copied(), created, used, dt);
                    seen.insert(pid, (created, used));
                    if !exe.is_empty() {
                        let entry = by_exe.entry(exe).or_insert((0.0, 0));
                        entry.0 += cpu;
                        entry.1 += c.PrivateWorkingSetSize as u64;
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        self.top_at = Some(now);
        by_exe.into_iter().map(|(exe, (load, memory))| Process { exe, load, memory }).collect()
    }
}

fn process_cpu(old: Option<(u64, u64)>, created: u64, used: u64, dt: u64) -> f32 {
    match old {
        // Ignore a reused PID so a new process does not inherit an old one's CPU delta.
        Some((old_created, old_used)) if old_created == created && dt > 0 => used.saturating_sub(old_used) as f32 / dt as f32,
        _ => 0.0,
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// The number of the drive a letter is on. A volume over several drives has none.
fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
fn drive_times(n: u32) -> Option<(i64, i64)> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| (p.IdleTime, p.QueryTime))
}

/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.filter(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) == FIXED }).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed()
        .into_iter()
        .filter_map(|letter| unsafe {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, busy: 0.0, heat: None })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
    #[test]
    fn process_cpu_ignores_reused_pids_and_clears_state() {
        assert_eq!(process_cpu(None, 10, 50, 100), 0.0);
        assert_eq!(process_cpu(Some((10, 20)), 10, 45, 100), 0.25);
        assert_eq!(process_cpu(Some((10, 20)), 99, 45, 100), 0.0);
        let mut s = Sampler { process_total: 123, top_at: Some(Instant::now()), ..Default::default() };
        s.per_process.insert(42, (10, 20));
        s.clear_top();
        assert!(s.per_process.is_empty());
        assert_eq!(s.process_total, 0);
        assert!(s.top_at.is_none());
    }
    #[test]
    fn sample_skips_disks_and_clears_drive_history_when_unused() {
        let mut s = Sampler::default();
        s.drives.insert(0, (10, 20));
        let out = s.sample(Ask::default());
        assert!(out.disks.is_empty() && out.gpu.is_none() && out.processor == Processor::default());
        assert!(s.drives.is_empty());
    }
}
