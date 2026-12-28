//! The pill's main panel: music, timer, things kept, the day.
use super::bar::music_color;
use super::playlists;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{capital, day_month, long_date, rough, span, tr, weekday, weekday_short};
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
/// From the island Home is four squares.
const TILE: f32 = 100.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;
const TABS: f32 = 36.0 + GAP + LIST + GAP;

pub(super) fn whole_day(st: &State) -> bool {
    st.cfg.home.calendar && st.whole_day && !playlists::open(st)
}

fn tabs(st: &State) -> Vec<Tab> {
    // The island gives the clipboard and the lists pages of their own.
    if st.cfg.bar.floats_home() {
        return vec![];
    }
    all_tabs(st)
}
fn all_tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    // Alerts about the computer have no other place.
    let notes = h.notifications || st.pc.list().next().is_some();
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (notes, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
pub fn tab(st: &State, ctx: Ctx) -> Option<Tab> {
    // Keep the day and its input together, even in a six-week month.
    if playlists::open(st) || whole_day(st) || st.cfg.home.calendar && st.month && base_height(st) + TABS + agenda_height(st) > ctx.h - 24.0 {
        return None;
    }
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
fn agenda_height(st: &State) -> f32 {
    st.agenda(st.day).len().clamp(1, 4) as f32 * 40.0
}

fn base_height(st: &State) -> f32 {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if let Some(p) = player_head(st) {
        y += p + GAP;
    }
    if h.timer {
        y += 52.0 + GAP;
    }
    if h.calendar {
        y += 34.0 + 22.0 + weeks(st) as f32 * 40.0 + 8.0 + 8.0 + 40.0 + PAD;
    }
    y
}

/// Keep the usual space for messages below the alerts when there are any.
fn notification_height(st: &State, alerts: f32) -> f32 {
    if st.home_notes().is_empty() {
        alerts.max(LIST)
    } else {
        alerts + LIST
    }
}

/// The month, the day's list and the playlists need the long form.
fn tiles(st: &State) -> bool {
    st.cfg.bar.floats_home() && !st.month && !playlists::open(st) && !whole_day(st)
}

/// What comes next today: an appointment, or else a prayer.
fn next_up(st: &State) -> (String, String) {
    let today = st.agenda(st.today());
    if let Some((start, _, title, ..)) = today.into_iter().find(|e| e.0 >= st.now) {
        return (st.clock(minutes(start)), title);
    }
    if let Some(p) = &st.praying {
        let (i, left) = smooth_core::prayer::next(&p.times, p.tomorrow_fajr, minutes(st.now));
        return (st.clock((minutes(st.now) + left).rem_euclid(1440)), prayer_name(i).to_string());
    }
    (String::new(), tr("Nothing planned").to_string())
}

fn squares(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(14.0, 0.0);
    a.cut_top(8.0);
    let top = a.cut_top(TILE).columns(2, 8.0);
    a.cut_top(8.0);
    let low = a.cut_top(TILE).columns(2, 8.0);
    let [day, timer, music, next] = [top[0], top[1], low[0], low[1]];

    ui.card(day);
    let mut d = day.inset(12.0, 10.0);
    ui.text(&capital(weekday(st.today().weekday())), d.cut_top(18.0), ty::SMALL, 600, c.accent);
    ui.text(&st.clock(minutes(st.now)), d.cut_top(40.0), ty::HERO, 600, c.text);
    ui.text(&day_month(st.today()), d.cut_top(18.0), ty::SMALL, 400, c.dim);
    ui.spot(day, tr("Whole month"), round::CARD, Act::Month);

    ui.card(timer);
    let mut t = timer.inset(10.0, 10.0);
    if let Some(x) = &st.timer {
        let left = x.left().as_secs_f32();
        ui.center(&countdown(left.ceil() as i64), t.cut_top(42.0), ty::HERO, 600, c.text);
        t.cut_top(6.0);
        let [p, s] = t.cut_top(32.0).center(76.0, 32.0).columns(2, 12.0)[..] else { return };
        let (gl, l) = if x.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(p, gl, l, Act::TimerPause);
        ui.icon_button(s, g::CLOSE, tr("End"), Act::TimerStop);
    } else {
        let focus = format!("{} {}", tr("Focus"), span(st.cfg.home.focus_minutes * 60));
        ui.button(t.cut_top(36.0), Some(g::FOCUS), &focus, Kind::Primary, Act::Focus);
        t.cut_top(8.0);
        for (r, n) in t.cut_top(34.0).columns(2, 6.0).into_iter().zip([5, 15]) {
            ui.button(r, None, &span(n * 60), Kind::Normal, Act::Timer(n * 60));
        }
    }

    ui.card(music);
    let mut m = music.inset(10.0, 9.0);
    match st.track.as_ref().filter(|_| st.cfg.home.media) {
        Some(x) => {
            ui.out.player = Some(music);
            let mut head = m.cut_top(40.0);
            let cover = head.cut_left(40.0);
            match &st.cover {
                Some(k) => ui.p.image(&k.1, cover, round::CONTROL, 1.0),
                None => ui.picture(&IconRef::App(x.app.clone()), cover.center(32.0, 32.0)),
            }
            head.cut_left(8.0);
            ui.text(&x.title, head.cut_top(20.0), ty::SMALL, 600, c.text);
            ui.text(&x.artist, head, ty::CAPTION, 400, c.dim);
            m.cut_top(8.0);
            use smooth_platform::media::Cmd;
            ui.upright(m, |ui, m| transport_keys(ui, rect(m.x, m.y, m.w, 32.0), x.playing, x.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), x.can_next.then_some(Cmd::Next)));
        }
        None => {
            ui.center(tr("Nothing is playing"), m, ty::SMALL, 400, c.dim);
        }
    }

    ui.card(next);
    let (when, what) = next_up(st);
    let mut n = next.inset(12.0, 10.0);
    ui.p.icon(g::CALENDAR, rect(n.x, n.y, 18.0, 18.0), 14.0, c.dim);
    n.cut_top(24.0);
    ui.text(&when, n.cut_top(30.0), ty::TITLE, 600, c.text);
    ui.text(&what, n.cut_top(20.0), ty::SMALL, 400, c.dim);
    ui.spot(next, tr("Whole month"), round::CARD, Act::Month);
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let agenda = if st.cfg.home.calendar { agenda_height(st) } else { 0.0 };
    if tiles(st) {
        return (400.0, (8.0 + 2.0 * TILE + 8.0 + 14.0).min(ctx.h - 24.0));
    }
    let extra = match tab(st, ctx) {
        Some(Tab::Notes) => TABS - LIST + notification_height(st, super::pc_alerts::height(st, sh, W - 2.0 * PAD)),
        Some(_) => TABS,
        None if whole_day(st) || playlists::open(st) => TABS,
        None => 0.0,
    };
    (W, (base_height(st) + agenda + extra).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    if tiles(ui.st) {
        return squares(ui);
    }
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.pin(&mut head, &What::Home);
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.icon_spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, ty::HERO, 600) + 6.0;
    ui.right(&time, head.cut_right(w), ty::HERO, 600, c.text);
    head.cut_right(10.0);
    ui.text(&capital(weekday(st.today().weekday())), rect(head.x, head.y + 2.0, head.w, 26.0), ty::TITLE, 600, c.text);
    ui.text(&day_month(st.today()), rect(head.x, head.y + 28.0, head.w, 18.0), ty::SMALL, 400, c.dim);

    if let Some(p) = player_height(st, ui.p.area().h) {
        player(ui, a.cut_top(p));
        a.cut_top(GAP);
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(GAP);
    }
    if let Some(on) = tab(st, ui.ctx) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Clipboard"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(GAP);
        // In week view the tabs stay reachable. Give the agenda room for at least one row.
        let alerts = if on == Tab::Notes { super::pc_alerts::height(st, ui.p.shared(), a.w) } else { 0.0 };
        let height = if on == Tab::Notes { notification_height(st, alerts) } else { LIST };
        let room = ui.p.area().h - base_height(st) - (TABS - LIST);
        let mut list = a.cut_top(if h.calendar { (room - 40.0).clamp(84.0, height) } else { height });
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), ty::BODY);
            list.cut_bottom(6.0);
        }
        list_area(ui, list, on, alerts);
    }
    if h.calendar {
        calendar(ui, a);
    }
}

/// The rows of a list, or what to say when there are none.
fn list_area(ui: &mut Ui, list: Rect, on: Tab, alerts: f32) {
    let st = ui.st;
    let rows = rows(st, on);
    if rows == 0 && alerts == 0.0 {
        match on {
            Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
            Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
            Tab::Notes if st.notes_denied => {
                ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
            }
            Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
        }
    } else {
        let extra = if on == Tab::Todo || rows == 0 { 0.0 } else { 34.0 };
        ui.out.body = Some((list, alerts + rows as f32 * row_height(on) + extra));
    }
}

/// Which of the two lists the island's page shows.
pub fn listed(st: &State) -> Tab {
    let t = all_tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or_else(|| t.iter().copied().find(|x| *x != Tab::Stash)).unwrap_or(Tab::Todo)
}
const PAGE_LIST: f32 = 320.0;
pub fn lists_size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let on = listed(st);
    let alerts = if on == Tab::Notes { super::pc_alerts::height(st, sh, 400.0 - 2.0 * PAD) } else { 0.0 };
    // What is kept has no heading of its own, and is only as tall as what is in it.
    let list = if on == Tab::Stash {
        (rows(st, on) as f32 * row_height(on) + 36.0).clamp(150.0, PAGE_LIST)
    } else {
        36.0 + GAP + PAGE_LIST.max(alerts)
    };
    (400.0, (PAD + list + PAD).min(ctx.h - 70.0))
}
pub fn lists_draw(ui: &mut Ui) {
    let st = ui.st;
    let on = listed(st);
    let mut a = ui.p.area().inset(PAD, PAD);
    let items: Vec<_> = all_tabs(st)
        .into_iter()
        .filter(|t| *t != Tab::Stash)
        .map(|t| {
            let (name, n) = match t {
                Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                _ => (tr("Notifications"), st.unread()),
            };
            (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
        })
        .collect();
    if on != Tab::Stash {
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(GAP);
    }
    let alerts = if on == Tab::Notes { super::pc_alerts::height(st, ui.p.shared(), a.w) } else { 0.0 };
    list_area(ui, a, on, alerts);
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

const PLAYER: f32 = 116.0;
fn player_head(st: &State) -> Option<f32> {
    if st.cfg.home.media && st.track.is_some() {
        Some(PLAYER)
    } else {
        playlists::there(st).then_some(playlists::HEAD)
    }
}
/// Playlists take the place of the tabs. Leave the calendar one row and its input.
fn player_height(st: &State, height: f32) -> Option<f32> {
    let head = player_head(st)?;
    if !playlists::open(st) {
        return Some(head);
    }
    let room = height - base_height(st) - if st.cfg.home.calendar { 40.0 } else { 0.0 };
    Some(head + room.clamp(0.0, TABS))
}
fn player(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let (tint, on) = (music_color(st), st.cfg.home.media && st.track.is_some());
    ui.p.fill_gradient(r, round::CARD, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r;
    if on {
        media(ui, a.cut_top(PLAYER));
    } else {
        playlists::head(ui, a.cut_top(playlists::HEAD));
    }
    if playlists::open(st) && a.h > 12.0 {
        ui.p.fill(rect(a.x + 12.0, a.y, a.w - 24.0, 1.0), 0.0, ui.c.line);
        let list = rect(a.x + 6.0, a.y + 6.0, a.w - 12.0, a.h - 12.0);
        match playlists::rows(st) {
            0 => playlists::empty(ui, list),
            n => ui.out.body = Some((list, n as f32 * playlists::ROW)),
        }
    }
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    ui.out.player = Some(r);
    let open = player_target(st, &t.app);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, round::CONTROL, 1.0),
        None => {
            ui.p.fill(cover, round::CONTROL, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::SWITCH, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    if playlists::there(st) {
        let b = top.cut_right(30.0);
        playlists::button(ui, rect(b.x, b.y, 28.0, 28.0));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), ty::HEAD, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), ty::SMALL, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, ty::HEAD, 600).max(ui.p.measure(artist, ty::SMALL, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        ui.spot(hit, tr("Open"), round::SMALL, act).detail = t.title.clone();
    }
    ui.upright(a, playback);
}
/// The line and the keys: time runs from left to right on every player.
fn playback(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    // Keep Play at the same keyboard position while the seek slider is hidden.
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    let level = st.music.volume.display;
    if t.duration > 0.0 || level.is_some() {
        let line = rect(a.x, a.bottom() - 24.0, a.w, 24.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = level.map_or((now / t.duration) as f32, |n| f32::from(n) / 100.0);
        ui.p.fill(bar, 2.0, c.track);
        if level != Some(0) {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        }
        if t.can_seek && level.is_none() {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        let (mut left, right) = (keys.cut_left(w), keys.cut_right(w));
        if let Some(n) = level {
            ui.p.icon(super::bar::level_glyph(n.into()), left.cut_left(16.0), 14.0, c.dim);
            ui.right(&smooth_core::i18n::percent(n), right, ty::CAPTION, 400, c.dim);
        } else {
            ui.text(&countdown(now as i64), left, ty::CAPTION, 400, c.dim);
            ui.right(&countdown(t.duration as i64), right, ty::CAPTION, 400, c.dim);
        }
    }
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.icon_spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), ty::TITLE, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, ty::SMALL, 400, c.dim);
        return;
    }
    let label = format!("{} {}", tr("Focus"), span(st.cfg.home.focus_minutes * 60));
    // Keep the example readable even when the presets have long names.
    let width = ui.button_width(Some(g::FOCUS), &label) - 10.0;
    ui.button(a.cut_right(width), Some(g::FOCUS), &label, Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        let label = span(n * 60);
        let width = ui.button_width(None, &label) - 10.0;
        ui.button(a.cut_right(width), None, &label, Kind::Normal, Act::Timer(n * 60)).label = format!("{} {label}", tr("Timer"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), round::SMALL, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30m"), ty::BODY);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.home_notes().len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(utc: i64) -> String {
    let s = (smooth_platform::util::now() - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        _ => rough(s),
    }
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let a = ui.p.area();
    if playlists::open(st) {
        return playlists::body(ui, a);
    }
    if whole_day(st) {
        return agenda(ui, a, usize::MAX);
    }
    let Some(t) = tab(st, ui.ctx) else { return };
    rows_of(ui, t);
}
pub fn rows_of(ui: &mut Ui, t: Tab) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), round::CONTROL, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(i.at), r.cut_right(58.0), ty::CAPTION, 400, c.faint);
                r.cut_right(8.0);
                ui.text(&title, r, ty::BODY, 400, c.text);
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::Open(What::Menu(Menu::Clear)));
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, round::SMALL, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, round::TINY, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, round::TINY, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, ty::BODY, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => {
            super::pc_alerts::draw(ui, &mut a);
            for n in st.home_notes() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), round::CONTROL, Act::NoteOpen(n.id));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), ty::CAPTION, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), ty::BODY, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: ty::SMALL, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            if !st.home_notes().is_empty() {
                ui.button(a.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
            }
        }
    }
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(if st.month { st.day.add_months(n as i32) } else { st.day.add(n * 7) });
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = smooth_core::i18n::month_year(st.day);
    let w = ui.p.measure(&title, ty::HEAD, 600) + 34.0;
    let mut t = head.cut_left(w);
    ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), round::SMALL, Act::Month).role = Role::Toggle(st.month);
    ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(20.0), 10.0, c.dim);
    ui.text(&title, t, ty::HEAD, 600, c.text);

    let first = if st.month { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, ty::CAPTION, 400, c.faint);
    }
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, round::CONTROL, c.accent);
            } else if d == today {
                ui.p.stroke(q, round::CONTROL, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), ty::BODY, 600, col);
            let dots = st.agenda(d).len().min(3);
            for k in 0..dots {
                let n = dots as f32;
                ui.p.circle(q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), round::CONTROL, Act::Day(d)).role = Role::Radio(on);
        }
    }
    a.cut_top(8.0);
    let input = a.cut_bottom(40.0);
    a.cut_bottom(8.0);
    // Leave the switch outside the list so it stays put while the day scrolls.
    let n = st.agenda(st.day).len();
    if whole_day(st) {
        ui.icon_button(head.cut_right(42.0).center(30.0, 28.0), g::UP, tr("Back"), Act::WholeDay);
        ui.out.body = Some((a, n.max(1) as f32 * 40.0));
    } else {
        let limit = ((a.h / 40.0) as usize).clamp(1, 4);
        if n > limit {
            let label = format!("+{}", n - limit);
            let more = head.cut_right((ui.p.measure(&label, ty::SMALL, 600) + 14.0).max(42.0));
            ui.center(&label, more, ty::SMALL, 600, c.accent);
            ui.spot(more, &label, round::SMALL, Act::WholeDay);
        }
        agenda(ui, a, limit);
    }
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(input, Field::Agenda, hint, Some(g::ADD), ty::BODY);
}

fn agenda(ui: &mut Ui, mut a: Rect, limit: usize) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(40.0).inset(4.0, 0.0), ty::BODY, 400, c.dim);
    }
    for (start, end, title, place, own) in list.iter().take(limit) {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        ui.p.fill(r, round::SMALL, c.card);
        let all_day = own.map_or_else(|| end - start >= 86400 || minutes(*start) == 0 && end > start && minutes(*end) == 0, |i| st.own[i].all_day());
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), ty::SMALL, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        let w = ui.p.measure(title, ty::BODY, 400).min(r.w);
        ui.text(title, r, ty::BODY, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), ty::SMALL, 400, c.faint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pc_alerts_do_not_bring_messages_back() {
        use smooth_core::pc_alerts::{Found, Scope, Space};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.notes.push(smooth_platform::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: "Private".into(), body: String::new(), at: 0, face: None, link: None });
        st.cfg.home.notifications = false;
        assert!(!tabs(&st).contains(&Tab::Notes));
        st.pc.look(Scope::All, &Found { system: Some(Space { letter: 'C', free: 10, total: 100 }), ..Default::default() }, 1);
        assert!(tabs(&st).contains(&Tab::Notes));
        assert_eq!((rows(&st, Tab::Notes), st.unread()), (0, 1));
        st.cfg.home.notifications = true;
        assert_eq!((rows(&st, Tab::Notes), st.unread()), (1, 2));
    }
    #[test]
    fn notifications_make_room_for_alerts_up_to_the_screen_edge() {
        use smooth_core::pc_alerts::{Drive, Found, Scope, Space};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        st.tab = Tab::Notes;
        let before = size(&st, &sh, ctx).1;
        let drive = Drive { id: "one".into(), letters: vec!['D'], trouble: Some(4), ..Default::default() };
        st.pc.look(Scope::All, &Found { drives: vec![drive], system: Some(Space { letter: 'C', free: 10, total: 100 }), ..Default::default() }, 1);
        assert_eq!(st.unread(), 2);
        assert!(size(&st, &sh, ctx).1 > before);
        assert_eq!(size(&st, &sh, Ctx { h: before + 40.0, ..ctx }).1, before + 16.0);
        st.tab = Tab::Stash;
        assert_eq!(size(&st, &sh, ctx).1, before);
    }
    #[test]
    fn the_month_and_the_whole_day_take_the_place_of_the_tabs() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.home.calendar = true;
        st.cfg.home.timer = true;
        st.cfg.home.media = true;
        st.cfg.home.todo = true;
        st.track = Some(smooth_platform::media::Track {
            app: String::new(),
            title: String::new(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            sources: 1,
        });
        st.day = smooth_core::date::Date::new(2026, 8, 1);
        st.month = true;
        let small = Ctx { apps: 0, monitor: 0, w: 1366.0, h: 768.0 };
        let large = Ctx { h: 1200.0, ..small };
        let sh = smooth_compose::Gfx::fonts().unwrap();
        assert_eq!(weeks(&st), 6);
        assert_eq!(tab(&st, small), None);
        assert_eq!(size(&st, &sh, small).1, base_height(&st) + 40.0);
        st.month = false;
        assert!(tab(&st, small).is_some());
        assert!(tab(&st, Ctx { h: 720.0, ..small }).is_some());
        st.month = true;
        assert!(tab(&st, large).is_some());
        let before = size(&st, &sh, large);
        st.tab = Tab::Notes;
        st.cfg.home.notifications = true;
        st.whole_day = true;
        assert_eq!(tab(&st, large), None);
        assert_eq!(size(&st, &sh, large), before);
        st.whole_day = false;
        st.cfg.home.playlists = true;
        st.music.access = smooth_core::music::Access::Ready;
        let calendar = base_height(&st) - PLAYER + 40.0;
        st.music.open = true;
        assert_eq!(size(&st, &sh, large), before);
        let height = size(&st, &sh, small).1;
        assert_eq!(player_height(&st, height).unwrap() + calendar, height);
        assert_eq!(tab(&st, large), None);
        st.show_tab(Tab::Notes);
        assert_eq!(tab(&st, small), Some(Tab::Notes));
        st.music.open = true;
        st.month = true;
        st.whole_day = true;
        st.show_tab(Tab::Stash);
        assert_eq!(tab(&st, small), Some(Tab::Stash));
    }

    #[test]
    fn from_the_island_home_is_small_until_the_month_is_asked_for() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let long = size(&st, &sh, ctx);
        st.cfg.bar.island = true;
        assert_eq!(size(&st, &sh, ctx), (400.0, 230.0));
        st.month = true;
        assert_eq!(size(&st, &sh, ctx).0, long.0);
    }
}
