//! Each service's own tool reads the limits without sharing its sign-in.
use crate::tool::{ask, find, Answer, Talk};
use crate::util::{now, to_local, to_utc};
use smooth_core::usage::{self, Plan, Reset, Service, Trouble};
use smooth_core::warmup::SENTENCE;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// They take up to ten seconds, and at their low priority ten times as long while something else needs the processor.
const PATIENCE: Duration = Duration::from_secs(120);
/// An answer of a model takes longer.
const REPLY: Duration = Duration::from_secs(180);

type Plans = Result<Vec<Plan>, Trouble>;

fn at(var: &str, rest: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(|d| PathBuf::from(d).join(rest))
}
/// The tool of a service, if it is on this PC.
fn tool(s: Service) -> Option<PathBuf> {
    let (name, place) = match s {
        Service::Claude => ("claude", at("USERPROFILE", r".local\bin\claude.exe")),
        Service::Codex => ("codex", at("APPDATA", r"npm\codex.cmd")),
        Service::Antigravity => ("agy", at("LOCALAPPDATA", r"agy\bin\agy.exe")),
    };
    find(name, &place.into_iter().collect::<Vec<_>>())
}
/// Whether the service's tool is on this PC.
pub fn here(s: Service) -> bool {
    tool(s).is_some()
}

/// Ask one service. It may take as long as `PATIENCE`.
pub fn read(s: Service) -> Plans {
    let exe = tool(s).ok_or(Trouble::Missing)?;
    let run = |args: &[&str]| {
        let a = ask(&exe, args, PATIENCE).ok_or(Trouble::Unreadable)?;
        if a.ok {
            Ok(a)
        } else {
            Err(why(&a))
        }
    };
    let (a, plans) = match s {
        Service::Codex => return codex(&exe),
        Service::Claude => {
            let a = run(&["-p", "/usage", "--output-format", "json", "--no-session-persistence", "--strict-mcp-config", "--setting-sources", "", "--tools", ""])?;
            let mut plans: Vec<_> = usage::claude(&a.out, now(), &to_local, &to_utc).into_iter().collect();
            // The limits come without the name of the plan.
            if let Some(p) = plans.first_mut() {
                p.plan = run(&["auth", "status", "--json"]).ok().and_then(|a| usage::claude_plan(&a.out)).unwrap_or_default();
            }
            (a, plans)
        }
        Service::Antigravity => {
            let a = run(&["--no-server", "usage", "--json"])?;
            let plans = usage::antigravity(&a.out, now());
            (a, plans)
        }
    };
    if plans.is_empty() {
        return Err(why(&a));
    }
    Ok(plans)
}
fn why(a: &Answer) -> Trouble {
    if usage::signed_out(&a.err) || usage::signed_out(&a.out) {
        Trouble::SignedOut
    } else {
        Trouble::Unreadable
    }
}

/// Codex answers questions of other programs on a line to its own server.
fn codex_line(exe: &Path) -> Option<Talk> {
    let mut t = Talk::start(exe, &["app-server"], PATIENCE)?;
    let hello = format!(r#"{{"id":1,"method":"initialize","params":{{"clientInfo":{{"name":"vf9bar","title":"VF9 Bar","version":"{}"}}}}}}"#, env!("CARGO_PKG_VERSION"));
    (t.say(&hello) && answer(&mut t, 1).is_some() && t.say(r#"{"method":"initialized"}"#)).then_some(t)
}
/// The answer to the question with this number. Whatever else it has to tell is left aside.
fn answer(t: &mut Talk, id: u64) -> Option<String> {
    let start = format!(r#""id":{id}"#);
    loop {
        let l = t.hear()?;
        let l2 = l.replace(' ', "");
        if l2.starts_with(&format!("{{{start},")) || l2.ends_with(&format!(",{start}}}")) {
            return Some(l);
        }
    }
}
fn codex(exe: &Path) -> Plans {
    let mut t = codex_line(exe).ok_or(Trouble::Unreadable)?;
    t.say(r#"{"id":2,"method":"account/rateLimits/read"}"#);
    let limits = answer(&mut t, 2).ok_or(Trouble::Unreadable)?;
    if let Some(e) = usage::codex_error(&limits) {
        return Err(if usage::signed_out(&e) { Trouble::SignedOut } else { Trouble::Unreadable });
    }
    usage::codex(&limits, now()).map(|p| vec![p]).ok_or(Trouble::Unreadable)
}
/// Use up one of the saved resets of Codex. The same `attempt` twice is one reset. `None`: nobody knows what came of it.
pub fn reset(attempt: &str) -> Option<Reset> {
    let mut t = codex_line(&tool(Service::Codex)?)?;
    t.say(&format!(r#"{{"id":4,"method":"account/rateLimitResetCredit/consume","params":{{"idempotencyKey":"{attempt}"}}}}"#));
    usage::codex_reset(&answer(&mut t, 4)?)
}

/// Send the message that starts the five hours of an account. It has no tools, no memory and no settings of the user, and must never be
/// paid for with credits. Whether it helped shows in the next reading; `false` means that it was not answered.
pub fn warm_up(account: &str) -> bool {
    let sent = |s: Service, args: &[&str]| tool(s).and_then(|exe| ask(&exe, args, REPLY)).is_some_and(|a| a.ok);
    match account {
        "claude" => sent(
            Service::Claude,
            &["-p", SENTENCE, "--model", "haiku", "--output-format", "json", "--no-session-persistence", "--strict-mcp-config", "--setting-sources", "", "--tools", "", "--disable-slash-commands"],
        ),
        "codex" => {
            let model = tool(Service::Codex).and_then(|exe| {
                let mut t = codex_line(&exe)?;
                t.say(r#"{"id":5,"method":"model/list","params":{}}"#);
                usage::codex_cheap(&answer(&mut t, 5)?)
            });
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
            let list = tool(Service::Antigravity).and_then(|exe| ask(&exe, &["models"], PATIENCE)).filter(|a| a.ok);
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
