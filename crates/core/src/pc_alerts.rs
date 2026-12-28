//! What is worth a word about the computer itself, and when. `platform/checks.rs` looks; what it finds is judged here.
//! What could not be read is no reason for an alert, and no sign that one is over.
use crate::batteries::{Device, Kind, Power};
use crate::config::PcAlerts;
use crate::hardware::{Heat, Ram};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How much of a look is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    All,
    /// Only how warm the drives are.
    Heat,
    /// Only the batteries of wireless devices, which no other look covers.
    Batteries,
}

/// What a look at the computer has found. Whatever was not asked for or gave no answer is missing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub drives: Vec<Drive>,
    /// The drive Windows is on.
    pub system: Option<Space>,
    /// The ones that can be judged now.
    pub screens: Vec<Screen>,
    pub memory: Option<Ram>,
    pub blue_screens: Option<Crashes>,
    pub restart: Option<Restart>,
    pub batteries: Vec<Device>,
}
/// One drive, with everything that has a letter on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    /// A volume can span several drives, all with the same letters.
    pub id: String,
    pub letters: Vec<char>,
    pub heat: Option<Heat>,
    /// What it warns about; 0 is nothing.
    pub trouble: Option<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub letter: char,
    pub free: u64,
    pub total: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// The same for as long as it hangs on the same socket.
    pub id: String,
    pub name: String,
    pub hz: u32,
    /// The highest it offers at the size in use.
    pub best: u32,
}
/// Since 30 days ago.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Crashes {
    pub count: u32,
    /// Seconds since 1970, UTC; 0 without any.
    pub last: i64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Restart {
    None,
    /// Windows waits for one, at least since then.
    Waiting(i64),
}

/// What an alert says.
#[derive(Clone, Debug, PartialEq)]
pub enum About {
    Trouble { drive: Vec<char>, bits: u8 },
    Hot { drive: Vec<char>, now: f32, limit: f32 },
    Full(Space),
    BlueScreens(Crashes),
    Memory(Ram),
    RefreshRate { name: String, hz: u32, best: u32 },
    Restart,
    Battery { name: String, kind: Kind, level: u8 },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    /// The same for as long as it is about the same thing.
    pub key: String,
    pub about: About,
}
impl Alert {
    /// The most pressing first.
    fn rank(&self) -> u8 {
        match self.about {
            About::Trouble { .. } => 0,
            About::Hot { .. } => 1,
            About::Battery { .. } => 2,
            About::Full(_) => 3,
            About::BlueScreens(_) => 4,
            About::Memory(_) => 5,
            About::RefreshRate { .. } => 6,
            About::Restart => 7,
        }
    }
    /// A warning mask for drives, a measure of how bad it is for the rest.
    fn weight(&self) -> i64 {
        match &self.about {
            About::Trouble { bits, .. } => *bits as i64,
            About::Full(s) if s.share() < VERY_FULL => 2,
            About::Battery { level, .. } if *level <= VERY_LOW => 2,
            About::BlueScreens(c) => c.last,
            About::Memory(r) => r.can as i64 - r.now as i64,
            About::RefreshRate { hz, best, .. } => *best as i64 - *hz as i64,
            _ => 1,
        }
    }
    fn wanted(&self, by: &PcAlerts) -> bool {
        match self.about {
            About::Trouble { .. } | About::Hot { .. } => by.drives,
            About::Full(_) => by.space,
            About::BlueScreens(_) => by.blue_screens,
            About::Memory(_) => by.memory,
            About::RefreshRate { .. } => by.refresh_rate,
            About::Restart => by.restart,
            About::Battery { .. } => by.batteries,
        }
    }
}
impl Space {
    /// How much is free, 0–1.
    fn share(&self) -> f64 {
        self.free as f64 / self.total.max(1) as f64
    }
}

/// Windows gets slower when less than this is free. On a big drive that is still a lot of room.
const FULL: f64 = 0.15;
const ROOM: u64 = 100 << 30;
const VERY_FULL: f64 = 0.05;
/// An alert is over a little later than it began, or it would come and go with every file and every degree.
const ROOM_AGAIN: f64 = 0.17;
const COOL_AGAIN: f32 = 5.0;
const CHARGED_AGAIN: u8 = 25;
const VERY_LOW: u8 = 5;
const DAY: i64 = 86400;
const AGAIN: i64 = 30 * DAY;
/// Two looks at the heat count as two in a row if they are this far apart, in seconds.
const TWICE: std::ops::RangeInclusive<i64> = 300..=2700;
/// Boards round the speed of the memory each in their own way.
const ROUNDING: u32 = 50;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    weight: i64,
    /// When it was told, in seconds since 1970; 0 if it was not yet.
    told: i64,
    dismissed: bool,
}
/// The alerts there are. What was told and dismissed is kept in `pc-alerts.json`, the rest is looked up anew after every start.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Watch {
    known: BTreeMap<String, Known>,
    /// When Windows was first seen waiting for a restart.
    restart: Option<i64>,
    #[serde(skip)]
    all: Vec<Alert>,
    /// Drives that were too warm at the last look, and when that was.
    #[serde(skip)]
    warm: BTreeMap<String, i64>,
}

impl Watch {
    /// Judge what was found. Returns whether there is something to write down.
    pub fn look(&mut self, scope: Scope, f: &Found, now: i64) -> bool {
        let was = (self.known.clone(), self.restart);
        let mut list: Vec<Alert> = std::mem::take(&mut self.all);
        list.retain(|a| match a.about {
            About::Battery { .. } => scope != Scope::Batteries,
            About::Hot { .. } => scope == Scope::Batteries,
            _ => scope != Scope::All,
        });
        let (mut bad, mut fine) = (vec![], vec![]);
        // `None`: it cannot be said yet.
        let mut judge = |key: String, wrong: Option<bool>, about: About| match wrong {
            Some(true) => bad.push(Alert { key, about }),
            Some(false) => fine.push(key),
            None => {}
        };
        for d in &f.drives {
            let name = &d.id;
            if let Some(Heat { now: t, warning: Some(limit) }) = d.heat {
                let key = format!("heat-{name}");
                let hot = if self.known.contains_key(&key) { Some(t > limit - COOL_AGAIN) } else { self.twice(&key, t > limit, now) };
                judge(key, hot, About::Hot { drive: d.letters.clone(), now: t, limit });
            }
            if let Some(bits) = d.trouble.filter(|_| scope == Scope::All) {
                judge(format!("drive-{name}"), Some(bits != 0), About::Trouble { drive: d.letters.clone(), bits });
            }
        }
        if scope == Scope::All {
            if let Some(s) = f.system.filter(|s| s.total > 0) {
                let (limit, room) = if self.known.contains_key("space") { (ROOM_AGAIN, ROOM / 10 * 11) } else { (FULL, ROOM) };
                judge("space".into(), Some(s.share() < limit && s.free < room), About::Full(s));
            }
            for s in &f.screens {
                judge(format!("screen-{}", s.id), Some(s.best > s.hz + 1), About::RefreshRate { name: s.name.clone(), hz: s.hz, best: s.best });
            }
            if let Some(r) = f.memory {
                judge("memory".into(), Some(r.now <= r.basic + ROUNDING && r.can > r.now + 2 * ROUNDING), About::Memory(r));
            }
            if let Some(c) = f.blue_screens {
                judge("blue-screens".into(), Some(c.count > 0), About::BlueScreens(c));
            }
            match f.restart {
                Some(Restart::Waiting(since)) => {
                    let first = *self.restart.get_or_insert(now);
                    judge("restart".into(), Some(now - first.min(since) >= DAY), About::Restart);
                }
                Some(Restart::None) => {
                    self.restart = None;
                    judge("restart".into(), Some(false), About::Restart);
                }
                None => {}
            }
        }
        for d in &f.batteries {
            let key = format!("battery-{}", d.id);
            let low = d.low() || d.power == Power::Battery && d.level < CHARGED_AGAIN && self.known.contains_key(&key);
            // It takes a real reading to begin with.
            let low = (!d.asleep || self.known.contains_key(&key)).then_some(low);
            judge(key, low, About::Battery { name: d.name.clone(), kind: d.kind, level: d.level });
        }
        for k in fine {
            self.known.remove(&k);
        }
        for a in bad {
            let weight = a.weight();
            let k = self.known.entry(a.key.clone()).or_insert(Known { weight, ..Default::default() });
            // A new warning can be a lower bit than the one dismissed.
            let drive = matches!(a.about, About::Trouble { .. });
            let worse = if drive { weight & !k.weight != 0 } else { weight > k.weight };
            if k.dismissed && worse {
                *k = Known::default();
            }
            if !k.dismissed && (drive || weight > k.weight) {
                k.weight = weight;
            }
            list.push(a);
        }
        list.sort_by(|a, b| a.rank().cmp(&b.rank()).then_with(|| a.key.cmp(&b.key)));
        self.all = list;
        (self.known.clone(), self.restart) != was
    }
    /// One hot moment is none yet: it takes two looks in a row, some minutes apart.
    fn twice(&mut self, key: &str, hot: bool, now: i64) -> Option<bool> {
        if !hot {
            self.warm.remove(key);
            return Some(false);
        }
        let gone = now - *self.warm.entry(key.into()).or_insert(now);
        if TWICE.contains(&gone) {
            self.warm.remove(key);
            return Some(true);
        }
        if !(0..=*TWICE.end()).contains(&gone) {
            self.warm.insert(key.into(), now);
        }
        None
    }
    /// Forget what is switched off for now.
    pub fn keep(&mut self, by: &PcAlerts) {
        self.all.retain(|a| a.wanted(by));
    }
    /// The ones that are neither solved nor dismissed.
    pub fn list(&self) -> impl Iterator<Item = &Alert> {
        self.all.iter().filter(|a| self.known.get(&a.key).is_some_and(|k| !k.dismissed))
    }
    fn untold(&self, now: i64) -> Option<&Alert> {
        self.list().find(|a| self.known.get(&a.key).is_some_and(|k| k.told == 0 || (now - k.told).abs() >= AGAIN))
    }
    pub fn has_news(&self, now: i64) -> bool {
        self.untold(now).is_some()
    }
    /// The next one to tell. It counts as told from here on.
    pub fn tell(&mut self, now: i64) -> Option<Alert> {
        let a = self.untold(now)?.clone();
        self.known.get_mut(&a.key)?.told = now;
        Some(a)
    }
    /// Leave it out until it gets worse, or goes away and comes back.
    pub fn dismiss(&mut self, key: &str) {
        if let Some(k) = self.known.get_mut(key) {
            k.dismissed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: i64 = 1_800_000_000;
    const QUARTER: i64 = 900;

    fn keys(w: &Watch) -> Vec<&str> {
        w.list().map(|a| a.key.as_str()).collect()
    }
    fn space(free: u64) -> Found {
        Found { system: Some(Space { letter: 'C', free, total: 1000 }), ..Default::default() }
    }
    fn hot(now: f32) -> Found {
        Found { drives: vec![Drive { id: "one".into(), letters: vec!['D', 'E'], heat: Some(Heat { now, warning: Some(70.0) }), trouble: Some(0) }], ..Default::default() }
    }

    #[test]
    fn a_big_drive_is_not_full_with_100_gb_left() {
        let disk = |free: u64| Found { system: Some(Space { letter: 'C', free: free << 30, total: 4000 << 30 }), ..Default::default() };
        let mut w = Watch::default();
        w.look(Scope::All, &disk(120), 0);
        assert_eq!(w.list().count(), 0);
        w.look(Scope::All, &disk(90), 1);
        assert_eq!(w.list().count(), 1);
        w.look(Scope::All, &disk(105), 2);
        assert_eq!(w.list().count(), 1, "not over yet");
        w.look(Scope::All, &disk(120), 3);
        assert_eq!(w.list().count(), 0);
    }
    #[test]
    fn nothing_known_is_no_alert() {
        let mut w = Watch::default();
        let drive = Drive { id: "one".into(), letters: vec!['C'], heat: Some(Heat { now: 90.0, warning: None }), trouble: None };
        assert!(!w.look(Scope::All, &Found { drives: vec![drive], ..Default::default() }, T));
        assert!(keys(&w).is_empty() && !w.has_news(T));
    }
    #[test]
    fn told_once_and_again_after_a_month() {
        let mut w = Watch::default();
        assert!(!w.look(Scope::All, &space(150), T) && keys(&w).is_empty());
        assert!(w.look(Scope::All, &space(149), T));
        assert_eq!(w.tell(T).map(|a| a.key), Some("space".into()));
        assert!(!w.look(Scope::All, &space(140), T + DAY) && !w.has_news(T + DAY));
        assert_eq!(keys(&w), ["space"], "it stays until it is solved");
        assert!(w.has_news(T + AGAIN));
        // A clock that was set back does not silence it for years.
        assert!(w.has_news(T - 2 * AGAIN));
    }
    #[test]
    fn told_again_when_it_comes_back() {
        let mut w = Watch::default();
        w.look(Scope::All, &space(100), T);
        w.tell(T);
        // A little more room is not over yet.
        w.look(Scope::All, &space(160), T + DAY);
        assert_eq!(keys(&w), ["space"]);
        assert!(w.look(Scope::All, &space(170), T + DAY) && keys(&w).is_empty());
        w.look(Scope::All, &space(140), T + 2 * DAY);
        assert!(w.has_news(T + 2 * DAY));
    }
    #[test]
    fn dismissed_until_it_gets_worse() {
        let mut w = Watch::default();
        w.look(Scope::All, &space(140), T);
        w.tell(T);
        w.dismiss("space");
        w.look(Scope::All, &space(60), T + AGAIN);
        assert!(keys(&w).is_empty() && !w.has_news(T + AGAIN));
        w.look(Scope::All, &space(40), T + AGAIN);
        assert!(keys(&w) == ["space"] && w.has_news(T + AGAIN));
        // It got better again, which is no news.
        w.dismiss("space");
        w.look(Scope::All, &space(100), T + AGAIN);
        w.look(Scope::All, &space(40), T + AGAIN);
        assert!(keys(&w).is_empty());
        w.dismiss("nothing of that name");
    }
    #[test]
    fn hot_twice_in_a_row() {
        let mut w = Watch::default();
        w.look(Scope::All, &hot(71.0), T);
        w.look(Scope::Heat, &hot(71.0), T + 60);
        assert!(keys(&w).is_empty(), "the second look came too soon");
        w.look(Scope::Heat, &hot(75.0), T + QUARTER);
        assert_eq!(keys(&w), ["heat-one"]);
        w.look(Scope::Heat, &hot(66.0), T + 2 * QUARTER);
        assert_eq!(keys(&w), ["heat-one"]);
        w.look(Scope::Heat, &hot(65.0), T + 3 * QUARTER);
        assert!(keys(&w).is_empty());
        // Cool in between, or a night's sleep, begins anew.
        w.look(Scope::Heat, &hot(75.0), T);
        w.look(Scope::Heat, &hot(70.0), T + QUARTER);
        w.look(Scope::Heat, &hot(75.0), T + 2 * QUARTER);
        w.look(Scope::Heat, &hot(75.0), T + DAY);
        assert!(keys(&w).is_empty());
        w.look(Scope::Heat, &hot(75.0), T + DAY + QUARTER);
        assert_eq!(keys(&w), ["heat-one"]);
    }
    #[test]
    fn a_look_at_the_heat_leaves_the_rest_alone() {
        let mut w = Watch::default();
        w.look(Scope::All, &space(100), T);
        assert!(!w.look(Scope::Heat, &hot(40.0), T + QUARTER));
        assert_eq!(keys(&w), ["space"]);
        // Asleep, a drive says nothing, and that is no change either.
        w.look(Scope::All, &Found::default(), T + DAY);
        assert!(keys(&w).is_empty() && w.known.contains_key("space"));
    }
    #[test]
    fn a_drive_in_trouble_comes_first() {
        let mut w = Watch::default();
        let mut f = space(10);
        f.drives = vec![Drive { id: "one".into(), letters: vec!['D'], heat: None, trouble: Some(4) }, Drive { id: "two".into(), letters: vec!['C'], heat: None, trouble: Some(0) }];
        w.look(Scope::All, &f, T);
        assert_eq!(keys(&w), ["drive-one", "space"]);
        w.dismiss("drive-one");
        f.drives[0].trouble = Some(12);
        w.look(Scope::All, &f, T);
        assert_eq!(keys(&w), ["drive-one", "space"], "a further warning");
        w.keep(&PcAlerts { drives: false, ..Default::default() });
        assert_eq!(keys(&w), ["space"]);
    }
    #[test]
    fn drives_sharing_a_volume_are_judged_separately() {
        let mut w = Watch::default();
        let mut f = hot(75.0);
        f.drives.push(hot(40.0).drives.remove(0));
        f.drives[1].id = "two".into();
        f.drives[0].trouble = Some(4);
        w.look(Scope::All, &f, T);
        let key = w.tell(T).unwrap().key;
        w.dismiss(&key);
        f.drives[1].trouble = Some(4);
        w.look(Scope::All, &f, T + QUARTER);
        assert_eq!(w.list().count(), 2, "the other warning and the first drive's heat");
        assert_ne!(w.tell(T + QUARTER).unwrap().key, key);
    }
    #[test]
    fn a_different_warning_can_have_a_smaller_number() {
        let mut w = Watch::default();
        let mut f = hot(40.0);
        f.drives[0].trouble = Some(12);
        w.look(Scope::All, &f, T);
        let key = w.tell(T).unwrap().key;
        w.dismiss(&key);
        f.drives[0].trouble = Some(4);
        w.look(Scope::All, &f, T);
        assert!(keys(&w).is_empty());
        f.drives[0].trouble = Some(5);
        w.look(Scope::All, &f, T);
        assert!(w.has_news(T));
    }
    #[test]
    fn rates_and_speeds() {
        let judge = |f: Found| {
            let mut w = Watch::default();
            w.look(Scope::All, &f, T);
            w.list().count()
        };
        let screen = |hz, best| Found { screens: vec![Screen { id: "1".into(), name: String::new(), hz, best }], ..Default::default() };
        assert_eq!([screen(60, 360), screen(59, 60), screen(143, 144), screen(144, 144)].map(judge), [1, 0, 0, 0]);
        let ram = |basic, now, can| Found { memory: Some(Ram { basic, now, can }), ..Default::default() };
        assert_eq!([ram(4800, 4800, 6000), ram(2666, 2667, 3200), ram(4800, 3600, 5600)].map(judge), [1; 3]);
        assert_eq!([ram(4800, 4800, 4800), ram(4800, 6000, 6000), ram(4800, 5600, 6400), ram(2666, 2666, 2667)].map(judge), [0; 4]);
    }
    #[test]
    fn a_new_blue_screen_is_more_than_the_old_one() {
        let f = |count, last| Found { blue_screens: Some(Crashes { count, last }), ..Default::default() };
        let mut w = Watch::default();
        w.look(Scope::All, &f(2, T), T);
        w.tell(T);
        w.look(Scope::All, &f(3, T + DAY), T + DAY);
        assert!(!w.has_news(T + DAY), "it is in the list, and that was told");
        w.dismiss("blue-screens");
        // An old one leaves the count.
        w.look(Scope::All, &f(2, T + DAY), T + 2 * DAY);
        assert!(keys(&w).is_empty());
        w.look(Scope::All, &f(3, T + 3 * DAY), T + 3 * DAY);
        assert!(w.has_news(T + 3 * DAY));
        w.look(Scope::All, &f(0, 0), T + 40 * DAY);
        assert!(w.known.is_empty());
    }
    #[test]
    fn a_restart_may_wait_for_a_day() {
        let f = |r| Found { restart: Some(r), ..Default::default() };
        let mut w = Watch::default();
        assert!(w.look(Scope::All, &f(Restart::Waiting(T)), T), "since when is written down");
        assert!(keys(&w).is_empty());
        // Windows has touched it since, but it was there before.
        w.look(Scope::All, &f(Restart::Waiting(T + DAY - 5)), T + DAY);
        assert_eq!(keys(&w), ["restart"]);
        w.look(Scope::All, &f(Restart::None), T + DAY);
        assert!(keys(&w).is_empty() && w.restart.is_none());
        w.look(Scope::All, &f(Restart::Waiting(T)), T + 3 * DAY);
        assert_eq!(keys(&w), ["restart"]);
    }
    #[test]
    fn what_was_told_outlives_a_restart() {
        let mut w = Watch::default();
        w.look(Scope::All, &space(100), T);
        w.tell(T);
        w.dismiss("space");
        let mut w: Watch = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
        w.look(Scope::All, &space(100), T);
        assert!(keys(&w).is_empty());
        assert!(serde_json::from_str::<Watch>("{\"known\":{\"space\":{}},\"later\":1}").is_ok());
    }
    #[test]
    fn a_low_battery_is_told_once_until_it_was_charged() {
        let mut w = Watch::default();
        let at = |level, power| Found { batteries: vec![Device { id: "m".into(), name: "Mouse".into(), level, power, ..Default::default() }], ..Default::default() };
        let mut look = |level, power, now| {
            w.look(Scope::Batteries, &at(level, power), now);
            (w.list().count(), w.tell(now).is_some())
        };
        assert_eq!(look(16, Power::Battery, T), (0, false));
        assert_eq!(look(15, Power::Battery, T), (1, true));
        assert_eq!(look(17, Power::Battery, T + 60), (1, false), "some levels go up and down a little");
        assert_eq!(look(4, Power::Battery, T + DAY), (1, false));
        assert_eq!(look(4, Power::Charging, T + DAY), (0, false));
        assert_eq!(look(14, Power::Battery, T + 2 * DAY), (1, true), "taken off the cable too soon");
        let asleep = Found { batteries: vec![Device { id: "k".into(), level: 3, asleep: true, ..Default::default() }], ..Default::default() };
        let mut other = Watch::default();
        other.look(Scope::Batteries, &asleep, T);
        assert!(keys(&other).is_empty(), "nobody has measured that now");
        // Other looks leave it alone, and it leaves them alone.
        w.look(Scope::All, &space(100), T);
        w.look(Scope::Heat, &Found::default(), T);
        assert_eq!(keys(&w), ["battery-m", "space"]);
        w.look(Scope::Batteries, &Found::default(), T);
        assert_eq!(keys(&w), ["space"]);
        w.keep(&PcAlerts { space: false, ..Default::default() });
        assert!(keys(&w).is_empty());
    }
}
