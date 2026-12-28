//! Print what the modules see. `cargo run -p smooth-platform --example probe -- wins apps`
use smooth_platform::*;
use std::time::Instant;
fn show<T: std::fmt::Debug>(what: &'static str) -> Post<T> {
    std::sync::Arc::new(move |v| println!("{what}: {v:?}"))
}
fn wait(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}
fn main() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    for a in std::env::args().skip(1) {
        let t = Instant::now();
        println!("== {a}");
        match a.as_str() {
            "sys" => {
                println!("{:?}", util::system_look());
                for m in util::monitors() {
                    println!("{m:?}");
                }
                println!("local-utc {} idle {} name set: {}", util::local_now() - util::now(), util::idle_seconds(), !util::user_name().is_empty());
            }
            "wins" => {
                let l = wins::Lister::default();
                for w in l.list() {
                    println!("{} [{}] {} min={} full={:?}", w.title.chars().take(24).collect::<String>(), w.aumid, w.exe, w.minimized, wins::fullscreen(w.hwnd));
                }
                let t = Instant::now();
                l.list();
                println!("second listing {:?}", t.elapsed());
            }
            "apps" => {
                let v = apps::installed();
                println!("{} apps, {:?}", v.len(), t.elapsed());
                for a in v.iter().step_by((v.len() / 12).max(1)) {
                    println!("{a:?}");
                }
                for a in v.iter().filter(|a| std::env::args().skip(2).any(|n| a.name.to_lowercase().contains(&n.to_lowercase()) || a.target.to_lowercase().contains(&n.to_lowercase()))) {
                    println!("asked for {a:?}");
                }
                println!("games: {:?}", apps::steam().iter().map(|a| &a.name).collect::<Vec<_>>());
                println!("pins: {:#?}", apps::taskbar_pins());
                println!("recent: {}", apps::recent(8).len());
            }
            "icons" => {
                for id in
                    apps::taskbar_pins().into_iter().map(|p| p.id).chain(apps::installed().into_iter().rev().take(std::env::var("ICONS").ok().and_then(|n| n.parse().ok()).unwrap_or(24)).map(|a| a.id))
                {
                    let t = Instant::now();
                    println!("{id}: {:?} {:?}", apps::icon(&id, 64), t.elapsed());
                }
            }
            "audio" => {
                let tx = audio::start(show("sound"));
                let _ = tx.send(audio::Cmd::Watch(true));
                audio::listen(String::new(), show("levels"));
                wait(700);
                audio::stop_listening();
            }
            "media" => {
                let _tx = media::start(show("track"), show("players"));
                wait(900);
            }
            "spotify" => {
                let tx = spotify::start(std::sync::Arc::new(|e| match e {
                    spotify::Event::Library(_, l) => println!("{} playlists and folders, {} with a cover", l.len(), l.iter().filter(|i| i.cover.is_some()).count()),
                    spotify::Event::Songs(_, s) => println!("songs: {:?}", s.map(|s| s.len())),
                    e => println!("{e:?}"),
                }));
                let _ = tx.send(spotify::Cmd::Look(1, false));
                let _ = tx.send(spotify::Cmd::Songs(1, smooth_core::music::Place::Queue, false));
                wait(5000);
                // The volume of Spotify itself, and of any other program named after it.
                for (n, app) in std::env::args().skip(2).enumerate() {
                    let _ = tx.send(spotify::Cmd::Volume(n as u64, app, n == 0, smooth_core::music::Adjustment::Read));
                    wait(700);
                }
            }
            "net" => {
                let tx = net::start(show("net"));
                let _ = tx.send(net::Cmd::Scan);
                let _ = tx.send(net::Cmd::Devices);
                wait(4000);
            }
            // The second look knows whom to ask.
            "batteries" => {
                let mut links = batteries::Links::default();
                for _ in 0..2 {
                    let t = Instant::now();
                    let all = batteries::look(&mut links);
                    println!("{:?} in {:?}", all.iter().map(|d| (&d.name, d.kind, d.level, d.power, d.asleep)).collect::<Vec<_>>(), t.elapsed());
                }
            }
            "power" => {
                println!("{:?} {:?}", power::battery(), power::mode());
                println!("{:?}", power::plans());
                let tx = power::brightness(show("screens"));
                let _ = tx.send(power::Cmd::Refresh);
                wait(2500);
            }
            "stats" => {
                let mut s = stats::Sampler::default();
                let ask = stats::Ask { disks: true, disk_activity: true, disk_heat: true, sensors: true, clock: true, gpu: true, top_memory: true, top_processor: true, top_gpu: true };
                s.sample(ask);
                s.tops(5, ask);
                wait(500);
                let t = Instant::now();
                println!("{:?} in {:?}", s.sample(ask), t.elapsed());
                let t = Instant::now();
                println!("{:#?} in {:?}", s.tops(4, ask), t.elapsed());
            }
            // No names, no letters of anything but drives, and nothing is judged for good: heat takes two looks, a restart a day.
            "checks" => {
                fn timed<T: std::fmt::Debug>(what: &str, f: impl Fn() -> T) {
                    let t = Instant::now();
                    let v = f();
                    println!("{what}: {v:?} in {:?}", t.elapsed());
                }
                timed("drives", || checks::drives(true));
                timed("heat alone", || checks::drives(false));
                timed("system drive", || checks::system().map(|s| format!("{} GB of {} GB free", s.free >> 30, s.total >> 30)));
                timed("screens", || checks::screens().iter().map(|s| (s.hz, s.best)).collect::<Vec<_>>());
                timed("memory", checks::memory);
                timed("blue screens", checks::blue_screens);
                timed("restart", checks::restart);
                let on = smooth_core::config::PcAlerts { restart: true, ..Default::default() };
                let (found, mut watch) = (checks::look(smooth_core::pc_alerts::Scope::All, &on), smooth_core::pc_alerts::Watch::default());
                watch.look(smooth_core::pc_alerts::Scope::All, &found, util::now());
                println!("would tell: {:?}", watch.list().map(|a| a.key.split('-').next().unwrap_or_default()).collect::<Vec<_>>());
            }
            "clip" => println!(
                "{}",
                match clipboard::read_changed(0, &mut 0) {
                    Some(clipboard::Clip::Text(t)) => format!("text, {} characters", t.chars().count()),
                    Some(clipboard::Clip::Files(f)) => format!("{} files", f.len()),
                    Some(clipboard::Clip::Image(p)) => format!("{p:?}"),
                    Some(clipboard::Clip::Png(b)) => format!("PNG, {} bytes", b.len()),
                    None => "nothing".into(),
                }
            ),
            "notes" => {
                let _tx = notify::start(std::sync::Arc::new(|e| match e {
                    notify::Event::Denied => println!("denied"),
                    notify::Event::All(v, new) => println!("{} notes from {:?}, new {new:?}", v.len(), v.iter().map(|n| &n.app).collect::<Vec<_>>()),
                }));
                wait(2500);
            }
            "files" => {
                for q in ["smooth", "zdj", "pdf"] {
                    let t = Instant::now();
                    let r = files::search(q, 8);
                    println!("{q}: {:?} in {:?}", r.map(|v| v.len()), t.elapsed());
                    let t = Instant::now();
                    println!("  elsewhere: {} in {:?}", files::elsewhere(q, 8).len(), t.elapsed());
                }
            }
            // An app id, then the files.
            "open" => {
                let v: Vec<String> = std::env::args().skip(2).collect();
                println!("{}", apps::open_files(&v[0], "", &v[1..]));
                break;
            }
            "tidy" => util::give_back(),
            // Time to look at the process from outside.
            "pause" => wait(4000),
            "tray" => {
                let (tx, rx) = std::sync::mpsc::channel();
                tray::start(std::sync::Arc::new(move |e| {
                    let _ = tx.send(e);
                }));
                wait(3000);
                tray::stop();
                let last = rx.try_iter().filter_map(|e| if let tray::Event::Icons(v) = e { Some(v) } else { None }).last().unwrap_or_default();
                for i in last {
                    let exe = util::process_path(tray::owner_pid(&i)).unwrap_or_default();
                    println!("{} uid={} hidden={} of windows={} picture={}", exe.rsplit('\\').next().unwrap_or(""), i.uid, i.hidden, i.of_windows(), i.image.is_some());
                }
            }
            "wall" => {
                let p = wallpaper::current(100, 100);
                if let wallpaper::Picture::File(f) = &p {
                    println!("{f}");
                }
                let mut x = wallpaper::pixels(&p, 320, 180);
                println!("accent {:?}", smooth_core::color::accent(&x.rgba()).map(|c| c.hex()));
                x.blur(8);
                println!("{} choices", wallpaper::choices(60).len());
            }
            "web" => println!("{:?}", web::get("https://api.open-meteo.com/v1/forecast?latitude=52&longitude=21&current=temperature_2m").map(|t| t.len())),
            "privacy" => {
                privacy::watch(show("in use"));
                wait(200);
            }
            // The services that are on this PC, or the ones named after it: percentages and times only.
            "ai" => {
                use smooth_core::usage::Service;
                let named: Vec<String> = std::env::args().skip(2).collect();
                let asked = Service::ALL.iter().copied().filter(|s| if named.is_empty() { ai::here(*s) } else { named.iter().any(|id| id == s.id()) });
                std::thread::scope(|scope| {
                    for s in asked {
                        scope.spawn(move || {
                            let r = ai::read(s);
                            let t = t.elapsed();
                            let Ok(all) = r else { return println!("{}: {:?} in {t:?}", s.name(), r.err()) };
                            println!("{} in {t:?}", s.name());
                            for p in all {
                                println!("  {} [{}] resets left {}", p.id, p.plan, p.spare);
                                for w in &p.windows {
                                    let left = if w.resets_at > 0 { smooth_core::date::span(w.resets_at - util::now()) } else { "-".into() };
                                    println!("    {:?} of {}: {:.1}% used, starts over in {left}", w.label, smooth_core::date::span(w.length), w.used);
                                }
                                println!("    a message now: {:?}", smooth_core::warmup::may(&p, None, util::now()));
                            }
                        });
                    }
                });
                break;
            }
            _ => println!("unknown"),
        }
        println!("   {:?}", t.elapsed());
    }
}
