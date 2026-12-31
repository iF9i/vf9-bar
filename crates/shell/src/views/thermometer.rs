//! The temperature of the processor: what has to be installed for it, and what is in the way.
use super::update::{FOOT, HEAD, PAD, W};
use crate::helper::trouble;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::helper::{driver, Trouble};
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_platform::sensors::Source;

/// The icon of a line and the room next to it.
const ICON: f32 = 32.0;

type Line = (char, &'static str);

/// What there is to say, and what the button says that does something about it.
fn words(st: &State) -> (Vec<Line>, Option<&'static str>) {
    let driver = (g::DOWNLOAD, tr("Installs PawnIO, a driver some anti-cheats block"));
    let once = (g::SHIELD, tr("Windows asks for an administrator once"));
    match st.stats.processor.source {
        Source::Program | Source::Helper => (vec![(g::CHECK, tr("It is in the Processor panel now"))], None),
        Source::Trouble(t @ (Trouble::Processor | Trouble::Virtual | Trouble::Reading)) => (vec![(g::INFO, trouble(t))], None),
        Source::Trouble(t) => (vec![(g::INFO, trouble(t)), driver, once], Some(tr("Set up again"))),
        Source::Outdated => (vec![(g::INFO, tr("The helper is from another version of VF9 Bar")), once], Some(tr("Update the helper"))),
        Source::NotSetUp | Source::Waiting | Source::Unasked => (vec![(g::CPU, tr("Adds a small helper that reads the sensor")), driver, once], Some(tr("Set up"))),
    }
}
fn height(sh: &Shared, s: &str, size: f32, indent: f32) -> f32 {
    sh.measure(s, size, 400, Some(W - 2.0 * PAD - indent)).1.ceil()
}
/// What went wrong the last time.
fn failure(st: &State) -> Option<&str> {
    match &st.helper.stage {
        Stage::Failed(e) => Some(e),
        _ => None,
    }
}

pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let text: f32 = words(st).0.iter().map(|(_, s)| height(sh, s, ty::BODY, ICON) + GAP).sum();
    let bad = failure(st).map_or(0.0, |e| height(sh, e, ty::SMALL, 0.0) + GAP);
    (W, PAD + HEAD + 12.0 + text + bad + 10.0 + FOOT + PAD - 4.0)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    a.h += 4.0;
    let mut head = a.cut_top(HEAD);
    let close = if st.pin(&What::Thermometer).is_some() { Act::PinPanel } else { Act::Close };
    ui.head_button(&mut head, g::CLOSE, tr("Close"), close.clone());
    ui.p.icon(g::CPU, head.cut_left(38.0).center(38.0, 38.0), 30.0, c.accent);
    head.cut_left(GAP);
    let beta = if st.stats.processor.source == Source::Program { "" } else { tr("Beta") };
    super::widgets::title(ui, head, &What::Thermometer, tr("Processor temperature"), beta, true);
    a.cut_top(12.0);
    let (text, button) = words(st);
    for (glyph, s) in text {
        let mut r = a.cut_top(height(ui.p.shared(), s, ty::BODY, ICON));
        // Next to the first line, if there are more.
        let icon = r.cut_left(ICON);
        ui.p.icon(glyph, rect(icon.x, icon.y, 20.0, r.h.min(18.0)), 15.0, c.accent);
        ui.para(s, r, ty::BODY, c.text);
        a.cut_top(GAP);
    }
    if let Some(e) = failure(st) {
        let r = a.cut_top(height(ui.p.shared(), e, ty::SMALL, 0.0));
        ui.para(e, r, ty::SMALL, c.bad);
    }
    let mut foot = a.cut_bottom(FOOT);
    match st.helper.stage {
        Stage::Fetching(v) => return super::update::progress(ui, foot, v, tr("Fetching the PawnIO driver")),
        Stage::Ready => return super::update::progress(ui, foot, 1.0, tr("Windows asks for an administrator")),
        _ => {}
    }
    let mut last = |ui: &mut Ui, label: &str, kind, act| {
        let w = (ui.p.measure(label, ty::BODY, 600) + 36.0).max(92.0);
        ui.button(foot.cut_right(w), None, label, kind, act);
        foot.cut_right(6.0);
    };
    let Some(button) = button else { return last(ui, tr("Close"), Kind::Normal, close) };
    last(ui, if failure(st).is_some() { tr("Try again") } else { button }, Kind::Primary, Act::AddHelper);
    last(ui, tr("Not now"), Kind::Quiet, close);
    let label = tr("About PawnIO");
    let w = ui.p.measure(label, ty::BODY, 600) + 26.0;
    // The words, not the invisible button, line up with what is above.
    foot.x -= 13.0;
    ui.button(foot.cut_left(w), None, label, Kind::Quiet, Act::Url(driver::SITE.into()));
}
