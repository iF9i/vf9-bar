//! AI usage: whom to ask and when, what to tell about it, and starting the five hours of an account. What the answers mean and whether
//! something may be sent is decided in `core/usage.rs` and `core/warmup.rs`; asking is done by `platform/ai.rs`, on threads of its own.
use crate::app::{file, App};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_core::config::{Ai, Warm};
use smooth_core::date::minutes;
use smooth_core::i18n::tr;
use smooth_core::store;
use smooth_core::usage::{self, Plan, Reading, Reset, Service, Trouble, YOUNG};
use smooth_core::warmup::{self, Hold, Log, Now, Sent, Verdict, ACCOUNTS};
use smooth_platform as os;
use smooth_platform::util::{local_now, now, to_local, to_utc};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum View {
    #[default]
    Hidden,
    Bar,
    Panel,
}

/// Everything known about AI usage.
#[derive(Default)]
pub struct Known {
    pub readings: BTreeMap<Service, Reading>,
    pub(crate) view: View,
    /// Accounts in service order.
    pub accounts: Vec<Plan>,
    /// The last message to each account.
    pub log: Log,
    /// A message is on its way to these.
    pub sending: BTreeSet<String>,
    /// When the next one goes out by itself.
    pub next: BTreeMap<String, i64>,
    /// These were asked for by hand and wait for fresh numbers, or for the answer.
    pub(crate) by_hand: BTreeSet<String>,
    pub files: Vec<Plan>,
    pub request: u64,
    pub refreshing: bool,
    /// One attempt to use a saved reset has one number, however often it has to be repeated.
    attempt: Option<String>,
    pub resetting: bool,
}
impl Known {
    pub fn load() -> Known {
        Known { log: store::load(&log_file()), ..Default::default() }
    }
    fn record(&mut self, account: &str, path: &Path) -> bool {
        let mut log = self.log.clone();
        log.insert(account.into(), Sent::now(log.get(account), now()));
        if store::save(path, &log).is_err() {
            return false;
        }
        self.log = log;
        true
    }
    pub(crate) fn cancel_disabled(&mut self, cfg: &Ai) {
        self.by_hand.retain(|id| service(id).is_some_and(|s| enabled(cfg, id, s)));
    }
    pub fn plan(&self, account: &str) -> Option<&Plan> {
        self.readings.get(&service(account)?)?.plans.iter().find(|p| p.id == account)
    }
    pub fn gather(&mut self) {
        let live = self.readings.values().flat_map(|r| r.plans.iter().cloned());
        self.accounts = usage::in_order(usage::merge(live.chain(self.files.iter().cloned()).collect()));
        if !self.readings.values().any(|r| r.busy) {
            self.refreshing = false;
        }
    }
}
pub(crate) fn service(account: &str) -> Option<Service> {
    ACCOUNTS.iter().find(|a| a.0 == account).map(|a| a.1)
}
fn enabled(cfg: &Ai, account: &str, s: Service) -> bool {
    cfg.warm(account) != Warm::Off && cfg.asks(s)
}
fn log_file() -> PathBuf {
    file("warmup.json")
}

impl App {
    // Saved resets of Codex.

    pub fn use_reset(&mut self) {
        // The same number again after an attempt nobody knows the end of, so that it can never cost two.
        let new = || format!("{:08x}-{:04x}-4{:03x}-a{:03x}-{:012x}", random() as u32, random() as u16, random() & 0xfff, random() & 0xfff, random() & 0xffff_ffff_ffff);
        if self.run.hands_off || !self.st.cfg.ai.asks(Service::Codex) || std::mem::replace(&mut self.st.ai.resetting, true) {
            return;
        }
        let attempt = self.st.ai.attempt.get_or_insert_with(new).clone();
        self.dirty |= topic::LIMITS;
        let link = self.link.clone();
        if !os::util::try_thread("ai", move || link.send(Msg::AiReset(os::ai::reset(&attempt)))) {
            self.reset_used(None);
        }
    }
    pub fn reset_used(&mut self, r: Option<Reset>) {
        self.st.ai.resetting = false;
        if r.is_some() {
            self.st.ai.attempt = None;
        }
        let name = Service::Codex.name();
        match r {
            Some(Reset::Done) => self.say(&format!("{name}: {}", tr("limit is back")), ""),
            Some(Reset::Nothing) => self.say(name, tr("There is nothing to reset yet")),
            Some(Reset::NoneLeft) => self.say(name, tr("No saved reset is left")),
            None => self.say(tr("That did not work"), name),
        }
        self.ai_read(Service::Codex);
        self.dirty |= topic::LIMITS;
    }

    // Starting the five hours.

    /// Sends what is due by itself. Returns when to look again.
    pub(crate) fn warm_tick(&mut self, t: i64) -> i64 {
        let mut first = i64::MAX;
        let clock = Now { utc: t, local: to_local(t), to_utc: &to_utc };
        for (account, s) in ACCOUNTS {
            let reading = self.st.ai.readings.get(&s);
            // Automatic checks must not cost anybody anything.
            if self.run.hands_off || !self.st.cfg.ai.asks(s) || reading.is_some_and(|r| r.busy || r.trouble == Some(Trouble::Spent)) {
                continue;
            }
            let plan = self.st.ai.plan(account);
            let at = match warmup::decide(account, &self.st.cfg.ai, plan, self.st.ai.log.get(account), &clock) {
                Verdict::Never => {
                    self.st.ai.next.remove(account);
                    continue;
                }
                Verdict::Send => {
                    self.warm(account, s);
                    continue;
                }
                Verdict::Read => match reading.and_then(|r| r.retry(account)).filter(|d| *d > t) {
                    Some(d) => d,
                    None => {
                        self.ai_read(s);
                        continue;
                    }
                },
                Verdict::Wait(w) => {
                    if self.st.ai.next.insert(account.into(), w) != Some(w) {
                        self.dirty |= topic::LIMITS;
                    }
                    w
                }
            };
            first = first.min(at);
        }
        first
    }
    fn warm(&mut self, account: &str, s: Service) {
        // Better none than one that nobody knows of after a restart.
        if !self.st.ai.record(account, &log_file()) {
            if self.st.ai.by_hand.remove(account) {
                self.say(tr("Could not save the warm-up log"), s.name());
            }
            return;
        }
        self.st.ai.sending.insert(account.into());
        self.st.ai.readings.entry(s).or_default().busy = true;
        self.dirty |= topic::LIMITS;
        let (link, account) = (self.link.clone(), account.to_string());
        let failed = account.clone();
        if !os::util::try_thread("ai", move || {
            let answered = os::ai::warm_up(&account);
            let mut looks = vec![];
            // The service takes a moment to count it.
            for pause in [5, 15] {
                std::thread::sleep(Duration::from_secs(pause));
                looks.push(os::ai::read(s));
                if until(&account, &looks).is_some() {
                    break;
                }
            }
            link.send(Msg::Warmed(account, answered, looks));
        }) {
            self.warmed(failed, false, vec![Err(Trouble::Unreadable)]);
        }
    }
    pub fn warmed(&mut self, account: String, answered: bool, mut looks: Vec<Result<Vec<Plan>, Trouble>>) {
        let until = until(&account, &looks);
        self.st.ai.sending.remove(&account);
        let by_hand = self.st.ai.by_hand.remove(&account);
        if let Some(l) = self.st.ai.log.get_mut(&account) {
            l.until = until.unwrap_or(0);
        }
        let _ = store::save(&log_file(), &self.st.ai.log);
        let name = self.st.ai.plan(&account).map_or(String::new(), |p| p.name.clone());
        if by_hand || self.st.cfg.ai.warn && !self.quiet() && !self.game {
            match until {
                Some(t) => self.say(&format!("{name}: {}", tr("5 hours started")), &tr("They end at {}").replace("{}", &self.st.moment(t))),
                None if answered => self.say(&name, tr("The message went out, but the 5 hours did not start")),
                None => self.say(&name, tr("The message did not go through")),
            }
        }
        if let (Some(s), Some(last)) = (service(&account), looks.pop()) {
            self.ai_answer(s, last);
        }
    }
    /// The button in the panel. The same rules hold as for those that go out by themselves.
    pub fn warm_by_hand(&mut self, account: String) {
        let Some(s) = service(&account).filter(|_| !self.run.hands_off) else { return };
        if !enabled(&self.st.cfg.ai, &account, s) {
            self.st.ai.by_hand.remove(&account);
            return;
        }
        if self.st.ai.sending.contains(&account) {
            return;
        }
        let first = self.st.ai.by_hand.insert(account.clone());
        let r = self.st.ai.readings.get(&s);
        if r.is_some_and(|r| r.busy) {
            // The answer brings us back here.
            return;
        }
        let t = now();
        let failed = r.is_some_and(|r| r.trouble.is_some() && t - r.tried < YOUNG);
        let plan = self.st.ai.plan(&account).filter(|_| first || !failed);
        let may = plan.map_or(Err(Hold::Old), |p| warmup::may(p, self.st.ai.log.get(&account), t));
        match may {
            Ok(()) => self.warm(&account, s),
            Err(Hold::Old) if first && !failed => self.ai_read(s),
            Err(h) => {
                self.st.ai.by_hand.remove(&account);
                let name = self.st.ai.plan(&account).map_or(s.name().into(), |p| p.name.clone());
                self.say(&name, &self.st.hold(h));
            }
        }
    }
}

fn until(account: &str, looks: &[Result<Vec<Plan>, Trouble>]) -> Option<i64> {
    let plans: Vec<&Plan> = looks.iter().flatten().flatten().filter(|p| p.id == account).collect();
    warmup::opened(&plans)
}
/// Different every time; Windows seeds the hasher.
fn random() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}

impl State {
    /// A moment as the clock here shows it, with the day when that is not today.
    pub fn moment(&self, utc: i64) -> String {
        let t = to_local(utc);
        let day = smooth_core::date::Date::of(t);
        let clock = self.clock(minutes(t));
        match day.days() - smooth_core::date::Date::of(local_now()).days() {
            0 => clock,
            // Later than that the name of the day could be this week's.
            1..=6 => format!("{} {clock}", smooth_core::i18n::weekday_short(day.weekday())),
            _ => format!("{}, {clock}", self.long_date(day)),
        }
    }
    /// Why nothing is sent to an account, in words.
    pub fn hold(&self, h: Hold) -> String {
        match h {
            Hold::NoWindow => tr("This plan has no 5-hour limit").into(),
            Hold::Open(0) => tr("The 5 hours are running").into(),
            Hold::Open(t) => tr("The 5 hours run until {}").replace("{}", &self.moment(t)),
            Hold::Spent(_) => tr("Too little is left of the week").into(),
            Hold::Had(t) | Hold::Rest(t) => tr("Already tried. Again from {}").replace("{}", &self.moment(t)),
            Hold::Old => tr("Could not read the limits").into(),
        }
    }
    /// What to say about starting the 5 hours of an account, and whether there is something to press.
    pub fn warm_line(&self, account: &str) -> Option<(String, bool)> {
        let mode = self.cfg.ai.warm(account);
        let p = self.ai.plan(account).filter(|_| mode != Warm::Off)?;
        if self.ai.sending.contains(account) {
            return Some((tr("Starting the 5 hours…").into(), false));
        }
        let next = self.ai.next.get(account).filter(|t| mode != Warm::ByHand && **t > now()).map(|t| tr("Next warm-up: {}").replace("{}", &self.moment(*t)));
        Some(match warmup::may(p, self.ai.log.get(account), now()) {
            Ok(()) | Err(Hold::Old) => (next.unwrap_or(tr("The 5 hours have not started").into()), true),
            Err(h @ (Hold::NoWindow | Hold::Spent(_))) => (self.hold(h), false),
            Err(h) => (next.unwrap_or_else(|| self.hold(h)), false),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_off_either_setting_cancels_a_waiting_message() {
        let mut cfg = Ai::default();
        let mut k = Known::default();
        for id in ["claude", "codex", "antigravity"] {
            cfg.warm.insert(id.into(), Warm::ByHand);
            k.by_hand.insert(id.into());
        }
        cfg.claude = false;
        cfg.warm.insert("codex".into(), Warm::Off);
        k.cancel_disabled(&cfg);
        assert_eq!(k.by_hand, ["antigravity".to_string()].into());
    }
    #[test]
    fn a_failed_write_does_not_count_as_a_try() {
        let mut k = Known::default();
        let path = std::env::current_exe().unwrap().join("warmup.json");
        k.log.insert("claude".into(), Sent::now(None, now() - 2000));
        let before = k.log.clone();
        for id in ["claude", "codex"] {
            assert!(!k.record(id, &path));
            assert_eq!(k.log, before);
        }
    }
    #[test]
    fn numbers_for_attempts_differ() {
        let v: BTreeSet<u64> = (0..100).map(|_| random()).collect();
        assert_eq!(v.len(), 100);
    }
    #[test]
    fn accounts_of_one_maker_stand_together() {
        let plan = |id: &str, maker: &str| Plan { id: id.into(), maker: maker.into(), seen: 5, ..Default::default() };
        let mut k = Known::default();
        k.readings.entry(Service::Claude).or_default().take(Ok(vec![plan("claude", "Claude")]), 5);
        k.readings.entry(Service::Codex).or_default().take(Ok(vec![plan("codex", Service::Codex.name())]), 5);
        k.readings.entry(Service::Antigravity).or_default().take(Ok(vec![plan("antigravity", "Antigravity"), plan(usage::OTHERS, "Antigravity")]), 5);
        k.gather();
        assert_eq!(k.accounts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["claude", "codex", "antigravity", usage::OTHERS]);
        assert_eq!(k.plan("codex").unwrap().seen, 5);
        assert_eq!(k.plan(usage::OTHERS).unwrap().maker, "Antigravity");
        assert!(k.plan("missing").is_none());
    }
}
