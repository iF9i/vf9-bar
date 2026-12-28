//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;
const CHOICE: f32 = 44.0;
const DEVICE: f32 = 48.0;
const PASSWORD: f32 = 46.0;
pub const FOOT: f32 = 36.0 + GAP;

/// How many rows stand in for those that are still looked for.
const FIRST: usize = 3;

fn wifi_height(st: &State) -> f32 {
    let n = &st.net;
    if n.wifi != Some(true) {
        return 96.0;
    }
    if n.blocked {
        return 150.0;
    }
    if n.networks.is_empty() {
        return if n.scanned { 96.0 } else { FIRST as f32 * DEVICE };
    }
    let ask = n.networks.iter().any(|w| st.wifi_ask.as_ref() == Some(&w.ssid));
    n.networks.len() as f32 * DEVICE + if ask { PASSWORD } else { 0.0 }
}

fn bluetooth_height(st: &State) -> f32 {
    if st.net.bluetooth != Some(true) || st.net.devices.is_empty() {
        if st.net.listed || st.net.bluetooth != Some(true) {
            96.0
        } else {
            FIRST as f32 * DEVICE
        }
    } else {
        st.net.devices.len() as f32 * DEVICE
    }
}

fn sound_height(st: &State) -> f32 {
    28.0 + st.sound.devices.len() as f32 * CHOICE + 12.0 + 28.0 + 4.0 + session_height(st)
}

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

/// The icons Quick settings lists. With an island the bar below already has them.
fn listed_tray(st: &State) -> Vec<usize> {
    if st.cfg.bar.floats_home() {
        vec![]
    } else {
        tray(st)
    }
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Change::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.icon_spot(q, &tip, round::SMALL, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let page = PAD * 2.0 + 48.0 + FOOT;
    let h = match q {
        Quick::Main => {
            let sliders = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
            PAD * 2.0 + 2.0 * 62.0 + 8.0 + 12.0 + sliders * 48.0 + 152.0 + tray_height(listed_tray(st).len()) + 36.0
        }
        Quick::Wifi => (page + wifi_height(st)).min(440.0),
        Quick::Bluetooth => (page + bluetooth_height(st)).min(440.0),
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (page + sound_height(st)).min(620.0),
        Quick::Power => (page + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len().max(1) as f32 * CHOICE).min(520.0),
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, ty::BODY, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            ui.button(footer(&mut a), None, tr("Sound settings"), Kind::Normal, Act::Url("ms-settings:sound".into()));
            ui.out.body = Some((a, sound_height(ui.st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, ty::HEAD, 600, ui.c.text);
}

pub fn footer(a: &mut Rect) -> Rect {
    let mut foot = a.cut_bottom(FOOT);
    foot.cut_top(GAP);
    foot
}
/// The button at the left of a footer that asks again, and says so while that goes on.
pub fn refresh(ui: &mut Ui, foot: &mut Rect, what: Asked, act: Act) {
    let r = foot.cut_left(132.0);
    foot.cut_left(8.0);
    if ui.st.refreshing(what) {
        ui.button(r, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
    } else {
        ui.button(r, Some(g::REFRESH), tr("Refresh"), Kind::Normal, act);
    }
}

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    ui.p.fill(r, round::CARD, if on { c.accent.alpha(0.24) } else { c.card });
    if !matches!(act, Act::None) {
        ui.spot(r, &format!("{title}: {sub}"), round::CARD, act).role = Role::Toggle(on);
    }
    let mut a = r.inset(8.0, 0.0);
    let i = a.cut_left(32.0).center(32.0, 32.0);
    ui.p.circle(i.cx(), i.cy(), 16.0, if on { c.accent } else { c.track });
    ui.p.icon(glyph, i, 16.0, if on { c.on_accent } else { c.text });
    a.cut_left(6.0);
    if let Some(m) = more {
        let b = a.cut_right(16.0);
        a.cut_right(8.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.icon_spot(rect(a.right(), r.y, r.right() - a.right(), r.h), &format!("{title}: {}", tr("more")), round::CARD, m);
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), ty::BODY, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), ty::CAPTION, 400, c.dim);
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.fill(r, round::CONTROL, if lit { c.accent } else { c.card });
    // A long name takes two lines, and the glyph makes room for it.
    let (w, ink) = (r.w - 6.0, if lit { c.on_accent } else { c.dim });
    let long = ui.p.measure(label, ty::CAPTION, 400) > w;
    ui.p.icon(glyph, rect(r.x, r.y + if long { 4.0 } else { 9.0 }, r.w, 24.0), 17.0, if lit { c.on_accent } else { c.text });
    let at = rect(r.x + 3.0, r.bottom() - if long { 34.0 } else { 25.0 }, w, if long { 30.0 } else { 16.0 });
    ui.p.text(label, at, TextStyle { wrap: long, ..Ui::style(ty::CAPTION, 400, ink, Align::Center) });
    let s = ui.spot(r, label, round::CONTROL, act);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn tray_height(n: usize) -> f32 {
    if n == 0 {
        0.0
    } else {
        28.0 + n.div_ceil(TRAY_COLS) as f32 * 42.0 + 8.0
    }
}

fn background(ui: &mut Ui, mut a: Rect, icons: &[usize]) {
    let c = ui.c;
    if !icons.is_empty() {
        let mut heading = a.cut_top(28.0).inset(4.0, 0.0);
        let label = tr("Pin icons");
        let width = ui.p.measure(label, ty::BODY, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        ui.text(tr("In the background"), heading, ty::SMALL, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(38.0, 38.0));
            }
        }
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let n = &st.net;
    let row = a.cut_top(62.0).columns(2, 8.0);
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            wide(ui, row[0], if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
        }
        w => wide(
            ui,
            row[0],
            net_glyph(st),
            tr("Network"),
            name,
            n.online,
            if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
            w.map(|_| Act::Open(What::Quick(Quick::Wifi))),
        ),
    }
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    wide(ui, row[1], g::BLUETOOTH, tr("Bluetooth"), sub, bt, n.bluetooth.map_or(Act::None, |on| Act::Bluetooth(!on)), n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth))));
    a.cut_top(8.0);
    let row = a.cut_top(62.0).columns(2, 8.0);
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    wide(
        ui,
        row[0],
        if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER },
        tr("Sound"),
        out.map_or(tr("No output"), |d| &d.name),
        !st.sound.muted && out.is_some(),
        Act::Mute,
        Some(Act::Open(What::Quick(Quick::Sound))),
    );
    let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    wide(ui, row[1], if saver { g::LEAF } else { g::SPEED }, tr("Power"), plan, saver, Act::Open(What::Quick(Quick::Power)), Some(Act::Open(What::Quick(Quick::Power))));
    a.cut_top(12.0);
    if let Some(s) = brightness(st, ui.ctx) {
        ui.slider(a.cut_top(38.0), s.level, Some(g::SUN), tr("Brightness"), Slide::Brightness(s.monitor));
        a.cut_top(10.0);
    }
    let mut volume = a.cut_top(38.0);
    let button = volume.cut_right(38.0);
    volume.cut_right(6.0);
    ui.slider(volume, if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    a.cut_top(10.0);

    let label = tr("Volume mixer");
    let toggle = ui.icon_button(button, if st.mixer { g::UP } else { g::DOWN }, label, Act::Mixer);
    toggle.role = Role::Toggle(st.mixer);

    let mut foot = a.cut_bottom(36.0);
    let icons = listed_tray(st);
    let height = tray_height(icons.len());
    // There is one scroller. When space runs out, the tray follows the mixer in it.
    let fits = a.h >= 152.0 + height;
    if st.mixer {
        ui.text(label, a.cut_top(28.0).inset(4.0, 0.0), ty::SMALL, 600, c.dim);
        if fits {
            ui.out.body = Some((a.cut_top(112.0), session_height(st)));
            a.cut_top(12.0);
        } else {
            ui.out.body = Some((a, mixer_height(st) + height));
        }
    } else {
        shortcuts(ui, a.cut_top(152.0));
        if !fits {
            ui.out.body = Some((a, height));
        }
    }
    if fits {
        background(ui, a, &icons);
    }
    ui.icon_button(foot.cut_right(36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(foot.cut_right(36.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(foot.cut_right(36.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    ui.pin_at(foot.cut_right(36.0).center(30.0, 30.0), &What::Quick(Quick::Main));
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, ty::SMALL, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), foot, ty::SMALL, 400, c.dim);
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let tiles: [(char, &str, Option<bool>, Act); 8] = [
        (g::BELL, tr("Do not disturb"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Change::new(|c| c.toggle_do_not_disturb()))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (g::BRUSH, if c.dark { tr("Dark") } else { tr("Light") }, Some(c.dark), {
            let dark = c.dark;
            Act::Set(Change::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark }))
        }),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
        (g::ACCESS, tr("Accessibility"), None, Act::Url("ms-settings:easeofaccess".into())),
    ];
    let mut it = tiles.into_iter();
    for _ in 0..2 {
        for r in a.cut_top(66.0).columns(4, 8.0) {
            if let Some((gl, l, on, act)) = it.next() {
                small(ui, r, gl, l, on, act);
            }
        }
        a.cut_top(8.0);
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = footer(&mut a);
    if on {
        refresh(ui, &mut foot, Asked::Wifi, Act::RefreshWifi);
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        let button = a.cut_bottom(36.0).center(180.0, 34.0);
        ui.empty(a, g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(button, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() && !st.net.scanned {
        first(ui, a);
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("No networks found"), "");
    } else {
        ui.out.body = Some((a, wifi_height(st)));
    }
}

/// Rows until the first devices or networks are found.
fn first(ui: &mut Ui, mut a: Rect) {
    ui.waits(a);
    for n in 0..FIRST {
        ui.bones(a.cut_top(DEVICE).inset(12.0, 2.0), 20.0, 2, n);
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, tr("Bluetooth"), st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    ui.button(footer(&mut a), None, tr("Bluetooth settings"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() && !st.net.listed {
        first(ui, a);
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, bluetooth_height(st)));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), ty::TITLE, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), ty::SMALL, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), ty::SMALL, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), ty::SMALL, 600, c.dim);
    ui.button(footer(&mut a), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
    ui.out.body = Some((a, st.plans.len() as f32 * CHOICE));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, round::CONTROL, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, ty::BODY, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, round::CONTROL, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.p.fill(r, round::CONTROL, c.card);
                ui.toggle(r, 12.0, round::CONTROL, on, &label, toggle_pin(key));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, ty::BODY, 400, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(DEVICE).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, round::CONTROL, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), ty::BODY, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), ty::CAPTION, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), ty::BODY, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), ty::CAPTION, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, ty::BODY, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(PASSWORD).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), ty::BODY);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(DEVICE).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), ty::SMALL, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), ty::BODY, if d.connected { 600 } else { 400 }, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), ty::CAPTION, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), ty::SMALL, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(CHOICE).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), ty::SMALL, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Power => {
            for p in &st.plans {
                let r = a.cut_top(CHOICE).inset(0.0, 2.0);
                choice(ui, r, &p.name, p.active, Act::Plan(p.id));
            }
        }
        Quick::Main => {
            if st.mixer {
                sessions(ui, a.cut_top(mixer_height(st)));
            }
            if a.h > 0.0 {
                background(ui, a, &tray(st));
            }
        }
    }
}

fn mixer_height(st: &State) -> f32 {
    session_height(st).max(112.0) + 12.0
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), ty::BODY, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.icon_spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), round::SMALL, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), ty::CAPTION, 400, c.dim);
        ui.text(&name, top, ty::SMALL, 600, c.text);
        let line = r.cut_top(24.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        st.mixer = true;
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 56.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 560.0);
    }

    #[test]
    fn a_large_tray_does_not_make_the_panel_taller_than_the_screen() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1050.0, h: 591.0 };
        st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.5 });
        let mut icon = smooth_platform::tray::Icon::default();
        icon.image = Some(std::sync::Arc::new(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }));
        st.tray = vec![icon; 24];
        assert_eq!(tray_height(tray(&st).len()), 162.0);
        assert_eq!(size(&st, ctx, Quick::Main).1, 567.0);
        st.mixer = true;
        assert_eq!(size(&st, ctx, Quick::Main).1, 567.0);
    }

    #[test]
    fn device_lists_grow_with_their_rows_and_password() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        st.net.wifi = Some(true);
        st.net.bluetooth = Some(true);
        st.net.networks.push(smooth_platform::net::Wifi { ssid: "Library".into(), ..Default::default() });
        st.net.devices.push(Default::default());
        let one = size(&st, ctx, Quick::Wifi).1;
        assert_eq!(size(&st, ctx, Quick::Bluetooth).1, one);
        st.wifi_ask = Some("Library".into());
        assert_eq!(size(&st, ctx, Quick::Wifi).1, one + PASSWORD);
        st.net.devices.push(Default::default());
        assert_eq!(size(&st, ctx, Quick::Bluetooth).1, one + DEVICE);
        st.net.devices.resize(10, Default::default());
        assert_eq!(size(&st, ctx, Quick::Bluetooth).1, 440.0);
        st.net.bluetooth = Some(false);
        assert!(size(&st, ctx, Quick::Bluetooth).1 < 440.0);
    }

    #[test]
    fn power_panel_caps_height_for_many_plans() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        st.plans = (0..12).map(|i| smooth_platform::power::Plan { id: i, name: format!("Plan {i}"), active: i == 0 }).collect();
        assert!(size(&st, ctx, Quick::Power).1 <= 520.0);
    }
}
