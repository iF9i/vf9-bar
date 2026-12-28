//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{Color, Palette};
use smooth_core::config::Island;
use smooth_core::i18n::{capital, span, tr, weekday, weekday_short, whole};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::stats::Top;
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const TOP: usize = 6;
const CHART: f32 = 80.0;
/// A row of facts under a chart.
const FACTS: f32 = 56.0;
const FACT_PAD: f32 = 12.0;
const TRANSPORT: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 376.0),
        What::Prayer => (300.0, PAD * 2.0 + 54.0 + 5.0 * 36.0),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(4) as f32;
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory => (340.0, PAD * 2.0 + 30.0 + 92.0 + 34.0 + TOP as f32 * 38.0),
            Island::Cpu => (384.0, (PAD * 2.0 + 30.0 + 92.0 + FACTS + 10.0 + 34.0 + TOP as f32 * 38.0).min(max)),
            Island::Gpu if st.stats.gpu.is_none() => (384.0, 130.0),
            Island::Gpu => (384.0, (PAD * 2.0 + 30.0 + 92.0 + 2.0 * (FACTS + 10.0) + 34.0 + TOP as f32 * 38.0).min(max)),
            Island::Network => (340.0, PAD * 2.0 + 30.0 + 150.0 + 66.0),
            Island::Disk => (330.0, PAD * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * 72.0 + 40.0),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    // The name of a part can be long.
    let w = (ui.p.measure(right, ty::SMALL, 400) + 4.0).min(h.w - ui.p.measure(s, ty::HEAD, 600) - 14.0);
    ui.right(right, h.cut_right(w), ty::SMALL, 400, ui.c.dim);
    ui.text(s, h, ty::HEAD, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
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
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            top(ui, a, Top::Memory);
        }
        Island::Cpu => {
            let p = &st.stats.processor;
            title(ui, &mut a, tr("Processor"), &p.name);
            load(ui, &mut a, st.stats.cpu, &st.cpu);
            let mut r = a.cut_top(FACTS);
            a.cut_top(10.0);
            let clock = p.mhz.map_or("–".into(), |m| {
                let s = format!("{:.2}", m as f32 / 1000.0);
                whole(format!("{} {}", if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }, tr("GHz")))
            });
            if p.sensors.temperature.is_none() {
                fact(ui, r.cut_left(112.0), tr("Clock speed"), &clock, c.text);
                r.cut_left(10.0);
                ui.card(r);
                let q = r.inset(12.0, 9.0);
                ui.text(tr("Temperature"), rect(q.x, q.y, q.w, 18.0), ty::SMALL, 400, c.dim);
                ui.text(tr("Needs HWiNFO or Core Temp"), rect(q.x, q.y + 19.0, q.w, 18.0), ty::SMALL, 400, c.text);
                let s = ui.spot(r, tr("Temperature"), round::CARD, Act::Open(What::Settings(Page::Bar)));
                s.detail = tr("Needs HWiNFO or Core Temp").into();
            } else {
                facts(ui, r, &[heat(st, &c, p.sensors.temperature), Some((tr("Clock speed"), clock, c.text)), fan(&c, p.sensors.fan)]);
            }
            top(ui, a, Top::Processor);
        }
        Island::Gpu => {
            let Some(g) = &st.stats.gpu else {
                title(ui, &mut a, tr("Graphics card"), "");
                ui.center(tr("Not available"), a, ty::BODY, 400, c.dim);
                return;
            };
            title(ui, &mut a, tr("Graphics card"), &g.name);
            load(ui, &mut a, g.load, &st.gpu);
            let r = a.cut_top(FACTS);
            a.cut_top(10.0);
            ui.card(r);
            let mut q = r.inset(12.0, 9.0);
            let mut t = q.cut_top(18.0);
            ui.right(&format!("{} / {}", bytes(g.used), bytes(g.total)), t.cut_right(150.0), ty::SMALL, 600, c.text);
            ui.text(tr("Video memory"), t, ty::SMALL, 400, c.dim);
            meter(ui, rect(q.x, q.bottom() - 10.0, q.w, 7.0), g.used as f32 / g.total.max(1) as f32);
            let r = a.cut_top(FACTS);
            a.cut_top(10.0);
            facts(ui, r, &[heat(st, &c, g.temperature), fan(&c, g.fan)]);
            top(ui, a, Top::Gpu);
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), ty::CAPTION, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), ty::SMALL, 400, c.dim);
                ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), ty::HEAD, 600, c.text);
            }
        }
        Island::Disk => {
            title(ui, &mut a, tr("Disks"), "");
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(72.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = if d.label.is_empty() { format!("{} {}", tr("Disk"), whole(format!("({}:)", d.letter))) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free))), t.cut_right(180.0), ty::SMALL, 400, c.dim);
                ui.text(&name, t, ty::BODY, 600, c.text);
                meter(ui, rect(q.x, q.bottom() - 10.0, q.w, 7.0), 1.0 - d.free as f32 / d.total.max(1) as f32);
                ui.spot(r, &name, round::CARD, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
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
    ui.p.fill(r, r.h / 2.0, ui.c.track);
    ui.p.fill(rect(r.x, r.y, (r.w * v.min(1.0)).max(r.h), r.h), r.h / 2.0, load_color(&ui.c, v));
}
/// A load now and in the last minute.
fn load(ui: &mut Ui, a: &mut Rect, v: f32, past: &std::collections::VecDeque<f32>) {
    let mut r = a.cut_top(CHART);
    a.cut_top(12.0);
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
    const GAP: f32 = 8.0;
    let known: Vec<_> = all.iter().flatten().collect();
    let need: Vec<f32> = known.iter().map(|f| ui.p.measure(f.0, ty::SMALL, 400).max(ui.p.measure(&f.1, ty::HEAD, 600)).ceil() + 2.0 * FACT_PAD + 1.0).collect();
    let rest = r.w - need.iter().sum::<f32>() - GAP * known.len().saturating_sub(1) as f32;
    for ((label, value, col), w) in known.iter().zip(&need) {
        fact(ui, r.cut_left(w + rest / known.len() as f32), label, value, *col);
        r.cut_left(GAP);
    }
}
fn fact(ui: &mut Ui, r: Rect, label: &str, value: &str, col: Color) {
    ui.card(r);
    let q = r.inset(FACT_PAD, 9.0);
    ui.text(label, rect(q.x, q.y, q.w, 18.0), ty::SMALL, 400, ui.c.dim);
    ui.text(value, rect(q.x, q.y + 18.0, q.w, 20.0), ty::HEAD, 600, col);
}

fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(CHART);
    a.cut_top(12.0);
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
fn top(ui: &mut Ui, mut a: Rect, by: Top) {
    let (st, c) = (ui.st, ui.c);
    let title = match by {
        Top::Memory => tr("Takes the most memory"),
        Top::Processor => tr("Works the hardest"),
        Top::Gpu => tr("Uses the graphics card most"),
    };
    ui.text(title, a.cut_top(28.0), ty::SMALL, 600, c.dim);
    a.cut_top(6.0);
    for p in st.top.iter().take(TOP) {
        // On a small screen there is no room for all.
        if a.h < 37.0 {
            break;
        }
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&if by == Top::Memory { bytes(p.memory) } else { share(p.load) }, r.cut_right(74.0), ty::SMALL, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, ty::BODY, 400, c.text);
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), ty::HERO, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), ty::HEAD, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), ty::SMALL, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in
        row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h"))), (tr("Humidity"), smooth_core::i18n::percent(w.humidity.round()))])
    {
        let lw = ui.p.measure(l, ty::SMALL, 400) + 5.0;
        ui.text(l, r, ty::SMALL, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), ty::SMALL, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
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
        ui.right(&degrees(st, *h), r.cut_right(36.0), ty::SMALL, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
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
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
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
    a.cut_top(8.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, round::TINY, c.card);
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
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), round::SMALL, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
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
    let rows = list.len().div_ceil(4).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * step, PREVIEW.0, step - 6.0);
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
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, round::CONTROL, 1.0),
                None => ui.p.fill(r, round::CONTROL, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, round::CONTROL, Act::Wallpaper(p.clone()));
        }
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
}

fn prayers(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    title(ui, &mut a, tr("Prayer times"), town);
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
