//! Every parser gets damaged versions of what it expects. None may panic or run for long: what
//! they read comes from the network, from other programs and from people.
use smooth_core::date::Date;
use smooth_core::*;

/// Small and repeatable (xorshift).
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

fn damage(seed: &str, d: &mut Dice) -> String {
    const BITS: &[&str] = &["€", "ż", "😀", "\u{0}", "\u{301}", "-", "9999999999999999999", "\"", ":", ";", "=", ",", "\n", "", " ", "0", "{", "[", "(", "^", "e", "."];
    let mut c: Vec<char> = seed.chars().collect();
    for _ in 0..1 + d.roll(4) {
        let at = d.roll(c.len() + 1);
        match d.roll(4) {
            0 => c.truncate(at),
            1 if at < c.len() => drop(c.remove(at)),
            2 if at < c.len() => {
                let to = (at + d.roll(12)).min(c.len());
                let piece: Vec<char> = c[at..to].to_vec();
                c.splice(at..at, piece);
            }
            _ => drop(c.splice(at..at, BITS[d.roll(BITS.len())].chars())),
        }
    }
    c.into_iter().collect()
}

fn feed(seeds: &[&str], mut f: impl FnMut(&str)) {
    let mut d = Dice(0x9E37_79B9_7F4A_7C15);
    for s in seeds {
        f(s);
        for _ in 0..4000 {
            f(&damage(s, &mut d));
        }
    }
}

#[test]
fn calendars() {
    let (from, to) = (Date::new(2026, 12, 1), Date::new(2027, 2, 1));
    feed(
        &[
            "BEGIN:VEVENT\nUID:a\nSUMMARY:Stand\\, up\nDTSTART;TZID=Europe/Warsaw:20261130T093000\nDTEND:20261130T100000Z\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,-1FR;UNTIL=20270101\nEXDATE:20261225T093000\nEND:VEVENT",
            "BEGIN:VEVENT\nSUMMARY:x\nDTSTART;VALUE=DATE:19900315\nDURATION:P1DT2H\nRRULE:FREQ=MONTHLY;COUNT=400;BYDAY=2TU\nRECURRENCE-ID:20261223T093000\nEND:VEVENT",
            "BEGIN:VEVENT\nDTSTART:20260101\nRRULE:FREQ=DAILY\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20240229\nRRULE:FREQ=YEARLY\nEND:VEVENT",
            "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:A\nBEGIN:STANDARD\nDTSTART:16010101T020000\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\nEND:STANDARD\nBEGIN:DAYLIGHT\nDTSTART:19700308T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\nRDATE:20260308T020000\nEND:DAYLIGHT\nEND:VTIMEZONE\nBEGIN:VEVENT\nDTSTART;TZID=\"A\":20261130T093000\nRRULE:FREQ=WEEKLY;UNTIL=20270101T000000Z\nEND:VEVENT",
        ],
        |t| drop(ics::events(t, from, to, &|x| x + 3600)),
    );
}

#[test]
fn network_answers() {
    feed(&[r#"{"results":[{"name":"London","latitude":51.5,"longitude":-0.1,"country":"UK","admin1":"England"}]}"#], |t| drop(feeds::towns(t)));
    feed(
        &[
            r#"{"current":{"temperature_2m":1.5,"apparent_temperature":-2,"relative_humidity_2m":80,"wind_speed_10m":12,"weather_code":3,"is_day":1},"hourly":{"time":["2026-12-24T00:00"],"temperature_2m":[1],"weather_code":[61],"precipitation_probability":[40]},"daily":{"time":["2026-12-24"],"temperature_2m_min":[0],"temperature_2m_max":[4],"weather_code":[0]}}"#,
        ],
        |t| drop(feeds::weather(t)),
    );
    feed(&["\"libraryfolders\"\n{\n \"0\"\n {\n  \"path\"\t\t\"C:\\\\Games\"\n }\n}"], |t| assert!(feeds::vdf(t, "path").len() < 100));
}

#[test]
fn releases() {
    feed(
        &[
            r##"{"tag_name":"v0.3.0","html_url":"https://github.com/iF9i/vf9-bar/releases/tag/v0.3.0","body":"Hi\n## New\n- **a** [b](c) `d`\n  e","assets":[{"name":"VF9Bar-Setup.exe","size":3000000,"digest":"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","browser_download_url":"https://github.com/iF9i/vf9-bar/releases/download/v0.3.0/VF9Bar-Setup.exe"}]}"##,
        ],
        |t| drop(release::read(t)),
    );
}

#[test]
fn notifications() {
    feed(&[r#"<toast><visual><image placement="appLogoOverride" hint-crop="circle" src="file:///C%3A/a%C4%85.png"/></visual></toast>"#], |t| drop(smooth_core::toast::face(t)));
    feed(&[r#"<toast activationType="protocol" launch="ms-settings:a&amp;b"><visual/></toast>"#], |t| drop(smooth_core::toast::link(t)));
}

#[test]
fn ai_limits() {
    use usage::Plan;
    let same = |t: i64| t;
    let fine = |p: Option<Plan>| {
        for w in p.iter().flat_map(|p| &p.windows) {
            assert!((0.0..=100.0).contains(&w.used) && w.length >= 0 && w.resets_at >= 0, "{w:?}");
            let _ = (w.runs_out(1_798_400_000), w.gone(1_798_400_000), w.current(1_798_400_000));
        }
    };
    let claude = r#"{"result":"Current session: 44% used · 1h 59m of 5h · resets Dec 28, 3am (Europe/Warsaw)\nCurrent week (all models): 20% used · day 1 of 7 · resets Jan 3, 2027, 5am (Europe/Warsaw)\nCurrent week (Fable): 0% used"}"#;
    feed(&[claude], |t| fine(usage::claude(t, 1_798_400_000, &same, &same)));
    let codex = r#"{"id":2,"result":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":46,"windowDurationMins":300,"resetsAt":1798932384},"credits":{"hasCredits":true,"balance":"1.5"},"planType":"prolite"},"rateLimitResetCredits":{"availableCount":2}}}"#;
    feed(&[codex], |t| {
        fine(usage::codex(t, 1));
        let _ = (usage::codex_error(t), usage::codex_reset(t), usage::codex_cheap(t), usage::signed_out(t));
    });
    feed(&[r#"{"command":{"data":{"groups":[{"buckets":[{"id":"gemini-5h","window":"5h","remaining_fraction":0.5,"reset_time":"2026-12-27T21:21:21Z"}]}]}}}"#], |t| {
        usage::antigravity(t, 1).into_iter().for_each(|p| fine(Some(p)))
    });
    feed(&["gemini-helium-low\tGemini Helium (Low)\nclaude-sonnet-5-5-low\tx"], |t| {
        for m in [usage::antigravity_cheap(t, true), usage::antigravity_cheap(t, false)].into_iter().flatten() {
            assert!(!m.starts_with('-') && !m.contains(char::is_whitespace), "{m}");
        }
    });
    feed(&["8:00, 13:30", "٨:٣٠ ص، ١٢ م", "8am-11pm"], |t| {
        let _ = (warmup::times(t), warmup::hours(t));
    });
}

#[test]
fn typed_text() {
    let today = Date::new(2026, 12, 24);
    feed(&["Dentist at 3 pm tomorrow", "Dentysta jutro o 15:30", "Obiad w czwartek 12.00", "1h 30m"], |t| {
        let _ = (quickadd::parse(t, today, today), quickadd::duration(t));
    });
    feed(&["2*(3+4)^2/sqrt(2)", "15% of 80", "-2^-3^2", "1,234.5+1,00,000"], |t| drop((calc::eval(t, false).map(calc::show), calc::eval(t, true))));
    feed(&["yt lo fi", "github.com/x?a=b", "wiki Łódź"], |t| {
        let _ = (search::score(t, "Visual Studio Code"), search::score("code", t), search::shortcut(t), search::as_url(t), search::encode(t));
    });
    let text = toml_of(&config::Config::default());
    feed(&[&text], |t| {
        let c = config::Config::parse(t);
        assert!(c.bar.order.contains(&config::Island::Apps) && (0.3..=0.95).contains(&c.look.tint));
    });
}

fn toml_of(c: &config::Config) -> String {
    let p = std::env::temp_dir().join(format!("smooth-garbage-{}.toml", std::process::id()));
    c.save(&p).unwrap();
    let t = std::fs::read_to_string(&p).unwrap();
    let _ = std::fs::remove_file(p);
    t
}

#[test]
fn text_fields() {
    use edit::{Move, TextBox};
    let mut d = Dice(7);
    let mut t = TextBox::new("zażółć 😀 gęślą\u{301} jaźń");
    for _ in 0..20_000 {
        let m = [Move::Left, Move::Right, Move::WordLeft, Move::WordRight, Move::Start, Move::End][d.roll(6)];
        match d.roll(6) {
            0 => t.insert(["a", "", "😀\u{301}", "x y\nz", "ż"][d.roll(5)]),
            1 => t.delete(m),
            2 => t.place(d.roll(60), d.roll(2) == 0),
            3 => t.select_all(),
            _ => t.go(m, d.roll(2) == 0),
        }
        let (a, b) = t.selection();
        assert!(a <= b && b <= t.len());
        let _ = (t.selected(), t.before(b));
    }
}

#[test]
fn playlists() {
    feed(
        &[
            r#"{"root":{"uri":"spotify:user:me:rootlist"},"items":[{"uri":"spotify:user:me:folder:a","name":"Work","type":"folder","depth":1,"parent_uri":"spotify:user:me:rootlist"},{"uri":"spotify:playlist:2","name":"Focus","type":"playlist","depth":2}]}"#,
            r#"{"tracks":[{"uri":"spotify:track:1","name":"One","artists":["A",{"name":"B"}]}],"next_tracks":[{"uri":"spotify:track:1","name":"One","artist":"A"}],"running":true,"logged_in":true}"#,
            r#"{"entities":[{"uri":"spotify:playlist:1","image_url":"https://mosaic.scdn.co/640/ab"}]}"#,
        ],
        |t| {
            let all = music::library(t).unwrap_or_default();
            for i in &all {
                music::above(&all, &music::Place::Playlist(i.uri.clone()));
            }
            drop((music::access(t), music::songs(t), music::last_page(t, 1), music::queue(t), music::covers(t), music::playing(t), music::is_uri(t), music::is_cover(t)));
        },
    );
}
#[test]
fn answers_of_the_hardware() {
    let mut d = Dice(11);
    let mut heat = vec![0u8; 40];
    (heat[10], heat[12], heat[26]) = (70, 1, 47);
    let mut log = vec![0u8; 560];
    (log[8], log[24], log[29], log[49], log[50]) = (3, 40, 2, 0x44, 1);
    let mut board = vec![0u8; 8];
    for kind in [3u8, 17, 17, 127] {
        let mut t = vec![0u8; 92];
        (t[0], t[1], t[13], t[14], t[18]) = (kind, 92, 64, 9, 34);
        (t[22], t[33]) = (23, 19);
        board.extend(t);
        board.extend(b"text\0\0");
    }
    assert!(hardware::drive_heat(&heat).is_some() && hardware::nvme_trouble(&log).is_some() && hardware::ram(&board).is_some());
    for seed in [&heat, &log, &board] {
        for _ in 0..20_000 {
            let mut b = seed.clone();
            for _ in 0..1 + d.roll(6) {
                let at = d.roll(b.len());
                b[at] = [0, 1, 0x7F, 0x80, 0xFF, d.roll(256) as u8][d.roll(6)];
            }
            b.truncate(if d.roll(3) == 0 { d.roll(b.len() + 1) } else { b.len() });
            let _ = (hardware::drive_heat(&b), hardware::nvme_trouble(&b), hardware::predicts_failure(&b), hardware::ram(&b));
        }
    }
    feed(&["<Event><System><TimeCreated SystemTime='2026-12-24T10:20:30.1234567Z'/></System></Event>"], |t| {
        let _ = hardware::event_time(t);
    });
    feed(&[r#"{"known":{"space":{"weight":1,"told":1800000000,"dismissed":true}},"restart":1800000000}"#], |t| drop(serde_json::from_str::<pc_alerts::Watch>(t)));
}
