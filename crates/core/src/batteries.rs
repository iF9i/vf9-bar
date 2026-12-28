//! The batteries of wireless devices: what is known about each, and which of them the bar shows.
use crate::config::BatteryShows;

/// At this level a battery is low.
pub const LOW: u8 = 15;
/// More devices would push the apps off the bar.
pub const BAR_DEVICES: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Mouse,
    Keyboard,
    Headset,
    Controller,
    Phone,
    #[default]
    Other,
}
impl Kind {
    /// From what Windows or a maker calls it.
    pub fn named(s: &str) -> Kind {
        let s = s.to_lowercase();
        // Headphones are no phones.
        let all: [(Kind, &[&str]); 5] = [
            (Kind::Headset, &["headset", "headphone", "earphone", "earbud", "buds", "airpods"]),
            (Kind::Mouse, &["mouse", "trackball", "touchpad"]),
            (Kind::Keyboard, &["keyboard"]),
            (Kind::Controller, &["controller", "gamepad", "joystick"]),
            (Kind::Phone, &["phone"]),
        ];
        all.into_iter().find(|(_, words)| words.iter().any(|w| s.contains(w))).map_or(Kind::Other, |k| k.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Power {
    #[default]
    Battery,
    Charging,
    Full,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// The same for as long as it is the same device, however it is connected.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// 0–100.
    pub level: u8,
    pub power: Power,
    /// It did not answer; this is what it said last.
    pub asleep: bool,
}
impl Device {
    pub fn low(&self) -> bool {
        self.level <= LOW && self.power == Power::Battery
    }
}

/// Each device once, in an order that stays. A mouse on its cable can still be paired with its receiver, where it seems to sleep.
pub fn once(mut all: Vec<Device>) -> Vec<Device> {
    all.sort_by(|a, b| (&a.id, a.asleep).cmp(&(&b.id, b.asleep)));
    all.dedup_by(|b, a| a.id == b.id);
    all.sort_by_cached_key(|d| (d.name.to_lowercase(), d.id.clone()));
    all
}

/// Those that belong on the bar.
pub fn on_bar<'a>(all: &'a [Device], shows: BatteryShows, hidden: &[String]) -> Vec<&'a Device> {
    let seen = all.iter().filter(|d| !hidden.contains(&d.id));
    match shows {
        BatteryShows::Lowest => seen.min_by_key(|d| d.level).into_iter().collect(),
        BatteryShows::All => seen.take(BAR_DEVICES).collect(),
        BatteryShows::Low => seen.filter(|d| d.low()).take(BAR_DEVICES).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn device(id: &str, level: u8) -> Device {
        Device { id: id.into(), name: id.into(), level, ..Default::default() }
    }
    fn ids(all: &[&Device]) -> Vec<String> {
        all.iter().map(|d| d.id.clone()).collect()
    }

    #[test]
    fn kinds_come_from_words() {
        for (words, kind) in [
            ("Audio.Headphone", Kind::Headset),
            ("Galaxy Buds2 Pro", Kind::Headset),
            ("Communication.Phone", Kind::Phone),
            ("Input.Mouse", Kind::Mouse),
            ("Xbox Wireless Controller", Kind::Controller),
            ("MX Keys keyboard", Kind::Keyboard),
            ("Pen", Kind::Other),
        ] {
            assert_eq!(Kind::named(words), kind, "{words}");
        }
    }
    #[test]
    fn low_only_while_it_runs_on_the_battery() {
        assert!(device("a", LOW).low() && !device("a", LOW + 1).low());
        assert!(!Device { power: Power::Charging, ..device("a", 3) }.low());
    }
    #[test]
    fn a_device_on_its_cable_counts_once_and_awake() {
        let asleep = Device { asleep: true, ..device("mouse", 40) };
        let cable = Device { power: Power::Charging, ..device("mouse", 41) };
        for all in [vec![asleep.clone(), cable.clone()], vec![cable.clone(), asleep.clone()]] {
            assert_eq!(once(all), std::slice::from_ref(&cable));
        }
        assert_eq!(once(vec![device("b", 1), device("a", 2)]).iter().map(|d| d.level).collect::<Vec<_>>(), [2, 1]);
    }
    #[test]
    fn the_bar_shows_what_was_chosen() {
        let all = ["a", "b", "c", "d"].iter().zip([80, 9, 50, 12]).map(|(id, l)| device(id, l)).collect::<Vec<_>>();
        assert_eq!(ids(&on_bar(&all, BatteryShows::Lowest, &[])), ["b"]);
        assert_eq!(ids(&on_bar(&all, BatteryShows::Lowest, &["b".into()])), ["d"]);
        assert_eq!(ids(&on_bar(&all, BatteryShows::All, &["a".into()])), ["b", "c", "d"]);
        assert_eq!(on_bar(&all, BatteryShows::All, &[]).len(), BAR_DEVICES);
        assert_eq!(ids(&on_bar(&all, BatteryShows::Low, &[])), ["b", "d"]);
        assert!(on_bar(&all[..1], BatteryShows::Low, &[]).is_empty());
    }
}
