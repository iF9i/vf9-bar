//! Each service's own tool reads the limits without sharing its sign-in.
use crate::ask::{talk, Next};
use crate::tool::{ask, find, Answer};
use crate::util;
use crate::util::{now, to_local, to_utc};
use smooth_core::usage::{self, Plan, Report, Reset, Service, Trouble};
use smooth_core::warmup::SENTENCE;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// They take up to ten seconds, and at their low priority ten times as long while something else needs the processor.
const PATIENCE: Duration = Duration::from_secs(120);
/// An answer of a model takes longer.
const REPLY: Duration = Duration::from_secs(180);

type Plans = Result<Vec<Plan>, Trouble>;

static SPENT: AtomicBool = AtomicBool::new(false);

fn tool(s: Service) -> Result<PathBuf, Trouble> {
    match s {
        Service::Claude => find_claude(),
        Service::Codex => find_codex().or_else(|| find("codex", &[])).ok_or(Trouble::Missing),
        Service::Antigravity => find("agy", &var("LOCALAPPDATA").map(|p| p.join(r"agy\bin\agy.exe")).into_iter().collect::<Vec<_>>()).ok_or(Trouble::Missing),
    }
}
pub fn read(s: Service) -> Plans {
    let exe = tool(s)?;
    let dir = util::data_dir().join("empty");
    let report = match s {
        Service::Claude => claude(&exe, &dir, PATIENCE, &SPENT)?,
        Service::Codex => codex(&exe, &dir, PATIENCE)?,
        Service::Antigravity => {
            let a = ask(&exe, &["--no-server", "usage", "--json"], PATIENCE).ok_or(Trouble::Unreadable)?;
            let plans = usage::antigravity(&a.out, now());
            return if a.ok && !plans.is_empty() { Ok(plans) } else { Err(why(&a)) };
        }
    };
    match report {
        Report::Limits(mut p) => {
            if s == Service::Claude {
                p.plan = crate::tool::run(&exe, &["auth", "status", "--json"], PATIENCE).and_then(|j| usage::claude_plan(&j)).unwrap_or_default();
            }
            Ok(vec![p])
        }
        Report::Nothing => Err(Trouble::Nothing),
        Report::Spent => Err(Trouble::Spent),
    }
}
fn why(a: &Answer) -> Trouble {
    if usage::signed_out(&a.err) || usage::signed_out(&a.out) {
        Trouble::SignedOut
    } else {
        Trouble::Unreadable
    }
}

/// Claude Code answers `/usage` by itself, and that costs nothing. Anything else in its place would be a question to the model, so these go to
/// the program as they are, never through a shell. Versions without `--safe-mode` refuse to start with it, before they send anything; it also
/// keeps out hooks, plugins and servers of the user, which have no business here.
const QUESTION: [&str; 9] = ["-p", "/usage", "--output-format", "stream-json", "--verbose", "--safe-mode", "--no-session-persistence", "--tools", ""];
/// The first version with `--safe-mode`.
const OLDEST: Version = [2, 1, 169];
type Version = [u32; 3];

fn claude(exe: &Path, dir: &Path, time: Duration, spent: &AtomicBool) -> Result<Report, Trouble> {
    if spent.load(Ordering::Relaxed) {
        return Ok(Report::Spent);
    }
    let mut all = String::new();
    let done = talk(exe, &QUESTION, dir, time, None, |line| {
        all += line;
        all.push('\n');
        Next::Listen
    });
    match (usage::claude_report(&all, util::now()), done) {
        (Report::Nothing, Err(_) | Ok(false)) => Err(Trouble::Unreadable),
        (Report::Nothing, _) if usage::signed_out(&all) => Err(Trouble::SignedOut),
        (Report::Nothing, _) => Ok(all.lines().rev().find_map(|line| usage::claude_text(line, now(), &to_local, &to_utc)).map_or(Report::Nothing, Report::Limits)),
        (Report::Spent, _) => {
            spent.store(true, Ordering::Relaxed);
            Ok(Report::Spent)
        }
        (r, _) => Ok(r),
    }
}
/// Codex brings a server for programs like editors, which talks through its input and output, one JSON object per line.
fn rpc(exe: &Path, dir: &Path, time: Duration, request: &str) -> Option<String> {
    let hello = format!(r#"{{"id":1,"method":"initialize","params":{{"clientInfo":{{"name":"vf9bar","title":"VF9 Bar","version":"{}"}},"capabilities":null}}}}"#, env!("CARGO_PKG_VERSION"));
    let mut answer = None;
    let done = talk(exe, &["app-server"], dir, time, Some(&hello), |line| match usage::codex_reply(line) {
        Some((1, true)) => Next::Say(format!("{{\"method\":\"initialized\"}}\n{request}")),
        Some((1 | 2, _)) => {
            answer = Some(line.to_owned());
            Next::End
        }
        _ => Next::Listen,
    });
    done.ok().filter(|ok| *ok).and(answer)
}

fn codex(exe: &Path, dir: &Path, time: Duration) -> Result<Report, Trouble> {
    let v = rpc(exe, dir, time, r#"{"id":2,"method":"account/rateLimits/read"}"#).ok_or(Trouble::Unreadable)?;
    if usage::codex_error(&v).is_some_and(|e| usage::signed_out(&e)) {
        return Err(Trouble::SignedOut);
    }
    Ok(usage::codex_limits(&v, now()))
}
fn codex_request(request: &str) -> Option<String> {
    rpc(&tool(Service::Codex).ok()?, &util::data_dir().join("empty"), PATIENCE, request)
}
/// The newest Claude Code on this computer.
fn find_claude() -> Result<PathBuf, Trouble> {
    newest(claude_places(), |p| {
        let says = |what| crate::wins::says(&p.to_string_lossy(), what);
        // The Claude app is called `claude.exe` too, and would open a window.
        says("ProductName").filter(|n| n == "Claude Code").and_then(|_| version(&says("ProductVersion")?))
    })
}
fn newest(all: Vec<PathBuf>, about: impl Fn(&Path) -> Option<Version>) -> Result<PathBuf, Trouble> {
    let (v, p) = all.into_iter().filter_map(|p| Some((about(&p)?, p))).max_by_key(|x| x.0).ok_or(Trouble::Missing)?;
    if v >= OLDEST {
        Ok(p)
    } else {
        Err(Trouble::Old)
    }
}
fn version(s: &str) -> Option<Version> {
    let mut n = s.split('.').map(|n| n.trim().parse().ok());
    Some([n.next()??, n.next()??, n.next()??])
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}
fn list(dir: PathBuf) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
}
fn named(p: &Path, start: &str) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(start))
}
/// Where programs for the terminal are, those of npm too.
fn commands() -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&path).filter(|d| d.is_absolute()).collect();
    dirs.extend(var("USERPROFILE").map(|h| h.join(r".local\bin")));
    dirs.extend(var("APPDATA").map(|d| d.join("npm")));
    dirs
}
/// The folders of an extension for VS Code, and for whatever is made from that.
fn extensions(start: &str) -> Vec<PathBuf> {
    let editors = var("USERPROFILE").into_iter().flat_map(list).filter(|p| named(p, "."));
    editors.flat_map(|e| list(e.join("extensions"))).filter(|p| named(p, start)).collect()
}
fn claude_places() -> Vec<PathBuf> {
    // npm puts a script on the path. The program it starts lies next to it.
    let mut all: Vec<PathBuf> = commands().iter().flat_map(|d| [d.join("claude.exe"), d.join(r"node_modules\@anthropic-ai\claude-code\bin\claude.exe")]).collect();
    all.extend(extensions("anthropic.claude-code-").iter().map(|p| p.join(r"resources\native-binary\claude.exe")));
    // The Claude app brings one of its own, in a folder for its version and there perhaps in one more.
    let editions = var("LOCALAPPDATA").into_iter().flat_map(|l| {
        let packages = list(l.join("Packages")).filter(|p| named(p, "Claude_")).map(|p| p.join(r"LocalCache\Roaming\Claude"));
        list(l.join("Claude-Data")).chain(packages).collect::<Vec<_>>()
    });
    for version in editions.chain(var("APPDATA").map(|d| d.join("Claude"))).flat_map(|d| list(d.join("claude-code"))) {
        all.extend(list(version.clone()).map(|d| d.join("claude.exe")));
        all.push(version.join("claude.exe"));
    }
    all.extend(find("claude", &[]));
    all.retain(|p| p.is_file());
    all
}
/// The Codex that was installed last. Its file does not say which version it is.
fn find_codex() -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = commands().iter().map(|d| d.join("codex.exe")).filter(|p| p.is_file()).collect();
    // npm and the extensions keep one for each kind of processor, some folders down.
    for root in commands().iter().map(|d| d.join(r"node_modules\@openai")).chain(extensions("openai.chatgpt-").iter().map(|p| p.join("bin"))) {
        below(root, 8, &mut all);
    }
    all.into_iter().filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).max().map(|x| x.1)
}
fn below(dir: PathBuf, deep: u32, found: &mut Vec<PathBuf>) {
    for p in list(dir) {
        if p.is_dir() {
            if deep > 0 {
                below(p, deep - 1, found);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("codex.exe")) {
            found.push(p);
        }
    }
}

/// Use up one of the saved resets of Codex. The same `attempt` twice is one reset. `None`: nobody knows what came of it.
pub fn reset(attempt: &str) -> Option<Reset> {
    usage::codex_reset(&codex_request(&format!(r#"{{"id":2,"method":"account/rateLimitResetCredit/consume","params":{{"idempotencyKey":"{attempt}"}}}}"#))?)
}
/// Send the message that starts the five hours of an account. It has no tools, no memory and no settings of the user, and must never be
/// paid for with credits. Whether it helped shows in the next reading; `false` means that it was not answered.
pub fn warm_up(account: &str) -> bool {
    let sent = |s: Service, args: &[&str]| tool(s).ok().and_then(|exe| ask(&exe, args, REPLY)).is_some_and(|a| a.ok);
    match account {
        "claude" => sent(
            Service::Claude,
            &["-p", SENTENCE, "--model", "haiku", "--output-format", "json", "--no-session-persistence", "--strict-mcp-config", "--setting-sources", "", "--tools", "", "--disable-slash-commands"],
        ),
        "codex" => {
            let model = codex_request(r#"{"id":2,"method":"model/list","params":{}}"#).and_then(|j| usage::codex_cheap(&j));
            let Some(model) = model else { return false };
            let args = [
                "exec",
                "--ephemeral",
                "--skip-git-repo-check",
                "--ignore-user-config",
                "--ignore-rules",
                "--sandbox",
                "read-only",
                "--color",
                "never",
                "-c",
                "model_reasoning_effort=low",
                "-m",
                &model,
            ];
            // Nothing it could do but answer.
            let off = ["shell_tool", "apps", "plugins", "hooks"].iter().flat_map(|f| ["--disable", *f]);
            sent(Service::Codex, &args.into_iter().chain(off).chain([SENTENCE]).collect::<Vec<_>>())
        }
        "antigravity" | usage::OTHERS => {
            let list = tool(Service::Antigravity).ok().and_then(|exe| ask(&exe, &["models"], PATIENCE)).filter(|a| a.ok);
            let Some(model) = list.and_then(|a| usage::antigravity_cheap(&a.out, account == usage::OTHERS)) else { return false };
            // A version that does not know these settings refuses to start, and then nothing is sent.
            let settings = r#"{"useG1Credits":false,"toolPermission":"strict"}"#;
            sent(
                Service::Antigravity,
                &["--no-server", "--sandbox", "--mode", "plan", "--disable-slash-commands", "--settings", settings, "--output-format", "json", "--model", &model, "-p", SENTENCE],
            )
        }
        _ => false,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// PowerShell alone can take half a minute to start on a busy machine.
    const LONG: Duration = Duration::from_secs(180);

    #[test]
    fn takes_the_newest_program_that_knows_the_question() {
        let of = |all: &[&str]| newest(all.iter().map(PathBuf::from).collect(), |p| version(p.to_str()?));
        assert_eq!(of(&["2.1.99", "2.1.358.0", "2.1.217"]), Ok("2.1.358.0".into()));
        assert_eq!((of(&["2.1.168", "1.9.999"]), of(&["2.1.169"])), (Err(Trouble::Old), Ok("2.1.169".into())));
        assert_eq!((of(&[]), of(&["", "2.1", "2.x.400"])), (Err(Trouble::Missing), Err(Trouble::Missing)));
    }
    /// A program that does this, in a folder of its own.
    fn fake(name: &str, script: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("smooth-ask-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("fake.cmd");
        std::fs::write(&exe, format!("@echo off\r\n{script}\r\n")).unwrap();
        (exe, dir)
    }
    #[test]
    fn never_asks_again_once_it_cost_something() {
        for (name, says, outcome, times) in
            [("spent", r#"{"type":"result","num_turns":1,"total_cost_usd":0.01}"#, true, 1), ("free", r#"{"usage_report":{"rate_limits":{"limits":[{"group":"session","percent":7}]}}}"#, false, 3)]
        {
            let (exe, dir) = fake(name, &format!("echo %*>>\"%~dp0asked.txt\"\r\necho {says}"));
            let spent = AtomicBool::new(false);
            for _ in 0..3 {
                let report = claude(&exe, &dir, LONG, &spent).unwrap();
                assert!(!matches!(report, Report::Nothing));
                assert_eq!(report == Report::Spent, outcome);
            }
            let asked = std::fs::read_to_string(dir.join("asked.txt")).unwrap();
            assert!(asked.lines().all(|l| l.trim() == "-p /usage --output-format stream-json --verbose --safe-mode --no-session-persistence --tools \"\""), "{asked}");
            assert_eq!((spent.load(Ordering::Relaxed), asked.lines().count()), (outcome, times));
            let _ = std::fs::remove_dir_all(dir);
        }
    }
    #[test]
    fn talks_with_codex() {
        // Batch files lose a line that comes together with another one.
        let script = r#"$in = [Console]::In
$a = $in.ReadLine()
'{"method":"news"}'
'{"id":1,"result":{}}'
$b = $in.ReadLine() + $in.ReadLine()
Set-Content "$PSScriptRoot\a.txt" $a
Set-Content "$PSScriptRoot\b.txt" $b
'{"id":2,"result":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":19,"resetsAt":700}}}}'
Start-Sleep 300"#;
        let (exe, dir) = fake("codex", "powershell -NoProfile -ExecutionPolicy Bypass -File \"%~dp0fake.ps1\"");
        std::fs::write(dir.join("fake.ps1"), script).unwrap();
        let Ok(Report::Limits(p)) = codex(&exe, &dir, LONG) else { panic!("no limits") };
        assert_eq!((p.id.as_str(), p.windows[0].used), ("codex", 19.0));
        let said = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
        assert!(said("a.txt").contains(r#""method":"initialize""#));
        assert_eq!(said("b.txt").trim(), r#"{"method":"initialized"}{"id":2,"method":"account/rateLimits/read"}"#);
        let _ = std::fs::remove_dir_all(dir);
        // One that is not signed in, and one that hangs.
        let (exe, dir) = fake("codex-no", "set /p a=\r\necho {\"id\":1,\"error\":{\"message\":\"no\"}}");
        assert_eq!(codex(&exe, &dir, LONG), Ok(Report::Nothing));
        let _ = std::fs::remove_dir_all(dir);
        let (exe, dir) = fake("codex-hangs", "ping -n 300 127.0.0.1 >nul");
        assert_eq!(codex(&exe, &dir, Duration::from_secs(2)), Err(Trouble::Unreadable));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn finds_codex_some_folders_down() {
        let (_, dir) = fake("below", "");
        let deep = dir.join(r"codex\node_modules\@openai\codex-win32-x64\vendor\x86_64-pc-windows-msvc\codex");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("codex.exe"), "x").unwrap();
        let mut found = vec![];
        below(dir.clone(), 8, &mut found);
        assert_eq!(found, [deep.join("codex.exe")]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
