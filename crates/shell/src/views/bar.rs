//! The bar: the islands and the pill at rest.
use super::batteries;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_compose::Bitmap;
use std::rc::Rc;
use smooth_core::batteries::Power;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Island, Seat};
use smooth_core::date::{countdown, minutes};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// The sprite of the mark, among those of the apps.
pub const START: &str = "start:";
/// The line under what is in use.
const ON: f32 = 16.0;
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st) } else { H };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, super::radius(&What::Island(i), a.h), whole.1);
        s.alt = Act::Open(What::Menu(if i.joinable() { Menu::Join(i) } else { Menu::Bar }));
        let parts = st.cfg.bar.parts(&i);
        s.detail = parts.iter().map(|&part| detail(st, part)).collect::<Vec<_>>().join(", ");
        s.tip = match i {
            _ if parts.len() > 1 => None,
            // The bar shows one figure, pointing at it shows the rest.
            Island::Memory | Island::Disk | Island::Gpu | Island::Ai | Island::Batteries if !s.detail.is_empty() => Some(s.detail.clone()),
            // Without words on it, it says them when pointed at.
            Island::ShowDesktop => Some(s.label.clone()),
            _ => None,
        };
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => with_heat(st, percent(s.cpu), s.processor.sensors.temperature),
        Island::Gpu => match &s.gpu {
            Some(g) => format!("{}: {}", g.name, with_heat(st, percent(g.load), g.temperature)),
            None => tr("Not available").into(),
        },
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::ScreenTime => span(st.screen.total(st.today())),
        Island::Ai => on_bar(st).map(|(p, w)| format!("{} {}", p.name, limit(&st.cfg.ai, w.used))).collect::<Vec<_>>().join(", "),
        Island::Batteries => batteries::detail(batteries::shown(st)),
        _ => String::new(),
    }
}

fn with_heat(st: &State, load: String, t: Option<f32>) -> String {
    t.map_or(load.clone(), |t| format!("{load}, {}", degrees(st, t)))
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    if let Some(parts) = st.cfg.bar.group(i) {
        return Some((super::settings::names(parts), Act::Toggle(What::Joined(i))));
    }
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                let act = match t.to {
                    To::Sender => Act::NoteOpen(t.note.id),
                    To::Update => Act::Open(What::Update),
                    To::PcAlerts => Act::PcAlerts,
                };
                (format!("{}: {}. {}", t.note.app, t.note.title, t.note.body), act)
            }
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray | Island::Groups => None,
        _ => Some((super::settings::island_name(i).into(), Act::Toggle(What::Widget(i)))),
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&Plan, Window)> {
    let (now, ai) = (smooth_platform::util::now(), &st.cfg.ai);
    let all = st.ai.accounts.iter().zip(seats(ai, &st.ai.accounts)).filter(|x| x.1 == Seat::Bar);
    all.filter_map(move |(p, _)| Some((p, p.main(ai.number, now)?)))
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => tr("{} used").replace("{}", &p),
    }
}
/// The empty part next to a load. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// A figure stays quiet until there is something to worry about.
fn load_text(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v)
    } else {
        c.text
    }
}
/// Processors and graphics cards slow themselves down from about 95 degrees.
pub fn heat_text(c: &Palette, t: f32, calm: Color) -> Color {
    heat_against(c, t, 95.0, calm)
}
/// The same for something with a limit of its own.
pub fn heat_against(c: &Palette, t: f32, limit: f32, calm: Color) -> Color {
    if t >= limit {
        c.bad
    } else if t >= limit - 10.0 {
        c.warn
    } else {
        calm
    }
}
/// The last values on record, with nothing before them.
pub fn history(v: &std::collections::VecDeque<f32>, n: usize) -> Vec<f32> {
    let have = v.len().min(n);
    std::iter::repeat_n(0.0, n - have).chain(v.iter().skip(v.len() - have).copied()).collect()
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    if s.muted {
        g::MUTE
    } else {
        level_glyph((s.volume * 100.0) as u32)
    }
}
pub fn level_glyph(percent: u32) -> char {
    match percent {
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

/// One button for each group; nothing at all without any.
fn groups(f: &mut Flow, st: &State) {
    if st.cfg.groups.list.is_empty() {
        return;
    }
    let c = f.c;
    f.gap(5.0);
    for (n, g) in st.cfg.groups.list.iter().enumerate() {
        let w = f.sh.measure(&g.name, ty::BODY, 600, None).0.ceil() + 20.0;
        f.add(w, |ui, r| {
            let s = ui.spot(r.center(r.w - 2.0, 34.0), &g.name, round::SMALL, Act::OpenGroup(n));
            s.alt = Act::Open(What::Menu(Menu::Bar));
            s.tip = Some(g.apps.iter().map(|a| st.app_name(a)).collect::<Vec<_>>().join(", "));
            ui.center(&g.name, r, ty::BODY, 600, c.text);
        });
    }
    f.gap(5.0);
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, ty::SMALL, 600, ui.c.dim);
            let hidden = if ui.st.cfg.bar.floats_home() { Quick::Tray } else { Quick::Main };
            ui.spot(q, tr("In the background"), round::SMALL, Act::Open(What::Quick(hidden)));
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = st.today();
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Wallpaper => {
            f.gap(5.0);
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        Island::Tray => return tray(f, st, ctx),
        Island::Groups => return groups(f, st),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, round::SMALL, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            if let Some(w) = &st.weather {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), ty::BODY, 600, c.text);
                });
            }
            // With only one there is nothing to tell.
            if let Some(k) = st.keyboards.iter().find(|k| k.id == st.keyboard).filter(|_| st.cfg.bar.language && st.keyboards.len() > 1) {
                chunk(f, tr("Keyboard language"), k.name.clone(), Act::Open(What::Menu(Menu::Keyboard)), &mut |f| f.text(&k.short, ty::SMALL, 600, c.text));
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            // The island at the top has the quick settings, when there is one.
            let quick = |f: &mut Flow| {
                listening(f, st);
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&smooth_core::i18n::percent(b.percent), "88%", ty::SMALL, 400, c.dim);
                }
            };
            if !st.cfg.bar.floats_home() {
                chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut { quick });
            }
            // Not read out every second.
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            let (time, widest) = st.bar_clock();
            if let Some(p) = st.praying.as_ref().filter(|_| !st.cfg.bar.floats_home()) {
                let (i, left) = smooth_core::prayer::next(&p.times, p.tomorrow_fajr, minutes(st.now));
                let soon = left <= smooth_core::prayer::COUNTDOWN;
                let when = if soon { tr("in {} min").replace("{}", &left.to_string()) } else { st.clock((minutes(st.now) + left).rem_euclid(1440)) };
                chunk(f, tr("Prayer times"), format!("{} {when}", prayer_name(i)), Act::Toggle(What::Prayer), &mut |f| {
                    f.text(prayer_name(i), ty::BODY, 400, c.dim);
                    f.gap(6.0);
                    f.text(&when, ty::BODY, 600, if soon { c.accent } else { c.text });
                });
            }
            if !st.cfg.bar.floats_home() {
                chunk(f, tr("Home"), now, Act::Toggle(What::Home), &mut |f| {
                    f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), ty::BODY, 400, c.dim);
                    f.gap(7.0);
                    f.sized(&time, &widest, ty::BODY, 600, c.text);
                });
            }
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    let parts: Vec<_> = st.cfg.bar.parts(&i).iter().filter(|p| **p != Island::Batteries || !batteries::quiet(st)).collect();
    if parts.is_empty() {
        return;
    }
    f.gap(12.0);
    for (n, &&part) in parts.iter().enumerate() {
        if n > 0 {
            f.gap(8.0);
            f.add(1.0, |ui, r| ui.p.fill(r.inset(0.0, 10.0), 0.0, c.line));
            f.gap(8.0);
        }
        widget(f, st, part);
    }
    f.gap(12.0);
}

fn widget(f: &mut Flow, st: &State, i: Island) {
    let c = f.c;
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            f.icon(g::MEMORY, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", ty::BODY, 600, load_text(&c, v));
        }
        Island::Cpu | Island::Gpu => {
            let (load, heat, past) = if i == Island::Cpu {
                f.icon(g::CPU, 15.0, c.dim);
                (Some(st.stats.cpu), st.stats.processor.sensors.temperature, &st.cpu)
            } else {
                f.add(19.0, |ui, r| graphics_card(ui, r, c.dim));
                let gpu = st.stats.gpu.as_ref();
                (gpu.map(|g| g.load), gpu.and_then(|g| g.temperature), &st.gpu)
            };
            f.gap(7.0);
            let v = load.unwrap_or(0.0);
            f.sized(&load.map_or("–".into(), percent), "88%", ty::BODY, 600, load_text(&c, v));
            if let Some(t) = heat.filter(|_| st.cfg.bar.temperatures) {
                f.gap(6.0);
                f.sized(&degrees(st, t), "88°", ty::BODY, 400, heat_text(&c, t, c.dim));
            }
            f.gap(8.0);
            f.add(52.0, |ui, r| ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &history(past, 30), 1.6, load_color(&c, v), true));
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    f.icon(g::DISK, 15.0, c.dim);
                    f.gap(7.0);
                    f.text(&bytes(d.free), ty::BODY, 600, load_text(&c, v));
                    f.gap(5.0);
                    f.text(tr("free"), ty::SMALL, 400, c.dim);
                }
                DiskShows::Activity => {
                    f.icon(g::DISK, 15.0, c.dim);
                    f.gap(7.0);
                    f.sized(&percent(d.busy), "88%", ty::BODY, 600, load_text(&c, d.busy));
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), ty::BODY, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", ty::SMALL, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            let day = st.today();
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), ty::BODY, 600, c.text);
        }
        Island::Ai => {
            let cfg = &st.cfg.ai;
            let mut any = false;
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(28.0, |ui, r| {
                    ui.p.ring(r.cx(), r.cy(), 12.0, 2.2, shown, load_color(&c, v), load_track(&c, v));
                    if let Some(i) = st.ai_icon(&p.maker) {
                        ui.picture(&i, r.center(14.0, 14.0));
                    } else if cfg.detail != Detail::Names {
                        // One letter would be the same for Claude and Codex.
                        let first: String = p.name.chars().take(2).collect();
                        ui.center(&first, r, ty::CAPTION, 600, c.dim);
                    }
                });
                if cfg.detail == Detail::Rings {
                    continue;
                }
                f.gap(6.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, ty::SMALL, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", ty::BODY, 600, load_text(&c, v));
            }
            if !any && st.unheard().next().is_some() {
                f.add(28.0, |ui, r| ui.bone(r.center(24.0, 24.0)));
                f.gap(6.0);
                f.add(30.0, |ui, r| ui.bone(r.center(r.w, 10.0)));
            } else if !any {
                f.icon(g::BOLT, 15.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI usage"), ty::SMALL, 400, c.dim);
            }
        }
        Island::Batteries => {
            let all = batteries::shown(st);
            for (n, d) in all.iter().enumerate() {
                f.gap(if n > 0 { 12.0 } else { 0.0 });
                f.icon(batteries::glyph(d.kind), 15.0, c.dim);
                f.gap(6.0);
                f.add(batteries::LEVEL, |ui, r| batteries::meter(ui, r.center(r.w, 6.0), d));
                f.gap(7.0);
                if d.power == Power::Charging {
                    f.icon(g::BOLT, 11.0, c.good);
                    f.gap(3.0);
                }
                f.sized(&percent(batteries::level(d)), "88%", ty::BODY, 600, batteries::ink(&c, d));
            }
            if st.batteries.all.is_none() {
                f.icon(g::BATTERY[10], 17.0, c.dim);
                f.gap(7.0);
                f.add(batteries::LEVEL + 30.0, |ui, r| ui.bone(r.center(r.w, 10.0)));
            } else if all.is_empty() {
                f.icon(g::BATTERY[10], 17.0, c.dim);
                f.gap(7.0);
                f.text(tr("Batteries"), ty::SMALL, 400, c.dim);
            }
        }
        _ => {}
    }
}

/// The icon font of Windows has none: a card with two fans, and the strip it stands on.
fn graphics_card(ui: &Ui, r: Rect, col: Color) {
    let b = rect(r.cx() - 8.5, r.cy() - 6.0, 17.0, 10.5);
    ui.p.stroke(b, 2.2, 1.2, col);
    for x in [b.x + 5.1, b.right() - 5.1] {
        ui.p.stroke(rect(x - 2.3, b.cy() - 2.3, 4.6, 4.6), 2.3, 1.1, col);
    }
    ui.p.fill(rect(b.x + 2.5, b.bottom() + 0.9, 8.0, 1.3), 0.6, col);
}

/// The line under an app: `w` wide, near the edge of its place.
fn underline(key: &str, r: Rect, w: f32, col: Color) -> Sprite {
    Sprite { key: format!("dot:{key}"), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), badge: None, magnify: false }
}
/// What the Start button shows: the user's own picture first.
fn start_draw(own: Option<Rc<Bitmap>>, squares: bool, open: bool) -> Drawn {
    match own {
        Some(b) => Drawn::Icon(b, 1.0),
        None if squares => Drawn::Squares(open),
        None => Drawn::Mark(open),
    }
}
fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let icon = st.cfg.bar.icon_size;
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        let open = st.start_on == Some(ctx.monitor);
        let own = st.cfg.bar.icons.get(START).and_then(|p| st.icon(p));
        // The logo of the program is wide, and so drawn a little larger.
        let side = if own.is_some() || st.cfg.bar.start_squares { icon } else { (icon * 1.3).min(36.0) };
        let draw = start_draw(own, st.cfg.bar.start_squares, open);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(side, side), draw, badge: None, magnify: true });
        if open {
            ui.out.sprites.push(underline(START, r, ON, c.accent));
        }
        let s = ui.icon_spot(a, tr("Start"), round::SMALL, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), round::SMALL, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, badge: st.badge(t), magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    ON
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(underline(&t.id, r, w, col));
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.icon_spot(r.center(36.0, 32.0), tr("More apps"), round::SMALL, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).map(|c| c.for_glass(st.pal.dark)).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    match st.pill() {
        // The island has the time instead.
        Pill::Idle if st.cfg.bar.floats_home() => f.gap(18.0),
        Pill::Idle => {
            f.gap(18.0);
            f.icon(g::HOME, 16.0, c.dim);
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, r.h / 2.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, ty::BODY, 600, None).0.max(f.sh.measure(&t.artist, ty::CAPTION, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, ty::BODY, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
                let style = Ui::style(ty::BODY, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, ty::CAPTION, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), ty::HEAD, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), round::SMALL, picked),
                None if n.app == smooth_core::APP => logo(ui.p, c.text, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, ty::BODY, 600, None).0.max(f.sh.measure(&body, ty::SMALL, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), ty::BODY, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), ty::SMALL, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, ty::BODY, 600, None).0.max(f.sh.measure(sub, ty::CAPTION, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), ty::BODY, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), ty::CAPTION, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Live => {
            let Some((_, glyph, words)) = &st.live else { return };
            f.gap(18.0);
            f.icon(*glyph, 16.0, c.accent);
            f.gap(12.0);
            let w = f.sh.measure(words, ty::BODY, 600, None).0.min(260.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(words, r, ty::BODY, 600, c.text));
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", ty::BODY, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, ty::BODY, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, ty::BODY, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &span(min * 60)) } else { tr("now").to_string() }, ty::SMALL, 400, c.dim);
            f.gap(18.0);
        }
    }
    if st.cfg.bar.floats_home() && !matches!(st.pill(), Pill::Toast | Pill::Volume | Pill::Shot | Pill::Live) {
        island_tail(f, st);
    }
}

/// Who has the microphone or the camera.
fn listening(f: &mut Flow, st: &State) {
    let c = f.c;
    for (on, glyph, col) in [(&st.in_use.microphone, g::MIC, c.warn), (&st.in_use.camera, g::CAMERA, c.good)] {
        if !on.is_empty() {
            f.icon(glyph, 13.0, col);
            f.gap(7.0);
        }
    }
}

/// What the island says besides its news: a player next to the timer, who listens and the time. At rest the next prayer
/// stands apart, on the other side.
fn island_tail(f: &mut Flow, st: &State) {
    let c = f.c;
    let idle = st.pill() == Pill::Idle;
    if let Some(t) = st.track.as_ref().filter(|t| t.playing && st.pill() == Pill::Timer) {
        f.add(24.0, |ui, r| {
            let r = r.center(24.0, 24.0);
            match &st.cover {
                Some(k) => ui.p.image(&k.1, r, r.h / 2.0, 1.0),
                None => ui.picture(&IconRef::App(t.app.clone()), r),
            }
        });
        f.gap(10.0);
    }
    listening(f, st);
    if !idle {
        f.add(1.0, |ui, r| ui.p.fill(r.inset(0.0, 12.0), 0.0, c.line));
        f.gap(12.0);
    }
    if idle && st.cfg.bar.island_date {
        let day = st.today();
        f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), ty::BODY, 400, c.dim);
        f.gap(10.0);
    }
    let (time, widest) = st.bar_clock();
    f.sized(&time, &widest, ty::BODY, 600, c.text);
    if let Some(b) = st.battery.as_ref().filter(|_| idle && st.cfg.bar.island_battery) {
        f.gap(12.0);
        f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
        f.gap(3.0);
        f.sized(&smooth_core::i18n::percent(b.percent), "88%", ty::SMALL, 400, c.dim);
    }
    if let Some(p) = st.praying.as_ref().filter(|_| idle && st.cfg.bar.island_prayer) {
        let (i, left) = smooth_core::prayer::next(&p.times, p.tomorrow_fajr, minutes(st.now));
        let soon = left <= smooth_core::prayer::COUNTDOWN;
        let when = if soon { tr("in {} min").replace("{}", &left.to_string()) } else { st.clock((minutes(st.now) + left).rem_euclid(1440)) };
        f.gap(52.0);
        f.text(prayer_name(i), ty::BODY, 400, c.dim);
        f.gap(6.0);
        f.text(&when, ty::BODY, 600, if soon { c.accent } else { c.text });
    }
    f.gap(18.0);
}

#[cfg(test)]
mod tests {
    #[test]
    fn start_shows_squares_only_when_asked_and_a_picture_wins() {
        use super::*;
        assert!(start_draw(None, false, true) == Drawn::Mark(true));
        assert!(start_draw(None, true, false) == Drawn::Squares(false));
        let own = Bitmap::new(1, 1, vec![255; 4]);
        assert!(start_draw(Some(own.clone()), true, false) == Drawn::Icon(own, 1.0));
    }
    #[test]
    fn light_glass_adjusts_the_cover_but_not_the_fallback_twice() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: false, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.pal = Palette::new(false, st.accent, 0.6);
        let cover = smooth_core::color::rgb(0xffcc99);
        let pixels = smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] };
        st.cover = Some((std::sync::Arc::new(pixels), smooth_compose::Bitmap::new(1, 1, vec![255; 4]), Some(cover)));
        st.cfg.look.album_colour = true;
        assert_eq!(music_color(&st), Palette::new(false, cover, 0.6).accent);
        assert!(music_color(&st).contrast(Color::WHITE) >= 4.5);
        st.cfg.look.album_colour = false;
        assert_eq!(music_color(&st), st.pal.accent);
    }

    #[test]
    fn a_group_names_and_opens_all_its_parts() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.join(Island::Cpu, Island::Memory);
        let (name, act) = whole(&st, Island::Cpu).unwrap();
        assert_eq!(name, format!("{} + {}", tr("Processor"), tr("Memory")));
        assert!(matches!(act, Act::Toggle(What::Joined(Island::Cpu))));
        st.cfg.bar.split(Island::Cpu);
        assert!(matches!(whole(&st, Island::Cpu), Some((_, Act::Toggle(What::Widget(Island::Cpu))))));
    }

    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }
}
