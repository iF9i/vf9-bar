//! The prayer times, on the bar, in the pill and in their panel.
use crate::state::*;
use crate::ui::{g, round, ty, Kind, Ui, GAP};
use smooth_core::color::Color;
use smooth_core::config::{Calendar, Method};
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{capital, comma, tr, weekday};
use smooth_core::prayers::Prayer;
use smooth_core::Rect;
use smooth_platform as os;

/// A dome between two minarets, as points on a grid of 240 like the marks.
const MOSQUE: &str = "62 140 54 124 54 108 62 92 78 78 98 64 110 52 115 40 115 12 125 12 125 40 130 52 142 64 162 78 178 92 186 108 186 124 178 140;\
                      48 154 192 154 192 230 146 230 146 200 138 184 120 172 102 184 94 200 94 230 48 230;6 230 6 86 19 58 32 86 32 230;208 230 208 86 221 58 234 86 234 230";

pub fn sign(ui: &Ui, r: Rect, size: f32, col: Color) {
    super::marks::shape(ui.p, MOSQUE, r.center(size, size), col);
}

/// What a method is called: most by their country, in the words Windows has for it.
pub fn method_name(m: Method) -> String {
    match m.country() {
        Some(code) => os::calendars::country(code).unwrap_or_else(|| code.into()),
        None if m == Method::Auto => tr("Automatic").into(),
        None if m == Method::Jafari => tr("Jafari").into(),
        None => tr("Muslim World League").into(),
    }
}
/// `at`: seconds of UTC.
pub fn clock(st: &State, at: i64) -> String {
    st.clock(minutes(os::util::to_local(at)))
}
/// How long it is until something begins.
pub fn away(secs: i64) -> String {
    let left = match (secs + 59) / 60 {
        ..=0 => return tr("now").into(),
        min @ 1..60 => format!("{min} {}", tr("min")),
        min => smooth_core::i18n::exact(min * 60),
    };
    tr("in {}").replace("{}", &left)
}
/// The next one in words.
pub fn detail(st: &State) -> String {
    st.next_prayer().map_or(String::new(), |(p, at)| tr(p.name()).to_string() + comma() + &clock(st, at))
}
/// The same with how long it is until then.
pub fn told(st: &State) -> String {
    st.next_prayer().map_or(String::new(), |(_, at)| detail(st) + comma() + &away(at - st.utc))
}

const NEXT: f32 = 64.0;
const LINE: f32 = 32.0;
const FOOT: f32 = 26.0;
/// What the panel needs below its heading.
pub fn height(st: &State) -> f32 {
    if st.prayers.is_some() {
        NEXT + GAP + Prayer::ALL.len() as f32 * LINE + FOOT
    } else {
        130.0
    }
}
pub fn panel(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (Some(days), Some((next, at))) = (&st.prayers, st.next_prayer()) else {
        let foot = a.cut_bottom(34.0);
        ui.empty(a, g::GLOBE, tr("Search for a town"), "");
        let w = ui.button_width(tr("Choose"));
        ui.button(foot.center(w, 32.0), None, tr("Choose"), Kind::Primary, Act::Open(What::Settings(Page::Feeds)));
        return;
    };
    let r = a.cut_top(NEXT);
    a.cut_top(GAP);
    ui.card(r);
    let mut q = r.inset(16.0, 10.0);
    let time = clock(st, at);
    ui.right(&time, q.cut_right(ui.p.measure(&time, ty::HERO, 600).ceil() + 2.0), ty::HERO, 600, c.text);
    q.cut_right(GAP);
    ui.text(tr(next.name()), q.cut_top(24.0), ty::HEAD, 600, c.text);
    ui.text(&away(at - st.utc), q.cut_top(20.0), ty::SMALL, 400, c.accent);
    ui.say(r, told(st));
    // Nobody needs the times of today once they are all over.
    let day = days.of(at);
    for (p, t) in days.day(day) {
        let row = a.cut_top(LINE);
        let on = t == at;
        if on {
            ui.plate(row.inset(0.0, 1.0), round::SMALL, c.card);
        }
        let mut q = row.inset(16.0, 0.0);
        let time = clock(st, t);
        // Sunrise is only there to say how long there is for Fajr.
        let (ink, weight) = match p {
            _ if on => (c.accent, 600),
            Prayer::Sunrise => (c.faint, 400),
            _ if t < at && t <= st.utc => (c.faint, 600),
            _ => (c.text, 600),
        };
        ui.right(&time, q.cut_right(ui.p.measure(&time, ty::BODY, weight).ceil() + 2.0), ty::BODY, weight, ink);
        ui.text(tr(p.name()), q, ty::BODY, 400, if ink == c.text { c.dim } else { ink });
        ui.say(row, tr(p.name()).to_string() + comma() + &time);
    }
    let day = st.today().add(day);
    if let Some(d) = hijri(day) {
        let d = capital(weekday(day.weekday())) + comma() + &d;
        ui.center(&d, a.cut_bottom(FOOT - 8.0), ty::CAPTION, 400, c.faint);
    }
}
/// `21 Rajab 1448`.
fn hijri(day: Date) -> Option<String> {
    let d = os::calendars::day(Calendar::Islamic, day)?;
    // Where the day comes last, only a comma keeps it apart from the year.
    let between = if d.full.ends_with(|c: char| c.is_ascii_digit()) { comma() } else { " " };
    Some(format!("{}{between}{}", d.full, d.year))
}

pub const PART: f32 = 36.0;
pub fn part(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some((p, at)) = st.next_prayer() else {
        return ui.center(tr("Search for a town"), a, ty::BODY, 400, c.dim);
    };
    let (time, name) = (clock(st, at), tr(p.name()));
    ui.right(&time, a.cut_right(ui.p.measure(&time, 22.0, 600).ceil() + 2.0), 22.0, 600, c.text);
    a.cut_right(GAP);
    ui.text(name, a.cut_left(ui.p.measure(name, ty::BODY, 600).ceil() + 2.0), ty::BODY, 600, c.text);
    a.cut_left(GAP);
    ui.text(&away(at - st.utc), a, ty::SMALL, 400, c.dim);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use crate::views::widgets;
    use smooth_core::config::{AtRest, Island, Zone};
    use smooth_core::feeds::Town;

    fn set(st: &mut State, utc: i64) {
        (st.utc, st.now) = (utc, os::util::to_local(utc));
    }
    fn cairo() -> State {
        let mut st = state();
        set(&mut st, os::util::to_utc(Date::new(2026, 5, 14).at(720)));
        st.bars = vec![0];
        st.cfg.weather.town = Some(Town { name: "Cairo".into(), region: String::new(), country: "EG".into(), lat: 30.04, lon: 31.24 });
        st.cfg.bar.put(Island::Prayers, Some(Zone::Middle));
        st.reckon_prayers(true);
        st
    }

    #[test]
    fn the_panel_shows_the_day_or_asks_for_a_town() {
        let (mut st, easel, ctx) = (cairo(), Easel::new(), screen(1080.0));
        let w = What::Widget(Island::Prayers);
        let draw = |st: &State| easel.draw(st, ctx, widgets::size(st, ctx, &w), |ui| widgets::draw(ui, &w));
        let asks = |st: &State| draw(st).spots.iter().any(|s| matches!(s.act, Act::Open(What::Settings(Page::Feeds))));
        let said = draw(&st).said;
        assert!(Prayer::ALL.iter().all(|p| said.iter().any(|(_, s)| s.starts_with(p.name()))), "{said:?}");
        assert!(!asks(&st));
        // After Isha it is the next day that matters.
        let (isha, fajr) = (st.prayers.as_ref().unwrap().day(0).last().unwrap().1, st.prayers.as_ref().unwrap().day(1).next().unwrap().1);
        set(&mut st, isha + 600);
        let row = |st: &State| draw(st).said.iter().filter(|(_, s)| *s == format!("Fajr, {}", clock(st, fajr))).count();
        assert_eq!(row(&st), 1);
        st.cfg.weather.town = None;
        st.reckon_prayers(true);
        assert!(asks(&st) && detail(&st).is_empty());
    }
    #[test]
    fn the_pill_tells_shortly_before_and_only_if_they_are_shown() {
        let mut st = cairo();
        let at = |st: &State, p| st.prayers.as_ref().unwrap().day(0).find(|x| x.0 == p).unwrap().1;
        let asr = at(&st, Prayer::Asr);
        let shows = |st: &mut State, now| {
            set(st, now);
            st.pill(0) == Pill::Prayer(Prayer::Asr, asr)
        };
        assert_eq!([asr - 60, asr, asr + 240, asr + 301].map(|t| shows(&mut st, t)), [false, true, true, false]);
        st.cfg.prayers.remind_minutes = 15;
        assert_eq!([asr - 16 * 60, asr - 15 * 60, asr].map(|t| shows(&mut st, t)), [false, true, true]);
        st.cfg.prayers.remind_minutes = -1;
        assert!(!shows(&mut st, asr));
        st.cfg.prayers.remind_minutes = 0;
        st.cfg.bar.put(Island::Prayers, None);
        assert!(!shows(&mut st, asr));
        st.cfg.pill.at_rest = AtRest::Prayers;
        assert!(shows(&mut st, asr));
        // Sunrise is no prayer.
        let sunrise = at(&st, Prayer::Sunrise);
        set(&mut st, sunrise);
        assert_eq!(st.pill(0), Pill::Idle);
    }
    #[test]
    fn an_island_that_no_screen_shows_reminds_of_nothing() {
        let mut st = cairo();
        st.displays = [1, 2].map(|monitor| Display { monitor, key: monitor.to_string(), name: String::new() }).into();
        st.bars = vec![1, 2];
        let dhuhr = st.prayers.as_ref().unwrap().day(0).nth(2).unwrap().1;
        set(&mut st, dhuhr);
        for (screen, told) in [("1", 1), ("2", 0)] {
            st.cfg.bar.on_screen(screen, |s| s.without.push(Island::Prayers));
            assert_eq!(st.prayers_due(dhuhr - 60).len(), told, "{screen}");
        }
    }
    #[test]
    fn prayers_that_are_due_together_are_all_told_and_none_twice() {
        let mut st = cairo();
        let days: Vec<_> = st.prayers.as_ref().unwrap().day(0).collect();
        let (dhuhr, asr) = (days[2].1, days[3].1);
        st.cfg.prayers.remind_minutes = (asr - dhuhr) / 60;
        set(&mut st, dhuhr);
        assert_eq!(st.prayers_due(dhuhr - 60), [(Prayer::Dhuhr, dhuhr), (Prayer::Asr, asr)]);
        set(&mut st, dhuhr + 60);
        assert_eq!(st.prayers_due(dhuhr), []);
    }
    #[test]
    fn a_pinned_home_does_not_take_the_prayer_times_away() {
        let mut st = cairo();
        st.cfg.bar.put(Island::Prayers, None);
        st.pinned.push(crate::overlay::Panel::new(What::Home, 0, Default::default()));
        st.pinned[0].hold = crate::overlay::Hold::Free;
        assert!(st.pill_away(0));
        st.cfg.pill.at_rest = AtRest::Prayers;
        assert!(!st.pill_away(0));
    }
}
