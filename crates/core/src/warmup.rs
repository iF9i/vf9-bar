//! Starting the five hours of an AI account with a short message, so that they are over when they are needed. This only decides: send
//! now, look first, wait, or leave it. A message costs a little of the week, so in doubt nothing is sent, and never twice for one window.
use crate::config::{Ai, Warm};
use crate::date::{Date, DAY};
use crate::usage::{Plan, Service, Window, OTHERS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How many set times there can be.
pub const TIMES: usize = 4;
/// A greeting of one word has been seen not to start anything.
pub const SENTENCE: &str = "Say hello and tell me in one sentence what you can help with.";
/// The accounts that can have such a window, and who answers for them.
pub const ACCOUNTS: [(&str, Service); 4] = [("claude", Service::Claude), ("codex", Service::Codex), ("antigravity", Service::Antigravity), (OTHERS, Service::Antigravity)];

const HOUR: i64 = 3600;
/// Older numbers are looked up again before anything is sent.
const FRESH: i64 = 180;
/// What did not work is left alone for so long.
const REST: i64 = 1800;
/// A set time that has gone by for longer is over: the computer was asleep.
const LATE: i64 = 1800;
/// Moments are not on time to the second.
const SLACK: i64 = 60;
/// Per cent of a limit from which on nothing is spent any more.
const SPENT: f32 = 95.0;

/// The last message to an account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sent {
    pub at: i64,
    /// How many times for the same window.
    pub tries: u8,
    /// When the window it opened is over; 0 while it is not known to have opened one.
    pub until: i64,
}
/// By account. It is written down before anything is sent, so a restart does not send it again.
pub type Log = BTreeMap<String, Sent>;

impl Sent {
    /// What to write down when sending now, after `last`.
    pub fn now(last: Option<&Sent>, now: i64) -> Sent {
        let again = last.filter(|l| l.until == 0 && now < l.at + 5 * HOUR).map_or(0, |l| l.tries);
        Sent { at: now, tries: again.saturating_add(1), until: 0 }
    }
}

/// Why nothing can be sent at the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// The plan has no window of five hours.
    NoWindow,
    /// It is running already, until then; 0 when nobody said.
    Open(i64),
    /// The week, or something else that counts for everything, is used up until then.
    Spent(i64),
    /// This window has had its message.
    Had(i64),
    /// The last one did not work.
    Rest(i64),
    /// The numbers are too old to go by.
    Old,
}

/// The window of five hours, if this account has one.
pub fn session(p: &Plan) -> Option<&Window> {
    p.windows.iter().find(|w| w.label.is_empty() && (w.length - 5 * HOUR).abs() < HOUR / 2)
}
/// Whether a window is running, going by numbers from `seen`. Some services give a time for one that has not begun, always five hours ahead.
fn running(w: &Window, seen: i64, now: i64) -> bool {
    if w.resets_at == 0 {
        return w.used > 0.0;
    }
    now < w.resets_at && (w.used > 0.0 || w.resets_at - seen < w.length - 90)
}

/// Whether the message may go out now, whoever asks for it.
pub fn may(p: &Plan, last: Option<&Sent>, now: i64) -> Result<(), Hold> {
    let w = session(p).ok_or(Hold::NoWindow)?;
    if running(w, p.seen, now) {
        return Err(Hold::Open(w.resets_at));
    }
    if p.seen < w.resets_at && w.resets_at <= now {
        return Err(Hold::Old);
    }
    let spent = p.windows.iter().filter(|x| x.label.is_empty() && !std::ptr::eq(*x, w)).map(|x| x.current(now)).filter(|x| x.used >= SPENT);
    if let Some(x) = spent.max_by_key(|x| x.resets_at) {
        return Err(Hold::Spent(x.resets_at));
    }
    // A clock that was put back must not hold things up for ever.
    let last = last.filter(|l| l.at <= now + HOUR);
    if let Some(l) = last {
        if now < l.until {
            return Err(Hold::Had(l.until));
        }
        if l.until == 0 && l.tries > 1 && now < l.at + 5 * HOUR {
            return Err(Hold::Had(l.at + 5 * HOUR));
        }
        if l.until == 0 && now < l.at + REST {
            return Err(Hold::Rest(l.at + REST));
        }
    }
    // For a second try the numbers have to be from after the first.
    if now - p.seen > FRESH || last.is_some_and(|l| l.until == 0 && p.seen <= l.at + 20) {
        return Err(Hold::Old);
    }
    Ok(())
}

/// Whether a message has opened a window, from one or two looks after it, and until when.
pub fn opened(looks: &[&Plan]) -> Option<i64> {
    let last = looks.last()?;
    let w = session(last)?;
    if running(w, last.seen, last.seen) {
        return Some(if w.resets_at > 0 { w.resets_at } else { last.seen + w.length });
    }
    // With nothing used yet, an end that stands still is the end of something that runs.
    let first = looks.first().filter(|f| last.seen - f.seen >= 8)?;
    let was = session(first)?.resets_at;
    (was > last.seen && (w.resets_at - was) * 2 < last.seen - first.seen).then_some(w.resets_at)
}

/// What to do about an account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Send,
    /// Ask for the numbers first.
    Read,
    /// Nothing changes before then.
    Wait(i64),
    /// Not by itself.
    Never,
}

/// The time, here and in general.
pub struct Now<'a> {
    pub utc: i64,
    pub local: i64,
    pub to_utc: &'a dyn Fn(i64) -> i64,
}
impl Now<'_> {
    /// The next time it is so many minutes after midnight.
    fn next(&self, minutes: i64) -> i64 {
        self.next_after(self.local, minutes)
    }
    fn next_after(&self, local: i64, minutes: i64) -> i64 {
        let day = Date::of(local);
        let t = day.at(minutes);
        (self.to_utc)(if t > local { t } else { day.add(1).at(minutes) })
    }
}

pub fn decide(account: &str, cfg: &Ai, plan: Option<&Plan>, last: Option<&Sent>, now: &Now) -> Verdict {
    match cfg.warm(account) {
        Warm::Off | Warm::ByHand => Verdict::Never,
        Warm::AfterReset => after_reset(cfg, plan, last, now),
        Warm::AtTimes => at_times(cfg, plan, last, now),
    }
}
/// Nothing happens before `t`, and by then the numbers will be old.
fn until(t: i64, now: i64) -> Verdict {
    if t > now {
        Verdict::Wait(t)
    } else {
        Verdict::Read
    }
}
fn after_reset(cfg: &Ai, plan: Option<&Plan>, last: Option<&Sent>, now: &Now) -> Verdict {
    let (from, to) = (cfg.warm_from, cfg.warm_to);
    let within = |local: i64| {
        let minute = local.rem_euclid(DAY) / 60;
        if from == to {
            true
        } else if from < to {
            (from..to).contains(&minute)
        } else {
            minute >= from || minute < to
        }
    };
    let inside = within(now.local);
    let night = Verdict::Wait(now.next(from % 1440));
    // What ends at night is seen to in the morning, and the panel says so.
    let day = |v: Verdict| match v {
        Verdict::Wait(t) => {
            let local = now.local + (t - now.utc);
            Verdict::Wait(if within(local) { t } else { now.next_after(local, from % 1440) })
        }
        v => v,
    };
    let Some(p) = plan else { return if inside { Verdict::Read } else { night } };
    match may(p, last, now.utc) {
        // A plan can change.
        Err(Hold::NoWindow) => day(until(p.seen + DAY, now.utc)),
        Err(Hold::Open(0)) => day(until(p.seen + REST, now.utc)),
        Err(Hold::Spent(0)) => day(until(p.seen + HOUR, now.utc)),
        Err(Hold::Open(t) | Hold::Spent(t)) => day(until(t + SLACK, now.utc)),
        Err(Hold::Had(t) | Hold::Rest(t)) => day(Verdict::Wait(t)),
        _ if !inside => night,
        Err(Hold::Old) => Verdict::Read,
        Ok(()) => Verdict::Send,
    }
}
fn at_times(cfg: &Ai, plan: Option<&Plan>, last: Option<&Sent>, now: &Now) -> Verdict {
    let Some(next) = cfg.warm_times.iter().map(|m| now.next(*m)).min() else { return Verdict::Never };
    let next = Verdict::Wait(next);
    // The last set time, also when that was before midnight, unless it is too long ago or has been seen to.
    let today = Date::of(now.local);
    let past = [today.add(-1), today].iter().flat_map(|d| cfg.warm_times.iter().map(|m| (now.to_utc)(d.at(*m)))).filter(|t| *t <= now.utc).max();
    let due = past.filter(|t| now.utc - t <= LATE && last.is_none_or(|l| l.at < *t)).map(|t| t + LATE);
    // The second try belongs to the time of the first.
    let again = last.filter(|l| l.until == 0 && l.tries == 1 && l.at <= now.utc).map(|l| l.at + REST + 900).filter(|t| now.utc <= *t);
    let Some(end) = due.or(again) else { return next };
    let Some(p) = plan else { return Verdict::Read };
    let soon = |t: i64| if t <= end { until(t, now.utc) } else { next };
    match may(p, last, now.utc) {
        Err(Hold::NoWindow | Hold::Open(0) | Hold::Spent(_)) => next,
        // One that is about to end is worth waiting for.
        Err(Hold::Open(t)) => soon(t + SLACK),
        Err(Hold::Had(t) | Hold::Rest(t)) => soon(t),
        Err(Hold::Old) => Verdict::Read,
        Ok(()) => Verdict::Send,
    }
}

/// `8:00, 13:30`, `8am`, `٨:٣٠ ص`: minutes of the day. `None` if a part of it is no time.
pub fn times(text: &str) -> Option<Vec<i64>> {
    let text = crate::arabic::digits(text).to_lowercase();
    let mut v = text.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()).map(|p| minute(p).filter(|m| *m < 1440)).collect::<Option<Vec<_>>>()?;
    v.sort_unstable();
    v.dedup();
    (v.len() <= TIMES).then_some(v)
}
/// `8:00-24:00`: from and to.
pub fn hours(text: &str) -> Option<(i64, i64)> {
    let text = crate::arabic::digits(text).to_lowercase().replace(['–', '—'], "-");
    let (a, b) = text.split_once('-')?;
    Some((minute(a.trim())?, minute(b.trim())?))
}
fn minute(s: &str) -> Option<i64> {
    let halves = [("am", 0), ("pm", 12), ("ص", 0), ("م", 12)];
    let half = halves.iter().find_map(|(h, add)| Some((s.strip_suffix(h)?.trim(), *add)));
    let (clock, add) = half.unwrap_or((s, -1));
    let (h, m) = clock.split_once([':', '.']).unwrap_or((clock, "0"));
    let (h, m) = (h.parse::<u8>().ok()? as i64, m.parse::<u8>().ok()? as i64);
    let h = match add {
        -1 => h,
        _ if (1..=12).contains(&h) => h % 12 + add,
        _ => return None,
    };
    (m < 60 && h * 60 + m <= 1440).then_some(h * 60 + m)
}
/// The way `times` reads it: `8:00`.
pub fn written(m: i64) -> String {
    format!("{}:{:02}", m / 60, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    const NIGHT: i64 = 3 * HOUR;
    fn to_utc(l: i64) -> i64 {
        l - NIGHT
    }
    /// A moment on 28 December 2026 by the clock here, three hours ahead.
    fn at(h: i64, m: i64) -> i64 {
        to_utc(Date::new(2026, 12, 28).at(h * 60 + m))
    }
    fn now(utc: i64) -> Now<'static> {
        Now { utc, local: utc + NIGHT, to_utc: &to_utc }
    }
    fn win(used: f32, resets_at: i64, length: i64) -> Window {
        Window { label: String::new(), used, resets_at, length }
    }
    fn plan(five: (f32, i64), week: f32, seen: i64) -> Plan {
        Plan { id: "claude".into(), seen, windows: vec![win(five.0, five.1, 5 * HOUR), win(week, at(0, 0) + 3 * DAY, 7 * DAY)], ..Default::default() }
    }
    fn cfg(w: Warm, times: &[i64]) -> Ai {
        Ai { warm: [("claude".to_string(), w)].into(), warm_times: times.to_vec(), ..Default::default() }
    }
    fn auto(p: Option<&Plan>, last: Option<&Sent>, t: i64) -> Verdict {
        decide("claude", &cfg(Warm::AfterReset, &[]), p, last, &now(t))
    }
    fn timed(times: &[i64], p: Option<&Plan>, last: Option<&Sent>, t: i64) -> Verdict {
        decide("claude", &cfg(Warm::AtTimes, times), p, last, &now(t))
    }

    #[test]
    fn nothing_goes_out_unless_asked_for() {
        let (t, p) = (at(12, 0), plan((0.0, 0), 20.0, at(12, 0)));
        for w in [Warm::Off, Warm::ByHand] {
            assert_eq!(decide("claude", &cfg(w, &[720]), Some(&p), None, &now(t)), Verdict::Never);
        }
        assert_eq!(decide("codex", &cfg(Warm::AfterReset, &[]), Some(&p), None, &now(t)), Verdict::Never, "each account for itself");
        assert_eq!(timed(&[], Some(&p), None, t), Verdict::Never);
        assert_eq!((auto(Some(&p), None, t), auto(None, None, t)), (Verdict::Send, Verdict::Read));
    }
    #[test]
    fn a_recent_reading_from_before_the_reset_is_too_old() {
        let t = at(12, 0);
        let p = plan((44.0, t), 20.0, t - 60);
        assert_eq!(auto(Some(&p), None, t + 60), Verdict::Read);
        assert_eq!(timed(&[720], Some(&p), None, t), Verdict::Read);
        assert_eq!(may(&p, None, t), Err(Hold::Old));
    }
    #[test]
    fn a_running_window_is_waited_for() {
        let t = at(12, 0);
        assert_eq!(auto(Some(&plan((44.0, at(15, 0)), 20.0, t)), None, t), Verdict::Wait(at(15, 1)));
        let old = plan((44.0, at(15, 0)), 20.0, t);
        assert_eq!(auto(Some(&old), None, at(15, 0) + 30), Verdict::Read, "numbers from before the reset prove nothing");
        assert_eq!(auto(Some(&old), None, at(15, 1)), Verdict::Read);
        assert_eq!(auto(Some(&plan((0.0, 0), 20.0, at(15, 2))), None, at(15, 2)), Verdict::Send);
        // Used, but nobody says until when.
        let odd = plan((5.0, 0), 20.0, t);
        assert_eq!((auto(Some(&odd), None, t + 5), auto(Some(&odd), None, t + 1801)), (Verdict::Wait(t + 1800), Verdict::Read));
    }
    #[test]
    fn a_time_that_moves_along_is_no_window() {
        let t = at(12, 0);
        let p = plan((0.0, t + 5 * HOUR), 20.0, t);
        assert_eq!(may(&p, None, t), Ok(()));
        assert_eq!(may(&plan((0.0, t + 4 * HOUR), 20.0, t), None, t), Err(Hold::Open(t + 4 * HOUR)), "that one was started with very little");
    }
    #[test]
    fn a_full_week_is_left_alone() {
        let t = at(12, 0);
        let end = at(0, 0) + 3 * DAY;
        assert_eq!(auto(Some(&plan((0.0, 0), 95.0, t)), None, t), Verdict::Wait(at(8, 0) + 3 * DAY), "it starts over at midnight, and the hours begin at 8");
        assert_eq!(auto(Some(&plan((0.0, 0), 94.9, t)), None, t), Verdict::Send);
        let mut p = plan((0.0, 0), 20.0, t);
        p.windows.push(Window { label: "Fable".into(), ..win(100.0, end, 7 * DAY) });
        assert_eq!(may(&p, None, t), Ok(()), "one model is not the whole plan");
        p.windows.push(win(99.0, end + DAY, 30 * DAY));
        assert_eq!(may(&p, None, t), Err(Hold::Spent(end + DAY)));
    }
    #[test]
    fn a_plan_without_five_hours_has_nothing_to_start() {
        let t = at(12, 0);
        let p = Plan { windows: vec![win(3.0, t + DAY, 7 * DAY)], seen: t, ..Default::default() };
        assert_eq!(may(&p, None, t), Err(Hold::NoWindow));
        assert_eq!((auto(Some(&p), None, t), auto(Some(&p), None, t + DAY)), (Verdict::Wait(t + DAY), Verdict::Read));
        assert_eq!(timed(&[720], Some(&p), None, t), Verdict::Wait(t + DAY));
    }
    #[test]
    fn only_within_the_chosen_hours() {
        let p = |t| plan((0.0, 0), 20.0, t);
        let ask = |from, to, h, m| {
            let c = Ai { warm_from: from, warm_to: to, ..cfg(Warm::AfterReset, &[]) };
            decide("claude", &c, Some(&p(at(h, m))), None, &now(at(h, m)))
        };
        assert_eq!((ask(480, 1440, 7, 59), ask(480, 1440, 8, 0), ask(480, 1440, 23, 59)), (Verdict::Wait(at(8, 0)), Verdict::Send, Verdict::Send));
        assert_eq!(ask(480, 1440, 0, 0), Verdict::Wait(at(8, 0)));
        assert_eq!(ask(480, 1020, 17, 0), Verdict::Wait(at(8, 0) + DAY));
        assert_eq!((ask(1320, 360, 23, 0), ask(1320, 360, 5, 0), ask(1320, 360, 6, 0)), (Verdict::Send, Verdict::Send, Verdict::Wait(at(22, 0))), "over midnight");
        assert_eq!((ask(600, 600, 3, 0), ask(1440, 300, 2, 0)), (Verdict::Send, Verdict::Send));
        // Nobody is asked at night either.
        assert_eq!(auto(None, None, at(3, 0)), Verdict::Wait(at(8, 0)));
        assert_eq!(auto(Some(&p(at(1, 0))), None, at(3, 0)), Verdict::Wait(at(8, 0)));
    }
    #[test]
    fn what_ends_at_night_waits_for_the_morning() {
        let t = at(2, 20);
        let ends = |h| plan((90.0, at(h, 0)), 20.0, t);
        assert_eq!(auto(Some(&ends(3)), None, t), Verdict::Wait(at(8, 0)));
        assert_eq!(auto(Some(&ends(9)), None, t), Verdict::Wait(at(9, 1)));
        let late = plan((10.0, at(0, 30) + DAY), 20.0, at(20, 0));
        assert_eq!(auto(Some(&late), None, at(20, 0)), Verdict::Wait(at(8, 0) + DAY));
        let always = Ai { warm_from: 0, warm_to: 1440, ..cfg(Warm::AfterReset, &[]) };
        assert_eq!(decide("claude", &always, Some(&ends(3)), None, &now(t)), Verdict::Wait(at(3, 1)));
    }
    #[test]
    fn never_twice_for_one_window() {
        let t = at(12, 0);
        let sent = Sent { at: t, tries: 1, until: t + 5 * HOUR };
        // Even if the numbers say otherwise.
        let p = plan((0.0, 0), 20.0, t + HOUR);
        assert_eq!(auto(Some(&p), Some(&sent), t + HOUR), Verdict::Wait(t + 5 * HOUR));
        assert_eq!(may(&p, Some(&sent), t + HOUR), Err(Hold::Had(t + 5 * HOUR)), "nor by hand");
        assert_eq!(auto(Some(&plan((0.0, 0), 20.0, t + 5 * HOUR)), Some(&sent), t + 5 * HOUR), Verdict::Send);
    }
    #[test]
    fn one_more_try_after_half_an_hour_and_a_look() {
        let t = at(12, 0);
        let first = Sent::now(None, t);
        assert_eq!(first, Sent { at: t, tries: 1, until: 0 });
        assert_eq!(auto(Some(&plan((0.0, 0), 20.0, t + 60)), Some(&first), t + 60), Verdict::Wait(t + 1800));
        let before = plan((0.0, 0), 20.0, t - 10);
        assert_eq!(auto(Some(&before), Some(&first), t + 1800), Verdict::Read);
        assert_eq!(may(&plan((0.0, 0), 20.0, t + 10), Some(&Sent { at: t - 1795, ..first }), t + 10), Ok(()));
        let look = plan((0.0, 0), 20.0, t + 1801);
        assert_eq!(auto(Some(&look), Some(&first), t + 1801), Verdict::Send);
        // It did open one after all.
        assert_eq!(auto(Some(&plan((1.0, t + 5 * HOUR), 20.0, t + 1801)), Some(&first), t + 1801), Verdict::Wait(t + 5 * HOUR + 60));
        let second = Sent::now(Some(&first), t + 1801);
        assert_eq!(second.tries, 2);
        let late = t + 1801 + 3600;
        assert_eq!(auto(Some(&plan((0.0, 0), 20.0, late)), Some(&second), late), Verdict::Wait(t + 1801 + 5 * HOUR), "that is enough for this window");
        assert_eq!(Sent::now(Some(&second), second.at + 5 * HOUR).tries, 1);
        assert_eq!(Sent::now(Some(&Sent { until: t + 5, ..first }), t + 60).tries, 1, "a new window counts from the start");
    }
    #[test]
    fn a_restart_in_the_middle_sends_nothing() {
        // Written down before it was sent, and nothing after that.
        let (t, log) = (at(12, 0), Sent { at: at(12, 0), tries: 1, until: 0 });
        for after in [1, 30, 600, 1799] {
            assert_eq!(auto(None, Some(&log), t + after), Verdict::Read);
            assert_eq!(auto(Some(&plan((0.0, 0), 20.0, t + after)), Some(&log), t + after), Verdict::Wait(t + 1800));
        }
    }
    #[test]
    fn a_clock_put_back_does_not_block_for_ever() {
        let t = at(12, 0);
        let from_the_future = Sent { at: t + 30 * DAY, tries: 2, until: t + 31 * DAY };
        assert_eq!(auto(Some(&plan((0.0, 0), 20.0, t)), Some(&from_the_future), t), Verdict::Send);
    }
    #[test]
    fn set_times() {
        let free = |t| plan((0.0, 0), 20.0, t);
        let times = [8 * 60, 13 * 60];
        assert_eq!(timed(&times, Some(&free(at(7, 0))), None, at(7, 0)), Verdict::Wait(at(8, 0)));
        assert_eq!((timed(&times, None, None, at(8, 0)), timed(&times, Some(&free(at(6, 0))), None, at(8, 0))), (Verdict::Read, Verdict::Read));
        assert_eq!((timed(&times, Some(&free(at(8, 1))), None, at(8, 1)), timed(&times, Some(&free(at(8, 30))), None, at(8, 30))), (Verdict::Send, Verdict::Send));
        assert_eq!(timed(&times, Some(&free(at(8, 31))), None, at(8, 31)), Verdict::Wait(at(13, 0)), "the computer was asleep");
        assert_eq!(timed(&times, Some(&free(at(20, 0))), None, at(20, 0)), Verdict::Wait(at(8, 0) + DAY));
        let sent = Sent { at: at(8, 0) + 5, tries: 1, until: at(13, 0) + 5 };
        assert_eq!(timed(&times, Some(&free(at(8, 2))), Some(&sent), at(8, 2)), Verdict::Wait(at(13, 0)), "seen to");
        // The first one ends a moment after the second is due.
        assert_eq!(timed(&times, Some(&plan((9.0, sent.until), 20.0, at(12, 59))), Some(&sent), at(13, 0)), Verdict::Wait(sent.until + 60));
        assert_eq!(timed(&times, Some(&free(at(13, 2))), Some(&sent), at(13, 2)), Verdict::Send);
        // It would end too late to be worth it.
        assert_eq!(timed(&times, Some(&plan((9.0, at(15, 0)), 20.0, at(13, 0))), None, at(13, 0)), Verdict::Wait(at(8, 0) + DAY));
        assert_eq!(timed(&times, Some(&plan((0.0, 0), 97.0, at(13, 0))), None, at(13, 0)), Verdict::Wait(at(8, 0) + DAY));
    }
    #[test]
    fn a_set_time_gets_its_second_try() {
        let free = |t| plan((0.0, 0), 20.0, t);
        let first = Sent { at: at(8, 0) + 5, tries: 1, until: 0 };
        let again = first.at + 1800;
        assert_eq!(timed(&[480], Some(&free(at(8, 1))), Some(&first), at(8, 1)), Verdict::Wait(again));
        assert_eq!(timed(&[480], Some(&free(at(8, 1))), Some(&first), again), Verdict::Read);
        assert_eq!(timed(&[480], Some(&free(again)), Some(&first), again), Verdict::Send);
        assert_eq!(timed(&[480], Some(&free(at(9, 0))), Some(&first), at(9, 0)), Verdict::Wait(at(8, 0) + DAY));
        let second = Sent::now(Some(&first), again);
        assert_eq!(timed(&[480], Some(&free(again + 60)), Some(&second), again + 60), Verdict::Wait(at(8, 0) + DAY));
    }
    #[test]
    fn a_time_shortly_before_midnight_is_not_lost() {
        let t = at(0, 10);
        assert_eq!(timed(&[1430], Some(&plan((0.0, 0), 20.0, t)), None, t), Verdict::Send);
        assert_eq!(timed(&[1430], Some(&plan((0.0, 0), 20.0, at(0, 21))), None, at(0, 21)), Verdict::Wait(at(23, 50)));
    }
    /// Lets a day go by the way the shell does it: at every moment it was told to wait for, and at some others.
    #[test]
    fn a_whole_day_sends_no_more_than_it_should() {
        for (restless, works) in [(false, true), (true, true), (false, false), (true, false)] {
            let c = Ai { warm_from: 0, warm_to: 0, ..cfg(Warm::AfterReset, &[]) };
            let (mut t, mut log, mut sent, mut until) = (at(0, 0), None::<Sent>, vec![], 0);
            let mut p = None::<Plan>;
            while t < at(0, 0) + DAY {
                let five = if t < until { (10.0, until) } else { (0.0, 0) };
                match decide("claude", &c, p.as_ref(), log.as_ref(), &now(t)) {
                    Verdict::Read => p = Some(plan(five, 20.0, t)),
                    Verdict::Send => {
                        assert!(t >= until, "sent into a running window");
                        let mut l = Sent::now(log.as_ref(), t);
                        if works {
                            until = t + 5 * HOUR;
                            l.until = until;
                        }
                        (log, p) = (Some(l), Some(plan(if works { (0.0, until) } else { (0.0, 0) }, 20.0, t + 25)));
                        sent.push(t);
                        t += 25;
                    }
                    Verdict::Wait(w) => {
                        assert!(w > t, "a moment that is over");
                        t = if restless { w.min(t + 421) } else { w };
                        continue;
                    }
                    Verdict::Never => unreachable!(),
                }
                t += 1;
            }
            let most = if works { 5 } else { 10 };
            assert!((4..=most).contains(&sent.len()), "{restless} {works}: {}", sent.len());
            assert!(sent.windows(2).all(|w| w[1] - w[0] >= if works { 5 * HOUR } else { 1800 }));
        }
    }
    #[test]
    fn tells_whether_it_worked() {
        let t = at(12, 0);
        let look = |used, resets, seen| plan((used, resets), 20.0, seen);
        assert_eq!(opened(&[&look(1.0, t + 5 * HOUR, t + 5)]), Some(t + 5 * HOUR));
        assert_eq!(opened(&[&look(0.0, 0, t + 5), &look(0.0, 0, t + 20)]), None);
        assert_eq!(opened(&[&look(0.0, 0, t + 5), &look(1.0, 0, t + 20)]), Some(t + 20 + 5 * HOUR));
        // Nothing used yet: does the end stand still or move along?
        let end = t + 5 * HOUR;
        assert_eq!(opened(&[&look(0.0, end + 5, t + 5), &look(0.0, end + 5, t + 20)]), Some(end + 5));
        assert_eq!(opened(&[&look(0.0, end + 5, t + 5), &look(0.0, end + 20, t + 20)]), None);
        assert_eq!(opened(&[&look(0.0, end + 5, t + 5)]), None, "one look cannot tell");
        assert_eq!(opened(&[]), None);
    }
    #[test]
    fn times_as_people_write_them() {
        assert_eq!(times("13:30, 8:00"), Some(vec![480, 810]));
        assert_eq!(times("8am; 1:15 PM"), Some(vec![480, 795]));
        assert_eq!(times("٨:٣٠ ص، ١٢ م"), Some(vec![510, 720]));
        assert_eq!((times(""), times("12am, 0:00")), (Some(vec![]), Some(vec![0])));
        for bad in ["soon", "25:00", "24:00", "8:60", "13pm", "0am", "8:00 9:00", "1,2,3,4,5", "-1", "8:-1", "ąę", "999999999999"] {
            assert_eq!(times(bad), None, "{bad}");
        }
        assert_eq!((hours("8:00-24:00"), hours("8 – 17:30"), hours("10pm-6am")), (Some((480, 1440)), Some((480, 1050)), Some((1320, 360))));
        assert_eq!((hours("8:00"), hours("8:00-"), hours("8-25")), (None, None, None));
        assert_eq!([0, 485, 1440].map(written), ["0:00", "8:05", "24:00"].map(String::from));
    }
}
