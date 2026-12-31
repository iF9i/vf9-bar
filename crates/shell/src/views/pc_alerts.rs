//! What the program has to say about the computer itself: the words, where they lead, and the cards above the notifications.
use super::bar::degrees;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::Island;
use smooth_core::date::Date;
use smooth_core::i18n::{capital, long_date, plural, together, tr};
use smooth_core::pc_alerts::{About, Alert};
use smooth_core::rect;

pub struct Words {
    pub title: String,
    /// One line, short enough for the pill.
    pub fact: String,
    /// What to do about it.
    pub advice: &'static str,
    /// The page of the Windows settings where that is done. Empty: our own panel shows more.
    pub page: &'static str,
}

/// The first `{}` is the first of `with`, and so on.
fn fill(text: &str, with: &[&str]) -> String {
    with.iter().fold(text.to_string(), |t, w| t.replacen("{}", w, 1))
}

pub fn words(st: &State, a: &Alert) -> Words {
    let disk = |letters: &[char]| together(letters.iter().map(|l| format!("{l}:")).collect::<Vec<_>>().join(", "));
    let warm = |t| together(degrees(st, t));
    let hz = |n: u32| together(format!("{n} Hz"));
    let say = |title, fact, advice, page| Words { title, fact, advice, page };
    match &a.about {
        About::Trouble { drive, .. } => {
            say(fill(tr("Disk {} reports a problem"), &[&disk(drive)]), tr("Copy your important files to another disk soon").into(), tr("Then replace this one."), "ms-settings:disksandvolumes")
        }
        About::Hot { drive, now, limit } => say(
            fill(tr("Disk {} is too hot"), &[&disk(drive)]),
            fill(tr("It is at {}, its limit is {}"), &[&warm(*now), &warm(*limit)]),
            tr("Clean the fans and let more air reach it."),
            "ms-settings:disksandvolumes",
        ),
        About::Full(s) => {
            say(fill(tr("Disk {} is almost full"), &[&disk(&[s.letter])]), capital(&fill(tr("{} left"), &[&bytes(s.free)])), tr("Windows gets slower without free space."), "ms-settings:storagesense")
        }
        About::BlueScreens(c) => say(
            plural(c.count as u64, "blue screen in the last 30 days", "blue screens in the last 30 days"),
            fill(tr("The last one was on {}"), &[&long_date(Date::of(smooth_platform::util::to_local(c.last)))]),
            tr("Usually a driver is behind it. Look for newer ones."),
            "ms-settings:windowsupdate-optionalupdates",
        ),
        About::Memory(r) => say(
            tr("Your memory can run faster").into(),
            fill(tr("It runs at {} and can do {}"), &[&r.now.to_string(), &together(format!("{} MT/s", r.can))]),
            tr("Turn on XMP or EXPO in the BIOS. Advanced startup takes you there."),
            "ms-settings:recovery",
        ),
        About::RefreshRate { name, hz: now, best } => say(
            fill(tr("Your screen can do {}"), &[&hz(*best)]),
            if name.is_empty() { fill(tr("It runs at {}"), &[&hz(*now)]) } else { fill(tr("{} runs at {}"), &[&together(name.clone()), &hz(*now)]) },
            tr("Choose the higher refresh rate in the settings."),
            "ms-settings:display-advanced",
        ),
        About::Battery { name, level, .. } => {
            say(fill(tr("Low battery: {}"), &[&together(name.clone())]), capital(&fill(tr("{} left"), &[&smooth_core::i18n::percent(*level)])), tr("Charge it soon."), "")
        }
        About::Restart => say(tr("Windows is waiting for a restart").into(), tr("An update is waiting to finish").into(), tr("Use Restart, not Shut down."), "ms-settings:windowsupdate"),
    }
}
fn glyph(a: &Alert) -> char {
    match a.about {
        About::Trouble { .. } | About::Hot { .. } | About::Full(_) => g::DISK,
        About::BlueScreens(_) => g::INFO,
        About::Memory(_) => g::MEMORY,
        About::RefreshRate { .. } => g::SCREEN,
        About::Restart => g::RESTART,
        About::Battery { kind, .. } => super::batteries::glyph(kind),
    }
}

const PAD: f32 = 10.0;
/// What stands to the left and to the right of the words.
const SIDES: (f32, f32) = (52.0, 40.0);
const TITLE: f32 = 20.0;
const BUTTON: f32 = 28.0;

fn body(w: &Words) -> String {
    format!("{}. {}", w.fact, w.advice)
}
fn card(sh: &Shared, w: &Words, width: f32) -> f32 {
    2.0 * PAD + TITLE + sh.measure(&body(w), ty::SMALL, 400, Some(width - SIDES.0 - SIDES.1)).1 + GAP + BUTTON
}
/// The room all of them take.
pub fn height(st: &State, sh: &Shared, width: f32) -> f32 {
    let height: f32 = st.pc.list().map(|a| card(sh, &words(st, a), width) + GAP).sum();
    if !st.cfg.home.notifications || st.notes.is_empty() {
        (height - GAP).max(0.0)
    } else {
        height
    }
}
pub fn draw(ui: &mut Ui, a: &mut smooth_core::Rect) {
    let (st, c) = (ui.st, ui.c);
    for alert in st.pc.list() {
        let w = words(st, alert);
        let r = a.cut_top(card(ui.p.shared(), &w, a.w));
        a.cut_top(GAP);
        ui.card(r);
        let pressing = matches!(alert.about, About::Trouble { .. } | About::Hot { .. });
        ui.p.icon(glyph(alert), rect(r.x + 8.0, r.y + PAD, 34.0, 34.0), 20.0, if pressing { c.warn } else { c.text });
        ui.icon_button(rect(r.right() - 34.0, r.y + 6.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::PcDismiss(alert.key.clone())).detail = w.title.clone();
        let mut q = rect(r.x + SIDES.0, r.y + PAD, r.w - SIDES.0 - SIDES.1, r.h - 2.0 * PAD);
        ui.text(&w.title, q.cut_top(TITLE), ty::BODY, 600, c.text);
        let text = body(&w);
        let (label, act) = if w.page.is_empty() { (tr("Show batteries"), Act::Open(What::Widget(Island::Batteries))) } else { (tr("Windows settings"), Act::Url(w.page.into())) };
        let foot = q.cut_bottom(BUTTON);
        ui.para(&text, q, ty::SMALL, c.dim);
        ui.button(rect(foot.x, foot.y, ui.p.measure(label, ty::BODY, 600) + 32.0, BUTTON), None, label, Kind::Normal, act).detail = format!("{}. {text}", w.title);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_are_filled_in_order() {
        assert_eq!(fill("{} runs at {}", &["A", "60 Hz"]), "A runs at 60 Hz");
        assert_eq!(fill("none", &["A"]), "none");
    }
}
