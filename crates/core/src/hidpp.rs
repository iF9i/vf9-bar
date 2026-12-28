//! HID++, the language of Logitech's devices, as far as it takes to read a battery. Nothing is ever written to a device but questions.
//! A question is a report: its number, the device behind the receiver, the feature, the function with a mark of ours, and what is asked.
//! Learnt from Solaar, OpenLogi and BatteryHub.
use crate::batteries::{Device, Kind, Power};
use std::collections::btree_map::{BTreeMap, Entry};
use std::time::Duration;

const SHORT: u8 = 0x10;
const LONG: u8 = 0x11;
/// G HUB and others ask as well, and everybody hears every answer. While a device is met, each question has another one of these, or a late answer
/// to one could pass for the answer to the next.
const MARK: u8 = 0x08;
const MARKS: u8 = 8;
/// Not behind a receiver: the device itself, or the receiver.
const SELF: u8 = 0xFF;
/// The devices a receiver can have.
const SLOTS: std::ops::RangeInclusive<u8> = 1..=6;
const ROOT: u8 = 0;
/// Devices from before features existed have numbered registers.
const REGISTER: u8 = 0x81;
const LONG_REGISTER: u8 = 0x83;

const USUAL: Duration = Duration::from_millis(500);
/// A sleepy device takes its time for the first answer.
const WAKING: Duration = Duration::from_millis(1000);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Yes([u8; 16]),
    /// The device does not know what it was asked.
    No,
    /// Said by a receiver, or by a device without features, with the reason.
    Old(u8),
    Silence,
}
/// The question makes no sense to a device this old.
const UNKNOWN_QUESTION: u8 = 1;

/// What carries questions and answers.
pub trait Wire {
    fn ask(&mut self, question: &[u8], patience: Duration) -> Answer;
}

/// Whether a report answers this question, and how.
pub fn answer(question: &[u8], report: &[u8]) -> Option<Answer> {
    if report.len() < 7 || !matches!(report[0], SHORT | LONG) || report[1] != question[1] {
        return None;
    }
    if report[2..4] == question[2..4] {
        let mut b = [0; 16];
        let n = (report.len() - 4).min(16);
        b[..n].copy_from_slice(&report[4..4 + n]);
        return Some(Answer::Yes(b));
    }
    match report[2] {
        0xFF if report[3..5] == question[2..4] => Some(Answer::No),
        0x8F if report[3..5] == question[2..4] => Some(Answer::Old(report[5])),
        _ => None,
    }
}

/// How a device tells its level, and the place of that feature.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gauge {
    Unified(u8),
    Level(u8),
    Voltage(u8),
    /// Headsets.
    Measured(u8),
    /// In percent, and in seven steps.
    Percent,
    Steps,
}
#[derive(Clone, Debug)]
struct Known {
    device: Device,
    gauge: Gauge,
    /// Where it keeps the number that tells it from others, and that number.
    unit: Option<(u8, [u8; 4])>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reading {
    Level(u8, Power),
    /// Asleep, off or away.
    Nothing,
    /// It is another device by now.
    Stranger,
}

/// One connection: a receiver with what is paired to it, or a device on its own.
#[derive(Default)]
pub struct Link {
    /// Whether a device answers itself, once that is known.
    direct: Option<bool>,
    /// `None`: it has no battery.
    slots: BTreeMap<u8, Option<Known>>,
}

impl Link {
    /// Every battery behind this connection. `key` tells it from others.
    pub fn read(&mut self, wire: &mut impl Wire, key: &str) -> Vec<Device> {
        if self.direct.is_none() {
            self.direct = match wire.ask(&ping(SELF), USUAL) {
                Answer::Yes(_) => Some(true),
                Answer::No | Answer::Old(_) => Some(false),
                Answer::Silence => None,
            };
        }
        if self.direct == Some(true) {
            let own = self.slot(wire, key, SELF);
            // Some receivers speak for themselves, and have no battery.
            if self.slots.get(&SELF).is_none_or(Option::is_some) {
                return own.unwrap_or_default().into_iter().collect();
            }
        }
        let mut all = vec![];
        for n in SLOTS {
            match self.slot(wire, key, n) {
                Some(d) => all.extend(d),
                // An empty place says so at once. Silence will not get better with the next one.
                None if self.direct != Some(false) => break,
                None => {}
            }
        }
        all
    }
    /// `None`: nobody has said anything.
    fn slot(&mut self, wire: &mut impl Wire, key: &str, n: u8) -> Option<Option<Device>> {
        if let Some(Some(k)) = self.slots.get_mut(&n) {
            // Another device may have been paired in its place, and answer the same question.
            let reading = match (k.gauge.read(wire, n), k.unit) {
                (Reading::Level(..), Some((f, unit))) if yes(insist(wire, &call(n, f, 0, &[]))).is_some_and(|b| b[1..5] != unit) => Reading::Stranger,
                (r, _) => r,
            };
            match reading {
                Reading::Level(level, power) => (k.device.level, k.device.power, k.device.asleep) = (level, power, false),
                Reading::Nothing => k.device.asleep = true,
                Reading::Stranger => {
                    self.slots.remove(&n);
                }
            }
        }
        let known = match self.slots.entry(n) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(match meet(wire, key, n) {
                Meeting::Met(k) => Some(k),
                // Whatever is wireless has one; maybe it could not be asked.
                Meeting::NoBattery if n != SELF => return Some(None),
                Meeting::NoBattery => None,
                Meeting::Nobody => return Some(None),
                Meeting::Silence => return None,
            }),
        };
        Some(known.as_ref().map(|k| k.device.clone()))
    }
}

fn call(device: u8, feature: u8, function: u8, with: &[u8]) -> [u8; 20] {
    let mut q = [0; 20];
    q[..4].copy_from_slice(&[LONG, device, feature, function << 4 | MARK]);
    q[4..4 + with.len()].copy_from_slice(with);
    q
}
fn register(device: u8, kind: u8, number: u8, with: u8) -> [u8; 7] {
    [SHORT, device, kind, number, with, 0, 0]
}
fn ping(device: u8) -> [u8; 20] {
    call(device, ROOT, 1, &[0, 0, 0x5A])
}
/// Now and then an answer gets lost on the way, and a mouse that has rested for a minute needs longer.
fn insist(wire: &mut impl Wire, question: &[u8]) -> Answer {
    match wire.ask(question, USUAL) {
        Answer::Silence => wire.ask(question, WAKING),
        a => a,
    }
}
fn yes(a: Answer) -> Option<[u8; 16]> {
    if let Answer::Yes(b) = a {
        Some(b)
    } else {
        None
    }
}

enum Meeting {
    Met(Known),
    NoBattery,
    Nobody,
    Silence,
}

fn meet(wire: &mut impl Wire, key: &str, n: u8) -> Meeting {
    let old = match wire.ask(&ping(n), WAKING) {
        Answer::Yes(_) => false,
        Answer::Old(UNKNOWN_QUESTION) => true,
        Answer::Silence => return Meeting::Silence,
        _ => return Meeting::Nobody,
    };
    let mut device = Device { id: format!("{key}:{n}"), ..Default::default() };
    // Whoever falls asleep in the middle is met again the next time, or it would keep half a name.
    let mut calls = Calls { wire, n, lost: false, asked: 0 };
    let gauges = if old {
        vec![Gauge::Percent, Gauge::Steps]
    } else {
        let all = [(0x1004, Gauge::Unified as fn(u8) -> Gauge), (0x1000, Gauge::Level), (0x1001, Gauge::Voltage), (0x1F20, Gauge::Measured)];
        all.into_iter().filter_map(|(id, g)| calls.place(id).map(g)).collect()
    };
    if gauges.is_empty() {
        return if calls.lost { Meeting::Nobody } else { Meeting::NoBattery };
    }
    let mut unit = None;
    if old {
        introduce_old(calls.wire, n, &mut device);
    } else {
        unit = introduce(&mut calls, &mut device);
    }
    if calls.lost {
        return Meeting::Nobody;
    }
    let read = gauges.into_iter().find_map(|g| if let Reading::Level(l, p) = g.read(calls.wire, n) { Some((g, l, p)) } else { None });
    let Some((gauge, level, power)) = read else { return Meeting::Nobody };
    (device.level, device.power) = (level, power);
    if device.kind == Kind::Other {
        device.kind = Kind::named(&device.name);
    }
    if device.name.is_empty() {
        device.name = "Logitech".into();
    }
    Meeting::Met(Known { device, gauge, unit })
}

/// Questions to a device that has features.
struct Calls<'a, W> {
    wire: &'a mut W,
    n: u8,
    /// It has stopped answering.
    lost: bool,
    asked: u8,
}
impl<W: Wire> Calls<'_, W> {
    fn ask(&mut self, feature: u8, function: u8, with: &[u8]) -> Option<[u8; 16]> {
        if self.lost {
            return None;
        }
        let mut q = call(self.n, feature, function, with);
        self.asked = (self.asked + 1) % MARKS;
        q[3] += self.asked;
        let a = insist(self.wire, &q);
        self.lost = matches!(a, Answer::Silence | Answer::Old(_));
        yes(a)
    }
    /// Where it keeps a feature, if it has it.
    fn place(&mut self, id: u16) -> Option<u8> {
        self.ask(ROOT, 0, &id.to_be_bytes()).map(|b| b[0]).filter(|i| *i != 0)
    }
}

/// Its name, what it is, and what tells it from another one of its kind.
fn introduce(calls: &mut Calls<impl Wire>, d: &mut Device) -> Option<(u8, [u8; 4])> {
    if let Some(f) = calls.place(0x0005) {
        let length = calls.ask(f, 0, &[]).map_or(0, |b| b[0] as usize);
        let mut name = vec![];
        while name.len() < length {
            let Some(part) = calls.ask(f, 1, &[name.len() as u8]) else { break };
            name.extend_from_slice(&part[..part.len().min(length - name.len())]);
        }
        d.name = String::from_utf8_lossy(&name).trim_matches(['\0', ' ']).into();
        d.kind = match calls.ask(f, 2, &[]).map(|b| b[0]) {
            Some(0 | 2) => Kind::Keyboard,
            Some(3..=5) => Kind::Mouse,
            Some(8) => Kind::Headset,
            Some(11 | 12) => Kind::Controller,
            _ => Kind::Other,
        };
    }
    let f = calls.place(0x0003)?;
    let unit = calls.ask(f, 0, &[]).map(|b| [b[1], b[2], b[3], b[4]]).filter(|u| *u != [0; 4])?;
    d.id = format!("logitech:{:08x}", u32::from_be_bytes(unit));
    Some((f, unit))
}
/// Old devices leave that to their receiver.
fn introduce_old(wire: &mut impl Wire, n: u8, d: &mut Device) {
    const PAIRED: u8 = 0xB5;
    if let Some(b) = yes(wire.ask(&register(SELF, LONG_REGISTER, PAIRED, 0x40 + n - 1), USUAL)) {
        d.name = String::from_utf8_lossy(&b[2..2 + (b[1] as usize).min(14)]).trim_matches(['\0', ' ']).into();
    }
    if let Some(b) = yes(wire.ask(&register(SELF, LONG_REGISTER, PAIRED, 0x20 + n - 1), USUAL)) {
        d.kind = match b[7] & 0x0F {
            1 | 3 => Kind::Keyboard,
            2 | 8 | 9 => Kind::Mouse,
            _ => Kind::Other,
        };
    }
}

impl Gauge {
    fn read(self, wire: &mut impl Wire, n: u8) -> Reading {
        let q = match self {
            Gauge::Unified(f) => call(n, f, 1, &[]).to_vec(),
            Gauge::Level(f) | Gauge::Voltage(f) | Gauge::Measured(f) => call(n, f, 0, &[]).to_vec(),
            Gauge::Percent => register(n, REGISTER, 0x0D, 0).to_vec(),
            Gauge::Steps => register(n, REGISTER, 0x07, 0).to_vec(),
        };
        match insist(wire, &q) {
            Answer::Yes(b) => self.decode(&b).map_or(Reading::Nothing, |(l, p)| Reading::Level(l, p)),
            Answer::No => Reading::Stranger,
            _ => Reading::Nothing,
        }
    }
    fn decode(self, b: &[u8; 16]) -> Option<(u8, Power)> {
        let volts = u16::from_be_bytes([b[0], b[1]]);
        Some(match self {
            Gauge::Unified(_) => {
                let level = match b[0] {
                    1..=100 => b[0],
                    // It knows no percentage, only: full, good, low, critical.
                    _ if b[1] & 8 != 0 => 100,
                    _ if b[1] & 4 != 0 => 50,
                    _ if b[1] & 2 != 0 => 15,
                    _ if b[1] & 1 != 0 => 5,
                    _ => 0,
                };
                (level, charge(b[2]))
            }
            Gauge::Level(_) => match charge(b[2]) {
                Power::Full => (100, Power::Full),
                // Some do not know it while they are charging.
                p if b[0] > 100 || b[0] == 0 && p == Power::Charging => return None,
                p => (b[0], p),
            },
            Gauge::Voltage(_) if volts > 0 => {
                let power = match b[2] {
                    s if s & 0x80 == 0 => Power::Battery,
                    s if s & 7 == 1 => Power::Full,
                    _ => Power::Charging,
                };
                (curve(volts, &MOUSE), power)
            }
            // The dongle answers for a headset that is off, without the lowest bit.
            Gauge::Measured(_) if volts > 0 && b[2] & 1 != 0 => (curve(volts, &HEADSET), if b[2] & 2 != 0 { Power::Charging } else { Power::Battery }),
            Gauge::Percent if (1..=100).contains(&b[0]) => {
                let power = match b[2] >> 4 {
                    5 => Power::Charging,
                    9 => Power::Full,
                    _ => Power::Battery,
                };
                (b[0], power)
            }
            Gauge::Steps if (1..=7).contains(&b[0]) => ([5, 10, 20, 35, 50, 75, 100][b[0] as usize - 1], old_charge(b[1])),
            _ => return None,
        })
    }
}
fn charge(status: u8) -> Power {
    match status {
        1 | 2 | 4 => Power::Charging,
        3 => Power::Full,
        _ => Power::Battery,
    }
}
fn old_charge(status: u8) -> Power {
    match status {
        0x22 | 0x26 => Power::Full,
        0x21 | 0x23..=0x25 => Power::Charging,
        _ => Power::Battery,
    }
}

/// Millivolts and what is left at them, for the batteries of mice and keyboards, and for those of headsets.
const MOUSE: [(u16, u8); 13] = [(4186, 100), (4067, 90), (3989, 80), (3922, 70), (3859, 60), (3811, 50), (3778, 40), (3751, 30), (3717, 20), (3671, 10), (3646, 5), (3579, 2), (3500, 0)];
const HEADSET: [(u16, u8); 6] = [(4100, 100), (3850, 50), (3780, 30), (3730, 20), (3650, 5), (3300, 0)];

fn curve(volts: u16, points: &[(u16, u8)]) -> u8 {
    if volts >= points[0].0 {
        return 100;
    }
    points.windows(2).find(|w| volts >= w[1].0).map_or(0, |w| {
        let ((high, most), (low, least)) = (w[0], w[1]);
        least + ((volts - low) as f32 / (high - low) as f32 * (most - least) as f32).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A receiver or a cable with devices that have features, by their slot.
    #[derive(Default)]
    struct Fake {
        slots: BTreeMap<u8, Toy>,
        /// What a slot without a device says; a cable says nothing.
        receiver: bool,
        asked: usize,
        waited: usize,
    }
    #[derive(Clone, Default)]
    struct Toy {
        name: &'static str,
        kind: u8,
        unit: [u8; 4],
        battery: Option<(u16, [u8; 3])>,
        asleep: bool,
    }
    const FEATURES: [u16; 4] = [0, 0x0005, 0x0003, 0xBA77];
    impl Wire for Fake {
        fn ask(&mut self, q: &[u8], _: Duration) -> Answer {
            self.asked += 1;
            assert!(q.len() == if q[0] == LONG { 20 } else { 7 });
            let mut a = [0; 16];
            let Some(t) = self.slots.get(&q[1]) else {
                self.waited += !self.receiver as usize;
                return if self.receiver { Answer::Old(if q[1] == SELF { UNKNOWN_QUESTION } else { 8 }) } else { Answer::Silence };
            };
            if t.asleep {
                return Answer::Old(9);
            }
            match (q[2], q[3] >> 4) {
                (0, 0) => {
                    let id = u16::from_be_bytes([q[4], q[5]]);
                    a[0] = match t.battery {
                        Some((b, _)) if b == id => 3,
                        _ => FEATURES.iter().position(|f| *f == id).unwrap_or(0) as u8,
                    };
                }
                (0, 1) => a[0] = 4,
                (1, 0) => a[0] = t.name.len() as u8,
                (1, 1) => t.name.bytes().skip(q[4] as usize).take(16).enumerate().for_each(|(i, b)| a[i] = b),
                (1, 2) => a[0] = t.kind,
                (2, 0) => a[1..5].copy_from_slice(&t.unit),
                (3, _) if t.battery.is_some() => a[..3].copy_from_slice(&t.battery.unwrap().1),
                _ => return Answer::No,
            }
            Answer::Yes(a)
        }
    }
    fn mouse() -> Toy {
        Toy { name: "PRO X SUPERLIGHT 2 DEX", kind: 3, unit: [0xAB, 1, 2, 3], battery: Some((0x1004, [36, 4, 0])), asleep: false }
    }

    #[test]
    fn a_mouse_behind_its_receiver() {
        let mut w = Fake { receiver: true, slots: [(1, mouse())].into(), ..Default::default() };
        let mut l = Link::default();
        let d = Device { id: "logitech:ab010203".into(), name: "PRO X SUPERLIGHT 2 DEX".into(), kind: Kind::Mouse, level: 36, power: Power::Battery, asleep: false };
        assert_eq!(l.read(&mut w, "a"), std::slice::from_ref(&d));
        // From then on it is one question for the mouse, and one for each empty place.
        w.asked = 0;
        w.slots.get_mut(&1).unwrap().battery = Some((0x1004, [35, 4, 1]));
        assert_eq!(l.read(&mut w, "a"), [Device { level: 35, power: Power::Charging, ..d.clone() }]);
        assert_eq!(w.asked, 7);
        w.slots.get_mut(&1).unwrap().asleep = true;
        assert_eq!(l.read(&mut w, "a"), [Device { level: 35, power: Power::Charging, asleep: true, ..d }], "what it told last stays");
    }
    #[test]
    fn one_lost_answer_is_no_sleep() {
        struct Lossy(Fake, usize);
        impl Wire for Lossy {
            fn ask(&mut self, q: &[u8], t: Duration) -> Answer {
                let a = self.0.ask(q, t);
                if self.1 > 0 && q[1] == 1 {
                    self.1 -= 1;
                    return Answer::Silence;
                }
                a
            }
        }
        let mut w = Lossy(Fake { receiver: true, slots: [(1, mouse())].into(), ..Default::default() }, 0);
        let mut l = Link::default();
        l.read(&mut w, "a");
        w.1 = 1;
        assert!(!l.read(&mut w, "a")[0].asleep);
        w.1 = 2;
        assert!(l.read(&mut w, "a")[0].asleep);
        // Lost in the middle of the first meeting, it is met another time, with all there is to know.
        for after in 1..12 {
            struct Leaves(Fake, usize);
            impl Wire for Leaves {
                fn ask(&mut self, q: &[u8], t: Duration) -> Answer {
                    if q[1] == 1 {
                        self.1 = self.1.saturating_sub(1);
                    }
                    if q[1] == 1 && self.1 == 0 {
                        Answer::Silence
                    } else {
                        self.0.ask(q, t)
                    }
                }
            }
            let toy = || Fake { receiver: true, slots: [(1, mouse())].into(), ..Default::default() };
            let mut l = Link::default();
            assert!(l.read(&mut Leaves(toy(), after), "a").is_empty(), "{after}");
            let d = l.read(&mut toy(), "a");
            assert_eq!((d[0].name.as_str(), d[0].id.as_str()), (mouse().name, "logitech:ab010203"), "{after}");
        }
    }
    #[test]
    fn a_sleeping_device_nobody_has_met_is_left_out() {
        let mut w = Fake { receiver: true, slots: [(2, Toy { asleep: true, ..mouse() })].into(), ..Default::default() };
        let mut l = Link::default();
        assert!(l.read(&mut w, "a").is_empty());
        w.slots.get_mut(&2).unwrap().asleep = false;
        assert_eq!(l.read(&mut w, "a").len(), 1);
    }
    #[test]
    fn on_a_cable_it_answers_itself() {
        let mut w = Fake { slots: [(SELF, mouse())].into(), ..Default::default() };
        assert_eq!(Link::default().read(&mut w, "a")[0].id, "logitech:ab010203");
        assert_eq!(w.waited, 0);
        // Without a battery it is asked about that only once, and nobody waits long for devices that are not there.
        let mut w = Fake { slots: [(SELF, Toy { battery: None, ..mouse() })].into(), ..Default::default() };
        let mut l = Link::default();
        assert!(l.read(&mut w, "a").is_empty());
        (w.asked, w.waited) = (0, 0);
        assert!(l.read(&mut w, "a").is_empty());
        assert_eq!((w.asked, w.waited), (1, 1));
    }
    #[test]
    fn a_receiver_that_speaks_for_itself_has_devices_all_the_same() {
        let mut w = Fake { slots: [(SELF, Toy { battery: None, ..mouse() }), (1, mouse())].into(), ..Default::default() };
        assert_eq!(Link::default().read(&mut w, "a").len(), 1);
    }
    #[test]
    fn another_device_in_the_same_place_is_met_anew() {
        let mut w = Fake { receiver: true, slots: [(1, mouse())].into(), ..Default::default() };
        let mut l = Link::default();
        l.read(&mut w, "a");
        // One that answers just like it.
        w.slots.insert(1, Toy { name: "G703", unit: [9; 4], ..mouse() });
        assert_eq!(l.read(&mut w, "a")[0].name, "G703");
        // The old place of the battery means nothing to it.
        struct Moved(Fake, bool);
        impl Wire for Moved {
            fn ask(&mut self, q: &[u8], t: Duration) -> Answer {
                if q[1] == 1 && !std::mem::replace(&mut self.1, true) {
                    Answer::No
                } else {
                    self.0.ask(q, t)
                }
            }
        }
        w.slots.insert(1, Toy { name: "G915", kind: 0, unit: [1; 4], ..mouse() });
        let d = l.read(&mut Moved(w, false), "a");
        assert_eq!((d[0].name.as_str(), d[0].kind), ("G915", Kind::Keyboard));
    }
    #[test]
    fn answers_find_their_question() {
        let q = call(1, 6, 1, &[]);
        let report = |head: &[u8]| {
            let mut r = [0; 20];
            r[..head.len()].copy_from_slice(head);
            r
        };
        assert!(matches!(answer(&q, &report(&[LONG, 1, 6, 0x18, 36])), Some(Answer::Yes(b)) if b[0] == 36));
        // Somebody else's, another device's, and news nobody asked for.
        for other in [[LONG, 1, 6, 0x1D], [LONG, 2, 6, 0x18], [LONG, 1, 6, 0x00], [0x20, 1, 6, 0x18]] {
            assert_eq!(answer(&q, &report(&other)), None);
        }
        assert_eq!(answer(&q, &report(&[LONG, 1, 0xFF, 6, 0x18, 7])), Some(Answer::No));
        assert_eq!(answer(&q, &[SHORT, 1, 0x8F, 6, 0x18, 9, 0]), Some(Answer::Old(9)));
        assert_eq!(answer(&q, &[SHORT, 1]), None);
    }
    #[test]
    fn every_way_to_tell_a_level() {
        let decode = |g: Gauge, head: [u8; 3]| {
            let mut b = [0; 16];
            b[..3].copy_from_slice(&head);
            g.decode(&b)
        };
        let volts = |v: u16, s| [v.to_be_bytes()[0], v.to_be_bytes()[1], s];
        for (g, b, is) in [
            (Gauge::Unified(3), [0, 2, 0], Some((15, Power::Battery))),
            (Gauge::Unified(3), [0, 8, 3], Some((100, Power::Full))),
            (Gauge::Unified(3), [80, 4, 4], Some((80, Power::Charging))),
            (Gauge::Level(3), [50, 30, 0], Some((50, Power::Battery))),
            (Gauge::Level(3), [0, 0, 1], None),
            (Gauge::Level(3), [0, 0, 3], Some((100, Power::Full))),
            (Gauge::Voltage(3), volts(3811, 0), Some((50, Power::Battery))),
            (Gauge::Voltage(3), volts(4300, 0x80), Some((100, Power::Charging))),
            (Gauge::Voltage(3), volts(3000, 0), Some((0, Power::Battery))),
            (Gauge::Voltage(3), volts(0, 0), None),
            (Gauge::Measured(3), volts(3815, 1), Some((40, Power::Battery))),
            (Gauge::Measured(3), volts(3815, 3), Some((40, Power::Charging))),
            (Gauge::Measured(3), volts(3815, 0), None),
            (Gauge::Percent, [70, 0, 0x30], Some((70, Power::Battery))),
            (Gauge::Percent, [10, 0, 0x50], Some((10, Power::Charging))),
            (Gauge::Percent, [100, 0, 0x90], Some((100, Power::Full))),
            (Gauge::Steps, [3, 0x21, 0], Some((20, Power::Charging))),
            (Gauge::Steps, [0, 0, 0], None),
        ] {
            assert_eq!(decode(g, b), is, "{g:?} {b:?}");
        }
    }
    #[test]
    fn an_old_mouse_is_introduced_by_its_receiver() {
        struct Old;
        impl Wire for Old {
            fn ask(&mut self, q: &[u8], _: Duration) -> Answer {
                let mut a = [0; 16];
                match (q[1], q[2], q[3], q[4]) {
                    (1, REGISTER, 0x07, _) => a[..2].copy_from_slice(&[5, 0]),
                    (SELF, LONG_REGISTER, 0xB5, 0x40) => a[..6].copy_from_slice(b"\x40\x04M510"),
                    (SELF, LONG_REGISTER, 0xB5, 0x20) => a[7] = 2,
                    (1 | SELF, ..) => return Answer::Old(UNKNOWN_QUESTION),
                    _ => return Answer::Old(8),
                }
                Answer::Yes(a)
            }
        }
        let d = Link::default().read(&mut Old, "a");
        assert_eq!(d, [Device { id: "a:1".into(), name: "M510".into(), kind: Kind::Mouse, level: 50, power: Power::Battery, asleep: false }]);
    }
}
