//! How much of an AI plan is used up: what each service answers, turned into the same accounts, and when to ask again.
//! Answers are taken as they are. What is not understood is left out, never guessed.
use crate::config::{Ai, Number, Seat};
use crate::date::{Date, DAY};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Each service reads the limits of the account signed in to its tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Service {
    Claude,
    Codex,
    Antigravity,
}
impl Service {
    pub const ALL: &'static [Service] = &[Self::Claude, Self::Codex, Self::Antigravity];
    pub fn name(self) -> &'static str {
        match self {
            Service::Claude => "Claude",
            Service::Codex => "ChatGPT Codex",
            Service::Antigravity => "Antigravity",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Service::Claude => "claude",
            Service::Codex => "codex",
            Service::Antigravity => "antigravity",
        }
    }
    pub fn plan(self, windows: Vec<Window>, seen: i64) -> Plan {
        Plan { id: self.id().into(), name: self.name().into(), maker: self.name().into(), windows, seen, ..Default::default() }
    }
}

/// Why there are no numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Its tool is not on this PC.
    Missing,
    SignedOut,
    /// It gave no answer, or none that makes sense.
    Unreadable,
}

/// What is known about one service.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// The last good ones, also after a later attempt that failed.
    pub plans: Vec<Plan>,
    /// The last attempt, and how many have failed in a row.
    pub tried: i64,
    pub failed: u32,
    pub trouble: Option<Trouble>,
    pub busy: bool,
}
/// How often to ask while the numbers can be seen.
const EVERY: i64 = 600;
/// Numbers younger than this are good enough for a panel that has just been opened.
pub const YOUNG: i64 = 60;
impl Reading {
    pub fn take(&mut self, r: Result<Vec<Plan>, Trouble>, now: i64) {
        (self.busy, self.tried) = (false, now);
        match r {
            Ok(p) => (self.plans, self.failed, self.trouble) = (p, 0, None),
            Err(t) => {
                self.failed += 1;
                self.trouble = Some(t);
            }
        }
    }
    /// One account may have disappeared even though the others answered.
    pub fn retry(&self, account: &str) -> Option<i64> {
        (self.failed > 0 || !self.plans.iter().any(|p| p.id == account)).then(|| self.due())
    }
    /// When to ask again: every ten minutes, a minute after a limit has started over, and ever less often while it fails.
    pub fn due(&self) -> i64 {
        if self.failed > 0 {
            return self.tried + (120i64 << (self.failed - 1).min(5)).min(3600);
        }
        if self.tried == 0 {
            return 0;
        }
        let resets = self.plans.iter().flat_map(|p| &p.windows).map(|w| w.resets_at + 60).filter(|t| *t > self.tried).min();
        resets.unwrap_or(i64::MAX).min(self.tried + EVERY)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// What is limited, when it is not simply everything: a model, a feature.
    pub label: String,
    /// Per cent.
    pub used: f32,
    /// Unix seconds; 0 when nobody said.
    pub resets_at: i64,
    pub length: i64,
}

/// One account somewhere.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Stays the same when the display name changes.
    pub id: String,
    pub name: String,
    /// Whose service it is; may be the same as the name.
    pub maker: String,
    pub windows: Vec<Window>,
    /// When the numbers were written, Unix seconds.
    pub seen: i64,
    /// How often a limit can still be reset by hand.
    pub spare: u32,
    /// What it is called where it is sold: `Pro 5x`.
    pub plan: String,
    /// What is left to pay with, as money or a number.
    pub credits: String,
}

/// Something worth telling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    NearlyOut,
    Fresh,
}
const NEARLY: f32 = 90.0;

/// What happened between two readings of the same limit, in per cent.
pub fn turn(was: f32, is: f32) -> Option<Turn> {
    match (was >= NEARLY, is >= NEARLY) {
        (false, true) => Some(Turn::NearlyOut),
        (true, false) if is < was / 2.0 => Some(Turn::Fresh),
        _ => None,
    }
}

impl Window {
    /// The window as of `now`: after its reset nothing is used.
    pub fn current(&self, now: i64) -> Window {
        let over = self.resets_at > 0 && now >= self.resets_at;
        Window { used: if over { 0.0 } else { self.used }, ..self.clone() }
    }
    /// How much of its time has gone by, 0–1.
    pub fn gone(&self, now: i64) -> Option<f32> {
        let left = self.resets_at - now;
        (self.length > 0 && left > 0 && left <= self.length).then_some(1.0 - left as f32 / self.length as f32)
    }
    /// In how many seconds it will be used up, if things go on like this and that is before the reset.
    pub fn runs_out(&self, now: i64) -> Option<i64> {
        let left = self.resets_at - now;
        let gone = self.length - left;
        // The first moments of a window say little about the rest.
        if left <= 0 || gone <= self.length / 20 || self.used <= 1.0 {
            return None;
        }
        let empty = ((100.0 - self.used) * gone as f32 / self.used) as i64;
        (empty < left).then_some(empty.max(0))
    }
}

impl Plan {
    /// The one number that stands for the whole plan.
    pub fn main(&self, which: Number, now: i64) -> Option<Window> {
        // A limit on everything says more than one on a single model.
        let whole: Vec<_> = self.windows.iter().filter(|w| w.label.is_empty()).collect();
        let from = if whole.is_empty() { self.windows.iter().collect() } else { whole };
        let from = from.into_iter().map(|w| w.current(now));
        match which {
            Number::Fullest => from.max_by(|a, b| a.used.total_cmp(&b.used)),
            Number::Session => from.min_by_key(|w| w.length),
            Number::Week => from.min_by_key(|w| (w.length - 7 * DAY).abs()),
        }
    }
}

/// The app that lends its icon to a service, out of (id, name). Only the service's own: "Codex Switcher" is not Codex.
pub fn app<'a>(maker: &str, mut apps: impl Iterator<Item = (&'a str, &'a str)> + Clone) -> Option<&'a str> {
    // Windows lists the packaged app as ChatGPT.
    if maker == Service::Codex.name() || maker == "Codex" {
        let packaged = apps.clone().find(|(id, _)| id.starts_with("OpenAI.Codex_"));
        return packaged.or_else(|| apps.find(|(_, name)| name.eq_ignore_ascii_case("Codex") || name.eq_ignore_ascii_case(Service::Codex.name()))).map(|(id, _)| id);
    }
    let wanted = maker.to_lowercase();
    let own = |name: &str| name.to_lowercase().strip_prefix(&wanted).is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("));
    apps.find(|(_, name)| !wanted.is_empty() && own(name)).map(|(id, _)| id)
}

/// How many accounts fit on the bar.
pub const BAR_ACCOUNTS: usize = 3;

/// By default the first account of each service is on the bar.
pub fn seats(cfg: &Ai, plans: &[Plan]) -> Vec<Seat> {
    let mut makers: Vec<&str> = vec![];
    let mut on_bar = 0;
    plans
        .iter()
        .map(|p| {
            let first = !makers.contains(&p.maker.as_str());
            if first {
                makers.push(&p.maker);
            }
            let seat = cfg.accounts.get(&p.id).copied().unwrap_or(if first && makers.len() <= BAR_ACCOUNTS { Seat::Bar } else { Seat::Panel });
            if seat == Seat::Bar {
                on_bar += 1;
                if on_bar > BAR_ACCOUNTS {
                    return Seat::Panel;
                }
            }
            seat
        })
        .collect()
}

fn num(v: &Value, key: &str) -> Option<f64> {
    let x = v.get(key)?;
    x.as_f64().or_else(|| x.as_str()?.parse().ok())
}
/// Whole seconds, within reason: what is read may be anything.
fn secs(n: f64) -> i64 {
    n.clamp(0.0, 1e11) as i64
}
fn length(minutes: Option<f64>) -> i64 {
    secs(minutes.unwrap_or(0.0) * 60.0)
}
/// A moment as Unix seconds, or written out: `2026-12-26T17:50:51.000Z`.
fn moment(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_f64() {
        // Some count in thousandths.
        return Some(secs(if n > 1e11 { n / 1000.0 } else { n }));
    }
    let s = v.as_str()?;
    let day = Date::parse(s.get(..10)?)?;
    let part = |r: std::ops::Range<usize>| s.get(r).and_then(|x| x.parse::<i64>().ok());
    let mut t = day.days() * DAY;
    if s.len() > 10 {
        t += part(11..13)? * 3600 + part(14..16)? * 60 + part(17..19).unwrap_or(0);
    }
    // `+02:00` at the end.
    let zone = s.len().checked_sub(6).and_then(|i| s.get(i..)).filter(|z| s.len() > 19 && z.starts_with(['+', '-']) && z.as_bytes()[3] == b':');
    if let Some(z) = zone {
        let away = z.get(1..3)?.parse::<i64>().ok()? * 3600 + z.get(4..6)?.parse::<i64>().ok()? * 60;
        t -= if z.starts_with('-') { -away } else { away };
    }
    Some(t.max(0))
}

fn share(w: f64) -> f32 {
    w.clamp(0.0, 100.0) as f32
}
fn window(label: &str, used: f64, resets_at: i64, length: i64) -> Window {
    Window { label: label.into(), used: share(used), resets_at, length }
}
const HOUR: i64 = 3600;
const WEEK: i64 = 7 * DAY;
/// The name a plan is sold under: `max_5x` is "Max 5x".
fn title(s: &str) -> String {
    s.split([' ', '_', '-']).filter(|w| !w.is_empty()).map(|w| crate::i18n::capital(&w.to_lowercase())).collect::<Vec<_>>().join(" ")
}
/// The number that stands right before `end`.
fn before(s: &str, end: &str) -> Option<f64> {
    let s = s[..s.find(end)?].trim_end();
    let from = s.rfind(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ','))).map_or(0, |i| i + s[i..].chars().next().map_or(1, char::len_utf8));
    s[from..].replace(',', "").parse().ok()
}
/// Whether a tool says that nobody is signed in, going by the words such tools use for it.
pub fn signed_out(answer: &str) -> bool {
    let a = answer.to_lowercase();
    ["not logged in", "not signed in", "/login", "login required", "log in to", "sign in to", "please sign in", "authentication required", "auth login", "unauthorized", "invalid api key"]
        .iter()
        .any(|w| a.contains(w))
}

/// `Dec 28, 3am`, `Jan 3, 2027, 5:30pm` or only `3:59pm`, as somebody at this PC reads it. The year is there only when it is another one.
fn written(s: &str, now: i64) -> Option<i64> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let s = s.to_lowercase();
    let mut parts: Vec<&str> = s.split([',', ' ']).filter(|p| !p.is_empty() && *p != "at").collect();
    let time = parts.pop()?;
    let (clock, late) = time.strip_suffix("pm").map(|t| (t, true)).or_else(|| Some((time.strip_suffix("am")?, false)))?;
    let (h, m) = clock.split_once(':').unwrap_or((clock, "0"));
    let (h, m) = (h.parse::<i64>().ok().filter(|h| (1..=12).contains(h))?, m.parse::<i64>().ok().filter(|m| (0..60).contains(m))?);
    let minutes = (h % 12 + if late { 12 } else { 0 }) * 60 + m;
    let today = Date::of(now);
    let day = |y: i32, m: usize, d: &str| Date::parse(&format!("{y}-{m}-{:02}", d.parse::<u8>().ok()?));
    let at = match parts[..] {
        [] => Some(today.at(minutes)).map(|t| if t < now { t + DAY } else { t }),
        [month, d, ref year @ ..] => {
            let m = MONTHS.iter().position(|x| month.starts_with(x))? + 1;
            match year {
                [] => {
                    let this = day(today.y, m, d)?.at(minutes);
                    // Far behind us, it is the one next year.
                    if this < now - 60 * DAY {
                        Some(day(today.y + 1, m, d)?.at(minutes))
                    } else {
                        Some(this)
                    }
                }
                [y] => Some(day(y.parse().ok().filter(|y| (2000..3000).contains(y))?, m, d)?.at(minutes)),
                _ => None,
            }
        }
        _ => None,
    };
    at
}
/// What `claude -p "/usage" --output-format json` answers: lines such as
/// `Current week (all models): 20% used · day 1 of 7 · resets Jan 3, 2027, 5am (Europe/Warsaw)`. `local` and `utc` turn a moment into the
/// time on this PC and back.
pub fn claude(json: &str, seen: i64, local: &dyn Fn(i64) -> i64, utc: &dyn Fn(i64) -> i64) -> Option<Plan> {
    let v: Value = serde_json::from_str(json).ok()?;
    let one = |line: &str| {
        let (name, rest) = line.trim().split_once(':')?;
        let (length, of) = match name.strip_prefix("Current ")? {
            s if s.starts_with("session") => (5 * HOUR, &s[7..]),
            s if s.starts_with("week") => (WEEK, &s[4..]),
            _ => return None,
        };
        let label = match of.trim() {
            "" | "(all models)" => "",
            m => m.strip_prefix('(')?.strip_suffix(')')?,
        };
        let used = before(rest, "% used")?;
        let resets_at = match rest.split_once("resets ") {
            Some((_, w)) => utc(written(w.split('(').next()?.trim(), local(seen))?),
            None => 0,
        };
        Some(window(label, used, resets_at, length))
    };
    let windows: Vec<_> = v.get("result")?.as_str()?.lines().filter_map(one).collect();
    (!windows.is_empty()).then(|| Service::Claude.plan(windows, seen))
}

/// What Codex' own server answers to `account/rateLimits/read`.
pub fn codex(limits: &str, seen: i64) -> Option<Plan> {
    let v: Value = serde_json::from_str(limits).ok()?;
    let v = v.get("result")?;
    let mut windows = vec![];
    let main = v.get("rateLimits")?;
    let main_id = main.get("limitId").and_then(Value::as_str).unwrap_or("codex");
    let others = v.get("rateLimitsByLimitId").and_then(Value::as_object).into_iter().flatten().filter(|(id, _)| *id != main_id);
    for (label, l) in std::iter::once(("", main)).chain(others.map(|(id, l)| (l.get("limitName").and_then(Value::as_str).unwrap_or(id), l))) {
        for k in ["primary", "secondary"] {
            let Some(w) = l.get(k).filter(|w| w.is_object()) else { continue };
            let Some(used) = num(w, "usedPercent") else { continue };
            windows.push(window(label, used, num(w, "resetsAt").map_or(0, secs), length(num(w, "windowDurationMins"))));
        }
    }
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let credits = main.get("credits").map_or(String::new(), |c| {
        let has = |k: &str| c.get(k).and_then(Value::as_bool) == Some(true);
        if has("unlimited") {
            "∞".into()
        } else if has("hasCredits") {
            num(c, "balance").map_or(String::new(), |n| format!("{:.0}", n.clamp(0.0, 1e12)))
        } else {
            String::new()
        }
    });
    let mut p = Service::Codex.plan(windows, seen);
    p.plan = match text(main, "planType").as_str() {
        // OpenAI sells two sizes of Pro, and calls the small one Lite only in here.
        "prolite" => "Pro 5x".into(),
        "pro" => "Pro 20x".into(),
        s => title(s),
    };
    p.credits = credits;
    p.spare = v.pointer("/rateLimitResetCredits/availableCount").and_then(Value::as_u64).unwrap_or(0).min(999) as u32;
    (!p.windows.is_empty() || !p.credits.is_empty()).then_some(p)
}
/// The error in an answer of Codex' server, if it is one.
pub fn codex_error(answer: &str) -> Option<String> {
    let v: Value = serde_json::from_str(answer).ok()?;
    Some(v.pointer("/error/message")?.as_str()?.to_string())
}
/// What came of using a saved reset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reset {
    Done,
    /// No limit has been touched.
    Nothing,
    NoneLeft,
}
pub fn codex_reset(answer: &str) -> Option<Reset> {
    let v: Value = serde_json::from_str(answer).ok()?;
    match v.pointer("/result/outcome")?.as_str()? {
        "reset" | "alreadyRedeemed" => Some(Reset::Done),
        "nothingToReset" => Some(Reset::Nothing),
        "noCredit" => Some(Reset::NoneLeft),
        _ => None,
    }
}
/// The lightest model in what `model/list` answers.
pub fn codex_cheap(models: &str) -> Option<String> {
    let v: Value = serde_json::from_str(models).ok()?;
    let all = v.pointer("/result/data")?.as_array()?;
    let text = |m: &Value, k: &str| m.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let light = |m: &&Value| {
        let (id, d) = (text(m, "id"), text(m, "description").to_lowercase());
        ["luna", "mini", "nano"].iter().any(|n| id.contains(n)) || d.contains("affordable")
    };
    // The newest come first.
    all.iter().find(light).map(|m| text(m, "id")).filter(|id| plain_word(id))
}
/// Fit to be handed to a program as it is.
fn plain_word(s: &str) -> bool {
    !s.is_empty() && s.len() < 80 && !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
}

/// The models of other makers in Antigravity have limits of their own, and so are an account of their own.
pub const OTHERS: &str = "antigravity-3p";
/// What `agy usage --json` answers.
/// Which plan it is, from `claude auth status --json`.
pub fn claude_plan(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    ["planTier", "subscriptionType"].iter().filter_map(|k| v.get(k)?.as_str()).map(title).find(|t| !t.is_empty())
}
pub fn antigravity(json: &str, seen: i64) -> Vec<Plan> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    let Some(groups) = v.pointer("/command/data/groups").and_then(Value::as_array) else { return vec![] };
    let one = |g: &Value| {
        let buckets = g.get("buckets")?.as_array()?;
        let id = |b: &Value| b.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
        let own = buckets.iter().any(|b| id(b).starts_with("gemini"));
        if !own && !buckets.iter().any(|b| id(b).starts_with("3p")) {
            return None;
        }
        let windows = buckets.iter().filter_map(|b| {
            let length = match b.get("window")?.as_str()? {
                "5h" => 5 * HOUR,
                "weekly" => WEEK,
                _ => return None,
            };
            Some(window("", 100.0 - num(b, "remaining_fraction")? * 100.0, b.get("reset_time").and_then(moment).unwrap_or(0), length))
        });
        let mut p = Service::Antigravity.plan(windows.collect(), seen);
        // The shorter one first, as with everybody else.
        p.windows.sort_by_key(|w| w.length);
        if !own {
            (p.id, p.name) = (OTHERS.into(), "Antigravity (Claude, GPT)".into());
        }
        (!p.windows.is_empty()).then_some(p)
    };
    groups.iter().filter_map(one).collect()
}
/// The lightest model in what `agy models` lists, of Google or of the others. Without one it knows, nothing is sent.
pub fn antigravity_cheap(list: &str, others: bool) -> Option<String> {
    let ids: Vec<&str> = list.lines().filter_map(|l| l.split_whitespace().next()).filter(|i| plain_word(i) && i.contains('-') && i.starts_with("gemini") != others).collect();
    // Google calls Helium the fast and efficient one; the others follow by what their names promise.
    let order: &[&str] = if others { &["haiku", "mini", "luna", "sonnet"] } else { &["helium", "flash", "hydrogen"] };
    order.iter().find_map(|n| ids.iter().find(|i| i.contains(n) && i.ends_with("-low"))).map(|i| i.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn win(used: f32, resets_at: i64, length: i64) -> Window {
        Window { label: String::new(), used, resets_at, length }
    }
    /// Three hours ahead, as in the answers below.
    fn ahead(t: i64) -> i64 {
        t + 3 * HOUR
    }
    fn back(t: i64) -> i64 {
        t - 3 * HOUR
    }
    fn at(y: i32, m: u8, d: u8, h: i64) -> i64 {
        back(Date::new(y, m, d).at(h * 60))
    }
    fn named(label: &str, used: f32, resets_at: i64, length: i64) -> Window {
        Window { label: label.into(), ..win(used, resets_at, length) }
    }
    fn ask_claude(text: &str, seen: i64) -> Option<Plan> {
        claude(&serde_json::json!({ "is_error": false, "result": text }).to_string(), seen, &ahead, &back)
    }
    #[test]
    fn reads_claude() {
        let text = "You are currently using your subscription to power your Claude Code usage\n\nCurrent session: 44% used · 1h 59m of 5h · resets Dec 28, 3am (Europe/Warsaw)\nCurrent week (all models): 20% used · day 1 of 7 · resets Jan 3, 2027, 5am (Europe/Warsaw)\nCurrent week (Fable): 0% used · resets Jan 3, 2027, 5:30pm (Europe/Warsaw)\n\nLast 24h · 3406 requests\n  96%  Start fresh when you switch tasks";
        let p = ask_claude(text, at(2026, 12, 27, 23)).unwrap();
        let week = at(2027, 1, 3, 5);
        assert_eq!(p.windows, [win(44.0, at(2026, 12, 28, 3), 5 * HOUR), win(20.0, week, WEEK), named("Fable", 0.0, week + 12 * HOUR + 1800, WEEK)]);
        assert_eq!((p.id.as_str(), p.name.as_str()), ("claude", "Claude"));
        // Closed: no time to go with it.
        assert_eq!(ask_claude("Current session: 0% used", 9).unwrap().windows, [win(0.0, 0, 5 * HOUR)]);
        // A line that is not understood goes, the others stay.
        assert_eq!(ask_claude("Current session: 5% used · resets when it rains\nCurrent week: 7.5% used\nCurrent month: 3% used\nCurrent weekend: 3% used", 9).unwrap().windows, [win(7.5, 0, WEEK)]);
        assert_eq!((ask_claude("Not logged in · Please run /login", 9), claude("{}", 9, &ahead, &back), claude("nope", 9, &ahead, &back)), (None, None, None));
        assert!(signed_out("Not logged in · Please run /login") && !signed_out(text));
    }
    #[test]
    fn moments_as_claude_writes_them() {
        let now = Date::new(2026, 12, 27).at(22 * 60);
        let d = |y, m, d, min| Some(Date::new(y, m, d).at(min));
        assert_eq!((written("3:59pm", now), written("11pm", now)), (d(2026, 12, 28, 959), d(2026, 12, 27, 1380)));
        assert_eq!((written("Dec 28, 12am", now), written("Dec 28 at 12:05pm", now)), (d(2026, 12, 28, 0), d(2026, 12, 28, 725)));
        assert_eq!((written("Jan 3, 5am", now), written("Dec 27, 9pm", now)), (d(2027, 1, 3, 300), d(2026, 12, 27, 1260)), "no year although it is another one");
        for bad in ["", "soon", "13pm", "0am", "3:60pm", "Dec 32, 3am", "Dec 28, 26, 3am", "28 3am", "Dec 3am", "ąpm", "Dec 28, 2027, 1, 3am"] {
            assert_eq!(written(bad, now), None, "{bad}");
        }
    }
    const CODEX: &str = r#"{"id":2,"result":{"rateLimits":{"limitId":"codex","limitName":null,"primary":{"usedPercent":46,"windowDurationMins":300,"resetsAt":600},"secondary":{"usedPercent":3,"windowDurationMins":10080,"resetsAt":900},"credits":{"hasCredits":true,"unlimited":false,"balance":"120.4"},"planType":"prolite"},"rateLimitsByLimitId":{"codex":{"limitId":"codex","primary":{"usedPercent":46}},"codex_x":{"limitId":"codex_x","limitName":"Spark","primary":{"usedPercent":98,"windowDurationMins":300,"resetsAt":null},"secondary":null}},"rateLimitResetCredits":{"availableCount":2,"credits":[]}}}"#;
    #[test]
    fn reads_codex() {
        let p = codex(CODEX, 100).unwrap();
        assert_eq!((p.id.as_str(), p.name.as_str(), p.maker.as_str()), ("codex", "ChatGPT Codex", "ChatGPT Codex"));
        assert_eq!(p.windows, [win(46.0, 600, 5 * HOUR), win(3.0, 900, WEEK), named("Spark", 98.0, 0, 5 * HOUR)]);
        assert_eq!((p.plan.as_str(), p.credits.as_str(), p.spare), ("Pro 5x", "120", 2));
        assert_eq!(p.main(Number::Fullest, 100).unwrap().used, 46.0, "an extra limit is not the plan");
        // A plan that only counts the week.
        let week = r#"{"id":2,"result":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":3,"windowDurationMins":10080,"resetsAt":900},"secondary":null,"credits":{"hasCredits":false,"unlimited":false,"balance":"0"}},"rateLimitResetCredits":null}}"#;
        let p = codex(week, 100).unwrap();
        assert_eq!((p.windows.len(), p.credits.as_str(), p.spare), (1, "", 0));
        assert_eq!(crate::warmup::may(&p, None, 100), Err(crate::warmup::Hold::NoWindow));
        let no = r#"{"id":2,"error":{"code":-32600,"message":"codex account authentication required to read rate limits"}}"#;
        assert_eq!(codex(no, 1), None);
        assert!(signed_out(&codex_error(no).unwrap()) && codex_error(CODEX).is_none());
    }
    #[test]
    fn codex_resets_and_models() {
        let say = |o: &str| codex_reset(&format!(r#"{{"id":4,"result":{{"outcome":"{o}"}}}}"#));
        assert_eq!(
            [say("reset"), say("alreadyRedeemed"), say("nothingToReset"), say("noCredit"), say("maybe")],
            [Some(Reset::Done), Some(Reset::Done), Some(Reset::Nothing), Some(Reset::NoneLeft), None]
        );
        let list = r#"{"id":4,"result":{"data":[{"id":"gpt-6.3-astra","description":"Our most capable and intuitive model."},{"id":"gpt-6-luna","description":"Fast and affordable model for easier tasks."},{"id":"gpt-5.6-luna","description":"Legacy fast model"}]}}"#;
        assert_eq!(codex_cheap(list).as_deref(), Some("gpt-6-luna"));
        assert_eq!((codex_cheap(&list.replace("luna", "sol").replace("affordable", "good")), codex_cheap(&list.replace("gpt-6-luna", "luna & calc"))), (None, None));
    }
    const AGY: &str = r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-weekly","window":"weekly","remaining_fraction":0.75,"reset_time":"1970-01-05T00:00:00Z"},{"id":"gemini-5h","window":"5h","remaining_fraction":0.5,"reset_time":"1970-01-01T04:00:00Z"}]},{"name":"Claude and GPT models","buckets":[{"id":"3p-weekly","window":"weekly","remaining_fraction":1},{"id":"3p-5h","window":"5h","remaining_fraction":1}]},{"name":"New","buckets":[{"id":"x","window":"5h","remaining_fraction":1}]}]}}}"#;
    #[test]
    fn reads_antigravity() {
        let v = antigravity(AGY, 5);
        assert_eq!(v.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["antigravity", OTHERS]);
        assert_eq!(v[0].windows, [win(50.0, 4 * HOUR, 5 * HOUR), win(25.0, 4 * DAY, WEEK)]);
        assert_eq!(v[1].windows, [win(0.0, 0, 5 * HOUR), win(0.0, 0, WEEK)]);
        assert_eq!(seats(&Ai::default(), &v), [Seat::Bar, Seat::Panel]);
        assert!(antigravity("{}", 5).is_empty() && antigravity("x", 5).is_empty());
        let models = "Fetching available models...\ngemini-4-neon-low\tGemini Neon (Low)\ngemini-helium-high\tx\ngemini-helium-low\tx\ngemini-4-hydrogen-low\tx\nclaude-opus-5-5-low\tx\nclaude-sonnet-5-5-low\tx";
        assert_eq!((antigravity_cheap(models, false).as_deref(), antigravity_cheap(models, true).as_deref()), (Some("gemini-helium-low"), Some("claude-sonnet-5-5-low")));
        assert_eq!((antigravity_cheap("gemini-4-neon-low", false), antigravity_cheap("claude-opus-5-5-low", true)), (None, None), "an expensive one is not sent to instead");
    }
    #[test]
    fn a_missing_account_waits_for_the_next_reading() {
        let mut r = Reading::default();
        r.take(Ok(vec![Plan { id: "antigravity".into(), ..Default::default() }]), 1000);
        assert_eq!(r.retry(OTHERS), Some(1600));
        assert_eq!(r.retry("antigravity"), None);
        r.take(Err(Trouble::Unreadable), 1600);
        assert_eq!(r.retry("antigravity"), Some(1720));
    }
    #[test]
    fn asks_again_when_there_is_news() {
        let mut r = Reading::default();
        assert_eq!(r.due(), 0, "at once");
        let p = |resets| vec![Plan { windows: vec![win(9.0, resets, 5 * HOUR)], ..Default::default() }];
        r.take(Ok(p(5000)), 1000);
        assert_eq!(r.due(), 1600);
        r.take(Ok(p(1200)), 1000);
        assert_eq!(r.due(), 1260, "a moment after the reset");
        r.take(Ok(p(900)), 1000);
        assert_eq!(r.due(), 1600, "that one is known");
        let waits: Vec<i64> = (0..8)
            .map(|_| {
                r.take(Err(Trouble::Unreadable), 1000);
                r.due() - 1000
            })
            .collect();
        assert_eq!(waits, [120, 240, 480, 960, 1920, 3600, 3600, 3600]);
        assert_eq!((r.plans.len(), r.trouble), (1, Some(Trouble::Unreadable)), "the last good ones stay");
        r.take(Ok(p(5000)), 2000);
        assert_eq!((r.failed, r.trouble, r.due()), (0, None, 2600));
    }
    #[test]
    fn knows_moments() {
        let m = |s: &str| moment(&Value::String(s.into()));
        assert_eq!(m("1970-01-01T02:00:00+02:00"), Some(0));
        assert_eq!(m("1970-01-01T00:00:05.250Z"), Some(5));
        assert_eq!(moment(&serde_json::json!(1_700_000_000_000i64)), Some(1_700_000_000));
        assert_eq!((m("soon"), m("1970-01-01T"), m("ąęśćżźółnń")), (None, None, None));
    }
    #[test]
    fn one_account_of_each_service_is_on_the_bar() {
        let p = |id: &str, maker: &str| Plan { id: id.into(), maker: maker.into(), ..Default::default() };
        let all = [p("a", "A"), p("a2", "A"), p("b", "B"), p("c", "C"), p("d", "D")];
        let mut cfg = Ai::default();
        assert_eq!(seats(&cfg, &all), [Seat::Bar, Seat::Panel, Seat::Bar, Seat::Bar, Seat::Panel]);
        cfg.accounts = [("a".to_string(), Seat::Hidden), ("a2".to_string(), Seat::Bar)].into();
        assert_eq!(seats(&cfg, &all)[..2], [Seat::Hidden, Seat::Bar]);
        cfg.accounts = all.iter().map(|p| (p.id.clone(), Seat::Bar)).collect();
        assert_eq!(seats(&cfg, &all), [Seat::Bar, Seat::Bar, Seat::Bar, Seat::Panel, Seat::Panel]);
    }
    #[test]
    fn predicts() {
        let w = win(80.0, 18000, 18000);
        assert!(w.runs_out(9000).is_some_and(|s| (s - 2250).abs() < 3));
        assert_eq!((w.current(18000).used, win(80.0, 0, 0).current(5).used), (0.0, 80.0));
        assert_eq!((w.gone(9000), w.gone(-1), w.gone(18000)), (Some(0.5), None, None));
        assert_eq!((win(30.0, 7 * DAY, 7 * DAY).runs_out(5 * DAY), win(9.0, 18000, 18000).runs_out(10), win(50.0, 0, 0).runs_out(5)), (None, None, None));
    }
    #[test]
    fn says_it_once() {
        assert_eq!([turn(89.0, 91.0), turn(91.0, 95.0), turn(95.0, 89.0), turn(95.0, 0.0), turn(0.0, 10.0)], [Some(Turn::NearlyOut), None, None, Some(Turn::Fresh), None]);
    }

    #[test]
    fn only_the_own_app_lends_its_icon() {
        let mut apps = vec![("com.lampese.codex-switcher", "Codex Switcher"), ("accounts", "Claude Accounts"), ("claude", "Claude")];
        let of = |apps: &[(&'static str, &'static str)], maker: &str| app(maker, apps.iter().copied());
        assert_eq!(of(&apps, "Claude"), Some("claude"));
        let maker = Service::Codex.name();
        assert_eq!((of(&apps, maker), of(&apps, "Codex"), of(&apps, "")), (None, None, None));
        for name in ["Codex", "ChatGPT Codex"] {
            apps.push(("local", name));
            assert_eq!(of(&apps, maker), Some("local"));
            apps.pop();
        }
        apps.push(("local", "Codex"));
        apps.push(("OpenAI.Codex_2p2nqsd0c76g0!App", "ChatGPT"));
        assert_eq!(of(&apps, maker), Some("OpenAI.Codex_2p2nqsd0c76g0!App"));
    }
    #[test]
    fn plans_have_the_names_they_are_sold_under() {
        let of = |j: &str| claude_plan(j).unwrap_or_default();
        assert_eq!(of(r#"{"loggedIn":true,"subscriptionType":"max","planTier":"max_5x"}"#), "Max 5x");
        assert_eq!((of(r#"{"subscriptionType":"pro"}"#), of(r#"{"subscriptionType":"max","planTier":null}"#)), ("Pro".into(), "Max".into()));
        assert_eq!((claude_plan("{}"), claude_plan("Not logged in")), (None, None));
        let codex = |t: &str| super::codex(&CODEX.replace("prolite", t), 100).unwrap().plan;
        assert_eq!((codex("prolite"), codex("pro"), codex("plus"), codex("team")), ("Pro 5x".into(), "Pro 20x".into(), "Plus".into(), "Team".into()));
    }
}
