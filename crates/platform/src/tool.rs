//! Running the command-line tools other programs bring, without anybody noticing: no window, below normal priority, in an empty folder of
//! ours, for a limited time, and together with everything they start.
#[cfg(not(test))]
use crate::util::data_dir;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver};
use std::time::{Duration, Instant};
#[cfg(test)]
use tests::data_dir;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Threading::*;

/// More than any of them has to say.
const MOST: u64 = 8 << 20;

/// What would make a tool work for another account than the one it is signed in to, or send the bill to a key.
const LEAVE_OUT: [&str; 15] = [
    "ANTHROPIC_",
    "CLAUDECODE",
    "CLAUDE_CODE_",
    "CLAUDE_AGENT_",
    "OPENAI_",
    "CODEX_API_KEY",
    "CODEX_ACCESS_TOKEN",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "GOOGLE_CLOUD_",
    "GOOGLE_APPLICATION_CREDENTIALS",
    "GOOGLE_GENAI_",
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
];
fn left_out(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_uppercase();
    LEAVE_OUT.iter().any(|x| if x.ends_with('_') { name.starts_with(x) } else { name == *x })
}

/// The program behind a command: first the places it is known to be in, then where the shell would look, then where the usual
/// installers put such things. Scripts (`.cmd`) count, as they are what npm leaves.
pub fn find(name: &str, extra_places: &[PathBuf]) -> Option<PathBuf> {
    let dir = |v: &str, rest: &str| std::env::var_os(v).map(|d| PathBuf::from(d).join(rest));
    let path = std::env::var_os("PATH").unwrap_or_default();
    // A copy that runs since before the installation does not have the new PATH.
    let usual = [dir("APPDATA", "npm"), dir("LOCALAPPDATA", r"Microsoft\WinGet\Links"), dir("USERPROFILE", r".local\bin"), dir("USERPROFILE", r"scoop\shims")];
    let dirs = std::env::split_paths(&path).chain(usual.into_iter().flatten()).filter(|d| d.is_absolute());
    let there = dirs.flat_map(|d| ["exe", "cmd"].map(|e| d.join(format!("{name}.{e}"))));
    extra_places.iter().cloned().chain(there).find(|p| p.is_file())
}

/// Ends everything in it when it is closed, also when that is because we end ourselves.
struct Job(HANDLE);
impl Job {
    fn new() -> Option<Job> {
        unsafe {
            let job = Job(CreateJobObjectW(None, None).ok()?);
            let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, &i as *const _ as _, size_of_val(&i) as u32).ok()?;
            Some(job)
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// It is started standing still, so that nothing it starts can be outside of the job.
fn start(exe: &Path, args: &[&str], stdin: Stdio, dir: Option<&Path>) -> Option<(Child, Job)> {
    let place = dir.map(Path::to_owned).unwrap_or_else(|| data_dir().join("empty"));
    std::fs::create_dir_all(&place).ok()?;
    let mut c = Command::new(exe);
    c.args(args).current_dir(place).stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::piped());
    c.creation_flags((CREATE_NO_WINDOW | CREATE_SUSPENDED | BELOW_NORMAL_PRIORITY_CLASS).0);
    for (name, _) in std::env::vars_os().filter(|v| left_out(&v.0)) {
        c.env_remove(name);
    }
    let job = Job::new()?;
    let mut child = c.spawn().ok()?;
    let held = unsafe { AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())) }.is_ok() && go_on(child.id());
    if !held {
        let _ = (child.kill(), child.wait());
        return None;
    }
    Some((child, job))
}
/// Lets the one thread run that a new process has.
fn go_on(pid: u32) -> bool {
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else { return false };
        let mut t = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut found = false;
        let mut more = Thread32First(all, &mut t).is_ok();
        while more {
            if t.th32OwnerProcessID == pid {
                if let Ok(h) = OpenThread(THREAD_SUSPEND_RESUME, false, t.th32ThreadID) {
                    found |= ResumeThread(h) != u32::MAX;
                    let _ = CloseHandle(h);
                }
            }
            more = Thread32Next(all, &mut t).is_ok();
        }
        let _ = CloseHandle(all);
        found
    }
}
fn ended(child: &Child, left: Duration) -> bool {
    unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), left.as_millis().min(u32::MAX as u128 - 1) as u32) == WAIT_OBJECT_0 }
}

pub struct Answer {
    pub ok: bool,
    pub out: String,
    pub err: String,
}

/// Run it to its end and hear what it said. `None` if it could not be started, took too long or said too much.
pub fn ask(exe: &Path, args: &[&str], limit: Duration) -> Option<Answer> {
    let until = Instant::now() + limit;
    let (mut child, job) = start(exe, args, Stdio::null(), None)?;
    // Both are read while it runs, or it would wait for room in the one nobody reads.
    fn hear(from: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut b = vec![];
            let _ = from.take(MOST + 1).read_to_end(&mut b);
            b
        })
    }
    let (out, err) = (hear(child.stdout.take()?), hear(child.stderr.take()?));
    let done = ended(&child, until.saturating_duration_since(Instant::now()));
    // What it left running holds on to the pipes.
    drop(job);
    let status = child.wait().ok()?;
    let (out, err) = (out.join().ok()?, err.join().ok()?);
    if !done || out.len() as u64 > MOST {
        return None;
    }
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    Some(Answer { ok: status.success(), out: text(out), err: text(err) })
}
/// What it prints, if all went well.
pub fn run(exe: &Path, args: &[&str], limit: Duration) -> Option<String> {
    ask(exe, args, limit).filter(|a| a.ok).map(|a| a.out)
}

/// A tool that is spoken with, line by line. It ends when this goes.
pub struct Talk {
    child: Child,
    to: Option<ChildStdin>,
    lines: Receiver<String>,
    until: Instant,
    _job: Job,
}
impl Talk {
    #[cfg(test)]
    pub fn start(exe: &Path, args: &[&str], limit: Duration) -> Option<Talk> {
        Self::in_dir(exe, args, limit, None, true)
    }
    pub fn in_dir(exe: &Path, args: &[&str], limit: Duration, dir: Option<&Path>, interactive: bool) -> Option<Talk> {
        let until = Instant::now() + limit;
        let (mut child, job) = start(exe, args, if interactive { Stdio::piped() } else { Stdio::null() }, dir)?;
        let (to, out, err) = (child.stdin.take(), child.stdout.take()?, child.stderr.take()?);
        std::thread::spawn(move || std::io::copy(&mut { err }, &mut std::io::sink()));
        let (tx, lines) = sync_channel(16);
        std::thread::spawn(move || {
            let mut from = BufReader::new(out.take(MOST));
            let mut b = vec![];
            while from.read_until(b'\n', &mut b).is_ok_and(|n| n > 0 && (n as u64) < MOST) {
                if tx.send(String::from_utf8_lossy(&b).trim().to_string()).is_err() {
                    return;
                }
                b.clear();
            }
        });
        Some(Talk { child, to, lines, until, _job: job })
    }
    pub fn say(&mut self, line: &str) -> bool {
        self.to.as_mut().is_some_and(|to| to.write_all(format!("{line}\n").as_bytes()).and_then(|_| to.flush()).is_ok())
    }
    pub fn finished(&self) -> bool {
        ended(&self.child, self.until.saturating_duration_since(Instant::now()))
    }
    pub fn hear(&mut self) -> Option<String> {
        if Instant::now() >= self.until {
            return None;
        }
        self.lines.recv_timeout(self.until.saturating_duration_since(Instant::now())).ok()
    }
}
impl Drop for Talk {
    fn drop(&mut self) {
        let _ = (self.child.kill(), self.child.wait());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOON: Duration = Duration::from_secs(20);
    fn cmd() -> PathBuf {
        find("cmd", &[]).unwrap()
    }
    // A process-wide VF9BAR_HOME would put unrelated tests into portable mode.
    struct Folder(PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    pub(super) fn data_dir() -> PathBuf {
        thread_local! {
            static DIR:Folder=Folder(std::env::temp_dir().join(format!("vf9bar-tools-{}-{:?}",std::process::id(),std::thread::current().id())));
        }
        DIR.with(|d| d.0.clone())
    }
    #[test]
    fn finds_programs() {
        assert!(cmd().is_absolute() && find("no such thing here", &[]).is_none());
        let own = std::env::current_exe().unwrap();
        assert_eq!(find("cmd", &["C:\\nowhere\\x.exe".into(), own.clone()]), Some(own), "the known place comes first");
    }
    #[test]
    fn extra_places_are_files() {
        let own = std::env::current_exe().unwrap();
        let folder = cmd().parent().unwrap().to_path_buf();
        assert_eq!(find("cmd", &[folder, own.clone()]), Some(own), "a folder containing cmd.exe is skipped");
    }
    #[test]
    fn leaves_keys_behind() {
        for (name, gone) in [
            ("ANTHROPIC_API_KEY", true),
            ("anthropic_base_url", true),
            ("CLAUDECODE", true),
            ("OPENAI_API_KEY", true),
            ("GOOGLE_CLOUD_PROJECT", true),
            ("CLAUDE_CONFIG_DIR", false),
            ("CODEX_HOME", false),
            ("PATH", false),
            ("GH_TOKEN", true),
            ("GH_TOKENS", false),
        ] {
            assert_eq!(left_out(OsStr::new(name)), gone, "{name}");
        }
    }
    #[test]
    fn hears_what_a_tool_says() {
        let home = data_dir();
        let before = std::env::var_os("CODEX_API_KEY");
        std::env::set_var("CODEX_API_KEY", "secret");
        let a = ask(&cmd(), &["/c", "cd & echo [%CODEX_API_KEY%] & echo oh 1>&2"], SOON).unwrap();
        if let Some(key) = before {
            std::env::set_var("CODEX_API_KEY", key);
        } else {
            std::env::remove_var("CODEX_API_KEY");
        }
        assert!(a.ok && a.out.contains(&home.join("empty").to_string_lossy().into_owned()) && a.err.contains("oh"), "{}", a.out);
        assert!(!a.out.contains("secret"));
        assert_eq!(run(&cmd(), &["/c", "echo x & exit 3"], SOON), None);
        assert!(ask(&cmd(), &["/c", "echo x & exit 3"], SOON).is_some_and(|a| !a.ok && a.out.contains('x')));
    }
    #[test]
    fn a_full_pipe_stops_nobody() {
        // Far more than a pipe holds, on both.
        let a = ask(&cmd(), &["/c", "for /l %i in (1,1,3000) do @(echo 0123456789012345678901234567890123456789 & echo 0123456789012345678901234567890123456789 1>&2)"], SOON).unwrap();
        assert!(a.out.len() > 100_000 && a.err.len() > 100_000);
    }
    #[test]
    fn whatever_takes_too_long_goes_with_all_it_started() {
        let t = Instant::now();
        // A child of the child would hold the pipe for ten seconds more.
        assert!(ask(&cmd(), &["/c", "cmd /c ping -n 11 127.0.0.1"], Duration::from_millis(700)).is_none());
        assert!(ask(&cmd(), &["/c", "start /b ping -n 11 127.0.0.1 & echo done"], SOON).is_some_and(|a| a.out.contains("done")));
        assert!(t.elapsed() < Duration::from_secs(6), "{:?}", t.elapsed());
    }
    #[test]
    fn scripts_get_their_words_whole() {
        let home = data_dir();
        let script = home.join("say.cmd");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(&script, "@echo off\r\necho 1=%1 2=%2 3=%3\r\n").unwrap();
        let out = run(&script, &["Say hello & stop.", "", "a%PATH%"], SOON).unwrap();
        assert!(out.contains(r#"1="Say hello & stop." 2="" 3="#), "{out}");
        assert!(!out.contains("Windows"), "nothing in it may be looked up: {out}");
    }
    #[test]
    fn talks_line_by_line() {
        let sort = find("sort", &[]).unwrap();
        let mut t = Talk::start(&cmd(), &["/v:on", "/c", "set /p x= & echo got !x! & set /p y= & echo and !y!"], SOON).unwrap();
        assert!(t.say("one"));
        assert_eq!(t.hear().as_deref(), Some("got one"));
        assert!(t.say("two"));
        assert_eq!(t.hear().as_deref(), Some("and two"));
        assert_eq!(t.hear(), None, "it has ended");
        let mut silent = Talk::start(&sort, &[], Duration::from_millis(300)).unwrap();
        assert_eq!(silent.hear(), None);
    }
}
