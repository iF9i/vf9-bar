//! The batteries of wireless devices: what is known about each, and which of them the bar shows.
use crate::bluetooth::{Bluetooth, DeviceKind};
use crate::config::BatteryShows;

/// Milliseconds until the next reading. No timer when there is no audience.
pub fn pace(panel: bool, island: bool, background: bool) -> Option<u64> {
    if panel {
        Some(15_000)
    } else if island {
        Some(120_000)
    } else {
        background.then_some(600_000)
    }
}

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

impl From<Kind> for DeviceKind {
    fn from(k: Kind) -> Self {
        match k {
            Kind::Mouse => Self::Mouse,
            Kind::Keyboard => Self::Keyboard,
            Kind::Headset => Self::Headphones,
            Kind::Controller => Self::Gamepad,
            Kind::Phone => Self::Phone,
            Kind::Other => Self::Other,
        }
    }
}

/// One list for the island and alerts, and the same levels alongside the paired devices.
/// A receiver has a single container for several peripherals, so its unit IDs must stay distinct.
pub fn wireless(paired: &[Bluetooth], receiver: &[Device], hidden: &[String]) -> (Vec<Device>, Vec<Bluetooth>) {
    let mut devices = paired.to_vec();
    let mut all = receiver.to_vec();
    for b in &mut devices {
        let Some(level) = b.battery.filter(|_| b.connected) else { continue };
        // Keep the GUID spelling used in 1.5 for hidden devices and dismissed alerts.
        let id = if b.container == 0 {
            format!("bluetooth:{}", b.name)
        } else {
            let n = b.container;
            format!("bluetooth:{:08X}-{:04X}-{:04X}-{:04X}-{:012X}", n >> 96, (n >> 80) as u16, (n >> 64) as u16, (n >> 48) as u16, n & 0xffffffffffff)
        };
        if hidden.contains(&id) {
            b.battery = None;
        }
        let kind = match b.kind {
            DeviceKind::Mouse => Kind::Mouse,
            DeviceKind::Keyboard => Kind::Keyboard,
            DeviceKind::Headphones | DeviceKind::Speaker => Kind::Headset,
            DeviceKind::Gamepad => Kind::Controller,
            DeviceKind::Phone => Kind::Phone,
            DeviceKind::Other => Kind::named(&b.name),
        };
        all.push(Device { id, level, name: b.name.clone(), kind, ..Default::default() });
    }
    devices.extend(receiver.iter().filter(|d| !hidden.contains(&d.id)).map(|d| Bluetooth {
        unit: Some(d.id.clone()),
        name: d.name.clone(),
        kind: d.kind.into(),
        battery: Some(d.level),
        connected: true,
        ..Default::default()
    }));
    devices.sort_by_key(|d| (!d.connected, d.name.to_lowercase()));
    (once(all), devices)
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
    fn quick_settings_rings_and_island_share_the_same_levels() {
        let mouse = device("logitech:1", 15);
        let paired = [Bluetooth { name: "Buds".into(), connected: true, container: 0x1234567890abcdef12123456789abcde, battery: Some(42), ..Default::default() }];
        let (all, shown) = wireless(&paired, std::slice::from_ref(&mouse), &[]);
        assert_eq!(all[0].id, "bluetooth:12345678-90AB-CDEF-1212-3456789ABCDE");
        assert_eq!(crate::bluetooth::rings(&shown).iter().map(|r| r.1).collect::<Vec<_>>(), [42, 15]);
        let (kept, shown) = wireless(&paired, &[mouse], &all.iter().map(|d| d.id.clone()).collect::<Vec<_>>());
        assert_eq!(kept, all);
        assert!(crate::bluetooth::rings(&shown).is_empty());
        assert_eq!(shown.len(), 1);
    }

    #[test]
    fn devices_rest_without_an_audience() {
        assert_eq!(pace(false, false, false), None);
        assert_eq!(pace(false, false, true), Some(600_000));
        assert_eq!(pace(false, true, true), Some(120_000));
        assert_eq!(pace(true, true, true), Some(15_000));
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
