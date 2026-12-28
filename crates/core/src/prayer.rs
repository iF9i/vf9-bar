//! Prayer times by the Umm al-Qura method, worked out on this PC. Times are minutes after midnight.
use crate::date::Date;

pub type Times = [i64; 5];
/// How long before a prayer the reminder comes, and the bar starts counting down.
pub const SOON: i64 = 10;
pub const COUNTDOWN: i64 = 15;

/// Fajr, Dhuhr, Asr, Maghrib, Isha. `offset` is the clock's distance from UTC in minutes. `None` where the sun
/// does not do what the method needs, far north or south.
pub fn times(day: Date, lat: f64, lon: f64, offset: i64, ramadan: bool) -> Option<Times> {
    // Days from noon on 1 January 2000, at local noon.
    let d = day.days() as f64 - 10957.0 - lon / 360.0;
    let sin = |x: f64| x.to_radians().sin();
    let cos = |x: f64| x.to_radians().cos();
    let anomaly = 357.529 + 0.985_600_28 * d;
    let mean = 280.459 + 0.985_647_36 * d;
    let long = mean + 1.915 * sin(anomaly) + 0.020 * sin(2.0 * anomaly);
    let tilt = 23.439 - 0.000_000_36 * d;
    let ascension = (cos(tilt) * sin(long)).atan2(cos(long)).to_degrees();
    let decl = (sin(tilt) * sin(long)).asin().to_degrees();
    let ahead = (mean - ascension + 180.0).rem_euclid(360.0) - 180.0;
    let noon = 720.0 + offset as f64 - lon * 4.0 - ahead * 4.0;
    // Minutes between noon and the sun standing `height` degrees above the horizon.
    let apart = |height: f64| {
        let c = (sin(height) - sin(lat) * sin(decl)) / (cos(lat) * cos(decl));
        (-1.0..=1.0).contains(&c).then(|| c.acos().to_degrees() * 4.0)
    };
    // Asr: a shadow as long as the thing itself, on top of its shadow at noon.
    let asr = (1.0 / (1.0 + (lat - decl).abs().to_radians().tan())).atan().to_degrees();
    let maghrib = noon + apart(-0.833)?;
    let isha = maghrib + if ramadan { 120.0 } else { 90.0 };
    Some([noon - apart(-18.5)?, noon, noon + apart(asr)?, maghrib, isha].map(|m| (m.round() as i64).rem_euclid(1440)))
}

/// Each prayer moved by its own few minutes, to match the call the user hears.
pub fn adjusted(t: Times, by: [i64; 5]) -> Times {
    std::array::from_fn(|i| (t[i] + by[i]).rem_euclid(1440))
}

/// The prayer that comes next and in how many minutes; after Isha it is tomorrow's Fajr.
pub fn next(today: &Times, tomorrow_fajr: i64, now: i64) -> (usize, i64) {
    today.iter().position(|t| *t >= now).map_or((0, tomorrow_fajr + 1440 - now), |i| (i, today[i] - now))
}

/// How long the bar stays quiet from the call to prayer, in seconds.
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

#[derive(Debug, PartialEq, Eq)]
pub enum Due {
    Now(usize),
    Soon(usize),
}

/// What is to be said in this very minute.
pub fn due(today: &Times, now: i64, remind: bool) -> Option<Due> {
    let at = |t: i64| today.iter().position(|x| *x == t);
    at(now).map(Due::Now).or_else(|| at(now + SOON).filter(|_| remind).map(Due::Soon))
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_you_play_yourself_during_the_quiet_is_yours() {
        let until = 10_000;
        let start = until - super::HUSH;
        assert!(super::still_ours(until, start + 1, true));
        assert!(super::still_ours(until, start + 60, false));
        assert!(!super::still_ours(until, start + 60, true));
    }
    #[test]
    fn the_quiet_ends_and_only_a_recent_one_plays_again() {
        assert_eq!(super::hush_over(1000, 999), None);
        assert_eq!(super::hush_over(1000, 1000), Some(true));
        assert_eq!(super::hush_over(1000, 1000 + 3600), Some(false));
    }
    use super::*;
    fn close(got: Option<Times>, want: [(i64, i64); 5]) {
        let got = got.unwrap();
        let want = want.map(|(h, m)| h * 60 + m);
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 1), "{got:?} is not {want:?}");
    }
    #[test]
    fn saudi_cities_match_umm_al_qura() {
        close(times(Date::new(2026, 3, 15), 24.6877, 46.7219, 180, true), [(4, 45), (12, 2), (15, 26), (18, 2), (20, 2)]);
        close(times(Date::new(2026, 6, 21), 21.4225, 39.8262, 180, false), [(4, 11), (12, 22), (15, 42), (19, 6), (20, 36)]);
        close(times(Date::new(2026, 12, 27), 26.4207, 50.0888, 180, false), [(5, 1), (11, 41), (14, 36), (16, 55), (18, 25)]);
    }
    #[test]
    fn a_polar_summer_has_no_times() {
        assert_eq!(times(Date::new(2026, 6, 21), 78.0, 15.0, 120, false), None);
    }
    #[test]
    fn each_prayer_moves_by_its_own_minutes() {
        assert_eq!(adjusted([300, 720, 900, 1080, 1439], [2, -3, 0, 0, 1]), [302, 717, 900, 1080, 0]);
    }
    #[test]
    fn after_isha_comes_tomorrows_fajr() {
        let t = [300, 720, 900, 1080, 1170];
        assert_eq!(next(&t, 301, 700), (1, 20));
        assert_eq!(next(&t, 301, 720), (1, 0));
        assert_eq!(next(&t, 301, 1400), (0, 341));
    }
    #[test]
    fn a_call_comes_once_at_its_minute_and_a_reminder_only_if_wanted() {
        let t = [300, 720, 900, 1080, 1170];
        assert_eq!(due(&t, 720, false), Some(Due::Now(1)));
        assert_eq!(due(&t, 721, true), None);
        assert_eq!(due(&t, 710, true), Some(Due::Soon(1)));
        assert_eq!(due(&t, 710, false), None);
    }
}
