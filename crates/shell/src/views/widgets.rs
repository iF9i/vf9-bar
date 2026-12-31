//! The panels that open above the smaller islands.
use super::bar::*;
use super::{batteries, prayers};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Count, Island, Showing};
use smooth_core::date::Date;
use smooth_core::feeds::air_level;
use smooth_core::i18n::{capital, pair, plural, span, tr, weekday, weekday_short};
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::sensors::Source;
use smooth_platform::stats::{By, Gpu};
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const HARDWARE_WIDTH: f32 = 432.0;
const TOP: usize = 6;
const APP_WIDTH: f32 = 108.0;
const HEADING: f32 = 24.0 + GAP;
const TRANSPORT: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

/// How many windows of an app stand next to each other: not so many that they cover the icon at an upright bar.
fn abreast(st: &State, ctx: Ctx) -> usize {
    if st.cfg.bar.edge.upright() {
        (((ctx.w - crate::layout::strip(st) - 36.0) / 236.0) as usize).clamp(1, 4)
    } else {
        4
    }
}

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Joined(i) => (HARDWARE_WIDTH, (joined_height(st, *i, ctx.monitor) + 2.0 * PAD).min(max)),
        What::Weather => (456.0, WEATHER + forecast(st, max) as f32 * FORECAST),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let most = abreast(st, ctx);
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (n.min(most) as f32 * 236.0 + 20.0, (n.div_ceil(most) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Batteries => (400.0, (PAD * 2.0 + HEADING + batteries::height(st)).min(max)),
            Island::Cpu => (HARDWARE_WIDTH, (PAD * 2.0 + HEADING + 90.0 + FACTS + GAP + 34.0 + TOP as f32 * 38.0).min(max)),
            Island::Memory => (384.0, (PAD * 2.0 + HEADING + 90.0 + 34.0 + TOP as f32 * 38.0).min(max)),
            Island::Gpu if st.stats.gpus.is_empty() => (372.0, (PAD * 2.0 + HEADING + 150.0).min(max)),
            Island::Gpu => (
                372.0,
                (PAD * 2.0
                    + HEADING
                    + 90.0
                    + card_height(st.stats.gpus.first())
                    + GAP
                    + if st.stats.gpus.len() > 1 { GAP } else { 0.0 }
                    + st.stats.gpus.len().saturating_sub(1) as f32 * LINE
                    + 34.0
                    + TOP as f32 * 38.0)
                    .min(max),
            ),
            Island::Network => (340.0, PAD * 2.0 + HEADING + 148.0 + 66.0),
            Island::Disk => (HARDWARE_WIDTH, (PAD * 2.0 + HEADING + disk_height(st) + 40.0).min(max)),
            Island::Ai => (432.0, (PAD * 2.0 + HEADING + if plans(st).next().is_none() && pending(st).next().is_none() { 210.0 } else { plans_height(st) }).min(max)),
            Island::Github => (400.0, 260.0),
            Island::Prayers => (340.0, PAD * 2.0 + HEADING + prayers::height(st)),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Tray => super::quick::tray_size(st, ctx),
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * APP_WIDTH + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

// The pin is taller than the heading. Keep both ends of the scrolling body clear.
const AIR: f32 = 4.0;
const SECTION_GAP: f32 = 18.0;
fn section_height(st: &State, i: Island) -> f32 {
    HEADING
        + match i {
            Island::Memory => 80.0,
            Island::Gpu if st.stats.gpus.is_empty() => 40.0,
            Island::Cpu | Island::Gpu => 90.0 + FACTS,
            Island::Batteries => batteries::part_height(st),
            Island::Network => 214.0,
            Island::Disk => disk_height(st),
            Island::Ai => ACCOUNT * (plans(st).count() + pending(st).count()).max(1) as f32,
            Island::ScreenTime => 36.0,
            Island::Prayers => prayers::PART,
            _ => 0.0,
        }
}
fn joined_height(st: &State, i: Island, monitor: isize) -> f32 {
    let parts = st.parts_on(i, monitor);
    if parts.is_empty() {
        // A pin can move to a screen where every part is hidden. Keep the unpin button in reach.
        return HEADING;
    }
    parts.iter().map(|p| section_height(st, *p)).sum::<f32>() + (parts.len() - 1) as f32 * SECTION_GAP
}
fn back(ui: &mut Ui, h: &mut Rect, i: Island) {
    if let Some(parts) = ui.st.cfg.bar.group(i) {
        ui.icon_button(h.cut_left(34.0).center(30.0, 30.0), g::BACK, tr("Back"), Act::Open(What::Joined(parts[0])));
    }
}

fn widget_heading(ui: &mut Ui, a: &mut Rect, i: Island, right: &str, compact: bool) {
    let mut h = a.cut_top(24.0);
    a.cut_top(GAP);
    let st = ui.st;
    let waiting = i == Island::Ai && st.ai.refreshing || i == Island::Batteries && st.batteries.answered < st.batteries.wished;
    if !compact {
        back(ui, &mut h, i);
        if i.meter() {
            ui.head_button(&mut h, g::SPEED, tr("Task Manager"), Act::Url(smooth_platform::util::system("taskmgr.exe")));
        }
        if matches!(i, Island::Ai | Island::Batteries | Island::Prayers) {
            ui.head_button(&mut h, g::SETTINGS, tr("Settings"), if i == Island::Ai { Act::Open(What::Settings(Page::Ai)) } else { Act::SettingsOf(i) });
        }
        if matches!(i, Island::Ai | Island::Batteries) {
            let refresh = if i == Island::Ai { Act::AiRefresh } else { Act::BatteryRefresh };
            if waiting {
                let r = h.cut_right(28.0);
                h.cut_right(GAP);
                ui.bone(r.center(16.0, 16.0));
                ui.say(r, tr("Refreshing…").into());
            } else {
                ui.head_button(&mut h, g::REFRESH, tr("Refresh"), refresh);
            }
        }
    }
    let name = super::settings::island_name(i);

    let pin = !compact || st.parts_on(i, ui.ctx.monitor).first() == Some(&i);
    title(ui, h, &What::Widget(i), name, right, pin);
}

pub(super) fn title(ui: &mut Ui, mut h: Rect, w: &What, name: &str, right: &str, pin: bool) {
    if pin {
        ui.pin(&mut h, w);
    }
    let profile = *w == What::Widget(Island::Github);
    let w = (ui.p.measure(right, ty::SMALL, 400) + 4.0).min((h.w - ui.p.measure(name, ty::HEAD, 600) - GAP).max(0.0));
    let sub = h.cut_right(w);
    if profile && !right.is_empty() {
        ui.spot(sub, tr("Open profile"), 8.0, Act::Url(format!("https://github.com/{right}")));
    }
    ui.right(right, sub, ty::SMALL, 400, ui.c.dim);
    ui.text(name, h, ty::HEAD, 600, ui.c.text);
    ui.say(h, if right.is_empty() { name.into() } else { pair(name, right) });
}
pub fn draw(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Joined(i) => {
            ui.out.body = Some((a.inset(0.0, -AIR), joined_height(st, *i, ui.ctx.monitor) + 2.0 * AIR));
            return;
        }
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(Island::Tray) => return super::quick::tray_panel(ui),
        What::Widget(i) => *i,
        _ => return,
    };
    widget(ui, a, i, false);
}
fn widget(ui: &mut Ui, mut a: Rect, i: Island, compact: bool) {
    let (st, c) = (ui.st, ui.c);
    let heading = |ui: &mut Ui, a: &mut Rect, right: &str| widget_heading(ui, a, i, right, compact);
    match i {
        Island::Memory => {
            let s = &st.stats;
            heading(ui, &mut a, &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, part(s.mem_used, s.mem_total), tr("in use"));
            if !compact {
                top(ui, a, By::Memory);
            }
        }
        Island::Batteries => {
            heading(ui, &mut a, "");
            if compact {
                batteries::part(ui, a);
            } else {
                batteries::panel(ui, a);
            }
        }
        Island::Cpu => {
            let p = &st.stats.processor;
            let up = if st.stats.uptime > 0 { tr("Up for {}").replace("{}", &span(st.stats.uptime)) } else { String::new() };
            heading(ui, &mut a, &p.name);
            lately(ui, &mut a, st.stats.cpu, &st.cpu, &up);
            let mut r = a.cut_top(FACTS);
            a.cut_top(GAP);
            let clock = p.mhz.map_or("–".into(), |m| {
                let s = format!("{:.2}", m as f32 / 1000.0);
                smooth_core::i18n::together(format!("{} {}", if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }, tr("GHz")))
            });
            let ask = match p.source {
                _ if compact || p.sensors.temperature.is_some() => None,
                Source::NotSetUp => Some((tr("Show temperature"), 600, c.accent)),
                Source::Outdated => Some((tr("Update the helper"), 600, c.accent)),
                Source::Trouble(_) => Some((tr("Not available"), 400, c.text)),
                _ => None,
            };
            if let Some((ask, weight, ink)) = ask {
                fact(ui, r.cut_left(112.0), tr("Clock speed"), &clock, c.text);
                r.cut_left(GAP);
                ui.card(r);
                let q = r.inset(12.0, 9.0);
                ui.text(tr("Temperature"), rect(q.x, q.y, q.w, 18.0), ty::SMALL, 400, c.dim);
                ui.text(ask, rect(q.x, q.y + 19.0, q.w, 18.0), ty::SMALL, weight, ink);
                ui.spot(r, tr("Temperature"), round::CARD, Act::Open(What::Thermometer)).detail = ask.into();
            } else {
                // On its way.
                let none = || (tr("Temperature"), "–".into(), c.text);
                facts(ui, r, &[heat(st, &c, p.sensors.temperature).or_else(|| Some(none())), Some((tr("Clock speed"), clock, c.text)), fan(&c, p.sensors.fan)]);
            }
            if !compact {
                top(ui, a, By::Cpu);
            }
        }
        Island::Gpu => {
            heading(ui, &mut a, "");
            let Some((g, others)) = st.stats.gpus.split_first() else {
                if compact {
                    return ui.center(tr("No graphics card found"), a, ty::BODY, 400, c.dim);
                }
                if !st.stats.gpus_read && !st.unavailable(i) {
                    ui.waits(a);
                    return ui.bones(a, 24.0, 2, 0);
                }
                return ui.empty(a, g::INFO, tr("No graphics card found"), "");
            };
            lately(ui, &mut a, g.load, st.gpu.of(g.id), "");
            if compact {
                facts(ui, a.cut_top(FACTS), &[Some((tr("Video memory"), bytes(g.used), c.text)), heat(st, &c, g.celsius), fan(&c, g.fan)]);
                return;
            }
            let r = a.cut_top(card_height(Some(g)));
            card(ui, r, g);
            a.cut_top(GAP);
            for g in others {
                let mut r = a.cut_top(LINE);
                ui.right(&percent(g.load), r.cut_right(48.0).offset(-14.0, 0.0), ty::SMALL, 600, c.dim);
                ui.text(&g.name, r.inset(14.0, 0.0), ty::SMALL, 400, c.dim);
            }
            if !others.is_empty() {
                a.cut_top(GAP);
            }
            top(ui, a, By::Gpu);
        }
        Island::Network => {
            let bar = &st.cfg.bar;
            let name = if bar.adapter.is_empty() { &st.net.name } else { &st.stats.adapter };
            heading(ui, &mut a, if name.is_empty() { tr("Not connected") } else { name });
            let r = a.cut_top(138.0);
            a.cut_top(GAP);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(bar, peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), ty::CAPTION, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, GAP).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), ty::SMALL, 400, c.dim);
                ui.text(&speed(bar, v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), ty::HEAD, 600, c.text);
            }
        }
        Island::Disk => {
            heading(ui, &mut a, "");
            if compact {
                return disks(ui, a, true);
            }
            let foot = a.cut_bottom(40.0);
            ui.out.body = Some((a, disk_height(st)));
            a = foot;
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai if compact => {
            heading(ui, &mut a, "");
            if plans(st).next().is_none() && pending(st).next().is_none() {
                if !st.limits_read {
                    ui.waits(a);
                    return ui.bones(a, 24.0, 1, 0);
                }
                return ui.center(tr("No numbers yet"), a, ty::BODY, 400, c.dim);
            }
            for (name, note) in pending(st) {
                let mut r = a.cut_top(ACCOUNT);
                ui.text(name, r.cut_left(116.0), ty::BODY, 600, c.text);
                if note.is_some() {
                    ui.right(tr("Not available"), r, ty::SMALL, 400, c.dim);
                } else {
                    ui.waits(r);
                    ui.bone(r.cut_right(74.0).center(74.0, 8.0));
                }
            }
            for p in plans(st) {
                let mut r = a.cut_top(ACCOUNT);
                let ring = r.cut_left(36.0);
                if let Some(w) = p.main(st.cfg.ai.number, utc(st)) {
                    let v = w.used / 100.0;
                    ui.p.ring(ring.cx(), ring.cy(), 12.0, 2.2, st.cfg.ai.shown(v), load_color(&c, v), load_track(&c, v));
                    let value = limit(&st.cfg.ai, w.used);
                    ui.right(&value, r.cut_right(94.0), ty::BODY, 600, c.text);
                } else {
                    ui.right(tr("Not available"), r.cut_right(112.0), ty::SMALL, 400, c.dim);
                }
                account_name(ui, p, r.inset(6.0, 0.0), 13.0);
            }
        }
        Island::Prayers => {
            heading(ui, &mut a, st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str()));
            if compact {
                prayers::part(ui, a);
            } else {
                prayers::panel(ui, a);
            }
        }
        Island::ScreenTime if compact => {
            heading(ui, &mut a, tr("Today"));
            ui.text(&span(st.screen.total(st.today())), a, 22.0, 600, c.text);
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            heading(ui, &mut a, "");
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(GAP);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let n = st.tasks_on(ui.ctx.monitor).len().saturating_sub(ui.ctx.apps);
            ui.out.body = Some((ui.p.area().inset(12.0, 12.0), n.div_ceil(5) as f32 * 86.0));
        }
        _ => {}
    }
}

/// The apps there was no room for on the bar.
fn more_apps(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let tasks = st.tasks_on(ui.ctx.monitor);
    let mut a = ui.p.area();
    for row in tasks[ui.ctx.apps.min(tasks.len())..].chunks(5) {
        let mut line = a.cut_top(86.0);
        for t in row {
            let r = line.cut_left(APP_WIDTH).inset(2.0, 2.0);
            let AppButton { name, act, menu, .. } = button(st, t);
            ui.spot(r, &name, 14.0, act).alt = menu;
            let icon = rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0);
            ui.picture(&IconRef::App(t.id.clone()), icon);
            if let Some(b) = st.badge(t) {
                b.draw(ui.p, b.place(icon));
            }
            ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), ty::CAPTION, 400, c.text);
            if !t.windows.is_empty() {
                let col = if st.alert(t) { c.warn } else { c.accent };
                ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
            }
        }
    }
}

/// The place of the graphics card that is shown.
fn has_sensors(g: &Gpu) -> bool {
    g.celsius.is_some() || g.fan.is_some()
}
fn card_height(g: Option<&Gpu>) -> f32 {
    if g.is_some_and(has_sensors) {
        106.0
    } else {
        84.0
    }
}
fn card(ui: &mut Ui, r: Rect, g: &Gpu) {
    let c = ui.c;
    ui.card(r);
    let mut q = r.inset(14.0, 10.0);
    let mut t = q.cut_top(20.0);
    ui.text(&g.name, t, ty::BODY, 600, c.text);
    if has_sensors(g) {
        t = q.cut_top(22.0);
        if let Some(v) = g.celsius {
            ui.text(&temperature(ui.st, v), t.cut_left(90.0), ty::BODY, 600, heat_text(&c, v, c.text));
        }
        if let Some((label, value, _)) = fan(&c, g.fan) {
            ui.right(&format!("{label}  {value}"), t, ty::SMALL, 400, c.dim);
        }
    }
    t = q.cut_top(20.0);
    ui.right(&format!("{} / {}", bytes(g.used), bytes(g.total)), t.cut_right(150.0), ty::SMALL, 400, c.dim);
    ui.text(tr("Video memory"), t, ty::SMALL, 400, c.dim);
    level(ui, rect(q.x, q.y + 5.0, q.w, 7.0), part(g.used, g.total));
}
const FACTS: f32 = 56.0;
const FACT_PAD: f32 = 12.0;
type Fact = (&'static str, String, Color);
fn heat(st: &State, c: &Palette, t: Option<f32>) -> Option<Fact> {
    t.map(|t| (tr("Temperature"), temperature(st, t), heat_text(c, t, c.text)))
}
fn fan(c: &Palette, rpm: Option<u32>) -> Option<Fact> {
    // Many fans stand still until it gets warm.
    rpm.map(|n| (tr("Fan"), if n == 0 { tr("Off").into() } else { format!("{n} {}", tr("rpm")) }, c.text))
}
/// What is known, side by side. Each gets the room its words need, and the same share of the rest.
fn facts(ui: &mut Ui, mut r: Rect, all: &[Option<(&str, String, Color)>]) {
    let known: Vec<_> = all.iter().flatten().collect();
    let need: Vec<f32> = known.iter().map(|f| ui.p.measure(f.0, ty::SMALL, 400).max(ui.p.measure(&f.1, ty::HEAD, 600)).ceil() + 2.0 * FACT_PAD + 1.0).collect();
    let n = known.len().max(1) as f32;
    let share = (r.w - need.iter().sum::<f32>() - GAP * (n - 1.0)) / n;
    // Where it is tight the margins give way, not the words.
    let pad = (FACT_PAD + share.min(0.0) / 2.0).max(4.0);
    for ((label, value, col), w) in known.iter().zip(&need) {
        padded_fact(ui, r.cut_left(w + share), pad, label, value, *col);
        r.cut_left(GAP);
    }
}
fn fact(ui: &mut Ui, r: Rect, label: &str, value: &str, col: Color) {
    padded_fact(ui, r, FACT_PAD, label, value, col);
}
fn padded_fact(ui: &mut Ui, r: Rect, pad: f32, label: &str, value: &str, col: Color) {
    ui.card(r);
    ui.say(r, pair(label, value));
    let q = r.inset(pad, 9.0);
    ui.text(label, rect(q.x, q.y, q.w, 18.0), ty::SMALL, 400, ui.c.dim);
    ui.text(value, rect(q.x, q.y + 18.0, q.w, 20.0), ty::HEAD, 600, col);
}

fn level(ui: &Ui, r: Rect, v: f32) {
    ui.meter(r, v, ui.c.track, load_color(&ui.c, v));
}
/// A load now, and how it was in the last minute.
fn lately(ui: &mut Ui, a: &mut Rect, load: f32, loads: &std::collections::VecDeque<f32>, note: &str) {
    let mut r = a.cut_top(80.0);
    a.cut_top(GAP);
    ui.card(r);
    r = r.inset(14.0, 12.0);
    let mut left = r.cut_left(if note.is_empty() { 100.0 } else { (ui.p.measure(note, ty::SMALL, 400) + GAP).clamp(100.0, r.w * 0.6) });
    if !note.is_empty() {
        ui.text(note, left.cut_bottom(18.0), ty::SMALL, 400, ui.c.dim);
    }
    ui.text(&percent(load), left, ty::HERO, 600, ui.c.text);
    curve(ui, r, loads, 60, 2.0);
}
fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(GAP);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    ui.text(&percent(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), ty::HERO, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 7.0, q.w, 18.0), ty::SMALL, 400, c.dim);
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    smooth_core::i18n::percent(if p < 9.95 { tenths(p as f64) } else { format!("{p:.0}") })
}
fn top(ui: &mut Ui, mut a: Rect, by: By) {
    let (st, c) = (ui.st, ui.c);
    let head = match by {
        By::Memory => tr("Takes the most memory"),
        By::Cpu => tr("Works the hardest"),
        By::Gpu => tr("Uses it the most"),
    };
    ui.text(head, a.cut_top(28.0), ty::SMALL, 600, c.dim);
    a.cut_top(6.0);
    if st.top.is_empty() && !st.top_read {
        ui.waits(a);
        for n in 0..TOP.min((a.h / 38.0) as usize) {
            ui.bones(a.cut_top(38.0), 24.0, 1, n);
        }
    }
    for p in smooth_core::stats::ranked(&st.top, by).into_iter().take(TOP.min((a.h / 38.0) as usize)) {
        let mut r = a.cut_top(38.0);
        let name = st.app_name(&p.exe);
        let act = super::menu::program(p);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        let all = rect(a.x - 8.0, r.y, a.w + 16.0, r.h);
        r.cut_left(GAP);
        let says = match by {
            By::Memory => bytes(p.memory),
            By::Cpu => share(p.cpu),
            By::Gpu => share(p.gpu),
        };
        if let Some(act) = act {
            let s = ui.spot(all, &name, 11.0, act.clone());
            (s.alt, s.detail) = (act, says.clone());
        }
        ui.right(&says, r.cut_right(74.0), ty::SMALL, 600, c.text);
        ui.text(&name, r, ty::BODY, 400, c.text);
    }
}

/// All but the days, and one of them.
const WEATHER: f32 = PAD * 2.0 + 64.0 + 8.0 + 46.0 + 10.0 + 92.0 + 10.0;
const FORECAST: f32 = 27.0;
fn forecast(st: &State, max: f32) -> usize {
    st.weather.as_ref().map_or(5, |w| w.days.len()).min(((max - WEATHER) / FORECAST) as usize)
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else {
        ui.pin(&mut a.cut_top(28.0), &What::Weather);
        if st.weather_failed {
            return ui.empty(a, g::GLOBE, tr("Weather"), tr("That did not work"));
        }

        // The same places as below.
        ui.waits(a);
        let mut h = a.cut_top(36.0);
        ui.bone(h.cut_left(46.0).center(42.0, 42.0));
        h.cut_left(22.0);
        ui.bone(h.cut_left(64.0).center(64.0, 24.0));
        ui.bone(h.cut_right(96.0).center(96.0, 14.0));
        a.cut_top(18.0);
        for r in a.cut_top(14.0).columns(3, 26.0) {
            ui.bone(r.center(r.w, 10.0));
        }
        a.cut_top(14.0);
        ui.bone(a.cut_top(92.0));
        a.cut_top(12.0);
        for n in 0..5.min((a.h / FORECAST) as usize) {
            ui.bones(a.cut_top(27.0), 16.0, 1, n);
        }
        return;
    };

    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.pin(&mut h, &What::Weather);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), ty::HERO, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), ty::HEAD, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), ty::SMALL, 400, c.dim);
    a.cut_top(8.0);
    let fahrenheit = st.fahrenheit();
    let mut facts = vec![
        (tr("Feels like"), degrees(st, w.feels), c.dim),
        (tr("Wind"), format!("{:.0} {}", w.wind_speed(st.us_measurements), if st.us_measurements { tr("mph") } else { tr("km/h") }), c.dim),
        (tr("Humidity"), smooth_core::i18n::percent(w.humidity.round()), c.dim),
        (tr("UV index"), w.days.first().and_then(|d| d.uv).map_or("–".into(), |v| format!("{v:.0}")), c.dim),
    ];
    facts.extend(w.sun().map(|(rises, at)| (if rises { tr("Sunrise") } else { tr("Sunset") }, st.clock(at), c.dim)));
    if let Some(v) = w.air.map(|v| v[fahrenheit as usize]) {
        let (word, col) = [(tr("good"), c.dim), (tr("moderate"), c.dim), (tr("poor"), c.warn), (tr("very poor"), c.warn)][air_level(v, fahrenheit)];
        facts.push((tr("Air"), format!("{v:.0} {word}"), col));
    }
    // Keep columns aligned where possible. Two long facts in different rows can borrow
    // from their own neighbours when the widest of each column would not fit together.
    let widths: Vec<_> = facts.iter().map(|(l, v, _)| (ui.p.measure(l, ty::SMALL, 400) + 5.0 + ui.p.measure(v, ty::SMALL, 600)).ceil() + 1.0).collect();
    let cols = [0, 1, 2].map(|n| widths.iter().skip(n).step_by(3).copied().fold(0.0, f32::max));
    for (row, need) in facts.chunks(3).zip(widths.chunks(3)) {
        let widths = if cols.iter().sum::<f32>() + 2.0 * GAP <= a.w { &cols[..] } else { need };
        let gap = ((a.w - widths.iter().sum::<f32>()) / 2.0).clamp(6.0, 40.0);
        let mut line = a.cut_top(23.0);
        for ((l, v, col), &w) in row.iter().zip(widths) {
            let mut r = line.cut_left(w);
            line.cut_left(gap);
            let lw = ui.p.measure(l, ty::SMALL, 400) + 5.0;
            ui.text(l, r.cut_left(lw), ty::SMALL, 400, c.faint);
            ui.text(v, r, ty::SMALL, 600, *col);
        }
    }
    a.cut_top(GAP);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    // `10:00 p. m.` is wider than a column.
    let size = ty::CAPTION * ((hours.w - 16.0) / 7.0 / (ui.p.measure(&st.clock(22 * 60), ty::CAPTION, 400) + 5.0)).min(1.0);
    let chance = |rain: f32| if rain >= 10.0 { smooth_core::i18n::percent(rain.round()) } else { String::new() };
    for (r, h) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours(st.forecast)) {
        ui.center(&st.clock(h.hour as i64 * 60), rect(r.x, r.y, r.w, 16.0), size, 400, c.faint);
        ui.p.text(sky_glyph(h.sky, h.light), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, h.temp), rect(r.x, r.y + 43.0, r.w, 18.0), ty::BODY, 600, c.text);
        ui.center(&chance(h.rain), rect(r.x, r.y + 61.0, r.w, 14.0), ty::CAPTION, 400, c.accent);
    }
    a.cut_top(GAP);
    let shown = &w.days[..((a.h / FORECAST + 0.5) as usize).min(w.days.len())];
    let (lo, hi) = shown.iter().fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.low), m.1.max(d.high)));
    for (n, d) in shown.iter().enumerate() {
        let mut r = a.cut_top(FORECAST);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.date.weekday())) };
        let row = rect(r.x - 8.0, r.y + 1.0, r.w + 16.0, r.h - 2.0);
        if n == st.forecast {
            ui.plate(row, 9.0, c.card);
        }
        ui.spot(row, &name, 9.0, Act::Forecast(n)).role = Role::Radio(n == st.forecast);
        ui.text(&name, r.cut_left(106.0), ty::BODY, 400, c.text);
        ui.p.text(sky_glyph(d.sky, true), r.cut_left(28.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&chance(d.rain), r.cut_left(36.0), ty::CAPTION, 400, c.accent);
        ui.right(&degrees(st, d.low), r.cut_left(36.0), ty::SMALL, 400, c.dim);
        ui.right(&degrees(st, d.high), r.cut_right(36.0), ty::SMALL, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (d.low - lo) / k, b.y, (b.w * (d.high - d.low) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
pub fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    let time = match (w.length + 1800) / 3600 {
        0 => "",
        5 => tr("5 hours"),
        1..=30 => tr("Day"),
        31..=300 => tr("Week"),
        _ => tr("Month"),
    };
    match (w.label.as_str(), time) {
        ("", "") => tr("Limit").into(),
        ("", t) => t.into(),
        (l, "") => l.into(),
        (l, t) => format!("{t} · {l}"),
    }
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.ai.accounts.iter().zip(seats(&st.cfg.ai, &st.ai.accounts)).filter(|x| x.1 != Showing::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const ACCOUNT: f32 = 38.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// Two limits side by side.
const PAIR: f32 = 32.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| pair(window_name(w), tr("runs out in {} at this pace").replace("{}", &span(s))))
}
fn extra_height(st: &State, p: &Plan) -> f32 {
    let press = st.warm_line(&p.id).is_some() as u8 + can_reset(st, p) as u8;
    press as f32 * 36.0 + if p.credits.is_empty() { 0.0 } else { LINE }
}
fn can_reset(st: &State, p: &Plan) -> bool {
    p.id == "codex" && p.spare > 0 && st.ai.plan("codex").is_some_and(|p| p.spare > 0)
}
fn plan_height(st: &State, p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0 && !can_reset(st, p)) as u8 + p.balance.is_some() as u8;
    extra_height(st, p) + 26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE
}
/// The accounts of the panel by service.
fn groups(st: &State) -> Vec<Vec<&Plan>> {
    let mut all: Vec<Vec<&Plan>> = vec![];
    for p in plans(st) {
        match all.iter_mut().find(|g| g[0].maker == p.maker) {
            Some(g) => g.push(p),
            None => all.push(vec![p]),
        }
    }
    all
}
/// An account that is alone and called like its service needs no line for its name.
fn named(group: &[&Plan]) -> bool {
    group.len() > 1 || group[0].name != group[0].maker
}
const NEXT: f32 = 8.0;
fn group_height(st: &State, group: &[&Plan]) -> f32 {
    let line = if named(group) { LINE } else { 0.0 };
    26.0 + HEAD + group.iter().map(|p| extra_height(st, p) + line + p.windows.len().div_ceil(2) as f32 * PAIR + NEXT).sum::<f32>() - NEXT
}
/// Missing programs stay out of the panel. An account already read from a file
/// needs no second card while its program is starting.
fn pending(st: &State) -> impl Iterator<Item = (&'static str, Option<&'static str>)> + '_ {
    use smooth_core::usage::Trouble;
    st.ai.readings.iter().filter_map(|(s, r)| {
        if !r.plans.is_empty() || st.ai.accounts.iter().any(|p| p.id == s.id() || p.maker == s.name()) {
            return None;
        }
        let note = match r.trouble {
            Some(Trouble::SignedOut) => Some(tr("Not signed in. Sign in with its own tool")),
            Some(Trouble::Missing) => return None,
            Some(Trouble::Spent) => Some(tr("Stopped until VF9 Bar restarts, as asking was not free")),
            Some(_) => Some(tr("Could not read the limits")),
            None if r.busy => None,
            None => return None,
        };
        Some((s.name(), note))
    })
}
fn plans_height(st: &State) -> f32 {
    // The scroll extent and the space reserved by size() must agree. A gap
    // belongs between cards, never after the last one.
    let now = utc(st);
    let mut all: Vec<f32> = if st.cfg.ai.grouped { groups(st).iter().map(|g| group_height(st, g)).collect() } else { plans(st).map(|p| plan_height(st, p, now)).collect() };
    all.extend(pending(st).map(|_| 26.0 + HEAD + LINE));
    all.iter().sum::<f32>() + GAP * all.len().saturating_sub(1) as f32
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    widget_heading(ui, &mut a, Island::Ai, what, false);
    if plans(st).next().is_none() && pending(st).next().is_none() {
        if !st.limits_read {
            ui.waits(a);
            for n in 0..2 {
                let r = a.cut_top(92.0);
                ui.card(r);
                ui.bones(r.inset(14.0, 10.0), 28.0, 2, n);
                a.cut_top(GAP);
            }
            return;
        }
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
/// The card of a service, with its icon. What is left of its first line, and what is below.
fn service(ui: &mut Ui, r: Rect, maker: &str) -> (Rect, Rect) {
    let st = ui.st;
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let icon = h.cut_left(22.0);
    match st.ai_icon(maker) {
        Some(i) => ui.p.image_fit(&i, icon, 1.0),
        None if super::marks::known(maker).is_some() => super::marks::draw(ui.p, maker, icon.center(18.0, 18.0), ui.c.text),
        None => letter(ui.p, &ui.c, maker, icon),
    }
    h.cut_left(9.0);
    (h, q)
}
fn old(p: &Plan, now: i64) -> Option<String> {
    (now - p.seen > 1800).then(|| tr("Last seen {} ago").replace("{}", &span(now - p.seen)))
}
/// How full a limit is, and where an even pace would be by now.
fn limit_bar(ui: &Ui, bar: Rect, w: &Window) {
    let (c, v, ai) = (&ui.c, w.used / 100.0, &ui.st.cfg.ai);
    ui.meter(bar, ai.shown(v), load_track(c, v), load_color(c, v));
    if let Some(g) = w.gone(utc(ui.st)) {
        let x = bar.x + bar.w * ai.shown(g);
        ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, bar.h + 4.0), 1.0, c.text.alpha(0.55));
    }
}
fn group(ui: &mut Ui, r: Rect, group: &[&Plan]) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    let (mut head, mut q) = service(ui, r, &group[0].maker);
    let named = named(group);
    if !named {
        rest(ui, &mut head, group[0], ty::HEAD);
    }
    if named {
        ui.text(&group[0].maker, head, ty::HEAD, 600, c.text);
    } else {
        account_name(ui, group[0], head, ty::HEAD);
    }
    for p in group {
        if named {
            let mut l = q.cut_top(LINE);
            rest(ui, &mut l, p, ty::BODY);
            account_name(ui, p, l, ty::BODY);
        }
        for pair in p.windows.chunks(2) {
            for (w, r) in pair.iter().zip(q.cut_top(PAIR).columns(2, 14.0)) {
                reset_tip(ui, r, w, now);
                let w = w.current(now);
                let v = w.used / 100.0;
                let mut t = rect(r.x, r.y, r.w, 20.0);
                // There is no room to say when it will be over, only that it will be too early.
                let col = if v > 0.8 { load_color(&c, v) } else { w.runs_out(now).map_or(c.text, |_| c.warn) };
                ui.right(&percent(st.cfg.ai.shown(v)), t.cut_right(40.0), ty::SMALL, 600, col);
                let name = if w.label.is_empty() { window_name(&w) } else { w.label.clone() };
                let long = ui.p.measure(&name, ty::SMALL, 400) + 6.0;
                ui.text(&name, t.cut_left(long), ty::SMALL, 400, c.dim);
                // Of a limit on spending the sum says more than the time.
                let more = w.money(st.cfg.ai.shown(v)).map(|m| m.text()).or_else(|| (w.resets_at > now).then(|| span(w.resets_at - now)));
                if let Some(more) = more.filter(|s| ui.p.measure(s, ty::SMALL, 400) + 2.0 <= t.w) {
                    ui.text(&more, t, ty::SMALL, 400, c.faint);
                }
                limit_bar(ui, rect(r.x, r.y + 22.0, r.w, 5.0), &w);
            }
        }
        extras(ui, &mut q, p);
        q.cut_top(NEXT);
    }
}
/// What there is to say about an account besides its limits, at the end of its line, as far as its name leaves room.
fn rest(ui: &Ui, line: &mut Rect, p: &Plan, size: f32) {
    let name = ui.p.measure(&p.name, size, 600) + 8.0;
    let c = &ui.c;
    let balance = p.balance.as_ref().map(|b| (b.text(), if b.amount > 0.0 { c.text } else { c.bad }));
    let spare = (p.spare > 0 && !can_reset(ui.st, p)).then(|| (plural(p.spare as u64, "reset left to use", "resets left to use"), c.dim));
    for (t, col) in [balance, spare, old(p, utc(ui.st)).map(|t| (t, c.faint))].into_iter().flatten() {
        let w = ui.p.measure(&t, ty::SMALL, 400) + 4.0;
        if line.w < name + w {
            break;
        }
        ui.right(&t, line.cut_right(w), ty::SMALL, 400, col);
        line.cut_right(8.0);
    }
}
fn account_name(ui: &Ui, p: &Plan, mut h: Rect, size: f32) {
    let w = (ui.p.measure(&p.name, size, 600) + 8.0).min(h.w);
    ui.text(&p.name, h.cut_left(w), size, 600, ui.c.text);
    let plan = ui.st.cfg.ai.plan_name(p);
    if !plan.is_empty() || !p.name.starts_with(&p.maker) && !ui.st.cfg.ai.grouped {
        ui.text(if plan.is_empty() { &p.maker } else { plan }, h, ty::SMALL, 400, ui.c.faint);
    }
}
fn reset_tip(ui: &mut Ui, r: Rect, w: &Window, now: i64) {
    if w.resets_at > now {
        let at = ui.st.moment(w.resets_at);
        let spot = ui.spot(r, &at, 0.0, Act::None);
        spot.tip = Some(at);
        spot.glow = None;
    }
}
fn extras(ui: &mut Ui, q: &mut Rect, p: &Plan) {
    if !p.credits.is_empty() {
        ui.text(&pair(tr("Credits"), &p.credits), q.cut_top(LINE), ty::SMALL, 400, ui.c.dim);
    }
    let mut action = |ui: &mut Ui, text: String, label: &str, act: Option<Act>, waiting: bool| {
        let mut l = q.cut_top(36.0);
        let width = ui.button_width(label);
        if waiting {
            ui.say(l, text);
            ui.bone(l.cut_right(width).center(width, 28.0));
            ui.bone(rect(l.x, l.cy() - 5.0, l.w * 0.6, 10.0));
            return;
        }
        if let Some(act) = act {
            ui.button(l.cut_right(width).center(width, 30.0), None, label, Kind::Normal, act).detail = p.name.clone();
            l.cut_right(GAP);
        }
        ui.text(&text, l, ty::SMALL, 400, ui.c.dim);
    };
    if can_reset(ui.st, p) {
        action(ui, plural(p.spare as u64, "reset left to use", "resets left to use"), tr("Use one"), Some(Act::Open(What::Menu(Menu::UseReset))), ui.st.ai.resetting);
    }
    if let Some((text, on)) = ui.st.warm_line(&p.id) {
        action(ui, text, tr("Start now"), on.then(|| Act::WarmUp(p.id.clone())), ui.st.ai.sending.contains(&p.id));
    }
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    let (mut h, mut q) = service(ui, r, &p.maker);
    if let Some(old) = old(p, now) {
        let w = ui.p.measure(&old, ty::CAPTION, 400) + 4.0;
        ui.right(&old, h.cut_right(w), ty::CAPTION, 400, c.faint);
    }
    account_name(ui, p, h, ty::HEAD);
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), ty::BODY, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => tr("resets in {}").replace("{}", &span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, ty::SMALL, 400) + 6.0;
        let at = t.cut_right(long);
        ui.right(&when, at, ty::SMALL, 400, c.faint);
        reset_tip(ui, at, &w, now);
        let name = window_name(&w);
        let long = ui.p.measure(&name, ty::BODY, 400) + 8.0;
        ui.text(&name, t.cut_left(long), ty::BODY, 400, c.dim);
        if let Some(m) = w.money(shown) {
            ui.text(&words(&st.cfg.ai).replace("{}", &m.text()), t, ty::SMALL, 400, c.faint);
        }
        limit_bar(ui, rect(l.x, l.y + 5.0, l.w, 7.0), &w);
    }
    if let Some(b) = &p.balance {
        let mut l = q.cut_top(LINE);
        let b = (b.text(), if b.amount > 0.0 { c.text } else { c.bad });
        let w = ui.p.measure(&b.0, ty::BODY, 600) + 4.0;
        ui.right(&b.0, l.cut_right(w), ty::BODY, 600, b.1);
        ui.text(tr("Balance"), l, ty::BODY, 400, c.dim);
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), ty::SMALL, 400, c.warn);
    }
    extras(ui, &mut q, p);
    if p.spare > 0 && !can_reset(st, p) {
        ui.text(&plural(p.spare as u64, "reset left to use", "resets left to use"), q.cut_top(LINE), ty::SMALL, 400, c.dim);
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    let profile = Act::Url(format!("https://github.com/{user}"));
    widget_heading(ui, &mut a, Island::Github, user, false);
    if !user.is_empty() && !st.github_read && st.github.is_empty() {
        ui.waits(a);
        for r in a.cut_top(56.0).columns(4, GAP) {
            ui.bone(r);
        }
        a.cut_top(GAP);
        return ui.bone(a);
    }
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let week = plural(7, "day", "days");
    let month = plural(30, "day", "days");
    facts(
        ui,
        a.cut_top(56.0),
        &[
            Some((tr("Today"), sum(1).to_string(), c.text)),
            Some((&week, sum(7).to_string(), c.text)),
            Some((&month, sum(30).to_string(), c.text)),
            Some((tr("Streak"), streak(st, today).to_string(), c.text)),
        ],
    );
    a.cut_top(GAP);
    let weeks = 24;
    let first = today.week_start(st.first_day()).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, profile).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    back(ui, &mut h, Island::ScreenTime);
    ui.pin(&mut h, &What::Widget(Island::ScreenTime));
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => st.long_date(day),
    };
    ui.text(tr("Screen time"), h, ty::HEAD, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), ty::SMALL, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.first_day());
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.plate(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &pair(weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), ty::BODY, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(GAP);
        ui.right(&span(s), r.cut_right(74.0), ty::SMALL, 600, c.text);
        ui.text(&st.app_name(&id), r, ty::BODY, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let st = ui.st;
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let most = abreast(st, ui.ctx);
    let rows = list.len().div_ceil(most).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % most) as f32 * 236.0, 13.0 + (n / most) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.chosen(r, 15.0, 0.18);
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    if let Some(id) = ui.st.owner.get(&w.hwnd) {
        ui.picture(&IconRef::App(ui.st.icon_of(id, w.hwnd)), h.cut_left(24.0).center(18.0, 18.0));
    }

    if closes {
        let x = h.cut_right(26.0);
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd)).tip = None;
    }
    let wrap = r.h >= 100.0 && ui.p.measure(&w.title, ty::SMALL, 400) > h.w;
    let extra = if wrap { 14.0 } else { 0.0 };
    if wrap {
        h.h += extra;
        ui.para(&w.title, h, ty::SMALL, ui.c.text);
    } else {
        ui.text(&w.title, h, ty::SMALL, 400, ui.c.text);
    }
    let shot = rect(r.x + 8.0, r.y + 34.0 + extra, r.w - 16.0, r.h - 42.0 - extra);
    if shot.h <= 0.0 {
        return;
    }
    ui.plate(shot, round::SMALL, ui.c.card);
    if w.minimized {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.wash(shot, round::SMALL, tint, 0.08);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        // The window manager keeps the last picture of it, which covers this. One that was never open has none.
        if let Some(id) = ui.st.owner.get(&w.hwnd) {
            ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
        }
    }
    ui.out.thumbs.push((w.hwnd, shot));
}

fn disks(ui: &mut Ui, mut a: Rect, compact: bool) {
    let st = ui.st;
    let c = ui.c;
    if !st.stats.disks_read && st.stats.disks.is_empty() {
        ui.waits(a);
        for n in 0..3 {
            let r = a.cut_top(72.0).inset(0.0, 4.0);
            ui.card(r);
            let mut q = r.inset(14.0, 8.0);
            ui.bones(q.cut_top(28.0), 18.0, 1, n);
            ui.bone(q.cut_bottom(7.0));
        }
    }
    if st.stats.disks_read && st.stats.disks.is_empty() {
        return ui.empty(a, g::DISK, tr("Nothing found"), "");
    }
    for d in &st.stats.disks {
        let r = a.cut_top(72.0).inset(0.0, 4.0);
        ui.card(r);
        let mut q = r.inset(14.0, 11.0);
        let name = d.name();
        let mut t = q.cut_top(20.0);
        if let Some(h) = d.heat.filter(|_| st.cfg.bar.temperatures) {
            ui.right(&temperature(st, h.now), t.cut_right(56.0), ty::BODY, 600, heat_against(&c, h.now, h.warning.unwrap_or(70.0), c.text));
        }
        let detail = format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free)));
        let width = (ui.p.measure(&detail, ty::SMALL, 400).ceil() + 2.0).min(t.w - 64.0);
        ui.right(&detail, t.cut_right(width), ty::SMALL, 400, c.dim);
        t.cut_right(GAP);
        ui.text(&name, t, ty::BODY, 600, c.text);
        let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
        level(ui, b, 1.0 - part(d.free, d.total));
        if !compact {
            ui.spot(r, &name, round::CARD, Act::Url(format!("{}:\\", d.letter))).detail = detail;
        }
    }
}
fn disk_height(st: &State) -> f32 {
    if !st.stats.disks_read && st.stats.disks.is_empty() {
        3.0 * 72.0
    } else {
        st.stats.disks.len().max(1) as f32 * 72.0
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Disk) {
        return disks(ui, a, false);
    }
    if *w == What::Widget(Island::Batteries) {
        return batteries::rows(ui, a);
    }
    if let What::Joined(i) = w {
        a.cut_top(AIR);
        let parts = st.parts_on(*i, ui.ctx.monitor);
        if parts.is_empty() {
            return title(ui, a.cut_top(HEADING), w, tr("Joined islands"), "", true);
        }
        for (n, &part) in parts.iter().enumerate() {
            if n > 0 {
                let gap = a.cut_top(SECTION_GAP);
                ui.p.fill(rect(gap.x, gap.cy(), gap.w, 1.0), 0.0, ui.c.line);
            }
            let r = a.cut_top(section_height(st, part));
            let detail = match part {
                Island::Batteries => batteries::detail(batteries::listed(st)),
                Island::Ai => plans(st).map(|p| p.main(st.cfg.ai.number, utc(st)).map_or_else(|| p.name.clone(), |w| pair(&p.name, limit(&st.cfg.ai, w.used)))).collect::<Vec<_>>().join(", "),
                _ => detail(st, part, ui.ctx.monitor),
            };
            ui.spot(r, super::settings::island_name(part), round::CARD, Act::Open(What::Widget(part))).detail = detail;
            widget(ui, r, part, true);
        }
        return;
    }
    if *w == What::Widget(Island::Ai) {
        for (name, note) in pending(st) {
            let (h, q) = service(ui, a.cut_top(26.0 + HEAD + LINE), name);
            ui.text(name, h, 14.0, 600, ui.c.text);
            if let Some(note) = note {
                ui.text(note, q, 12.0, 400, ui.c.warn);
            } else {
                ui.waits(q);
                ui.bone(rect(q.x, q.cy() - 4.0, q.w * 0.65, 8.0));
            }
            a.cut_top(GAP);
        }
        if st.cfg.ai.grouped {
            for g in groups(st) {
                group(ui, a.cut_top(group_height(st, &g)), &g);
                a.cut_top(GAP);
            }
            return;
        }
        let all: Vec<_> = plans(st).cloned().collect();
        let now = utc(st);
        for (i, p) in all.iter().enumerate() {
            if i > 0 {
                a.cut_top(GAP);
            }
            plan(ui, a.cut_top(plan_height(st, p, now)), p);
        }
        return;
    }
    if *w == What::Widget(Island::Apps) {
        return more_apps(ui);
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.plate(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::Easel;
    use smooth_core::feeds::{Day, Sky, Weather};

    #[test]
    fn first_readings_give_way_to_empty_answers() {
        let mut st = example();
        let easel = Easel::new();
        let ctx = crate::ui::tests::screen(1080.0);
        for i in [Island::Batteries, Island::Ai, Island::Disk, Island::Gpu] {
            let w = What::Widget(i);
            let waiting = |st: &State| {
                let frame = easel.draw(st, ctx, size(st, ctx, &w), |ui| draw(ui, &w));
                if let Some((r, h)) = frame.body {
                    !easel.draw(st, ctx, (r.w, h), |ui| body(ui, &w)).shimmer.is_empty()
                } else {
                    !frame.shimmer.is_empty()
                }
            };
            assert!(waiting(&st), "{i:?}");
            match i {
                Island::Batteries => st.batteries.all = Some(Default::default()),
                Island::Ai => st.limits_read = true,
                Island::Gpu => st.stats.gpus_read = true,
                _ => st.stats.disks_read = true,
            }
            assert!(!waiting(&st), "{i:?}");
        }
    }
    #[test]
    fn hidden_parts_leave_the_pin_with_the_first_visible_heading() {
        let mut st = example();
        st.displays = [1, 2].map(|monitor| Display { monitor, key: monitor.to_string(), name: String::new() }).into();
        let ctx = Ctx { apps: 0, monitor: 2, w: 1920.0, h: 1080.0 };
        st.cfg.bar.order = vec![Island::Batteries, Island::Ai];
        st.cfg.bar.join(Island::Batteries, Island::Ai);
        let panel = What::Joined(Island::Batteries);
        st.pinned.push(crate::overlay::Panel::new(panel.clone(), 2, Rect::default()));
        let easel = Easel::new();
        for (hidden, count) in [(Island::Batteries, 1), (Island::Ai, 0)] {
            st.cfg.bar.on_screen("2", |s| s.without.push(hidden));
            let (area, total) = easel.draw(&st, ctx, size(&st, ctx, &panel), |ui| draw(ui, &panel)).body.unwrap();
            let list = easel.draw(&st, ctx, (area.w, total), |ui| body(ui, &panel));
            assert_eq!(list.spots.iter().filter(|s| matches!(s.act, Act::PinPanel)).count(), 1);
            assert_eq!(list.spots.iter().filter(|s| matches!(s.act, Act::Open(What::Widget(_)))).count(), count);
        }
    }

    #[test]
    fn joined_devices_share_one_pin_and_include_pending_accounts() {
        let mut st = example();
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
        st.cfg.bar.order = vec![Island::Batteries, Island::Ai];
        st.cfg.bar.join(Island::Batteries, Island::Ai);
        let panel = What::Joined(Island::Batteries);
        st.ai.accounts.clear();
        for s in [smooth_core::usage::Service::Claude, smooth_core::usage::Service::Codex] {
            st.ai.readings.entry(s).or_default().busy = true;
        }
        let easel = Easel::new();
        let (area, total) = easel.draw(&st, ctx, size(&st, ctx, &panel), |ui| draw(ui, &panel)).body.unwrap();
        assert_eq!(total, 2.0 * (HEADING + AIR + ACCOUNT) + SECTION_GAP + batteries::part_height(&st));
        assert_eq!(area.h, total);
        let list = easel.draw(&st, ctx, (area.w, total), |ui| body(ui, &panel));
        assert_eq!(list.spots.iter().filter(|s| matches!(s.act, Act::PinPanel)).count(), 1);
        assert_eq!(list.spots.iter().filter(|s| matches!(s.act, Act::Open(What::Widget(_)))).count(), 2);
        for i in [Island::Batteries, Island::Ai] {
            let w = What::Widget(i);
            let out = easel.draw(&st, ctx, size(&st, ctx, &w), |ui| draw(ui, &w));
            assert!(out.spots.iter().any(|s| matches!(&s.act, Act::Open(p) if *p == panel)));
            assert!(out.spots.iter().any(|s| matches!(s.act, Act::PinPanel)));
        }
    }

    #[test]
    fn refresh_is_only_shown_after_a_press_and_reset_times_have_tips() {
        let mut st = example();
        let easel = Easel::new();
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
        let panel = What::Widget(Island::Ai);
        let now = utc(&st);
        let reset = now + 3600;
        let service = smooth_core::usage::Service::Claude;
        let r = st.ai.readings.entry(service).or_default();
        r.plans = vec![service.plan(vec![Window { length: 18000, resets_at: reset, ..Default::default() }], now)];
        r.busy = true;
        st.ai.gather();
        let frame = |st: &State| easel.draw(st, ctx, size(st, ctx, &panel), |ui| draw(ui, &panel));
        let refresh = |st: &State| frame(st).spots.iter().any(|s| matches!(s.act, Act::AiRefresh));
        assert!(refresh(&st));
        let (area, total) = frame(&st).body.unwrap();
        let content = easel.draw(&st, ctx, (area.w, total), |ui| body(ui, &panel));
        assert!(content.spots.iter().any(|s| s.tip == Some(st.moment(reset))));
        st.ai.refreshing = true;
        assert!(!refresh(&st));
        st.ai.readings.get_mut(&service).unwrap().busy = false;
        st.ai.gather();
        assert!(refresh(&st));
    }
    #[test]
    fn limits_are_named_by_how_long_they_run() {
        let w = |label: &str, length| window_name(&Window { label: label.into(), used: 0.0, resets_at: 0, length, worth: None });
        assert_eq!([w("", 18000), w("", 7 * 86400), w("", 28 * 86400), w("", 86400), w("", 0), w("Chat", 0)], ["5 hours", "Week", "Month", "Day", "Limit", "Chat"].map(String::from));
        assert_eq!(w("Fable", 7 * 86400), "Week · Fable");
    }

    #[test]
    fn limits_fit_the_last_warning_and_scroll_only_at_the_screen_edge() {
        let mut st = example();
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let panel = What::Widget(Island::Ai);
        assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + 34.0 + 210.0);
        for i in 1..=5 {
            let w = Window { used: 87.0, resets_at: utc(&st) + 4000, length: 7200, ..Default::default() };
            st.ai.accounts.push(Plan { id: i.to_string(), windows: vec![w], spare: 1, ..Default::default() });
            let cards = i as f32 * (26.0 + HEAD + LIMIT + 2.0 * LINE) + (i - 1) as f32 * GAP;
            assert_eq!(plans_height(&st), cards);
            assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + 34.0 + cards);
        }
        assert_eq!(size(&st, Ctx { h: 520.0, ..ctx }, &panel).1, 430.0);
        st.cfg.ai.accounts.insert("5".into(), Showing::Hidden);
        assert_eq!(plans(&st).count(), 4);
        assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + 34.0 + plans_height(&st));
    }

    #[test]
    fn accounts_of_one_service_share_a_card() {
        let mut st = example();
        st.cfg.ai.grouped = true;
        let plan = |name: &str, maker: &str, n| Plan { id: name.into(), name: name.into(), maker: maker.into(), windows: vec![Window::default(); n], ..Default::default() };
        st.ai.accounts = vec![plan("Claude", "Claude", 3), plan("Codex", "Codex", 2), plan("Claude work", "Claude", 2)];
        assert_eq!(groups(&st).iter().map(|g| (g[0].maker.as_str(), g.len(), named(g))).collect::<Vec<_>>(), [("Claude", 2, true), ("Codex", 1, false)]);
        assert_eq!(plans_height(&st), 2.0 * (26.0 + HEAD) + GAP + 2.0 * LINE + 4.0 * PAIR + NEXT);
    }

    #[test]
    fn the_weather_fits_and_each_day_can_be_chosen() {
        let easel = Easel::new();
        let mut st = example();
        let first = Date::new(2026, 12, 24);
        let day = |i| Day { date: first.add(i), low: -20.0, high: 30.0, sky: Sky::Rain, rain: 100.0, uv: None, sun: None };
        let days: Vec<_> = (0..7).map(day).collect();
        st.weather = Some(Weather { at: (first, 0), temp: 1.0, feels: 1.0, wind: 1.0, humidity: 1.0, sky: Sky::Rain, day: true, air: None, hours: vec![], days });
        for (h, n) in [(1080.0, 7), (540.0, 6), (480.0, 4)] {
            let ctx = Ctx { apps: 10, monitor: 1, w: 960.0, h };
            let (w, tall) = size(&st, ctx, &What::Weather);
            let days: Vec<_> = easel.draw(&st, ctx, (w, tall), |ui| draw(ui, &What::Weather)).spots.into_iter().filter(|s| matches!(s.act, Act::Forecast(_))).collect();
            assert_eq!(days.len(), n, "on {h}");
            assert!(tall <= h - 90.0 && days.iter().all(|d| d.r.bottom() <= tall - PAD + 1.0));
        }
    }

    #[test]
    fn previews_of_windows_leave_the_icons_of_an_upright_bar_free() {
        use smooth_core::config::Edge;
        let mut st = example();
        for hwnd in 10..16 {
            st.owner.insert(hwnd, "Player".into());
            st.wins.push(Win { hwnd, ..st.wins[0].clone() });
        }
        let what = What::Windows("Player".into());
        for (w, cols) in [(1920.0, 4), (1080.0, 4), (900.0, 3), (720.0, 2), (400.0, 1)] {
            let ctx = Ctx { apps: 10, monitor: 1, w, h: 1920.0 };
            for (edge, off) in [(Edge::Left, 12.0), (Edge::Right, w - 12.0 - 38.0)] {
                st.cfg.bar.edge = edge;
                let s = size(&st, ctx, &what);
                assert_eq!(s.0, cols as f32 * 236.0 + 20.0, "on {w}");
                let (icon, r) = (rect(off, 900.0, 38.0, 38.0), crate::layout::above(&st, ctx, rect(off, 900.0, 38.0, 38.0), s, 10.0));
                assert!(r.x >= icon.right() || r.right() <= icon.x, "{edge:?} on {w}: {r:?}");
            }
        }
        st.cfg.bar.edge = Edge::Bottom;
        assert_eq!(size(&st, Ctx { apps: 10, monitor: 1, w: 720.0, h: 1280.0 }, &what).0, 4.0 * 236.0 + 20.0);
    }

    #[test]
    fn joined_panels_follow_every_part_and_scroll_on_short_screens() {
        use crate::views::{topic, topics};
        use Island::*;
        let mut st = example();
        st.cfg.bar.order.extend([Ai, ScreenTime, Network, Batteries]);
        for i in [Cpu, Ai, ScreenTime, Network, Batteries] {
            st.cfg.bar.join(Memory, i);
        }
        let panel = What::Joined(Memory);
        let ctx = Ctx { apps: 0, monitor: 1, w: 900.0, h: 540.0 };
        let (width, height) = size(&st, ctx, &panel);
        assert_eq!(width, size(&st, ctx, &What::Widget(Cpu)).0);
        assert!(height < joined_height(&st, Memory, ctx.monitor) && height <= ctx.h - 90.0);
        let full = Ctx { h: 1600.0, ..ctx };
        assert_eq!(size(&st, full, &panel).1, joined_height(&st, Memory, ctx.monitor) + 2.0 * PAD);
        for bit in [topic::STATS, topic::SCREEN, topic::LIMITS, topic::CLOCK, topic::NET] {
            assert_ne!(topics(&st, &What::Island(Memory)) & bit, 0);
            assert_ne!(topics(&st, &panel) & bit, 0);
        }
        assert_ne!(topics(&st, &panel) & topic::TRAFFIC, 0);
        assert_eq!(topics(&st, &What::Widget(Memory)) & topic::LIMITS, 0);
    }

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn whole_numbers_have_no_zero_behind_them() {
        assert_eq!([80 << 20, 900 << 20, 3 << 29, 16 << 30].map(bytes), ["80 MB", "900 MB", "1.5 GB", "16 GB"]);
        assert_eq!([0.0, 0.004, 0.06, 0.0999, 0.12].map(share), ["0%", "0.4%", "6%", "10%", "12%"]);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }

    #[test]
    fn minimized_windows_have_a_picture_too_unless_they_play() {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let gfx = smooth_compose::Gfx::new().unwrap();
        let ctx = Ctx { w: 1920.0, h: 1080.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let shown = |st: &State| {
            let (w, h) = size(st, ctx, &what);
            let mut list = vec![];
            gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
                p.inner(rect(0.0, 0.0, w, h), |p| {
                    let mut ui = Ui::new(p, st, ctx);
                    draw(&mut ui, &what);
                    list = ui.out.thumbs.iter().map(|t| t.0).collect();
                })
            })
            .unwrap();
            list
        };
        let mut st = example();
        let open = shown(&st);
        st.wins.iter_mut().for_each(|w| w.minimized = true);
        assert!(!open.is_empty());
        assert_eq!(shown(&st), open);
        // The cover of what plays says more than the window did.
        let app = st.wins[0].aumid.clone();
        st.players[1].app = app.clone();
        st.cover = Some((std::sync::Arc::new(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }), smooth_compose::Bitmap::new(1, 1, vec![255; 4]), None));
        st.track = Some(smooth_platform::media::Track {
            app,
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            sources: 1,
            source: None,
        });
        assert!(shown(&st).is_empty());
    }
}
