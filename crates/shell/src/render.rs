//! Draws any view into a file, without touching the screen: `birdbar --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{BatteryShows, Config, Detail, Island, Warm};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Service, Trouble, Window, OTHERS};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [island] [en|pl|ru|…] [scale=1.5] [scroll=300] [wall=picture.jpg] [accent=#rrggbb]`
/// With an accent the picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(args.iter().find(|a| smooth_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        gfx.shared.set_locale(smooth_core::i18n::tag());
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let name = args.first().map_or("bar", |s| s.as_str());
        let scroll: f32 = val("scroll").and_then(|s| s.parse().ok()).unwrap_or(if name == "settings-bar" { 1050.0 } else { 0.0 });
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        st.cfg.bar.island = has("island");
        st.cfg.bar.start_squares = has("squares");
        crate::typeface::choose(&gfx, &st.cfg.look.font);
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && smooth_core::i18n::find(a).is_none() && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            let (w, h, px) = paint(&gfx, &st, &list, scale, scroll)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    if name.split('-').any(|w| w == "ai") {
        // Their apps lend the icons, if they are on this PC.
        for (id, name) in [("Claude_pzs8sxrjxfjjc!Claude", "Claude"), ("OpenAI.Codex_2p2nqsd0c76g0!App", "ChatGPT"), ("electron.app.Antigravity", "Antigravity")] {
            st.apps.push(os::apps::App { id: id.into(), name: name.into(), ..Default::default() });
        }
    }
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "bar-joined" | "widget-joined" | "widget-joined4" | "menu-join" | "settings-bar" => {
            use Island::*;
            let bar = &mut st.cfg.bar;
            bar.order = vec![Cpu, Gpu, Status, Pill, Apps, Memory, Disk, Network, ShowDesktop];
            bar.join(Cpu, Gpu);
            bar.join(Memory, Disk);
            bar.join(Memory, Network);
            match name {
                "bar-joined" => return Some(vec![]),
                "menu-join" => What::Menu(Menu::Join(Cpu)),
                "settings-bar" => What::Settings(Page::Bar),
                "widget-joined4" => {
                    bar.order.push(Ai);
                    bar.join(Memory, Ai);
                    What::Joined(Memory)
                }
                _ => What::Joined(Cpu),
            }
        }
        "bar-start" => {
            st.start_on = Some(1);
            return Some(vec![]);
        }
        "home" => What::Home,
        "lists" => What::Lists,
        "player-volume" => {
            st.music.volume.display = Some(39);
            What::Home
        }
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "playlists" | "playlist-queue" | "playlist-songs" | "playlist-folder" | "playlists-closed" | "playlists-wait" | "playlists-load" | "playlists-shut" | "playlists-silent" => {
            playlists(st, name);
            What::Home
        }
        // The value says which one the pill tells.
        "pc-alerts" | "pc-alerts-only" => {
            if name.ends_with("only") {
                st.notes.clear();
            }
            alarm(st);
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    st.track = None;
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "switcher" => What::Switcher,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("The download is not the published file").into()),
                _ => {}
            }
            What::Update
        }
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id, None) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" => {
            st.asked[Asked::Wifi as usize] = (name == "wifi-refreshing").then(Instant::now);
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        // What waits for its first data.
        "waits-wifi" => {
            st.net.networks.clear();
            What::Quick(Quick::Wifi)
        }
        "wifi-empty" => {
            st.net.networks.clear();
            st.net.scanned = true;
            What::Quick(Quick::Wifi)
        }
        "batteries-hidden" => {
            st.cfg.bar.hidden_batteries = st.batteries.all.iter().flatten().map(|d| d.id.clone()).collect();
            What::Widget(Island::Batteries)
        }
        "waits-bluetooth" => {
            st.net.devices.clear();
            What::Quick(Quick::Bluetooth)
        }
        "waits-weather" => {
            st.weather = None;
            What::Weather
        }
        "waits-memory" => {
            st.top.clear();
            What::Widget(Island::Memory)
        }
        "waits-ai" | "waits-ai-bar" | "waits-ai-joined" => {
            st.ai.accounts.clear();
            st.ai.readings.clear();
            Service::ALL.iter().for_each(|s| st.ai.readings.entry(*s).or_default().busy = true);
            st.batteries.all = None;
            st.cfg.bar.order.splice(0..0, [Island::Ai, Island::Batteries]);
            match name {
                "waits-ai" => What::Widget(Island::Ai),
                "waits-ai-bar" => return Some(vec![]),
                _ => {
                    st.cfg.bar.join(Island::Ai, Island::Batteries);
                    What::Joined(Island::Ai)
                }
            }
        }
        "waits-batteries" => {
            st.batteries.all = None;
            What::Widget(Island::Batteries)
        }
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "prayer" => What::Prayer,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "playlist-order" => What::Menu(Menu::PlaylistOrder),
        "song-order" => {
            playlists(st, name);
            What::Menu(Menu::SongOrder)
        }
        "menu-keyboard" => What::Menu(Menu::Keyboard),
        "menu-icon" => What::Menu(Menu::Icon),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-power" => What::Menu(Menu::Power),
        "menu-clear" => What::Menu(Menu::Clear),
        "menu-end" => What::Menu(Menu::EndProgram("Notes".into())),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "menu-reset" => What::Menu(Menu::UseReset),
        "bar-ai" | "bar-ai-names" | "bar-ai-rings" | "bar-ai-none" => {
            st.cfg.bar.order.insert(0, Island::Ai);
            st.cfg.ai.detail = match name {
                "bar-ai-names" => Detail::Names,
                "bar-ai-rings" => Detail::Rings,
                _ => Detail::Numbers,
            };
            if name == "bar-ai-none" {
                st.ai.accounts.clear();
            }
            return Some(vec![]);
        }
        "bar-batteries" | "bar-batteries-all" | "bar-batteries-none" | "bar-batteries-joined" => {
            st.cfg.bar.order.insert(0, Island::Batteries);
            match name {
                "bar-batteries-all" => st.cfg.bar.batteries = BatteryShows::All,
                "bar-batteries-none" => st.batteries.all = Some(vec![]),
                "bar-batteries-joined" => st.cfg.bar.join(Island::Memory, Island::Batteries),
                _ => {}
            }
            return Some(vec![]);
        }
        "batteries-joined" => {
            st.cfg.bar.order.insert(0, Island::Batteries);
            st.cfg.bar.join(Island::Memory, Island::Batteries);
            What::Joined(Island::Memory)
        }
        "batteries-settings" => {
            st.cfg.bar.order.insert(0, Island::Batteries);
            st.drafts.insert(Field::Settings, TextBox::new(tr("Batteries")));
            What::Settings(Page::Bar)
        }
        "batteries-none" => {
            st.batteries.all = Some(vec![]);
            What::Widget(Island::Batteries)
        }
        // As most people see it, short enough to fit without scrolling.
        "ai-plain" => {
            let known = &mut st.ai.readings;
            if let Some(codex) = known.get_mut(&Service::Codex) {
                (codex.plans[0].credits, codex.plans[0].spare) = (String::new(), 0);
            }
            if let Some(agy) = known.get_mut(&Service::Antigravity) {
                agy.plans.truncate(1);
            }
            st.cfg.ai.warm.remove("antigravity");
            st.ai.gather();
            What::Widget(Island::Ai)
        }
        "ai-none" => {
            st.ai.accounts.clear();
            st.ai.readings.clear();
            What::Widget(Island::Ai)
        }
        "ai-troubles" => {
            // A service that has stopped answering, and others that never did.
            st.ai.readings.get_mut(&Service::Claude)?.plans[0].seen -= 9000;
            for (s, t) in [(Service::Claude, Trouble::Unreadable), (Service::Codex, Trouble::SignedOut), (Service::Antigravity, Trouble::Missing)] {
                let r = st.ai.readings.entry(s).or_default();
                r.trouble = Some(t);
                if s != Service::Claude {
                    r.plans.clear();
                }
            }
            st.ai.gather();
            What::Widget(Island::Ai)
        }
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        "welcome3" => What::Welcome(3),
        _ => match name.split_once('-') {
            // `settings-find` with the word as its value.
            Some(("settings", p)) if p.starts_with("find") => {
                st.drafts.insert(Field::Settings, TextBox::new(p.split_once(':').map_or("", |v| v.1)));
                What::Settings(Page::General)
            }
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                if let Some(n) = mode.strip_prefix("alert").and_then(|n| n.parse::<usize>().ok()) {
                    alarm(st);
                    let w = views::pc_alerts::words(st, st.pc.list().nth(n)?);
                    let note = os::notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: w.title, body: w.fact, at: 0, face: None, link: None };
                    st.toast = Some(Toast { note, until: soon, to: To::PcAlerts });
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// A computer with everything wrong at once.
fn alarm(st: &mut State) {
    use smooth_core::hardware::{Heat, Ram};
    use smooth_core::pc_alerts::*;
    let day = Date::new(2026, 5, 12).at(12 * 60);
    let mut f = Found {
        drives: vec![Drive { id: "one".into(), letters: vec!['D'], heat: Some(Heat { now: 74.0, warning: Some(70.0) }), trouble: Some(4) }],
        system: Some(Space { letter: 'C', free: 41 << 30, total: 953 << 30 }),
        screens: vec![Screen { id: "1".into(), name: "Desk 27".into(), hz: 60, best: 360 }],
        memory: Some(Ram { basic: 4800, now: 4800, can: 6000 }),
        blue_screens: Some(Crashes { count: 3, last: day }),
        restart: Some(Restart::Waiting(day)),
        batteries: vec![],
    };
    for (scope, minutes) in [(Scope::All, 2900), (Scope::Heat, 2915)] {
        st.pc.look(scope, &f, day + minutes * 60);
        f.drives[0].trouble = None;
    }
    let low = Found { batteries: st.batteries.all.clone().unwrap_or_default(), ..Default::default() };
    st.pc.look(Scope::Batteries, &low, day);
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, s, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let list = |v: &[&str]| -> Vec<Note> { std::iter::once(Note::Head(v[0].into())).chain(v[1..].iter().map(|t| Note::Item((*t).into()))).collect() };
    let release = Release {
        version: if newer { Version(own.0, own.1 + 1, 0) } else { own },
        notes: list(&["New", "VF9 Bar tells when there is a new version, and one click brings it.", "Dates and timers can be written in Arabic."]),
        arabic: list(&["الجديد", "يخبرك VF9 Bar عند وجود إصدار جديد، وتحصل عليه بنقرة واحدة.", "يمكنك كتابة المواعيد والمؤقتات بالعربية."]),
        ..Default::default()
    };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32) {
    for i in (1..=if st.cfg.look.shadows { 14 } else { 0 }).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(if st.pal.dark { 0.018 } else { 0.007 }));
    }
    p.fill_gradient(r, radius, &[(0.0, st.pal.tint.0), (1.0, st.pal.tint.1)], false);
    p.stroke(r, radius, 1.0, st.pal.rim);
}

/// One view the way the compositor would show it, with its list so far down.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect, scroll: f32) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, s, s.r);
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y - scroll.min(h - r.h).max(0.0), r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32, scroll: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    // `width=3440` renders the bar of a wider screen.
    let wide: f32 = std::env::args().find_map(|a| a.strip_prefix("width=")?.parse().ok()).unwrap_or(1920.0);
    let mut ctx = Ctx { apps: 10, monitor: 1, w: wide, h: if wide > 1920.0 { 1440.0 } else { 1080.0 } };
    let (w, h) = match list.first() {
        // The island is at the other end of the screen.
        None => (wide, if st.cfg.bar.floats_home() { ctx.h } else { 130.0 }),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, st, r, views::radius(&what, r.h));
                    view(p, st, ctx, &what, r, 0.0);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::radius(x, r.h));
                view(p, st, ctx, x, r, scroll);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// Spotify, with what it would tell.
fn playlists(st: &mut State, view: &str) {
    use smooth_core::music::{Access, Item, Kind, Place, Song};
    let m = &mut st.music;
    m.open = view != "playlists-shut";
    m.access = if view == "playlists-closed" { Access::Closed } else { Access::Ready };
    let item = |n: usize, name: &str, kind, parent: &str| Item { uri: format!("spotify:playlist:{n}"), name: name.into(), kind, parent: parent.into(), cover: None };
    let all = [("Night drive", Kind::Playlist), ("Work", Kind::Folder), ("أغاني هادية", Kind::Playlist), ("Everything I liked this year and never sorted", Kind::Playlist)];
    m.library = all.iter().enumerate().map(|(n, (name, kind))| item(n, name, *kind, "")).collect();
    m.library.push(item(9, "Focus", Kind::Playlist, "spotify:playlist:1"));
    match view {
        "playlist-songs" | "playlist-queue" | "song-order" => {
            m.place = if view == "playlist-queue" { Place::Queue } else { Place::Playlist("spotify:playlist:0".into()) };
            let playing = st.track.as_ref().map_or(("", ""), |t| (t.title.as_str(), t.artist.as_str()));
            let songs =
                [("Paper Planets", "Ada and the Tides"), playing, ("طريق البحر", "نور"), ("Slow Train Home", "Winter Garden"), ("A File Without a Cover", "Nobody"), ("Second Sun", "Low Orbit")];
            let song = |(n, (name, artist)): (usize, &(&str, &str))| Song { uri: format!("spotify:track:{n}"), name: (*name).into(), artist: (*artist).into() };
            m.songs = Some(songs.iter().enumerate().map(song).collect());
            // A colour of its own for each, and the cover of the player for what is on.
            for (n, hue) in [(0, 0.58), (1, 0.0), (2, 0.47), (3, 0.75), (5, 0.93)] {
                let own = (0..96 * 96).flat_map(|i| {
                    let d = ((i % 96) as f32 / 96.0 - 0.6).hypot((i / 96) as f32 / 96.0 - 0.4);
                    let c = Color::from_hsl(hue * 360.0, 0.55, (0.62 - d * 0.5).max(0.12));
                    [c.b, c.g, c.r, 1.0].map(|v| (v * 255.0) as u8)
                });
                let picture = if n == 1 { st.cover.as_ref().map(|c| c.1.clone()) } else { Some(Bitmap::new(96, 96, own.collect())) };
                let url = format!("https://i.scdn.co/{n}");
                st.icons.borrow_mut().insert(format!("{}{url}", crate::icons::COVER), picture);
                m.covers.insert(format!("spotify:track:{n}"), url);
            }
        }
        "playlist-folder" => m.place = Place::Folder("spotify:playlist:1".into()),
        "playlists-wait" => m.place = Place::Queue,
        "playlists-load" => m.loading = true,
        _ => {}
    }
    if view == "playlists-silent" {
        st.track = None;
    } else if let Some(t) = &mut st.track {
        t.app = "Spotify.exe".into();
    }
}

/// AI accounts, with what they would tell.
fn limits(st: &mut State, utc: i64) {
    const HOUR: i64 = 3600;
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: if left > 0 { utc + left } else { 0 }, length };
    let plan = |s: Service, windows| s.plan(windows, utc - 60);
    let week = 7 * 24 * HOUR;
    let claude = Plan { plan: "Max 5x".into(), ..plan(Service::Claude, vec![win("", 58.0, 2 * HOUR, 5 * HOUR), win("", 34.0, 4 * 24 * HOUR, week), win("Fable", 81.0, 4 * 24 * HOUR, week)]) };
    let codex = Plan { plan: "Pro 5x".into(), credits: "120".into(), spare: 2, ..plan(Service::Codex, vec![win("", 97.0, 3 * 24 * HOUR + 5 * HOUR, week)]) };
    let agy = plan(Service::Antigravity, vec![win("", 0.0, 0, 5 * HOUR), win("", 12.0, 5 * 24 * HOUR, week)]);
    let others = Plan { id: OTHERS.into(), name: "Antigravity (Claude, GPT)".into(), ..plan(Service::Antigravity, vec![win("", 0.0, 0, 5 * HOUR), win("", 0.0, 0, week)]) };
    for (s, v) in [(Service::Claude, vec![claude]), (Service::Codex, vec![codex]), (Service::Antigravity, vec![agy, others])] {
        st.ai.readings.entry(s).or_default().take(Ok(v), utc - 60);
    }
    st.cfg.ai.warm = [("claude".to_string(), Warm::AfterReset), ("antigravity".to_string(), Warm::ByHand), (OTHERS.to_string(), Warm::AtTimes)].into();
    // Half past six, which goes with the clock of the pictures, unless that is over today.
    let evening = utc + 18 * HOUR + HOUR / 2 - os::util::local_now().rem_euclid(24 * HOUR);
    st.ai.next.insert("claude".into(), if evening > utc { evening } else { utc + 2 * HOUR + 60 });
    st.ai.gather();
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.groups.list = vec![
        smooth_core::config::Group { name: "Work".into(), apps: vec!["Notes".into(), "Terminal".into()], ..Default::default() },
        smooth_core::config::Group { name: "Play".into(), apps: vec!["Edge".into()], ..Default::default() },
    ];
    cfg.prayer.on = true;
    cfg.bar.order = vec![Island::Cpu, Island::Gpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Groups, Island::Disk, Island::ShowDesktop];
    cfg.weather.town = Some(Town { name: "Riyadh".into(), region: "Riyadh Region, Saudi Arabia".into(), lat: 24.6877, lon: 46.7219 });
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: "en", accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.praying = Praying::of(&st.cfg, st.now, 180);
    st.user = "Ada Nowak".into();
    st.monitors = 2;
    st.can_hibernate = true;
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    // A red dot, the plainest badge there is.
    let round = (0..1024i32).flat_map(|i| if (i % 32 * 2 - 31).pow(2) + (i / 32 * 2 - 31).pow(2) < 900 { [60, 60, 230, 255] } else { [0; 4] }).collect();
    st.badges.insert(61, Bitmap::new(32, 32, round));
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { id: String::new(), name: n.into(), kind: Default::default(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        scanning: false,
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        listed: false,
        scanned: false,
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    let keyboard = |id, short: &str, name: &str| os::layouts::Layout { id, short: short.into(), name: name.into() };
    st.keyboards = vec![keyboard(1, "ENG", "English (United Kingdom)"), keyboard(2, "POL", "Polish (Poland)")];
    st.keyboard = 1;
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    use smooth_core::batteries::{Device, Kind, Power};
    let battery = |name: &str, kind, level, power, asleep| Device { id: name.into(), name: name.into(), kind, level, power, asleep };
    st.batteries.all = Some(vec![
        battery("Headphones", Kind::Headset, 80, Power::Charging, false),
        battery("MX Keys S", Kind::Keyboard, 64, Power::Battery, true),
        battery("PRO X Superlight 2", Kind::Mouse, 12, Power::Battery, false),
    ]);
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy, heat: Option<f32>| os::stats::Disk {
        letter,
        label: label.into(),
        free: free * GB,
        total: total * GB,
        busy,
        heat: heat.map(|now| smooth_core::hardware::Heat { now, warning: Some(70.0) }),
    };
    let sensors = |temperature, fan| smooth_core::sensors::Sensors { temperature: Some(temperature), fan: Some(fan) };
    let processor = os::stats::Processor { name: "Ryzen 7 9800X3D".into(), mhz: Some(5240), sensors: sensors(62.0, 1180), source: os::sensors::Source::Program };
    let gpu = os::gpu::Gpu { name: "GeForce RTX 5070 Ti".into(), load: 0.63, used: 9 * GB + GB / 5, total: 16 * GB, temperature: Some(58.0), fan: Some(1450) };
    st.gpu = (0..60).map(|i| 0.55 + 0.2 * (i as f32 * 0.23).sin()).collect();
    st.stats = os::stats::Stats {
        cpu: 0.41,
        processor,
        gpu: Some(gpu),
        mem_used: 27 * GB,
        mem_total: 32 * GB,
        disks: vec![disk('C', "", 296, 953, 0.23, Some(47.0)), disk('D', "Games", 120, 1862, 0.04, Some(63.0)), disk('E', "Archive", 1290, 3725, 0.0, None)],
        down: 1.4e6,
        up: 9.2e4,
    };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    let top: Vec<_> = [("Paint", 0.12, 900), ("Explorer", 0.06, 420), ("Terminal", 0.02, 300), ("Notepad", 0.01, 210), ("Calculator", 0.01, 120), ("Settings", 0.0, 80)]
        .iter()
        .filter_map(|p| Some(os::stats::Process { exe: st.apps.iter().find(|a| a.name == p.0)?.id.clone(), load: p.1, memory: p.2 << 20 }))
        .collect();
    st.top = [os::stats::Top::Memory, os::stats::Top::Processor, os::stats::Top::Gpu].map(|by| (by, top.clone())).into();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30), timed: true }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    limits(&mut st, utc);
    st
}
