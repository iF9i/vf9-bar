//! The first run: a few short questions and nothing else.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Edge, Screens, Theme};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const SIZE: (f32, f32) = (520.0, 560.0);

pub fn draw(ui: &mut Ui, step: u8) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(34.0, 30.0);
    let mut foot = a.cut_bottom(40.0);
    for i in 0..4u8 {
        let on = i == step;
        ui.p.fill(rect(foot.x + i as f32 * 14.0 + if i > step { 14.0 } else { 0.0 }, foot.cy() - 3.5, if on { 21.0 } else { 7.0 }, 7.0), 3.5, if on { c.accent } else { c.track });
    }
    let next = foot.cut_right(140.0);
    match step {
        0 => {
            logo(ui.p, c.text, rect(a.x, a.y, 44.0, 44.0));
            // Each in its own words, for whoever cannot read the rest.
            let now = smooth_core::i18n::language_code();
            ui.segments(rect(a.right() - 250.0, a.y + 5.0, 250.0, 34.0), &super::settings::languages(now)[1..].iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
            a.cut_top(62.0);
            ui.text(&tr("This is {}").replace("{}", smooth_core::APP), a.cut_top(36.0), ty::HERO, 600, c.text);
            a.cut_top(6.0);
            let h = ui.para(tr("A floating bar instead of the taskbar, and one pill in the middle that turns into whatever you need: music, search, notes, a timer."), a, ty::HEAD, c.dim);
            a.cut_top(h + 20.0);
            for (gl, t) in [
                (
                    g::KEYBOARD,
                    if st.cfg.bar.screens == Screens::Others { tr("The main screen keeps the Windows taskbar, and Windows keeps its keys.") } else { tr("The Windows key opens Start and search") },
                ),
                (g::SHIELD, tr("No account, no tracking, everything stays on this PC")),
                (g::RESTART, tr("Right-click the clock, then Quit: your taskbar is back")),
            ] {
                let mut r = a.cut_top(30.0);
                ui.p.icon(gl, r.cut_left(20.0), 15.0, c.accent);
                r.cut_left(12.0);
                ui.text(t, r, ty::BODY, 400, c.text);
            }
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(1)));
        }
        1 => {
            head(ui, &mut a, tr("How should it look?"), tr("You can change all of this later in settings."));
            ui.text(tr("Theme"), a.cut_top(26.0), ty::SMALL, 600, c.dim);
            let t = st.cfg.look.theme;
            let set = |t: Theme| Act::Set(Rc::new(move |c| c.look.theme = t));
            ui.segments(
                a.cut_top(42.0),
                &[(tr("Dark").into(), t == Theme::Dark, set(Theme::Dark)), (tr("Light").into(), t == Theme::Light, set(Theme::Light)), (tr("Like Windows").into(), t == Theme::Auto, set(Theme::Auto))],
            );
            a.cut_top(14.0);
            ui.text(tr("Place on the screen"), a.cut_top(26.0), ty::SMALL, 600, c.dim);
            let e = st.cfg.bar.edge;
            let set = |e: Edge| Act::Set(Rc::new(move |c| c.bar.edge = e));
            ui.segments(a.cut_top(42.0), &[(tr("Bottom").into(), e == Edge::Bottom, set(Edge::Bottom)), (tr("Top").into(), e == Edge::Top, set(Edge::Top))]);
            if st.monitors > 1 {
                a.cut_top(14.0);
                ui.text(tr("Screens"), a.cut_top(26.0), ty::SMALL, 600, c.dim);
                let s = st.cfg.bar.screens;
                let set = |s: Screens| Act::Set(Rc::new(move |c| c.bar.screens = s));
                let choice = |name: &str, x: Screens| (name.to_string(), s == x, set(x));
                ui.segments(a.cut_top(42.0), &[choice(tr("Every screen"), Screens::All), choice(tr("Other screens"), Screens::Others), choice(tr("Main screen"), Screens::Main)]);
            }
            a.cut_top(14.0);
            ui.text(tr("Accent"), a.cut_top(26.0), ty::SMALL, 600, c.dim);
            super::settings::swatches(ui, a.cut_top(34.0));
            a.cut_top(14.0);
            let picture = a.cut_top(36.0);
            match st.cfg.bar.icons.contains_key(super::bar::START) {
                true => ui.button(picture, None, tr("Original icon"), Kind::Quiet, Act::ResetIcon(super::bar::START.into())),
                false => ui.button(picture, None, tr("Start button picture"), Kind::Quiet, Act::ChooseIcon(super::bar::START.into())),
            };
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(0)));
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(2)));
        }
        2 => {
            head(ui, &mut a, tr("Prayer times"), tr("The next prayer beside the clock, and a call at its time."));
            let on = st.cfg.prayer.on;
            let r = a.cut_top(52.0);
            ui.card(r);
            ui.text(tr("Show the next prayer on the bar"), r.inset(16.0, 0.0), ty::BODY, 600, c.text);
            ui.toggle(r, 16.0, round::CARD, on, tr("Show the next prayer on the bar"), Act::Set(Rc::new(|c| c.prayer.on ^= true)));
            a.cut_top(16.0);
            if on {
                match &st.cfg.weather.town {
                    Some(t) => {
                        let mut r = a.cut_top(40.0);
                        ui.button(r.cut_right(110.0), None, tr("Remove"), Kind::Quiet, Act::Set(Rc::new(|c| c.weather.town = None)));
                        ui.text(&t.name, r, ty::HEAD, 600, c.text);
                        ui.text(&t.region, a.cut_top(20.0), ty::SMALL, 400, c.dim);
                    }
                    None => {
                        ui.field(a.cut_top(40.0), Field::Town, tr("Search for a town"), None, ty::BODY);
                        a.cut_top(8.0);
                        for t in st.towns.iter().take(4) {
                            let label = if t.region.is_empty() { t.name.clone() } else { format!("{} · {}", t.name, t.region) };
                            ui.button(a.cut_top(36.0), None, &label, Kind::Quiet, Act::Town(t.clone()));
                            a.cut_top(4.0);
                        }
                        let none = st.no_town && st.draft(Field::Town).trim().chars().count() >= 2;
                        let note = if none { tr("No town of that name. Its English name may work.") } else { tr("Searching for a town needs the internet.") };
                        ui.text(note, a.cut_top(22.0), ty::SMALL, 400, c.dim);
                    }
                }
            }
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(1)));
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(3)));
        }
        _ => {
            head(ui, &mut a, tr("How deep should it go?"), tr("Everything here can be undone with one click."));
            let g = &st.cfg.general;
            type Row<'a> = (&'a str, &'a str, bool, Act);
            let rows: [Row; 3] = [
                (tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), g.replace_taskbar, Act::Set(Rc::new(|c| c.general.replace_taskbar ^= true))),
                (tr("Windows key and Alt+Tab"), tr("Open Start and the window switcher from here"), g.win_key && g.alt_tab, {
                    let on = !(g.win_key && g.alt_tab);
                    Act::Set(Rc::new(move |c| (c.general.win_key, c.general.alt_tab) = (on, on)))
                }),
                (tr("Start with Windows"), tr("Be there right after signing in"), st.autostart, Act::Autostart(!st.autostart)),
            ];
            for (t, s, on, act) in rows {
                let r = a.cut_top(60.0).inset(0.0, 4.0);
                ui.card(r);
                let pad = 16.0;
                let q = r.inset(pad, 0.0);
                ui.text(t, rect(q.x, q.y + 7.0, q.w - 60.0, 20.0), ty::BODY, 600, c.text);
                ui.text(s, rect(q.x, q.y + 27.0, q.w - 60.0, 18.0), ty::SMALL, 400, c.dim);
                ui.toggle(r, pad, round::CARD, on, t, act);
            }
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(2)));
            ui.button(next, None, tr("Start"), Kind::Primary, Act::Close);
        }
    }
}
fn head(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str) {
    ui.text(title, a.cut_top(36.0), ty::HERO, 600, ui.c.text);
    ui.text(sub, a.cut_top(24.0), ty::BODY, 400, ui.c.dim);
    a.cut_top(18.0);
}
