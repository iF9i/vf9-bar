//! What programs that read sensors share about the processor, and the short names of parts.
//!
//! Windows has no temperature of the processor for programs without a driver. HWiNFO and Core Temp have one, and hand out what they read in shared
//! memory. Any bytes may be in there, so nothing is taken for granted. The layouts are documented by both; reading them follows a proposal
//! for Smooth by yirock7 (fursonek/smooth#760).

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sensors {
    /// Celsius.
    pub temperature: Option<f32>,
    /// Turns per minute.
    pub fan: Option<u32>,
}

/// HWiNFO may know only the speed of the fan.
pub fn programs(hwinfo: Option<Sensors>, core_temp: impl FnOnce() -> Option<Sensors>) -> Sensors {
    let mut s = hwinfo.unwrap_or_default();
    s.temperature = s.temperature.or_else(|| core_temp()?.temperature);
    s
}

/// What a sensor says when it is not there is often 0 or 255.
pub fn celsius(v: f64) -> Option<f32> {
    (1.0..=125.0).contains(&v).then_some(v as f32)
}
fn from_fahrenheit(v: f64) -> f64 {
    (v - 32.0) / 1.8
}

fn word(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}
fn double(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}
/// The bytes of a text up to its end.
fn text(b: &[u8]) -> &[u8] {
    b.split(|c| *c == 0).next().unwrap_or_default()
}

/// How much of the beginning says where the rest is.
pub const HWINFO_HEAD: usize = 44;
const LARGEST: usize = 4 << 20;
/// HWiNFO writes down when it last looked. It can be told to look rarely, but not less often than this.
const STALE: u64 = 60;

/// A table in the memory of HWiNFO: where it starts and ends, and the size of a row.
fn table(b: &[u8], at: usize, least: usize) -> Option<(usize, usize, usize)> {
    let (start, row, rows) = (word(b, at)?, word(b, at + 4)?, word(b, at + 8)?);
    let end = start.checked_add(row.checked_mul(rows)?)?;
    (start >= HWINFO_HEAD && row >= least && end <= LARGEST).then_some((start, end, row))
}
fn tables(b: &[u8]) -> Option<[(usize, usize, usize); 2]> {
    if b.get(..4)? != b"HWiS" || word(b, 4)? != 2 {
        return None;
    }
    Some([table(b, 20, 264)?, table(b, 32, 316)?])
}
/// How many bytes there are to read, by the head of them.
pub fn hwinfo_size(head: &[u8]) -> Option<usize> {
    tables(head)?.iter().map(|t| t.1).max()
}
pub fn hwinfo(b: &[u8], now: i64) -> Option<Sensors> {
    let [devices, readings] = tables(b)?;
    let looked = i64::from_le_bytes(b.get(12..20)?.try_into().ok()?);
    if now.abs_diff(looked) > STALE {
        return None;
    }
    let devices: Vec<_> = b.get(devices.0..devices.1)?.chunks_exact(devices.2).collect();
    let (mut heat, mut fan) = (None::<(u8, f32)>, None);
    for r in b.get(readings.0..readings.1)?.chunks_exact(readings.2) {
        const TEMPERATURE: usize = 1;
        const FAN: usize = 3;
        let (name, v) = (text(&r[12..140]), double(r, 284)?);
        match word(r, 0)? {
            TEMPERATURE => {
                // The graphics card and the mainboard have temperatures with names of this kind too.
                if !devices.get(word(r, 4)?).is_some_and(|d| d[8..].starts_with(b"CPU")) {
                    continue;
                }
                let rank = match name {
                    b"CPU (Tctl/Tdie)" | b"CPU Package" | b"CPU (Tdie)" => 2,
                    b"CPU Die (average)" | b"Core Max" => 1,
                    _ => continue,
                };
                let v = if text(&r[268..284]).ends_with(b"F") { from_fahrenheit(v) } else { v };
                if let Some(t) = celsius(v).filter(|_| heat.is_none_or(|h| rank > h.0)) {
                    heat = Some((rank, t));
                }
            }
            // It hangs on the mainboard, whose sensors call it "CPU", "CPU1" or "CPU Fan".
            FAN if fan.is_none() && name.starts_with(b"CPU") && (1.0..20_000.0).contains(&v) => fan = Some(v.round() as u32),
            _ => {}
        }
    }
    let s = Sensors { temperature: heat.map(|h| h.1), fan };
    (s != Sensors::default()).then_some(s)
}

pub const CORE_TEMP_SIZE: usize = 2686;
/// Core Temp tells about each core; the hottest one counts.
pub fn core_temp(b: &[u8]) -> Option<Sensors> {
    let cores = word(b, 1536)?.checked_mul(word(b, 1540)?)?;
    let (fahrenheit, below_limit) = (*b.get(2684)? != 0, *b.get(2685)? != 0);
    if cores > 256 || below_limit {
        return None;
    }
    let all = b.get(1544..1544 + 4 * cores)?.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c) as f64);
    let hottest = all.filter_map(|v| celsius(if fahrenheit { from_fahrenheit(v) } else { v })).reduce(f32::max)?;
    Some(Sensors { temperature: Some(hottest), fan: None })
}

/// `AMD Ryzen 9 9950X3D 16-Core Processor` is `Ryzen 9 9950X3D` to those who own one.
pub fn short_name(full: &str) -> String {
    let plain = full.replace("(R)", " ").replace("(TM)", " ").replace("(tm)", " ");
    let words: Vec<&str> = plain.split_whitespace().collect();
    let model = words.iter().enumerate().take_while(|(_, w)| !matches!(**w, "CPU" | "Processor" | "@" | "with" | "w/") && !w.ends_with("-Core"));
    let own = |i: usize, w: &str| !matches!(w, "AMD" | "Intel" | "NVIDIA" | "Gen") && words.get(i + 1) != Some(&"Gen");
    let short: Vec<&str> = model.filter(|(i, w)| own(*i, w)).map(|(_, w)| *w).collect();
    if short.is_empty() {
        words.join(" ")
    } else {
        short.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(b: &mut [u8], at: usize, v: &[u8]) {
        b[at..at + v.len()].copy_from_slice(v);
    }
    fn number(b: &mut [u8], at: usize, n: u32) {
        put(b, at, &n.to_le_bytes());
    }
    const DEVICE: usize = 392;
    const READING: usize = 460;
    /// Readings of (kind, device, name, unit, value).
    fn shared(devices: &[&str], readings: &[(u32, u32, &str, &[u8], f64)]) -> Vec<u8> {
        let second = 48 + DEVICE * devices.len();
        let mut b = vec![0; second + READING * readings.len()];
        put(&mut b, 0, b"HWiS");
        put(&mut b, 12, &500i64.to_le_bytes());
        for (at, n) in [(4, 2), (20, 48), (24, DEVICE), (28, devices.len()), (32, second), (36, READING), (40, readings.len())] {
            number(&mut b, at, n as u32);
        }
        for (i, d) in devices.iter().enumerate() {
            put(&mut b, 48 + i * DEVICE + 8, d.as_bytes());
        }
        for (i, (kind, device, name, unit, v)) in readings.iter().enumerate() {
            let at = second + i * READING;
            number(&mut b, at, *kind);
            number(&mut b, at + 4, *device);
            put(&mut b, at + 12, name.as_bytes());
            put(&mut b, at + 268, unit);
            put(&mut b, at + 284, &v.to_le_bytes());
        }
        b
    }
    fn ryzen() -> Vec<u8> {
        shared(
            &["CPU [#0]: AMD Ryzen 9 9950X3D", "ASUS ROG (Nuvoton NCT6799D)", "GPU [#0]: NVIDIA GeForce RTX 4060"],
            &[
                (1, 2, "CPU Package", b"\xb0C", 99.0),
                (1, 0, "CPU Die (average)", b"\xb0C", 55.0),
                (1, 0, "CPU (Tctl/Tdie)", b"\xb0C", 61.625),
                (7, 0, "CPU Package", b"%", 12.0),
                (3, 1, "CPU_OPT", b"RPM", 0.0),
                (3, 1, "Chassis1", b"RPM", 700.0),
                (3, 1, "CPU", b"RPM", 1180.4),
            ],
        )
    }

    #[test]
    fn a_fan_does_not_hide_the_temperature() {
        let fan = shared(&["Board"], &[(3, 0, "CPU", b"RPM", 900.0)]);
        let other = || Some(Sensors { temperature: Some(57.0), fan: None });
        assert_eq!(programs(hwinfo(&fan, 500), other), Sensors { temperature: Some(57.0), fan: Some(900) });
        assert_eq!(programs(hwinfo(&ryzen(), 500), || panic!()).temperature, Some(61.625));
    }
    #[test]
    fn hwinfo_tells_the_processor_from_the_rest() {
        let b = ryzen();
        assert_eq!(hwinfo_size(&b[..HWINFO_HEAD]), Some(b.len()));
        assert_eq!(hwinfo(&b, 502), Some(Sensors { temperature: Some(61.625), fan: Some(1180) }));
        // It ended, or its time for sharing ran out.
        assert_eq!(hwinfo(&b, 900), None);
        let b = shared(&["CPU [#0]"], &[(1, 0, "CPU Package", b"\xb0F", 140.0)]);
        assert_eq!(hwinfo(&b, 500).unwrap().temperature.unwrap().round(), 60.0);
        let b = shared(&["CPU [#0]"], &[(1, 0, "CPU Package", b"\xb0C", 0.0)]);
        assert_eq!(hwinfo(&b, 500), None);
    }
    #[test]
    fn hwinfo_survives_any_bytes() {
        let whole = ryzen();
        for n in 0..whole.len() {
            assert_eq!(hwinfo(&whole[..n], 500), None);
        }
        for at in (0..HWINFO_HEAD).step_by(4) {
            for n in [0, 1, 43, 47, 5000, u32::MAX] {
                let mut b = whole.clone();
                number(&mut b, at, n);
                let _ = (hwinfo(&b, 500), hwinfo_size(&b));
            }
        }
        let far = shared(&["CPU [#0]"], &[(1, 7, "CPU Package", b"\xb0C", 50.0)]);
        assert_eq!(hwinfo(&far, 500), None);
    }
    #[test]
    fn core_temp_has_the_hottest_core() {
        let mut b = vec![0; CORE_TEMP_SIZE];
        assert_eq!(core_temp(&b), None);
        number(&mut b, 1536, 2);
        number(&mut b, 1540, 1);
        put(&mut b, 1544, &49f32.to_le_bytes());
        put(&mut b, 1548, &64f32.to_le_bytes());
        assert_eq!(core_temp(&b).unwrap().temperature, Some(64.0));
        b[2684] = 1;
        assert_eq!(core_temp(&b).unwrap().temperature.unwrap().round(), 18.0);
        // Degrees below the limit are not a temperature.
        b[2685] = 1;
        assert_eq!(core_temp(&b), None);
        b[2685] = 0;
        number(&mut b, 1536, u32::MAX);
        assert_eq!(core_temp(&b), None);
        assert_eq!(core_temp(&b[..2000]), None);
    }
    #[test]
    fn names_people_use() {
        for (full, short) in [
            ("AMD Ryzen 9 9950X3D 16-Core Processor          ", "Ryzen 9 9950X3D"),
            ("AMD Ryzen 7 7840U w/ Radeon 780M Graphics", "Ryzen 7 7840U"),
            ("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz", "Core i7-9700K"),
            ("12th Gen Intel(R) Core(TM) i5-12400F", "Core i5-12400F"),
            ("Intel(R) Core(TM) Ultra 7 265K", "Core Ultra 7 265K"),
            ("NVIDIA GeForce RTX 4060", "GeForce RTX 4060"),
            ("AMD Radeon(TM) Graphics", "Radeon Graphics"),
            ("Intel(R) UHD Graphics 770", "UHD Graphics 770"),
            ("Processor", "Processor"),
            ("", ""),
        ] {
            assert_eq!(short_name(full), short);
        }
    }
}
