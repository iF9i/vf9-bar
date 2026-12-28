//! What drives, the mainboard and the event log of Windows answer, taken apart. Any bytes may be in there, so nothing is taken for granted:
//! what makes no sense is no answer.
use crate::date::Date;
use crate::sensors::celsius;

fn half(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn word(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// How warm a drive is, in Celsius.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heat {
    pub now: f32,
    /// From here on the drive itself calls it too warm, if it says.
    pub warning: Option<f32>,
}
/// A `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`. The first sensor is the one the warning is about.
pub fn drive_heat(b: &[u8]) -> Option<Heat> {
    let degrees = |at| half(b, at).and_then(|v| celsius(v as i16 as f64));
    if half(b, 12)? == 0 {
        return None;
    }
    // A limit below this would be passed in a warm room.
    Some(Heat { now: degrees(26)?, warning: degrees(10).filter(|w| *w >= 40.0) })
}

/// What an NVMe drive warns about in its health log, one bit for each; the heat is told apart. The log comes in a `STORAGE_PROTOCOL_DATA_DESCRIPTOR`.
pub fn nvme_trouble(b: &[u8]) -> Option<u8> {
    const LOG: usize = 512;
    const NVME: u32 = 3;
    // Few spare blocks left, errors, only readable, no longer safe when the power goes.
    const BITS: u8 = 0b1_1101;
    if word(b, 8)? != NVME || (word(b, 28)? as usize) < LOG {
        return None;
    }
    let at = 8usize.checked_add(word(b, 24)? as usize)?;
    let log = b.get(at..at.checked_add(LOG)?)?;
    // Some adapters make up an answer. This one has the marks of a real log: no unknown warnings, a temperature in kelvin, and shares in percent.
    let real = log[0] & 0xC0 == 0 && (200..400).contains(&half(log, 1)?) && log[3] <= 100 && log[4] <= 100;
    real.then_some(log[0] & BITS)
}
/// A `STORAGE_PREDICT_FAILURE`: whether a SATA drive expects to fail.
pub fn predicts_failure(b: &[u8]) -> Option<u8> {
    word(b, 0).map(|v| (v != 0) as u8)
}

/// Memory in sticks, in millions of transfers per second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ram {
    /// What every board runs this kind at by itself.
    pub basic: u32,
    pub now: u32,
    /// What all of the sticks can do.
    pub can: u32,
}
/// From the tables of the mainboard (`RSMB`). `None` for laptops and for memory that is not in full-size sticks: nobody can set its speed.
pub fn ram(b: &[u8]) -> Option<Ram> {
    const CHASSIS: u8 = 3;
    const STICK: u8 = 17;
    const END: u8 = 127;
    const LAPTOPS: [u8; 11] = [8, 9, 10, 11, 12, 14, 18, 21, 30, 31, 32];
    const DIMM: u8 = 9;
    let mut found: Option<Ram> = None;
    let mut rest = b.get(8..)?;
    while let Some(&len) = rest.get(1) {
        let len = len as usize;
        let t = rest.get(..len).filter(|_| len >= 4)?;
        match t[0] {
            CHASSIS if t.get(5).is_some_and(|k| LAPTOPS.contains(&(k & 0x7F))) => return None,
            STICK if half(t, 12)? != 0 => {
                let basic = match *t.get(18)? {
                    26 => 2666,
                    34 => 4800,
                    _ => return None,
                };
                if t[14] != DIMM {
                    return None;
                }
                // Too fast for 16 bits, it stands further back.
                let speed = |at, far| match half(t, at)? {
                    0 => None,
                    0xFFFF => word(t, far).map(|v| v & 0x7FFF_FFFF).filter(|v| *v > 0),
                    v => Some(v as u32),
                };
                let (can, now) = (speed(21, 84)?, speed(32, 88)?);
                found = Some(match found {
                    Some(r) if r.basic != basic => return None,
                    Some(r) => Ram { basic, now: r.now.min(now), can: r.can.min(can) },
                    None => Ram { basic, now, can },
                });
            }
            END => break,
            _ => {}
        }
        // Texts follow, up to two zeros.
        let texts = &rest[len..];
        rest = &texts[texts.windows(2).position(|w| w == [0, 0])? + 2..];
    }
    found
}

/// One way a screen can run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mode {
    pub w: u32,
    pub h: u32,
    pub hz: u32,
    /// Only every other line at a time.
    pub interlaced: bool,
}
/// The highest rate among `all` at the size in use, or nothing if Windows does not say how fast it runs. 59 and 60 are the same rate, rounded differently.
pub fn faster(now: Mode, all: &[Mode]) -> Option<u32> {
    // 0 and 1 stand for "whatever the hardware does".
    if now.hz < 2 || now.interlaced {
        return None;
    }
    let best = all.iter().filter(|m| (m.w, m.h, m.interlaced) == (now.w, now.h, false)).map(|m| m.hz).max()?;
    Some(if best > now.hz + 1 { best } else { now.hz })
}

/// When an event was written down, in seconds since 1970, UTC, from its XML.
pub fn event_time(xml: &str) -> Option<i64> {
    let at = xml.find("SystemTime=")? + 12;
    let t = xml.get(at..at + 19)?;
    let shape = t.bytes().zip(*b"0000-00-00T00:00:00").all(|(c, like)| if like == b'0' { c.is_ascii_digit() } else { c == like });
    if !shape {
        return None;
    }
    let n = |from: usize, to: usize| t[from..to].parse::<i64>().ok();
    let (y, m, d, h, min, s) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    if !(1970..=9999).contains(&y) || !(1..=12).contains(&m) || h > 23 || min > 59 || s > 60 || d < 1 || d > Date::new(y as i32, m as u8, 1).month_len() as i64 {
        return None;
    }
    Some(Date::new(y as i32, m as u8, d as u8).days() * 86400 + h * 3600 + min * 60 + s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(b: &mut [u8], at: usize, v: &[u8]) {
        b[at..at + v.len()].copy_from_slice(v);
    }
    fn heat(now: i16, warning: i16, count: u16) -> Vec<u8> {
        let mut b = vec![0; 40];
        for (at, v) in [(8, i16::MIN), (10, warning), (12, count as i16), (26, now)] {
            put(&mut b, at, &v.to_le_bytes());
        }
        b
    }
    #[test]
    fn heat_of_a_drive() {
        assert_eq!(drive_heat(&heat(47, 70, 1)), Some(Heat { now: 47.0, warning: Some(70.0) }));
        // Not every drive says from where on it is too much, and some say nonsense.
        for w in [0, i16::MIN, 5, 300] {
            assert_eq!(drive_heat(&heat(47, w, 1)), Some(Heat { now: 47.0, warning: None }));
        }
        assert_eq!([heat(0, 70, 1), heat(i16::MIN, 70, 1), heat(47, 70, 0), vec![], vec![1; 27]].map(|b| drive_heat(&b)), [None; 5]);
    }

    fn log(warning: u8, kelvin: u16) -> Vec<u8> {
        let mut b = vec![0; 560];
        for (at, v) in [(8, 3u32), (12, 2), (16, 2), (24, 40), (28, 512)] {
            put(&mut b, at, &v.to_le_bytes());
        }
        b[48] = warning;
        put(&mut b, 49, &kelvin.to_le_bytes());
        put(&mut b, 51, &[100, 10, 4]);
        b
    }
    #[test]
    fn health_of_an_nvme_drive() {
        assert_eq!(nvme_trouble(&log(0, 324)), Some(0));
        assert_eq!(nvme_trouble(&log(0b10, 360)), Some(0), "too warm is another matter");
        assert_eq!(nvme_trouble(&log(0b1101, 324)), Some(0b1101));
        // An adapter that answers with anything.
        assert_eq!([log(0, 0), log(0xFF, 0xFFFF), vec![0; 560], vec![0xFF; 560], log(0, 324)[..300].to_vec()].map(|b| nvme_trouble(&b)), [None; 5]);
    }
    #[test]
    fn a_sata_drive_expects_to_fail() {
        assert_eq!((predicts_failure(&[0; 516]), predicts_failure(&[1, 0, 0, 0]), predicts_failure(&[1])), (Some(0), Some(1), None));
    }

    struct Stick {
        size: u16,
        form: u8,
        kind: u8,
        can: u16,
        now: u16,
    }
    const DDR5: Stick = Stick { size: 16384, form: 9, kind: 34, can: 6000, now: 4800 };
    fn board(chassis: u8, sticks: &[Stick]) -> Vec<u8> {
        let mut b = vec![0; 8];
        let mut add = |t: &[u8], texts: &[u8]| {
            b.extend_from_slice(t);
            b.extend_from_slice(texts);
        };
        let mut c = [0; 22];
        put(&mut c, 0, &[3, 22, 0, 0, 1, chassis]);
        add(&c, b"Maker\0\0");
        for s in sticks {
            let mut t = [0; 92];
            put(&mut t, 0, &[17, 92]);
            for (at, v) in [(12, s.size), (21, s.can), (32, s.now)] {
                put(&mut t, at, &v.to_le_bytes());
            }
            (t[14], t[18]) = (s.form, s.kind);
            put(&mut t, 84, &8800u32.to_le_bytes());
            put(&mut t, 88, &4800u32.to_le_bytes());
            add(&t, b"\0\0");
        }
        add(&[127, 4, 0, 0], b"\0\0");
        b
    }
    #[test]
    fn speed_of_the_memory() {
        let empty = || Stick { size: 0, form: 2, kind: 2, can: 0, now: 0 };
        assert_eq!(ram(&board(3, &[DDR5, empty(), DDR5, empty()])), Some(Ram { basic: 4800, now: 4800, can: 6000 }));
        // The slowest of them sets the pace.
        assert_eq!(ram(&board(3, &[DDR5, Stick { can: 5600, ..DDR5 }])), Some(Ram { basic: 4800, now: 4800, can: 5600 }));
        assert_eq!(ram(&board(0x83, &[Stick { kind: 26, can: 3600, now: 2666, ..DDR5 }])), Some(Ram { basic: 2666, now: 2666, can: 3600 }));
        assert_eq!(ram(&board(3, &[Stick { can: 0xFFFF, now: 0xFFFF, ..DDR5 }])), Some(Ram { basic: 4800, now: 4800, can: 8800 }));
    }
    #[test]
    fn memory_nobody_can_set() {
        let none = [
            board(10, &[DDR5]),
            board(0x8A, &[DDR5]),
            // Soldered, or in the small sticks of laptops.
            board(3, &[Stick { form: 11, ..DDR5 }]),
            board(3, &[Stick { form: 13, ..DDR5 }]),
            board(3, &[Stick { kind: 35, ..DDR5 }]),
            // Older, unknown or mixed.
            board(3, &[Stick { kind: 24, ..DDR5 }]),
            board(3, &[Stick { now: 0, ..DDR5 }]),
            board(3, &[DDR5, Stick { kind: 26, ..DDR5 }]),
            board(3, &[]),
            vec![],
            vec![0; 400],
            board(3, &[DDR5])[..90].to_vec(),
        ];
        assert!(none.iter().all(|b| ram(b).is_none()));
    }

    #[test]
    fn the_highest_rate_of_a_screen() {
        let m = |w, hz| Mode { w, h: 1080, hz, interlaced: false };
        let all = [m(1920, 60), m(1920, 143), m(1920, 144), m(1280, 240), Mode { hz: 200, interlaced: true, ..m(1920, 0) }];
        assert_eq!(faster(m(1920, 60), &all), Some(144));
        assert_eq!((faster(m(1920, 143), &all), faster(m(1920, 144), &all)), (Some(143), Some(144)));
        assert_eq!((faster(m(1920, 59), &[m(1920, 60)]), faster(m(1920, 1), &all), faster(m(800, 60), &all)), (Some(59), None, None));
    }
    #[test]
    fn when_an_event_was() {
        let of = |t: &str| event_time(&format!("<Event><System><EventID>1001</EventID><TimeCreated SystemTime='{t}'/></System></Event>"));
        assert_eq!(of("2026-12-24T10:20:30.1234567Z"), Some(Date::new(2026, 12, 24).at(10 * 60 + 20) + 30));
        for bad in ["", "2026-13-24T10:20:30Z", "2026-02-30T10:20:30Z", "2026-12-24 10:20:30", "2026-12-24T25:20:30Z", "٢026-12-24T10:20:30Z", "+026-12-24T10:20:30"] {
            assert_eq!(of(bad), None, "{bad}");
        }
        assert_eq!(event_time("SystemTime="), None);
    }
}
