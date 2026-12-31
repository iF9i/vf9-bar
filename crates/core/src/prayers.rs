//! The times of the five daily prayers, worked out from where the sun is.
//!
//! Dhuhr is when the sun is highest, Maghrib when it sets, and Asr when a shadow has grown by the length of what throws it (by twice
//! that in the Hanafi school). Fajr and Isha are twilight: the sun is so many degrees below the horizon, and how many is what the
//! authorities of the countries differ in. Those of `Method` come from their published tables, as collected by AlAdhan and Batoul Apps'
//! Adhan. Malaysia, Singapore and Indonesia follow the timetables their governments publish, with the minutes those add to be safe.
//!
//! In a northern summer the twilight can last all night. Then Fajr and Isha are no further from the sun than a part of the night, the
//! angle in sixtieths of it. Where the sun hardly rises or sets, or not at all, the day is that of the nearest latitude where it does.
use crate::calendars::{sin, sun};
use crate::config::{Method, Prayers};
use crate::date::Date;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prayer {
    Fajr,
    /// No prayer, but the end of the time for the first one.
    Sunrise,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}
impl Prayer {
    pub const ALL: [Self; 6] = [Self::Fajr, Self::Sunrise, Self::Dhuhr, Self::Asr, Self::Maghrib, Self::Isha];
    /// The five that are prayed. Corrections are kept in this order.
    pub const FIVE: [Self; 5] = [Self::Fajr, Self::Dhuhr, Self::Asr, Self::Maghrib, Self::Isha];
    /// English, for `tr`.
    pub fn name(self) -> &'static str {
        ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"][self as usize]
    }
}

/// What a method goes by. Fajr is an angle below the horizon.
struct Rule {
    fajr: f64,
    /// An angle as well. Otherwise it is sunset.
    maghrib: Option<f64>,
    isha: Isha,
    /// Minutes added to the six times, sunrise included.
    adds: [i64; 6],
}
enum Isha {
    Angle(f64),
    /// So many minutes after Maghrib.
    After(i64),
}

impl Method {
    fn rule(self, ramadan: bool) -> Rule {
        use Isha::*;
        let (fajr, isha, adds) = match self {
            Self::Auto | Self::League => (18.0, Angle(17.0), [0; 6]),
            Self::SaudiArabia => (18.5, After(if ramadan { 120 } else { 90 }), [0; 6]),
            Self::Egypt => (19.5, Angle(17.5), [0; 6]),
            Self::Jordan => (18.0, Angle(18.0), [0, 0, 0, 0, 5, 0]),
            Self::Kuwait => (18.0, Angle(17.5), [0; 6]),
            Self::Qatar => (18.0, After(90), [0; 6]),
            Self::Emirates => (18.2, Angle(18.2), [0, -3, 3, 3, 3, 0]),
            Self::Turkey => (18.0, Angle(17.0), [0, -7, 5, 4, 7, 0]),
            Self::Morocco => (19.0, Angle(17.0), [0; 6]),
            Self::Algeria => (18.0, Angle(17.0), [0; 6]),
            Self::Tunisia => (18.0, Angle(18.0), [0; 6]),
            Self::Iran => (17.7, Angle(14.0), [0; 6]),
            Self::Jafari => (16.0, Angle(14.0), [0; 6]),
            Self::Pakistan => (18.0, Angle(18.0), [0; 6]),
            Self::Malaysia => (18.0, Angle(18.0), [2, -1, 3, 2, 2, 2]),
            Self::Singapore => (20.0, Angle(18.0), [1, 1, 2, 1, 1, 1]),
            Self::Indonesia => (20.0, Angle(18.0), [2, -3, 3, 2, 3, 2]),
            Self::France => (12.0, Angle(12.0), [0; 6]),
            Self::Russia => (16.0, Angle(15.0), [0; 6]),
            Self::UnitedStates => (15.0, Angle(15.0), [0; 6]),
        };
        let maghrib = match self {
            Self::Iran => Some(4.5),
            Self::Jafari => Some(4.0),
            _ => None,
        };
        Rule { fajr, maghrib, isha, adds }
    }
    /// The country whose authority it is of, by its two letters. The others have a name of their own.
    pub fn country(self) -> Option<&'static str> {
        Some(match self {
            Self::Auto | Self::League | Self::Jafari => return None,
            Self::SaudiArabia => "SA",
            Self::Egypt => "EG",
            Self::Jordan => "JO",
            Self::Kuwait => "KW",
            Self::Qatar => "QA",
            Self::Emirates => "AE",
            Self::Turkey => "TR",
            Self::Morocco => "MA",
            Self::Algeria => "DZ",
            Self::Tunisia => "TN",
            Self::Iran => "IR",
            Self::Pakistan => "PK",
            Self::Malaysia => "MY",
            Self::Singapore => "SG",
            Self::Indonesia => "ID",
            Self::France => "FR",
            Self::Russia => "RU",
            Self::UnitedStates => "US",
        })
    }
    /// The one to go by, for a town in that country. For a town without one it is the time zone of Windows that tells.
    pub fn resolve(self, country: &str, zone: &str) -> Self {
        if self != Self::Auto {
            return self;
        }
        let country = if country.is_empty() { country_of(zone) } else { country };
        let near = match country {
            "YE" => "SA",
            "LY" | "SD" | "SY" | "LB" => "EG",
            "AF" | "BD" | "IN" => "PK",
            "CA" => "US",
            c => c,
        };
        Self::ALL.iter().copied().find(|m| m.country() == Some(near)).unwrap_or(Self::League)
    }
}
/// The country of a time zone by the name Windows keeps it under, where a zone is that of one method.
fn country_of(zone: &str) -> &'static str {
    match zone.trim_end_matches(" Standard Time") {
        "Arab" => "SA",
        "Egypt" | "Libya" | "Sudan" | "Syria" | "Middle East" => "EG",
        "Jordan" => "JO",
        "Arabian" => "AE",
        "Turkey" => "TR",
        "Morocco" => "MA",
        "Iran" => "IR",
        "Pakistan" | "Afghanistan" | "India" | "Bangladesh" => "PK",
        "Singapore" => "MY",
        "Russian" => "RU",
        "Eastern" | "Central" | "Mountain" | "US Mountain" | "Pacific" | "Alaskan" | "Hawaiian" => "US",
        _ => "",
    }
}

/// When the prayers of a day are, sunrise included, in seconds of UTC: the clocks here can change between two of them.
pub type Times = [i64; 6];

/// The times of yesterday, today and tomorrow: Isha can be after midnight, and after it comes the next Fajr.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Days([Times; 3]);
impl Days {
    /// `ramadan`: whether a day is in that month. `to_local` turns UTC seconds into local ones. `None` if there is no such place.
    pub fn new(today: Date, (lat, lon): (f64, f64), cfg: &Prayers, method: Method, ramadan: &dyn Fn(Date) -> bool, to_local: &dyn Fn(i64) -> i64) -> Option<Self> {
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return None;
        }
        // The sun may be highest on another date there than here.
        let noon = |date: Date| to_local(date.at(720) - (lon * 240.0) as i64);
        let shift = [0, -1, 1].into_iter().find(|k| Date::of(noon(today.add(*k))) == today).unwrap_or(0);
        let day = |n| times(today.add(shift + n), lat, lon, cfg, &method.rule(ramadan(today.add(n))));
        let mut days = [day(-1)?, day(0)?, day(1)?];
        // Near the poles the next day can be that of another latitude, and its Fajr a little early for this Isha.
        for i in 0..2 {
            days[i][5] = days[i][5].min(days[i + 1][0]).max(days[i][4]);
        }
        Some(Self(days))
    }
    /// `n`: 0 for today, 1 for tomorrow, -1 for yesterday.
    pub fn day(&self, n: i64) -> impl Iterator<Item = (Prayer, i64)> + '_ {
        Prayer::ALL.into_iter().zip(self.0[(n + 1).clamp(0, 2) as usize])
    }
    /// Which day the prayer at that time is one of. After Isha that is tomorrow.
    pub fn of(&self, at: i64) -> i64 {
        self.0.iter().position(|day| day.contains(&at)).map_or(0, |n| n as i64 - 1)
    }
    /// The prayers of all three days.
    pub fn prayers(&self) -> impl Iterator<Item = (Prayer, i64)> + '_ {
        self.0.iter().flat_map(|day| Prayer::ALL.into_iter().zip(*day)).filter(|p| p.0 != Prayer::Sunrise)
    }
    /// The next prayer. One that has just begun is still that for five minutes. `utc`: the time now.
    pub fn next(&self, utc: i64) -> Option<(Prayer, i64)> {
        self.prayers().filter(|p| p.1 > utc - 300).min_by_key(|p| p.1)
    }
}

fn times(date: Date, lat: f64, lon: f64, cfg: &Prayers, rule: &Rule) -> Option<Times> {
    const HOUR: f64 = 1.0 / 24.0;
    let day = date.days() as f64;
    // Step towards the equator until the sun rises and sets, with room for the prayers between.
    let (sky, dusk, rise, asr, set, dawn) = (0..=90).find_map(|k| {
        let on = |n: f64| Sky { day: day + n, lat: lat.signum() * (lat.abs() - k as f64 * 0.5).max(0.0), lon };
        let edge = |n: f64, way| on(n).at(-0.8333, way).map(|t| t + n);
        let (rise, set) = (edge(0.0, Way::Rises)?, edge(0.0, Way::Sets)?);
        // The evening before and the next morning. Where the sun does not set on those days, they are as on this one.
        let (dusk, dawn) = (edge(-1.0, Way::Sets).unwrap_or(set - 1.0), edge(1.0, Way::Rises).unwrap_or(rise + 1.0));
        let asr = on(0.0).asr(if cfg.hanafi { 2.0 } else { 1.0 })?;
        let room = [rise - dusk, set - rise, dawn - set].iter().all(|t| *t >= HOUR) && on(0.0).noon() < asr && asr < set;
        room.then_some((on(0.0), dusk, rise, asr, set, dawn))
    })?;
    // The sun may never be as low as that, or only when the night is half over.
    let before = |angle: f64| rise - (rise - sky.at(-angle, Way::Rises).unwrap_or(f64::MIN)).min((rise - dusk) * angle / 60.0);
    let after = |angle: f64| set + (sky.at(-angle, Way::Sets).unwrap_or(f64::MAX) - set).min((dawn - set) * angle / 60.0);
    let maghrib = rule.maghrib.map_or(set, after);
    let isha = match rule.isha {
        Isha::Angle(angle) => after(angle),
        // Before the night is half over, however short it is.
        Isha::After(minutes) => maghrib + (minutes as f64 / 1440.0).min((dawn - set) / 2.0),
    };
    let parts = [before(rule.fajr), rise, sky.noon(), asr, maghrib, isha];
    let mut out = [0; 6];
    for (i, p) in Prayer::ALL.into_iter().enumerate() {
        let own = Prayer::FIVE.iter().position(|x| *x == p).map_or(0, |k| cfg.adjust[k] as i64);
        out[i] = (((day + parts[i]) * 1440.0).round() as i64 + rule.adds[i] + own) * 60;
    }
    // Added minutes must not turn the order around where the day is short.
    for i in 1..6 {
        out[i] = out[i].max(out[i - 1]);
    }
    Some(out)
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Rises,
    Sets,
}
/// The sun over a place on one day. Times are parts of that day, by the clock of UTC.
#[derive(Clone, Copy)]
struct Sky {
    day: f64,
    lat: f64,
    lon: f64,
}
impl Sky {
    fn noon(&self) -> f64 {
        let mean = 0.5 - self.lon / 360.0;
        mean - sun(self.day + mean).1
    }
    /// When the sun is at that height, in degrees. It moves on while it gets there, so what comes out is put in again.
    fn at(&self, height: f64, way: Way) -> Option<f64> {
        self.until(|_| height, way)
    }
    fn asr(&self, shadow: f64) -> Option<f64> {
        self.until(
            |north| match (self.lat - north).abs() {
                // The middle of the sun stays below the horizon, and nothing has a shadow.
                90.0.. => f64::NAN,
                from_zenith => (1.0 / (shadow + from_zenith.to_radians().tan())).atan().to_degrees(),
            },
            Way::Sets,
        )
    }
    /// `height`: by how far north of the equator the sun is.
    fn until(&self, height: impl Fn(f64) -> f64, way: Way) -> Option<f64> {
        let mean = 0.5 - self.lon / 360.0;
        let mut t = mean;
        for _ in 0..5 {
            let (north, ahead) = sun(self.day + t);
            let cos = (sin(height(north)) - sin(self.lat) * sin(north)) / (sin(90.0 - self.lat) * sin(90.0 - north));
            let turn = (-1.0..=1.0).contains(&cos).then(|| cos.acos().to_degrees() / 360.0)?;
            t = mean - ahead + if way == Way::Rises { -turn } else { turn };
        }
        Some(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(date: Date, place: (f64, f64), hours: i64, cfg: &Prayers, ramadan: bool) -> Vec<String> {
        let method = cfg.method.resolve("", "");
        let days = Days::new(date, place, cfg, method, &|_| ramadan, &|utc| utc + hours * 3600).unwrap();
        days.day(0).map(|(_, t)| crate::date::clock(crate::date::minutes(t + hours * 3600), true)).collect()
    }
    fn by(method: Method) -> Prayers {
        Prayers { method, ..Default::default() }
    }
    fn minutes(s: &str) -> i64 {
        let (h, m) = s.split_once(':').unwrap();
        h.parse::<i64>().unwrap() * 60 + m.parse::<i64>().unwrap()
    }
    /// How far apart the two are at most, in minutes.
    fn apart(ours: &[String], theirs: &str) -> i64 {
        let theirs: Vec<_> = theirs.split(' ').collect();
        assert_eq!(ours.len(), theirs.len());
        ours.iter().zip(theirs).map(|(a, b)| (minutes(a) - minutes(b)).abs()).max().unwrap()
    }

    #[test]
    fn the_times_are_those_that_are_published() {
        let (winter, summer) = (Date::new(2026, 12, 30), Date::new(2026, 6, 21));
        use Method::*;
        for (place, method, hours, date, theirs) in [
            // AlAdhan.
            ((24.71, 46.68), SaudiArabia, 3, winter, "5:13 6:37 11:56 14:55 17:15 18:45"),
            ((24.71, 46.68), SaudiArabia, 3, summer, "3:33 5:05 11:55 15:16 18:45 20:15"),
            ((30.04, 31.24), Egypt, 2, winter, "5:18 6:50 11:57 14:46 17:05 18:28"),
            ((30.04, 31.24), Egypt, 3, summer, "4:08 5:54 12:57 16:32 19:59 21:33"),
            ((31.95, 35.93), Jordan, 3, winter, "6:09 7:36 12:39 15:23 17:46 19:09"),
            ((31.95, 35.93), Jordan, 3, summer, "3:51 5:31 12:38 16:18 19:50 21:26"),
            ((51.51, -0.13), League, 0, winter, "6:02 8:06 12:03 13:43 16:00 17:57"),
            // The twilight lasts all night.
            ((51.51, -0.13), League, 1, summer, "2:31 4:43 13:02 17:25 21:22 23:27"),
            // The Diyanet, for Istanbul on 28 December.
            ((41.01, 28.98), Turkey, 3, Date::new(2026, 12, 28), "6:49 8:21 13:10 15:29 17:50 19:16"),
            // JAKIM, for Kuala Lumpur on 1 January.
            ((3.15, 101.69), Malaysia, 8, Date::new(2026, 1, 1), "6:06 7:18 13:19 16:42 19:17 20:31"),
            // The ministry of religion in Jakarta, on 1 December.
            ((-6.2, 106.82), Indonesia, 7, Date::new(2026, 12, 1), "4:06 5:25 11:45 15:10 17:58 19:13"),
            // MUIS, for Singapore on 3 January.
            ((1.35, 103.82), Singapore, 8, Date::new(2024, 1, 3), "5:45 7:08 13:11 16:35 19:11 20:26"),
        ] {
            let ours = on(date, place, hours, &by(method), false);
            assert!(apart(&ours, theirs) <= 1, "{method:?} {date:?}: {ours:?} and {theirs}");
        }
    }
    #[test]
    fn choices_move_only_what_they_are_about() {
        let (date, cairo) = (Date::new(2026, 12, 30), (30.04, 31.24));
        let plain = on(date, cairo, 2, &by(Method::Egypt), false);
        let differ = |cfg: &Prayers| on(date, cairo, 2, cfg, false).iter().zip(&plain).map(|(a, b)| minutes(a) - minutes(b)).collect::<Vec<_>>();
        assert_eq!(differ(&Prayers { adjust: [2, 0, -3, 0, 30], ..by(Method::Egypt) }), [2, 0, 0, -3, 0, 30]);
        let hanafi = differ(&Prayers { hanafi: true, ..by(Method::Egypt) });
        assert!(hanafi[3] > 30, "{hanafi:?}");
        assert_eq!(hanafi.iter().filter(|d| **d != 0).count(), 1);
        let isha = |ramadan| minutes(&on(date, (21.42, 39.83), 3, &by(Method::SaudiArabia), ramadan)[5]);
        assert_eq!(isha(true) - isha(false), 30);
        // The Shia methods wait for the red in the east to go.
        assert!(minutes(&on(date, (35.7, 51.4), 3, &by(Method::Iran), false)[4]) > minutes(&on(date, (35.7, 51.4), 3, &by(Method::League), false)[4]) + 10);
    }
    #[test]
    fn every_place_has_a_day_in_the_right_order() {
        for lat in [-90.0, -78.0, -66.5, -34.6, 0.0, 21.4, 48.0, 59.9, 66.6, 69.6, 90.0] {
            for lon in [-180.0, -172.0, -74.0, 0.0, 106.8, 179.9] {
                let hours = (lon / 15.0f64).round() as i64;
                for method in Method::ALL {
                    for day in (0..366).step_by(7) {
                        let date = Date::new(2027, 1, 1).add(day);
                        let days = Days::new(date, (lat, lon), &by(*method), *method, &|_| false, &|utc| utc + hours * 3600).unwrap();
                        assert!(days.0.as_flattened().is_sorted(), "{method:?} {lat} {lon} {date:?}: {days:?}");
                    }
                }
            }
        }
        for place in [(f64::NAN, 0.0), (91.0, 0.0), (0.0, 1000.0), (0.0, f64::INFINITY)] {
            assert_eq!(Days::new(Date::new(2027, 1, 1), place, &by(Method::League), Method::League, &|_| false, &|t| t), None);
        }
    }
    #[test]
    fn corrections_do_not_put_isha_before_maghrib() {
        let cfg = Prayers { adjust: [-30, 0, 0, 30, 0], ..by(Method::League) };
        for day in 1..=30 {
            let days = Days::new(Date::new(2026, 6, day), (66.56, 25.85), &cfg, Method::League, &|_| false, &|t| t + 10800).unwrap();
            assert!(days.0.iter().all(|day| day.is_sorted()), "{day}: {days:?}");
        }
    }
    #[test]
    fn dates_are_those_of_the_clock_here() {
        // Samoa is a day ahead of what its place on the globe says.
        let days = |hours: i64| Days::new(Date::new(2026, 12, 30), (-13.8, -171.8), &by(Method::League), Method::League, &|_| false, &move |t| t + hours * 3600).unwrap();
        // With a clock from the other side of the world the sun is highest around midnight, and some dates have no Dhuhr.
        for day in 0..366 {
            let date = Date::new(2026, 1, 1).add(day);
            let days = |date| Days::new(date, (51.51, -0.13), &by(Method::League), Method::League, &|_| false, &|t| t + 12 * 3600).unwrap();
            let (now, next) = (days(date), days(date.add(1)));
            assert_eq!(now.0[1..], next.0[..2], "{date:?}");
        }
        for hours in [13, -11] {
            assert_eq!(Date::of(days(hours).day(0).nth(2).unwrap().1 + hours * 3600), Date::new(2026, 12, 30));
        }
    }
    #[test]
    fn after_isha_comes_the_next_fajr() {
        let date = Date::new(2026, 12, 30);
        let days = Days::new(date, (30.04, 31.24), &by(Method::Egypt), Method::Egypt, &|_| false, &|t| t + 7200).unwrap();
        let next = |h: i64, m: i64| days.next(date.at(h * 60 + m) - 7200).map(|p| p.0);
        assert_eq!([next(0, 5), next(6, 0), next(12, 0), next(12, 3), next(23, 0)], [Prayer::Fajr, Prayer::Dhuhr, Prayer::Dhuhr, Prayer::Asr, Prayer::Fajr].map(Some));
        assert_eq!(days.next(date.at(23 * 60) - 7200).map(|p| (Date::of(p.1 + 7200), days.of(p.1))), Some((date.add(1), 1)));
        assert_eq!(days.of(days.next(date.at(12 * 60) - 7200).unwrap().1), 0);
        assert_eq!((days.prayers().count(), days.day(0).count()), (15, 6));
    }
    #[test]
    fn the_country_decides_and_then_the_time_zone() {
        let auto = |country, zone| Method::Auto.resolve(country, zone);
        assert_eq!(
            [auto("JO", ""), auto("YE", ""), auto("SY", ""), auto("CA", ""), auto("DE", "Jordan Standard Time")],
            [Method::Jordan, Method::SaudiArabia, Method::Egypt, Method::UnitedStates, Method::League]
        );
        assert_eq!(
            [auto("", "Jordan Standard Time"), auto("", "Arab Standard Time"), auto("", "Tokyo Standard Time"), auto("", "")],
            [Method::Jordan, Method::SaudiArabia, Method::League, Method::League]
        );
        assert_eq!(Method::Kuwait.resolve("EG", ""), Method::Kuwait);
        for m in Method::ALL {
            assert!(m.country().is_none_or(|c| auto(c, "") == *m), "{m:?}");
        }
    }
    #[test]
    fn a_short_night_is_measured_to_the_next_sunrise() {
        // On Svalbard the sun rises twelve minutes later from one day to the next.
        let days = Days::new(Date::new(2026, 8, 25), (78.22, 15.65), &by(Method::League), Method::League, &|_| false, &|t| t + 7200).unwrap();
        let ([.., set, isha], [_, rise, ..]) = (days.0[1], days.0[2]);
        assert!(((isha - set) - (rise - set) * 17 / 60).abs() <= 60, "{set} {isha} {rise}");
    }
}

/// How long the bar stays quiet at prayer time, in seconds.
pub const HUSH: i64 = 20 * 60;

/// `None` while the quiet lasts. Then whether to play again what was paused: not after the PC slept through the end.
pub fn hush_over(until: i64, now: i64) -> Option<bool> {
    (now >= until).then_some(now < until + 5 * 60)
}

/// Whether what was paused is still ours to play again. Not once something plays during the quiet: the first seconds are
/// left for the pause to arrive.
pub fn still_ours(until: i64, now: i64, playing: bool) -> bool {
    !playing || until - now > HUSH - 5
}

#[cfg(test)]
mod quiet_tests {
    use super::*;

    #[test]
    fn the_quiet_ends_on_time_but_resumes_nothing_after_a_long_sleep() {
        assert_eq!(hush_over(1000, 999), None);
        assert_eq!(hush_over(1000, 1000), Some(true));
        assert_eq!(hush_over(1000, 1000 + 5 * 60), Some(false));
    }

    #[test]
    fn what_plays_during_the_quiet_is_no_longer_ours() {
        assert!(still_ours(HUSH, 1, true), "the pause has not arrived yet");
        assert!(!still_ours(HUSH, 60, true));
        assert!(still_ours(HUSH, 60, false));
    }
}
