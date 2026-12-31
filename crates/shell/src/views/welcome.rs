//! The first run: a few short questions and nothing else.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Edge, Screens, Theme};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (520.0_f32.min(ctx.w - 24.0), 400.0_f32.min(ctx.h - 100.0))
}

pub fn draw(ui: &mut Ui, step: u8) {
    let (st, c) = (ui.st, ui.c);
    let compact = ui.p.area().h < 398.0;
    let mut a = ui.p.area().inset(34.0, if compact { 12.0 } else { 30.0 });
    let mut foot = a.cut_bottom(40.0);
    for i in 0..4u8 {
        let on = i == step;
        ui.p.fill(rect(foot.x + i as f32 * 14.0 + if i > step { 14.0 } else { 0.0 }, foot.cy() - 3.5, if on { 21.0 } else { 7.0 }, 7.0), 3.5, if on { c.accent } else { c.track });
    }
    let next = foot.cut_right(140.0);
    match step {
        0 => {
            let mut top = a.cut_top(if compact { 40. } else { 46. });
            let logo = top.h;
            mark(ui, top.cut_left(logo));
            top.cut_left(12.);
            let label = smooth_core::i18n::find(smooth_core::i18n::language_code()).map_or("English", |l| l.name());
            let width = (ui.p.measure(label, ty::BODY, 600) + 68.).clamp(142., 210.);
            let choice = top.cut_right(width);
            super::settings::selector(ui, choice.center(width, 32.), tr("Language"), label, Menu::Language);
            let title = if compact {
                top
            } else {
                a.cut_top(16.);
                a.cut_top(36.)
            };
            ui.text(&tr("This is {}").replace("{}", smooth_core::APP), title, if compact { 21. } else { ty::HERO }, 600, c.text);
            a.cut_top(if compact { 8. } else { 6. });
            let h = ui.para(tr("A floating bar in place of the taskbar, with music, search, notes and a timer in the middle."), a, 14.0, c.dim);
            a.cut_top(h + if compact { 6.0 } else { 20.0 });
            for (gl, t) in [
                (g::KEYBOARD, if st.cfg.bar.selection == Screens::Others { tr("The main screen keeps the Windows taskbar and its keys.") } else { tr("The Windows key opens Start and search") }),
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
            let many = st.displays.len() > 1;
            let (label, control, gap) = match (many, compact) {
                (true, true) => (20., 34., 4.),
                (true, false) => (24., 38., 8.),
                (false, true) => (26., 42., 8.),
                (false, false) => (26., 42., 14.),
            };
            ui.text(tr("Theme"), a.cut_top(label), ty::SMALL, 600, c.dim);
            let t = st.cfg.look.theme;
            let set = |t: Theme| Act::Set(Rc::new(move |c| c.look.theme = t));
            ui.segments(
                a.cut_top(control),
                &[(tr("Dark").into(), t == Theme::Dark, set(Theme::Dark)), (tr("Light").into(), t == Theme::Light, set(Theme::Light)), (tr("Like Windows").into(), t == Theme::Auto, set(Theme::Auto))],
            );
            a.cut_top(gap);
            ui.text(tr("Place on the screen"), a.cut_top(label), ty::SMALL, 600, c.dim);
            let e = st.cfg.bar.edge;
            let set = |e: Edge| Act::Set(Rc::new(move |c| c.bar.edge = e));
            let edges = [(tr("Bottom"), Edge::Bottom), (tr("Top"), Edge::Top), (tr("Left"), Edge::Left), (tr("Right"), Edge::Right)];
            ui.segments(a.cut_top(control), &edges.map(|(name, to)| (name.into(), e == to, set(to))));
            if many {
                a.cut_top(gap);
                ui.text(tr("Screens"), a.cut_top(label), ty::SMALL, 600, c.dim);
                let choices = [(tr("Every screen"), Screens::All), (tr("Other screens"), Screens::Others), (tr("Main screen"), Screens::Main)];
                ui.segments(a.cut_top(control), &choices.map(|(name, to)| (name.into(), st.cfg.bar.selection == to, Act::Set(Rc::new(move |c| c.bar.selection = to)))));
            }
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(0)));
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(2)));
        }
        2 => {
            use smooth_core::config::{Island, Zone};
            head(ui, &mut a, tr("Prayer times"), tr("The next prayer on the bar, and a call at its time."));
            let on = st.cfg.bar.zone(Island::Prayers).is_some();
            let rows: [(&str, &str, bool, Act); 1] = [(tr("Show the next prayer on the bar"), "", on, {
                Act::Set(Rc::new(move |c| c.bar.put(Island::Prayers, (!on).then_some(Zone::Middle))))
            })];
            super::settings::switches(ui, a.cut_top(52.0), rows);
            a.cut_top(8.0);
            if on {
                match &st.cfg.weather.town {
                    Some(t) => {
                        let mut r = a.cut_top(36.0);
                        ui.button(r.cut_right(110.0), None, tr("Remove"), Kind::Quiet, Act::Set(Rc::new(|c| c.weather.town = None)));
                        ui.text(&t.name, r, ty::HEAD, 600, c.text);
                        ui.text(&t.region, a.cut_top(20.0), ty::SMALL, 400, c.dim);
                    }
                    None => {
                        ui.field(a.cut_top(34.0), Field::Town, tr("Search for a town"), None, 13.0);
                        for t in st.towns.iter().take(if compact { 2 } else { 3 }) {
                            a.cut_top(4.0);
                            let label = if t.region.is_empty() { t.name.clone() } else { format!("{} · {}", t.name, t.region) };
                            ui.button(a.cut_top(30.0), None, &label, Kind::Quiet, Act::Town(t.clone()));
                        }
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
            super::settings::switches(ui, a, rows);
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(2)));
            ui.button(next, None, tr("Start"), Kind::Primary, Act::Close);
        }
    }
}
fn head(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str) {
    ui.text(title, a.cut_top(36.0), 24.0, 600, ui.c.text);
    if a.h < 260.0 {
        a.cut_top(4.0);
    } else {
        ui.text(sub, a.cut_top(24.0), ty::BODY, 400, ui.c.dim);
        a.cut_top(18.0);
    }
}
pub fn mark(ui: &Ui, r: Rect) {
    if let Some(b) = ui.st.logo(ui.st.cfg.look.logo) {
        ui.p.image_fit(&b, r, 1.0);
    } else {
        draw_sprite(ui.p, &ui.c, &Drawn::Squares, r);
    }
}

#[test]
fn short_welcome_keeps_the_language_and_screen_choices_clear_of_navigation() {
    use crate::ui::tests;
    let easel = tests::Easel::new();
    let mut st = tests::state();
    let ctx = Ctx { w: 683., ..tests::screen(384.) };
    let first = easel.draw(&st, ctx, size(ctx), |ui| draw(ui, 0));
    assert!(first.spots.iter().any(|s| matches!(s.act, Act::Open(What::Menu(Menu::Language)))));
    for monitor in 1..=2 {
        st.displays.push(Display { monitor, key: monitor.to_string(), name: String::new() });
        let page = easel.draw(&st, ctx, size(ctx), |ui| draw(ui, 1));
        let n = if monitor == 1 { 7 } else { 10 };
        assert_eq!(page.spots.len(), n + 2);
        assert!(page.spots[..n].iter().all(|s| s.r.bottom() < page.spots[n].r.y));
        if monitor == 2 {
            let Act::Set(change) = &page.spots[8].act else { panic!() };
            change(&mut st.cfg);
            assert_eq!(st.cfg.bar.selection, Screens::Others);
        }
    }
}

#[test]
fn the_prayer_step_puts_the_prayers_on_the_bar() {
    use crate::ui::tests;
    use smooth_core::config::Island;
    let easel = tests::Easel::new();
    let mut st = tests::state();
    let ctx = tests::screen(1080.);
    let page = easel.draw(&st, ctx, size(ctx), |ui| draw(ui, 2));
    let Some(Act::Set(change)) = page.spots.iter().find(|s| matches!(s.act, Act::Set(_))).map(|s| &s.act) else { panic!("no switch") };
    change(&mut st.cfg);
    assert!(st.cfg.bar.zone(Island::Prayers).is_some());
    let page = easel.draw(&st, ctx, size(ctx), |ui| draw(ui, 2));
    assert!(page.spots.iter().any(|s| matches!(s.act, Act::Field(Field::Town))), "no town field");
    assert!(page.spots.iter().any(|s| matches!(s.act, Act::Open(What::Welcome(3)))), "no way on");
}
