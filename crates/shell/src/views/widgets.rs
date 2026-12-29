//! The panels that open above the smaller islands.
use super::bar::*;
use super::batteries;
use super::quick;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Count, Island, Seat};
use smooth_core::i18n::{capital, plural, span, tr, weekday, weekday_short, whole};
use smooth_core::usage::{seats, Plan, Trouble, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::stats::Top;
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const PROCESSOR_WIDTH: f32 = 384.0;
const SECTION_GAP: f32 = 24.0;
/// The buttons of a title are higher than its row, and where a list begins they would be cut off.
const AIR: f32 = 4.0;
const ACCOUNT: f32 = 38.0;
/// The title of a panel, and the room below it.
const HEAD: f32 = 24.0 + GAP;
const TOP: usize = 6;
const CHART: f32 = 80.0;
const DISK: f32 = 64.0;
/// A row of facts under a chart.
const FACTS: f32 = 56.0;
const FACT_PAD: f32 = 12.0;
const TRAFFIC: f32 = 138.0;
const TRANSPORT: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

fn wallpaper_height(count: usize) -> f32 {
    let rows = count.div_ceil(3);
    rows as f32 * 80.0 + rows.saturating_sub(1) as f32 * 8.0
}

fn preview_columns(width: f32) -> usize {
    (((width - 20.0) / 236.0) as usize).clamp(1, 4)
}

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 380.0),
        What::Prayer => (300.0, PAD * 2.0 + 54.0 + 5.0 * 36.0),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(preview_columns(ctx.w));
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (cols as f32 * 236.0 + 20.0, (n.div_ceil(cols) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Joined(i) => (PROCESSOR_WIDTH, (2.0 * PAD + joined_height(st, *i)).min(max)),
        What::Widget(i) => match i {
            Island::Memory => (340.0, PAD * 2.0 + HEAD + CHART + GAP + 34.0 + (TOP + 1) as f32 * 38.0),
            Island::Cpu => (PROCESSOR_WIDTH, (PAD * 2.0 + HEAD + CHART + GAP + FACTS + GAP + 34.0 + TOP as f32 * 38.0).min(max)),
            Island::Gpu if st.stats.gpu.is_none() => (384.0, 130.0),
            Island::Gpu => (384.0, (PAD * 2.0 + HEAD + CHART + GAP + 2.0 * (FACTS + GAP) + 34.0 + TOP as f32 * 38.0).min(max)),
            Island::Network => (340.0, PAD * 2.0 + HEAD + TRAFFIC + GAP + 66.0),
            Island::Disk => (384.0, PAD * 2.0 + HEAD + st.stats.disks.len().max(1) as f32 * (DISK + GAP) - GAP + quick::FOOT),
            Island::ScreenTime => {
                let day = st.today().add(st.screen_day);
                let rows = st.screen.top(day, TOP).len().max(1);
                (350.0, PAD * 2.0 + HEAD + 60.0 + 118.0 + GAP + rows as f32 * 38.0)
            }
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Ai => (404.0, (PAD * 2.0 + HEAD + cards_height(&cards(st)) + quick::FOOT).min(max).min(680.0)),
            Island::Batteries => (372.0, (PAD * 2.0 + HEAD + batteries::height(st) + quick::FOOT).min(max)),
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

fn section_height(st: &State, i: Island) -> f32 {
    let body = match i {
        Island::Memory => CHART,
        Island::Gpu if st.stats.gpu.is_none() => 40.0,
        Island::Cpu | Island::Gpu => CHART + GAP + FACTS,
        Island::Network => CHART + GAP + 66.0,
        Island::Disk => DISK,
        Island::Ai => (accounts(st).count() + st.unheard().count()).max(1) as f32 * ACCOUNT,
        Island::ScreenTime => 36.0,
        Island::Batteries => batteries::part_height(st),
        _ => 0.0,
    };
    HEAD + body
}

fn joined_height(st: &State, i: Island) -> f32 {
    let parts = st.cfg.bar.parts(&i);
    parts.iter().map(|&p| section_height(st, p)).sum::<f32>() + (parts.len() - 1) as f32 * SECTION_GAP
}

fn back(ui: &mut Ui, h: &mut Rect, i: Island) {
    if let Some(parts) = ui.st.cfg.bar.group(i) {
        ui.icon_button(h.cut_left(34.0).center(30.0, 30.0), g::BACK, tr("Back"), Act::Open(What::Joined(parts[0])));
    }
}

fn title(ui: &mut Ui, mut h: Rect, s: &str, right: &str) {
    // The name of a part can be long.
    let w = (ui.p.measure(right, ty::SMALL, 400) + 4.0).min(h.w - ui.p.measure(s, ty::HEAD, 600) - 14.0);
    ui.right(right, h.cut_right(w), ty::SMALL, 400, ui.c.dim);
    ui.text(s, h, ty::HEAD, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Prayer => return prayers(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Joined(i) => {
            ui.out.body = Some((a.inset(0.0, -AIR), joined_height(st, *i) + 2.0 * AIR));
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    widget(ui, a, i, false);
}

fn widget(ui: &mut Ui, mut a: Rect, i: Island, compact: bool) {
    let (st, c) = (ui.st, ui.c);
    let title = |ui: &mut Ui, a: &mut Rect, right: &str| {
        let mut h = a.cut_top(24.0);
        a.cut_top(GAP);
        if !compact {
            back(ui, &mut h, i);
        }
        // Joined parts share the one of the first.
        if !compact || st.cfg.bar.glass(i) == i {
            ui.pin(&mut h, &What::Widget(i));
        }
        title(ui, h, super::settings::island_name(i), right);
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            if !compact {
                top(ui, a, Top::Memory);
            }
        }
        Island::Cpu => {
            let p = &st.stats.processor;
            title(ui, &mut a, &p.name);
            load(ui, &mut a, st.stats.cpu, &st.cpu);
            let r = a.cut_top(FACTS);
            a.cut_top(GAP);
            let clock = p.mhz.map_or("–".into(), |m| {
                let s = format!("{:.2}", m as f32 / 1000.0);
                whole(format!("{} {}", if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }, tr("GHz")))
            });
            // On its way.
            let none = || (tr("Temperature"), "–".into(), c.text);
            facts(ui, r, &[heat(st, &c, p.sensors.temperature).or_else(|| Some(none())), Some((tr("Clock speed"), clock, c.text)), fan(&c, p.sensors.fan)]);
            if !compact {
                top(ui, a, Top::Processor);
            }
        }
        Island::Gpu => {
            let Some(g) = &st.stats.gpu else {
                title(ui, &mut a, "");
                ui.center(tr("Not available"), a, ty::BODY, 400, c.dim);
                return;
            };
            title(ui, &mut a, &g.name);
            load(ui, &mut a, g.load, &st.gpu);
            let r = a.cut_top(FACTS);
            if compact {
                facts(ui, r, &[Some((tr("Video memory"), bytes(g.used), c.text)), heat(st, &c, g.temperature), fan(&c, g.fan)]);
                return;
            }
            a.cut_top(GAP);
            ui.card(r);
            let mut q = r.inset(12.0, 9.0);
            let mut t = q.cut_top(18.0);
            ui.right(&format!("{} / {}", bytes(g.used), bytes(g.total)), t.cut_right(150.0), ty::SMALL, 600, c.text);
            ui.text(tr("Video memory"), t, ty::SMALL, 400, c.dim);
            meter(ui, rect(q.x, q.bottom() - 10.0, q.w, 7.0), g.used as f32 / g.total.max(1) as f32);
            let r = a.cut_top(FACTS);
            a.cut_top(GAP);
            facts(ui, r, &[heat(st, &c, g.temperature), fan(&c, g.fan)]);
            top(ui, a, Top::Gpu);
        }
        Island::Network => {
            title(ui, &mut a, if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(if compact { CHART } else { TRAFFIC });
            a.cut_top(GAP);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x + 12.0, r.y + 22.0, r.w - 24.0, r.h - 34.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), ty::CAPTION, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, GAP).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), ty::SMALL, 400, c.dim);
                ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), ty::HEAD, 600, c.text);
            }
        }
        Island::Disk => {
            title(ui, &mut a, "");
            let foot = if compact { a } else { quick::footer(&mut a) };
            for d in &st.stats.disks {
                let r = a.cut_top(DISK);
                a.cut_top(GAP);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let label = if d.label.is_empty() { tr("Disk") } else { &d.label };
                let name = format!("{label} {}", whole(format!("({}:)", d.letter)));
                let mut t = q.cut_top(20.0);
                let facts = format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free)));
                ui.right(&facts, t.cut_right(ui.p.measure(&facts, ty::SMALL, 400).ceil() + 1.0), ty::SMALL, 400, c.dim);
                t.cut_right(8.0);
                ui.text(&name, t, ty::BODY, 600, c.text);
                let mut line = rect(q.x, q.bottom() - 15.0, q.w, 17.0);
                let heat = d.heat.filter(|_| st.cfg.bar.temperatures).map(|h| (degrees(st, h.now), h.warning.map_or(c.dim, |w| heat_against(&c, h.now, w, c.dim))));
                if let Some((t, col)) = &heat {
                    ui.right(t, line.cut_right(ui.p.measure(t, ty::SMALL, 600).ceil() + 1.0), ty::SMALL, 600, *col);
                    line.cut_right(10.0);
                }
                meter(ui, rect(line.x, line.y + 5.0, line.w, 7.0), 1.0 - d.free as f32 / d.total.max(1) as f32);
                if compact {
                    return;
                }
                let s = ui.spot(r, &name, round::CARD, Act::Url(format!("{}:\\", d.letter)));
                s.detail = heat.map_or(String::new(), |h| format!("{} {}", tr("Temperature"), h.0));
            }
            if compact {
                ui.center(tr("Not available"), a, ty::BODY, 400, c.dim);
                return;
            }
            ui.button(foot, None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::ScreenTime if compact => {
            title(ui, &mut a, tr("Today"));
            ui.text(&span(st.screen.total(st.today())), a, ty::HERO, 600, c.text);
        }
        Island::ScreenTime => screen(ui, a),
        Island::Ai => {
            let what = match st.cfg.ai.count {
                // Each ring says it.
                _ if compact => "",
                Count::Left => tr("What is left"),
                Count::Used => tr("What is used"),
            };
            title(ui, &mut a, what);
            if compact {
                rings(ui, a);
            } else {
                limits(ui, a);
            }
        }
        Island::Batteries => {
            title(ui, &mut a, "");
            if compact {
                batteries::part(ui, a);
            } else {
                batteries::panel(ui, a);
            }
        }
        Island::Wallpaper => {
            title(ui, &mut a, "");
            let foot = quick::footer(&mut a);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, wallpaper_height(st.wallpapers.len())));
        }
        Island::Apps => {
            let tasks = st.tasks_on(ui.ctx.monitor);
            let rest = &tasks[ui.ctx.apps.min(tasks.len())..];
            for (n, t) in rest.iter().enumerate() {
                let r = rect(12.0 + (n % 5) as f32 * 84.0, 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, round::CONTROL, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                ui.picture(&IconRef::App(t.id.clone()), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), ty::CAPTION, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

/// How full something is, as a line.
fn meter(ui: &Ui, r: Rect, v: f32) {
    ui.meter(r, v, ui.c.track, load_color(&ui.c, v));
}
/// A load now and in the last minute.
fn load(ui: &mut Ui, a: &mut Rect, v: f32, past: &std::collections::VecDeque<f32>) {
    let mut r = a.cut_top(CHART);
    a.cut_top(GAP);
    ui.card(r);
    r = r.inset(14.0, 12.0);
    ui.text(&percent(v), r.cut_left(86.0), ty::HERO, 600, ui.c.text);
    ui.p.chart(r, &history(past, 60), 2.0, load_color(&ui.c, v), true);
}

type Fact = (&'static str, String, Color);
fn heat(st: &State, c: &Palette, t: Option<f32>) -> Option<Fact> {
    t.map(|t| (tr("Temperature"), degrees(st, t), heat_text(c, t, c.text)))
}
fn fan(c: &Palette, rpm: Option<u32>) -> Option<Fact> {
    // Many fans stand still until it gets warm.
    rpm.map(|n| (tr("Fan"), if n == 0 { tr("Off").into() } else { format!("{n} {}", tr("rpm")) }, c.text))
}
/// What is known, side by side. Each gets the room its words need, and the same share of the rest.
fn facts(ui: &mut Ui, mut r: Rect, all: &[Option<Fact>]) {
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
fn padded_fact(ui: &mut Ui, r: Rect, pad: f32, label: &str, value: &str, col: Color) {
    ui.card(r);
    let q = r.inset(pad, 9.0);
    ui.text(label, rect(q.x, q.y, q.w, 18.0), ty::SMALL, 400, ui.c.dim);
    ui.text(value, rect(q.x, q.y + 18.0, q.w, 20.0), ty::HEAD, 600, col);
}

fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(CHART);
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
    let s = if p < 9.95 { format!("{p:.1}") } else { format!("{p:.0}") };
    smooth_core::i18n::percent(if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s })
}
/// Part of all the memory, and how much that is.
fn of_memory(st: &State, v: u64) -> String {
    format!("{} · {}", share(v as f32 / st.stats.mem_total.max(1) as f32), bytes(v))
}
fn can_end(exe: &str) -> bool {
    let own = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    smooth_platform::util::can_end(exe, &std::env::var("SystemRoot").unwrap_or_default(), &own)
}
fn top(ui: &mut Ui, mut a: Rect, by: Top) {
    let (st, c) = (ui.st, ui.c);
    let title = match by {
        Top::Memory => tr("Takes the most memory"),
        Top::Processor => tr("Works the hardest"),
        Top::Gpu => tr("Uses the graphics card most"),
    };
    ui.text(title, a.cut_top(28.0), ty::SMALL, 600, c.dim);
    a.cut_top(6.0);
    match st.top.get(&by) {
        None => {
            ui.waits(a);
            for n in (0..TOP).take_while(|n| (n + 1) as f32 * 38.0 <= a.h + 1.0) {
                ui.bones(rect(a.x, a.y + n as f32 * 38.0, a.w, 38.0), 24.0, 1, n);
            }
        }
        Some(v) if v.is_empty() => ui.text(tr("Nothing here"), rect(a.x, a.y, a.w, 38.0f32.min(a.h.max(0.0))), ty::BODY, 400, c.faint),
        Some(_) => {}
    }
    for p in st.top.get(&by).into_iter().flatten().take(TOP) {
        // On a small screen there is no room for all.
        if a.h < 37.0 {
            break;
        }
        let mut r = a.cut_top(38.0);
        if by == Top::Memory && can_end(&p.exe) {
            let ask = Act::Open(What::Menu(Menu::EndProgram(p.exe.clone())));
            ui.spot(r, &format!("{}, {}", st.app_name(&p.exe), tr("End task")), round::SMALL, ask);
        }
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        let (value, wide) = if by == Top::Memory { (of_memory(st, p.memory), 112.0) } else { (share(p.load), 74.0) };
        ui.right(&value, r.cut_right(wide), ty::SMALL, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, ty::BODY, 400, c.text);
    }
    // What the list does not name: Windows itself, drivers, services and the smaller programs.
    let listed: u64 = st.top.get(&by).into_iter().flatten().take(TOP).map(|p| p.memory).sum();
    if by == Top::Memory && listed > 0 && a.h >= 37.0 {
        let mut r = a.cut_top(38.0);
        r.cut_left(36.0);
        ui.right(&of_memory(st, st.stats.mem_used.saturating_sub(listed)), r.cut_right(112.0), ty::SMALL, 600, c.dim);
        ui.text(tr("Windows and everything else"), r, ty::BODY, 400, c.dim);
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else {
        ui.pin(&mut a.cut_top(28.0), &What::Weather);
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
        for n in 0..5 {
            ui.bones(a.cut_top(27.0), 16.0, 1, n);
        }
        return;
    };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    let mut side = rect(h.x, h.y, h.w, 42.0);
    ui.pin(&mut side, &What::Weather);
    h.w = side.w;
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), ty::HERO, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), ty::HEAD, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), ty::SMALL, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    let metrics = [(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h"))), (tr("Humidity"), smooth_core::i18n::percent(w.humidity.round()))];
    for (i, (mut r, (l, v))) in row.into_iter().zip(metrics).enumerate() {
        let lw = ui.p.measure(l, ty::SMALL, 400) + 5.0;
        let space = (r.w - lw - ui.p.measure(&v, ty::SMALL, 600)).max(0.0);
        r.cut_left(space * i as f32 / 2.0);
        ui.text(l, r.cut_left(lw), ty::SMALL, 400, c.faint);
        ui.text(&v, r, ty::SMALL, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), ty::CAPTION, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), ty::BODY, 600, c.text);
        ui.center(&if *rain >= 10.0 { smooth_core::i18n::percent(rain.round()) } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), ty::CAPTION, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(108.0), ty::BODY, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&degrees(st, *l), r.cut_left(38.0), ty::SMALL, 400, c.dim);
        ui.text(&degrees(st, *h), r.cut_right(36.0), ty::SMALL, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 20.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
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

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(24.0);
    a.cut_top(GAP);
    back(ui, &mut h, Island::ScreenTime);
    ui.pin(&mut h, &What::Widget(Island::ScreenTime));
    let next = h.cut_right(30.0).center(28.0, 28.0);
    if st.screen_day < 0 {
        ui.icon_button(next, g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        ui.p.icon(g::RIGHT, next, 15.0, c.faint);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, ty::HEAD, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), ty::HERO, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), ty::SMALL, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(GAP);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, round::TINY, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, round::TINY, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            ty::CAPTION,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), round::SMALL, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, TOP);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), ty::BODY, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), ty::SMALL, 600, c.text);
        ui.text(&st.app_name(&id), r, ty::BODY, 400, c.text);
    }
}

// AI usage.

/// The name of an account, above its limits.
const NAME: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 21.0;
const PRESS: f32 = 40.0;

/// The part of an account below its name.
enum Row {
    Limit(Window),
    Line(String, Color),
    /// A limit that nobody knows yet.
    Wait,
    /// A line with something to press next to it.
    Press(String, &'static str, Act),
}
impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Limit(_) | Row::Wait => LIMIT,
            Row::Line(..) => LINE,
            Row::Press(..) => PRESS,
        }
    }
}
struct Card {
    name: String,
    maker: String,
    /// What the plan is called.
    plan: String,
    /// How old the numbers are, when that is worth knowing.
    old: String,
    rows: Vec<Row>,
}
impl Card {
    fn height(&self) -> f32 {
        24.0 + NAME + self.rows.iter().map(Row::height).sum::<f32>()
    }
}

/// What a limit counts, by how long it runs.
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
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {}", window_name(w), tr("runs out in {} at this pace").replace("{}", &span(s))))
}
fn plan_card(st: &State, p: &Plan) -> Card {
    let (c, now) = (&st.pal, smooth_platform::util::now());
    let mut rows: Vec<Row> = p.windows.iter().map(|w| Row::Limit(w.current(now))).collect();
    let old = now - p.seen;
    let stale = old > 1500 && p.seen > 0;
    if let Some(t) = st.ai.readings.values().find(|r| r.plans.iter().any(|x| x.id == p.id)).and_then(|r| r.trouble).filter(|_| stale) {
        rows.push(Row::Line(why_not(t).into(), c.warn));
    }
    rows.extend(trouble(p, now).map(|t| Row::Line(t, c.warn)));
    if !p.credits.is_empty() {
        rows.push(Row::Line(format!("{}: {}", tr("Credits"), whole(p.credits.clone())), c.dim));
    }
    if p.spare > 0 {
        let text = plural(p.spare as u64, "saved reset", "saved resets");
        rows.push(if p.id == "codex" && !st.ai.resetting { Row::Press(text, tr("Use one"), Act::Open(What::Menu(Menu::UseReset))) } else { Row::Line(text, c.dim) });
    }
    rows.extend(st.warm_line(&p.id).map(|(text, press)| if press { Row::Press(text, tr("Start now"), Act::WarmUp(p.id.clone())) } else { Row::Line(text, c.dim) }));
    Card {
        name: p.name.clone(),
        maker: p.maker.clone(),
        plan: st.cfg.ai.plan_name(p).into(),
        old: if stale { tr("{} ago").replace("{}", &smooth_core::i18n::rough(old)) } else { String::new() },
        rows,
    }
}
/// Why a service has no numbers. One that is not on this PC is nothing to talk about here.
pub fn why_not(t: Trouble) -> &'static str {
    match t {
        Trouble::Missing => tr("Not on this PC"),
        Trouble::SignedOut => tr("Not signed in. Sign in with its own tool"),
        Trouble::Unreadable => tr("Could not read the limits"),
    }
}
fn accounts(st: &State) -> impl Iterator<Item = &Plan> {
    st.ai.accounts.iter().zip(seats(&st.cfg.ai, &st.ai.accounts)).filter_map(|(p, seat)| (seat != Seat::Hidden).then_some(p))
}

fn rings(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let now = smooth_platform::util::now();
    let mut plans = accounts(st).peekable();
    let mut unheard = st.unheard().peekable();
    if plans.peek().is_none() && unheard.peek().is_none() {
        ui.center(tr("No limits found"), a, ty::BODY, 400, c.dim);
    }
    for p in plans {
        let mut r = a.cut_top(ACCOUNT);
        let ring = r.cut_left(36.0);
        if let Some(w) = p.main(st.cfg.ai.number, now) {
            let v = w.used / 100.0;
            ui.p.ring(ring.cx(), ring.cy(), 12.0, 2.2, st.cfg.ai.shown(v), load_color(&c, v), load_track(&c, v));
            let value = limit(&st.cfg.ai, w.used);
            ui.right(&value, r.cut_right(ui.p.measure(&value, ty::BODY, 600) + 4.0), ty::BODY, 600, c.text);
        } else {
            ui.right(tr("Not available"), r.cut_right(112.0), ty::SMALL, 400, c.dim);
        }
        ui.text(&p.name, r.inset(6.0, 0.0), ty::BODY, 400, c.text);
    }
    for name in unheard {
        let mut r = a.cut_top(ACCOUNT);
        ui.waits(r);
        ui.bone(r.cut_left(36.0).center(24.0, 24.0));
        ui.bone(r.cut_right(40.0).center(34.0, 10.0));
        ui.text(name, r.inset(6.0, 0.0), ty::BODY, 400, c.dim);
    }
}

fn cards(st: &State) -> Vec<Card> {
    let mut v: Vec<Card> = accounts(st).map(|p| plan_card(st, p)).collect();
    v.extend(st.unheard().map(|name| Card { name: name.into(), maker: name.into(), plan: String::new(), old: String::new(), rows: vec![Row::Wait, Row::Wait] }));
    for (s, r) in st.ai.readings.iter().filter(|(_, r)| r.plans.is_empty()) {
        if let Some(t) = r.trouble.filter(|t| *t != Trouble::Missing) {
            let name = s.name();
            v.push(Card { name: name.into(), maker: name.into(), plan: String::new(), old: String::new(), rows: vec![Row::Line(why_not(t).into(), st.pal.warn)] });
        }
    }
    v
}
fn cards_height(cards: &[Card]) -> f32 {
    if cards.is_empty() {
        return 160.0;
    }
    cards.iter().map(Card::height).sum::<f32>() + (cards.len() - 1) as f32 * GAP
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let mut foot = quick::footer(&mut a);
    quick::refresh(ui, &mut foot, Asked::Ai, Act::AiRefresh);
    ui.button(foot, None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
    let cards = cards(st);
    if cards.is_empty() {
        return ui.empty(a, g::BOLT, tr("No limits found"), tr("Sign in to an AI tool on this PC"));
    }
    ui.out.body = Some((a, cards_height(&cards)));
}
fn card(ui: &mut Ui, r: Rect, card: &Card) {
    let (st, c, now) = (ui.st, ui.c, smooth_platform::util::now());
    ui.card(r);
    let mut q = r.inset(15.0, 12.0);
    let mut h = q.cut_top(NAME);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let icon = h.cut_left(22.0);
    match st.ai_icon(&card.maker) {
        Some(i) => ui.picture(&i, icon),
        None => letter(ui.p, &c, &card.maker, icon),
    }
    h.cut_left(9.0);
    if !card.old.is_empty() {
        let w = ui.p.measure(&card.old, ty::CAPTION, 400) + 4.0;
        ui.right(&card.old, h.cut_right(w), ty::CAPTION, 400, c.faint);
    }
    let w = (ui.p.measure(&card.name, ty::BODY, 600) + 8.0).min(h.w);
    ui.text(&card.name, h.cut_left(w), ty::BODY, 600, c.text);
    if !card.plan.is_empty() {
        ui.text(&card.plan, h, ty::SMALL, 400, c.faint);
    }
    for row in &card.rows {
        let mut l = q.cut_top(row.height());
        let w = match row {
            Row::Limit(w) => w,
            Row::Wait => {
                let t = l.cut_top(20.0);
                ui.bone(rect(t.x, t.cy() - 5.0, 76.0, 10.0));
                ui.bone(rect(t.right() - 34.0, t.cy() - 5.0, 34.0, 10.0));
                ui.bone(rect(l.x, l.y + 5.0, l.w, 7.0));
                continue;
            }
            Row::Line(text, col) => {
                ui.text(text, l, ty::SMALL, 400, *col);
                continue;
            }
            Row::Press(text, label, act) => {
                let b = l.cut_right(ui.button_width(None, label)).center(ui.button_width(None, label), 30.0);
                ui.button(b, None, label, Kind::Normal, act.clone()).detail = format!("{}, {text}", card.name);
                l.cut_right(8.0);
                ui.text(text, l, ty::SMALL, 400, c.dim);
                continue;
            }
        };
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(44.0), ty::BODY, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => tr("resets in {}").replace("{}", &span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, ty::SMALL, 400) + 6.0;
        let at = t.cut_right(long);
        ui.right(&when, at, ty::SMALL, 400, c.faint);
        if left > 0 {
            // The exact time, for whoever points at it.
            let spot = ui.icon_spot(at, &st.moment(w.resets_at), round::TINY, Act::None);
            spot.glow = None;
            spot.detail = when.clone();
        }
        ui.text(&window_name(w), t, ty::BODY, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.meter(bar, shown, load_track(&c, v), load_color(&c, v));
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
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
    let (st, c) = (ui.st, ui.c);
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        ui.upright(keys, |ui, keys| {
            super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)))
        });
    }
    let cols = preview_columns(ui.ctx.w);
    let rows = list.len().div_ceil(cols).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % cols) as f32 * 236.0, 13.0 + (n / cols) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, round::CONTROL, c.accent.alpha(0.18));
        }
        ui.spot(r, &w.title, round::CONTROL, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, ty::SMALL, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    ui.p.fill(shot, round::SMALL, ui.c.card);
    if !w.minimized {
        ui.out.thumbs.push((w.hwnd, shot));
    } else if let Some(id) = ui.st.owner.get(&w.hwnd) {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.p.fill_gradient(shot, round::SMALL, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.08))], true);
                ui.p.image(&cover.1, shot.center(side, side), round::SMALL, 1.0);
                return;
            }
        }
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if let What::Joined(i) = w {
        a.cut_top(AIR);
        for (n, &part) in st.cfg.bar.parts(i).iter().enumerate() {
            if n > 0 {
                let gap = a.cut_top(SECTION_GAP);
                ui.p.fill(rect(gap.x, gap.cy(), gap.w, 1.0), 0.0, ui.c.line);
            }
            let r = a.cut_top(section_height(st, part));
            ui.spot(r, super::settings::island_name(part), round::CARD, Act::Open(What::Widget(part)));
            widget(ui, r, part, true);
        }
        return;
    }
    if *w == What::Widget(Island::Ai) {
        for c in cards(st) {
            card(ui, a.cut_top(c.height()), &c);
            a.cut_top(GAP);
        }
        return;
    }
    if *w == What::Widget(Island::Batteries) {
        return batteries::rows(ui, a);
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(80.0).columns(3, 8.0)) {
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, round::CONTROL, 1.0),
                None => ui.p.fill(r, round::CONTROL, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, round::CONTROL, Act::Wallpaper(p.clone()));
        }
        a.cut_top(8.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn joined_panels_follow_every_part_and_scroll_on_short_screens() {
        use crate::views::{topic, topics};
        use Island::*;
        let mut st = example();
        st.cfg.bar.order.extend([Ai, ScreenTime, Network]);
        for i in [Cpu, Ai, ScreenTime, Network] {
            st.cfg.bar.join(Memory, i);
        }
        let panel = What::Joined(Memory);
        let ctx = Ctx { apps: 0, monitor: 1, w: 900.0, h: 540.0 };
        let (width, height) = size(&st, ctx, &panel);
        assert_eq!(width, size(&st, ctx, &What::Widget(Cpu)).0);
        assert!(height < joined_height(&st, Memory) && height <= ctx.h - 90.0);
        let full = Ctx { h: 1600.0, ..ctx };
        assert_eq!(size(&st, full, &panel).1, joined_height(&st, Memory) + 2.0 * PAD);
        for bit in [topic::STATS, topic::SCREEN, topic::AI, topic::CLOCK] {
            assert_ne!(topics(&st, &What::Island(Memory)) & bit, 0);
            assert_ne!(topics(&st, &panel) & bit, 0);
        }
        assert_ne!(topics(&st, &panel) & topic::NET, 0);
        assert_eq!(topics(&st, &What::Widget(Memory)) & topic::AI, 0);
    }

    #[test]
    fn lists_leave_gaps_only_between_rows() {
        assert_eq!([0, 1, 3, 4, 12].map(wallpaper_height), [0.0, 80.0, 80.0, 168.0, 344.0]);
        let card = || Card { name: String::new(), maker: String::new(), plan: String::new(), old: String::new(), rows: vec![] };
        let cards = [card(), card()];
        assert_eq!(cards_height(&cards[..1]), cards[0].height());
        assert_eq!(cards_height(&cards), 2.0 * cards[0].height() + GAP);
    }

    #[test]
    fn screen_time_counts_only_the_apps_on_the_chosen_day() {
        let mut st = example();
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
        let height = |st: &State| size(st, ctx, &What::Widget(Island::ScreenTime)).1;
        let empty = height(&st);
        for n in 0..8 {
            st.screen.add(st.today(), &n.to_string(), 60);
            assert_eq!(height(&st), empty + n.min(5) as f32 * 38.0);
        }
        st.screen_day = -1;
        assert_eq!(height(&st), empty);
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
    fn limits_are_named_by_how_long_they_run() {
        let w = |label: &str, length| window_name(&Window { label: label.into(), used: 0.0, resets_at: 0, length });
        assert_eq!([w("", 18000), w("", 7 * 86400), w("", 28 * 86400), w("", 86400), w("", 0), w("Chat", 0)], ["5 hours", "Week", "Month", "Day", "Limit", "Chat"].map(String::from));
        assert_eq!(w("Fable", 7 * 86400), "Week · Fable");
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
    fn previews_wrap_on_a_portrait_screen() {
        let mut st = example();
        for hwnd in 2..=4 {
            st.owner.insert(hwnd, "Player".into());
            st.wins.push(Win { hwnd, ..st.wins[0].clone() });
        }
        let ctx = Ctx { w: 831.0, h: 1440.0, monitor: 1, apps: 1 };
        assert_eq!(size(&st, ctx, &What::Windows("Player".into())), (728.0, 372.0 + TRANSPORT));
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
}

fn prayers(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    title(ui, a.cut_top(HEAD), tr("Prayer times"), town);
    let Some(p) = &st.praying else { return };
    ui.text(&p.hijri.map_or(String::new(), hijri_text), a.cut_top(18.0), ty::SMALL, 400, c.dim);
    a.cut_top(6.0);
    let (next, _) = smooth_core::prayer::next(&p.times, p.tomorrow_fajr, smooth_core::date::minutes(st.now));
    for (i, t) in p.times.iter().enumerate() {
        let r = a.cut_top(36.0).inset(0.0, 2.0);
        if i == next {
            ui.card(r);
        }
        let mut q = r.inset(12.0, 0.0);
        ui.right(&st.clock(*t), q.cut_right(100.0), ty::BODY, 600, if i == next { c.accent } else { c.text });
        ui.text(prayer_name(i), q, ty::BODY, if i == next { 600 } else { 400 }, c.text);
    }
}
