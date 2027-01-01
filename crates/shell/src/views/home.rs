//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use super::playlists;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{countdown, minutes, part, Part};
use smooth_core::i18n::{capital, pair, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
/// As an island at the top it is as wide as the other pages of that.
const NARROW: f32 = 432.0;
/// The two cards in place of the heading there.
const TILE: f32 = 100.0;
/// The list of the page of the island for to-dos and notifications.
const PAGE_LIST: f32 = 300.0;
fn isle(st: &State) -> bool {
    st.cfg.bar.floats_home()
}
/// Small, with two cards, until the month is asked for.
fn tiles(st: &State) -> bool {
    isle(st) && !(st.month && st.cfg.home.calendar) && !playlists::open(st)
}
fn head_height(st: &State) -> f32 {
    match isle(st) {
        false => 50.0 + GAP,
        true if tiles(st) => TILE + GAP,
        true => 0.0,
    }
}
/// What comes next: two events of today at most, and the next prayer if there is room.
fn coming(st: &State) -> Vec<(String, String)> {
    let events = if st.cfg.home.calendar { st.agenda(st.today()) } else { vec![] };
    let mut v: Vec<_> = events.into_iter().filter(|e| e.0 >= st.now).take(2).map(|e| (st.clock(minutes(e.0)), e.2.to_string())).collect();
    if let Some((p, at)) = st.next_prayer().filter(|_| v.len() < 2) {
        v.push((super::prayers::clock(st, at), tr(p.name()).to_string()));
    }
    v
}
fn cards(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let [day, next] = r.columns(2, GAP)[..] else { return };
    for card in [day, next] {
        ui.card(card);
    }
    if st.cfg.home.calendar {
        ui.spot(r, tr("Whole month"), round::CARD, Act::Month);
    }
    let today = st.today();
    let mut a = day.inset(12.0, 10.0);
    ui.text(&capital(&st.long_date(today)), a.cut_top(18.0), ty::SMALL, 400, c.dim);
    ui.text(&st.clock(minutes(st.now)), a.cut_top(40.0), ty::HERO, 600, c.text);
    ui.text(&greeting(st), a, ty::SMALL, 400, c.faint);
    let mut a = next.inset(12.0, 10.0);
    let list = coming(st);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a, ty::BODY, 400, c.dim);
    }
    for (when, what) in list {
        ui.text(&when, a.cut_top(16.0), ty::CAPTION, 600, c.accent);
        ui.text(&what, a.cut_top(22.0), ty::BODY, 600, c.text);
    }
}
/// The tabs of the page for to-dos and notifications.
fn lists(st: &State) -> Vec<Tab> {
    tabs(st).into_iter().filter(|t| *t != Tab::Stash).collect()
}
pub fn lists_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let field = if tab(st) == Some(Tab::Todo) { 42.0 } else { 0.0 };
    (NARROW, (2.0 * PAD + 36.0 + GAP + PAGE_LIST + field).min(ctx.h - 90.0))
}
pub fn lists_draw(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, PAD);
    let Some(on) = tab(st) else { return };
    let items: Vec<_> = lists(st)
        .into_iter()
        .map(|t| {
            let (name, n) = match t {
                Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                _ => (tr("Notifications"), st.unread()),
            };
            (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
        })
        .collect();
    ui.segments(a.cut_top(36.0), &items);
    a.cut_top(GAP);
    list_area(ui, a, on);
}
const PAD: f32 = 18.0;
/// The list under the tabs, with three notifications in it, and with six.
const LIST: f32 = 186.0;
const LIST_MOST: f32 = 406.0;
/// Shorter than this a list is of no use.
const SHORT: f32 = 120.0;
/// A row in the list of the day, and how many of them show at once.
const EVENT: f32 = 40.0;
const EVENTS: usize = 4;
const WEEK: f32 = 40.0;
/// Month title, weekdays, gaps and the field for adding an event.
const CALENDAR_FRAME: f32 = 34.0 + 22.0 + 8.0 + 8.0 + 40.0 - 4.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications || st.pc.list().next().is_some(), Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
fn has_lyrics(st: &State) -> bool {
    st.cfg.pill.lyrics && st.music().is_some()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    if playlists::open(st) {
        return None;
    }
    // The words have their button where the song is.
    if st.tab == Tab::Lyrics && has_lyrics(st) {
        return Some(Tab::Lyrics);
    }
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let (first, len) = st.month_of(st.day);
    let start = first.week_start(st.first_day());
    ((first.days() - start.days() + len) as usize).div_ceil(7)
}

/// What there is room for.
struct Parts {
    media: bool,
    shortcut: bool,
    timer: bool,
    calendar: bool,
    /// How tall the list under the tabs is.
    list: Option<f32>,
    events: usize,
}
impl Parts {
    fn height(&self, st: &State, weeks: usize) -> f32 {
        let mut y = PAD + head_height(st);
        if self.media {
            y += 116.0 + GAP;
        }
        if self.shortcut {
            y += playlists::HEAD + GAP;
        }
        if self.timer {
            y += 52.0 + GAP;
        }
        if let Some(list) = self.list {
            // A single list needs no switch above it.
            y += if !playlists::open(st) && tabs(st).len() > 1 { 36.0 + GAP } else { 0.0 } + list + GAP;
        }
        if self.calendar {
            y += CALENDAR_FRAME + weeks as f32 * WEEK + self.events as f32 * EVENT + PAD;
        } else {
            y += PAD - GAP;
        }
        y
    }
}
/// The field for a new event is at the very end. To keep it in reach on a low screen the day shows fewer events and the
/// list gets shorter. The whole month can take the place of the lists.
fn parts(st: &State, ctx: Ctx) -> Parts {
    let (h, room) = (&st.cfg.home, crate::layout::room(st, ctx));
    let media = h.media && st.track.is_some();
    let open = playlists::open(st);
    let mut p = Parts { media, shortcut: !media && playlists::there(st), timer: h.timer && !open, calendar: h.calendar, list: if open { Some(SHORT) } else { tab(st).map(|_| SHORT) }, events: 1 };
    // The lists have a page of their own up there.
    if isle(st) && !open {
        (p.list, p.calendar) = (None, h.calendar && st.month);
        return p;
    }
    // Even one week can crowd out the tabs at high DPI. Use the existing standalone panels then.
    let month_fits = room >= 2.0 * PAD + 50.0 + GAP + CALENDAR_FRAME + WEEKS as f32 * 28.0 + EVENT;
    if (!st.month && p.height(st, 1) > room) || (st.month && !month_fits) {
        p.calendar = false;
        if !open && p.height(st, 1) > room {
            p.media = false;
            p.shortcut = false;
        }
    }
    if open {
        // Keep the list directly under the player and the calendar in reach.
        p.list = Some((SHORT + room - p.height(st, weeks(st))).clamp(SHORT, playlists::height(st).min(LIST_MOST)));
        return p;
    }
    if p.calendar && st.month {
        // As for the longest month, so that nothing comes and goes from one to the next.
        let leaving: [fn(&mut Parts); 4] = [|p| p.shortcut = false, |p| p.list = None, |p| p.timer = false, |p| p.media = false];
        for leave in leaving {
            if p.height(st, 6) > room {
                leave(&mut p);
            }
        }
    }
    let weeks = weeks(st);
    let more = ((room - p.height(st, weeks)) / EVENT).max(0.0) as usize;
    p.events = st.agenda(st.day).len().min(EVENTS).min(1 + more).max(1);
    let most = SHORT + room - p.height(st, weeks);
    // A longer list leaves the bar free, and a little air above the panel.
    let roomy = needs(st).min(LIST_MOST).min(most - crate::layout::strip(st) - 16.0);
    p.list = p.list.map(|_| most.min(LIST).max(roomy).max(SHORT));
    p
}
/// How tall the list has to be for all that waits there. The same for every tab, so that they stay where they are when
/// another one is chosen. What was copied is always a lot, and has a window of its own.
fn needs(st: &State) -> f32 {
    let alerts = if tab(st) == Some(Tab::Notes) { st.pc.list().count() as f32 * 132.0 } else { 0.0 };
    tabs(st).into_iter().map(|t| if t == Tab::Stash { 0.0 } else { rows(st, t) as f32 * row_height(t) + if t == Tab::Todo { 42.0 } else { 34.0 + alerts } }).fold(0.0, f32::max)
}
/// Whether the whole month leaves no room for the lists.
pub fn crowded_out(st: &State, ctx: Ctx) -> bool {
    tab(st).is_some() && parts(st, ctx).list.is_none()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let w = if isle(st) { NARROW } else { W };
    (w, parts(st, ctx).height(st, weeks(st)).min(ctx.h - 24.0))
}

pub fn player_size(st: &State, ctx: Ctx) -> (f32, f32) {
    (
        W,
        PAD * 2.0
            + 116.0
            + if playlists::open(st) {
                (crate::layout::room(st, ctx) - PAD * 2.0 - 116.0).clamp(SHORT, GAP + playlists::height(st).min(LIST_MOST))
            } else if tab(st) == Some(Tab::Lyrics) {
                10.0 + LIST
            } else {
                0.0
            },
    )
}
pub fn draw_player(ui: &mut Ui) {
    let mut a = ui.p.area().inset(PAD, PAD);
    media(ui, a.cut_top(116.0), true);
    a.cut_top(GAP);
    if playlists::open(ui.st) {
        playlists::panel(ui, a);
    } else if tab(ui.st) == Some(Tab::Lyrics) {
        match rows(ui.st, Tab::Lyrics) {
            0 => no_words(ui, a),
            n => ui.out.body = Some((a, n as f32 * row_height(Tab::Lyrics))),
        }
    }
}
fn no_words(ui: &mut Ui, list: Rect) {
    let st = ui.st;
    if st.lyrics_failed {
        return ui.empty(list, g::TEXT, tr("That did not work"), tr("They come from lrclib.net"));
    }
    if st.lyrics.is_none() && st.music().is_some_and(|t| t.duration > 0.0 && t.playing) {
        ui.waits(list);
        let mut a = list;
        for w in [0.48, 0.6, 0.4, 0.55, 0.42].into_iter().take((list.h / 34.0) as usize) {
            ui.bone(a.cut_top(34.0).center(list.w * w, 11.0));
        }
    } else {
        let title = if st.lyrics.is_some() { tr("No lyrics for this song") } else { st.track.as_ref().map_or("", |t| &t.title) };
        ui.empty(list, g::TEXT, title, tr("They come from lrclib.net"));
    }
}

fn heading(ui: &mut Ui, a: &mut Rect, parts: &Parts) {
    let (st, c) = (ui.st, ui.c);
    let mut head = a.cut_top(50.0);
    a.cut_top(GAP);
    ui.pin(&mut head, &What::Home);
    ui.head_button(&mut head, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if st.cfg.home.calendar && !parts.calendar {
        ui.head_button(&mut head, g::CALENDAR, tr("Calendar"), Act::Open(What::Calendar));
    }
    if !parts.media && !parts.shortcut && (st.cfg.home.media && st.track.is_some() || playlists::there(st)) {
        ui.head_button(&mut head, g::HEADPHONES, tr("Music"), Act::Open(What::Player));
    }
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.chosen(b, 15.0, 0.18);
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, ty::HERO, 600) + 6.0;
    ui.right(&time, head.cut_right(w), ty::HERO, 600, c.text);
    head.cut_right(GAP);
    let hello = greeting(st);
    let size = (ty::TITLE * (head.w - 1.0) / ui.p.measure(&hello, ty::TITLE, 600).max(1.0)).clamp(ty::HEAD, ty::TITLE);
    ui.text(&hello, rect(head.x, head.y + 2.0, head.w, 26.0), size, 600, c.text);
    let mut date = capital(&st.long_date(st.today()));
    if let Some(d) = st.second(st.today()) {
        date += &format!(" · {}", d.full);
    }
    ui.say(head, format!("{hello}. {date}. {time}"));
    ui.text(&date, rect(head.x, head.y + 28.0, head.w, 18.0), ty::SMALL, 400, c.dim);
}
pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let parts = parts(st, ui.ctx);
    let mut a = ui.p.area().inset(PAD, PAD);
    if isle(st) {
        if tiles(st) {
            cards(ui, a.cut_top(TILE));
            a.cut_top(GAP);
        }
    } else {
        heading(ui, &mut a, &parts);
    }

    if parts.media {
        media(ui, a.cut_top(116.0), false);
        a.cut_top(GAP);
    }
    if parts.shortcut {
        playlists::head(ui, a.cut_top(playlists::HEAD));
        a.cut_top(GAP);
    }
    if parts.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(GAP);
    }
    if playlists::open(st) {
        playlists::panel(ui, a.cut_top(parts.list.unwrap_or_default()));
        a.cut_top(GAP);
    }
    if let (Some(on), Some(height)) = (tab(st), parts.list) {
        if tabs(st).len() > 1 {
            let items: Vec<_> = tabs(st)
                .into_iter()
                .map(|t| {
                    let (name, n) = match t {
                        Tab::Stash => (tr("Stash"), 0),
                        Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                        Tab::Notes => (tr("Notifications"), st.unread()),
                        Tab::Lyrics => (tr("Lyrics"), 0),
                    };
                    (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
                })
                .collect();
            ui.segments(a.cut_top(36.0), &items);
            a.cut_top(GAP);
        }
        let list = a.cut_top(height);
        a.cut_top(GAP);
        list_area(ui, list, on);
    }
    if parts.calendar {
        calendar(ui, a, parts.events, None);
    }
}

/// How many weeks the calendar of the clock shows: always as many as the longest month has, so that it stays as it is while
/// one turns its leaves.
fn list_area(ui: &mut Ui, mut list: Rect, on: Tab) {
    let st = ui.st;
    if on == Tab::Todo {
        ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
        list.cut_bottom(6.0);
    }
    let rows = rows(st, on);
    if on == Tab::Notes && rows > 0 {
        ui.button(list.cut_bottom(28.0).center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
        list.cut_bottom(6.0);
    }
    let alerts = if on == Tab::Notes { super::pc_alerts::height(st, ui.p.shared(), list.w) } else { 0.0 };
    if rows == 0 && alerts == 0.0 {
        match on {
            Tab::Stash if !st.cfg.feeds.clipboard => ui.empty(list, g::STASH, tr("What you copy is not remembered"), tr("You decide that in the settings, under Privacy")),
            Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
            Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
            Tab::Notes if st.notes_denied => {
                ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
            }
            Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            Tab::Lyrics => no_words(ui, list),
        }
    } else {
        let extra = if on == Tab::Stash { 34.0 } else { 0.0 };
        ui.out.body = Some((list, rows as f32 * row_height(on) + extra + alerts));
    }
}
const WEEKS: usize = 6;
fn month_events(st: &State, ctx: Ctx) -> (usize, f32) {
    let rest = 2.0 * PAD + CALENDAR_FRAME + WEEKS as f32 * WEEK;
    let most = ((crate::layout::room(st, ctx) - rest) / EVENT).max(1.0) as usize;
    let n = st.agenda(st.day).len().clamp(1, EVENTS).min(most);
    (n, (rest + n as f32 * EVENT).min(crate::layout::room(st, ctx)))
}
pub fn month_size(st: &State, ctx: Ctx) -> (f32, f32) {
    (384.0, month_events(st, ctx).1)
}
/// The month on its own, for the clock.
pub fn month(ui: &mut Ui) {
    let a = ui.p.area().inset(PAD, PAD);
    calendar(ui, a, month_events(ui.st, ui.ctx).0, Some(WEEKS));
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
    let idx = smooth_core::tasks::media_app(source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

/// The name of a program that plays. Some go by a file, others by a number.
pub fn player_name(st: &State, source: &str) -> String {
    match player_target(st, source) {
        Some(Act::App(id) | Act::Launch(id)) => st.app_name(&id),
        _ => st.app_name(source),
    }
}

fn media(ui: &mut Ui, r: Rect, alone: bool) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else {
        if alone {
            let mut a = r.inset(12.0, 12.0);
            let mut head = a.cut_top(40.0);
            ui.pin(&mut head, &What::Player);
            let title = crate::views::title(st, &What::Player);
            if playlists::there(st) {
                ui.text(&title, head, 14.0, 600, c.text);
                playlists::head(ui, a);
            } else {
                ui.center(&title, r, 14.0, 600, c.dim);
            }
        }
        return;
    };
    ui.out.player = Some(r);
    let tint = music_color(st);
    let open = player_target(st, &t.app).map(|act| match act {
        Act::App(id) => Act::Playing(id),
        other => other,
    });
    ui.wash(r, round::CARD, tint, 0.07);
    let mut a = r.inset(12.0, 12.0);
    a.cut_right(6.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, round::CONTROL, 1.0),
        None => {
            ui.plate(cover, round::CONTROL, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if alone {
        ui.pin(&mut top, &What::Player);
    }
    if t.sources > 1 {
        use smooth_platform::media::Cmd;
        // With a dot for each, one goes straight to the right one. A long row of them says nothing.
        let dots = if t.sources <= 5 { t.sources } else { 0 };
        let b = top.cut_right((dots as f32 * 13.0).max(30.0));
        ui.icon_button(rect(b.cx() - 14.0, b.y - 3.0, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(Cmd::Source(t.source.map_or(0, |i| (i + 1) % t.sources))));
        for i in 0..dots {
            let r = rect(b.cx() + (i as f32 - dots as f32 / 2.0) * 13.0, b.y + 25.0, 13.0, 15.0);
            let on = t.source == Some(i);
            ui.p.circle(r.cx(), r.cy(), if on { 3.0 } else { 2.5 }, if on { c.text } else { c.faint });
            let who = st.players.get(i).filter(|_| st.players.len() == t.sources).map(|p| player_name(st, &p.app));
            let s = ui.spot(r, who.as_deref().unwrap_or(tr("Another player")), 6.5, Act::Media(Cmd::Source(i)));
            s.role = Role::Toggle(on);
            s.tip = who;
        }
        top.cut_right(GAP);
    }
    if playlists::there(st) {
        let b = top.cut_right(34.0);
        playlists::button(ui, rect(b.x, b.y - 3.0, 28.0, 28.0));
    }
    if has_lyrics(st) {
        let on = tab(st) == Some(Tab::Lyrics);
        let b = top.cut_right(34.0);
        let b = rect(b.x, b.y - 3.0, 28.0, 28.0);
        if on {
            ui.p.fill(b, 14.0, tint.alpha(0.3));
        }
        let back = tabs(st).first().copied().unwrap_or_default();
        ui.icon_button(b, g::TEXT, tr("Lyrics"), Act::Tab(if on { back } else { Tab::Lyrics })).role = Role::Toggle(on);
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), ty::HEAD, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), ty::SMALL, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, ty::HEAD, 600).max(ui.p.measure(artist, ty::SMALL, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        // A song runs from left to right in every language.
        let mut ends = [now, t.duration].map(|s| countdown(s as i64));
        let w = ui.p.measure(&ends[1], ty::CAPTION, 400) + 10.0;
        if st.rtl {
            ends.reverse();
        }
        let mut row = rect(a.x, a.y + 3.0, a.w, 14.0).inset(3.0, 0.0);
        ui.text(&ends[0], row.cut_left(w), ty::CAPTION, 400, c.dim);
        ui.right(&ends[1], row.cut_right(w), ty::CAPTION, 400, c.dim);
        let line = row;
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(ui.fixed(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), bar), 2.0, tint);
        if t.can_seek {
            ui.p.circle(ui.fixed(rect(bar.x + bar.w * v, bar.y, 0.0, 4.0), bar).x, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys.cut_left(128.0), t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    keys.cut_left(18.0);
    if let Some(level) = st.music.volume.display {
        let v = f32::from(level) / 100.0;
        ui.p.icon(super::bar::loud(v), keys.cut_left(28.0), 14.0, c.dim);
        ui.right(&smooth_core::i18n::percent(level), keys.cut_right(44.0), ty::SMALL, 600, c.text);
        let line = rect(keys.x, keys.cy() - 2.0, keys.w, 4.0);
        ui.p.fill(line, 2.0, c.track);
        if level > 0 {
            ui.p.fill(rect(line.x, line.y, (v * line.w).max(4.0), 4.0), 2.0, tint);
        }
    } else {
        loudness(ui, keys, &t.app);
    }
}

/// The volume of the program that plays, not of the computer.
fn loudness(ui: &mut Ui, mut r: Rect, source: &str) {
    let (st, c) = (ui.st, ui.c);
    let app = st.apps.iter().find(|a| a.id.eq_ignore_ascii_case(source));
    let windows = st.wins.iter().flat_map(|w| [w.aumid.as_str(), st.owner.get(&w.hwnd).map_or("", String::as_str)].map(|id| (id, w.exe.as_str())));
    let programs = windows.chain(app.map(|a| (a.id.as_str(), a.target.as_str())));
    let mixer = &st.sound.sessions;
    let found = smooth_core::tasks::media_audio(source, mixer.iter().map(|s| s.exe.as_str()), programs, app.map_or("", |a| a.place.trim_end_matches('\\')));
    let Some(s) = found.and_then(|exe| mixer.iter().find(|s| s.exe == exe)) else { return };
    let (name, v) = (player_name(st, source), if s.muted { 0.0 } else { s.volume.clamp(0.0, 1.0) });
    let icon = ui.icon_button(
        r.cut_left(28.0).center(28.0, 28.0),
        if s.muted { g::MUTE } else { super::bar::loud(v) },
        &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }),
        Act::MuteApp(s.exe.clone(), !s.muted),
    );
    icon.role = Role::Toggle(s.muted);
    let line = rect(r.x + 4.0, r.y, r.w - 10.0, r.h);
    let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
    ui.meter(bar, v, c.track, c.dim);
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, c.text);
    let spot = ui.spot(line, &pair(tr("Volume"), &name), 0.0, Act::Slide(Slide::App(s.exe.clone())));
    (spot.role, spot.glow, spot.value) = (Role::Slider, None, v);
    spot.tip = Some(format!("{name}{}{}", smooth_core::i18n::comma(), super::bar::percent(v)));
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
    // They point along the song, so they stay in their order.
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| ui.fixed(rect(m.x + x, m.y, 32.0, 32.0), m));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = match c.edge {
            Some(_) => c.solid,
            None if c.dark => smooth_core::color::rgb(0x111114),
            None => smooth_core::color::Color::WHITE,
        };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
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
        let (time, full) = t.shown();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, full, c.accent, c.track);
        a.cut_left(GAP);
        ui.text(&time, a.cut_left(86.0), ty::TITLE, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        let what = match t {
            t if t.focus => tr("Focus: alerts are quiet"),
            t if t.counts_up() => tr("Stopwatch"),
            _ => tr("Timer"),
        };
        ui.text(what, a, ty::SMALL, 400, c.dim);
        return;
    }
    let label = format!("{} {}", tr("Focus"), st.cfg.home.focus_minutes);
    let focus = a.cut_right((ui.p.measure(&label, ty::BODY, 600) + 40.0).max(118.0));
    ui.button(focus, Some(g::FOCUS), &label, Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    // A time that was typed can be started without Enter too, and has more room.
    if st.drafts.get(&Field::Timer).is_some_and(|t| !t.composing() && smooth_core::quickadd::duration(&t.text).is_some()) {
        ui.icon_button(a.cut_right(34.0), g::PLAY, tr("Set a timer"), Act::Submit(Field::Timer));
    } else {
        for n in st.cfg.home.timers.into_iter().rev() {
            let label = format!("{n} {}", tr("min"));
            let w = (ui.p.measure(&label, ty::BODY, 600) + 24.0).max(55.0);
            ui.button(a.cut_right(w), None, &label, Kind::Normal, Act::Timer(n * 60)).label = format!("{} {label}", tr("Timer"));
            a.cut_right(6.0);
        }
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.icon_button(a.cut_left(24.0).center(28.0, 28.0), g::TIMER, tr("Stopwatch"), Act::Stopwatch).tip = Some(tr("Stopwatch").into());
    a.cut_left(4.0);
    let hint = tr("Timer: 1h 30…");
    ui.edit(a, Field::Timer, if ui.p.measure(hint, ty::BODY, 400) < a.w { hint } else { tr("Timer") }, ty::BODY);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Lyrics => st.lyrics.as_ref().map_or(0, |l| l.len()),
        Tab::Notes => st.note_rows().len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
        Tab::Lyrics => 34.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &pair(tr("Copy"), &title), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(GAP);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), ty::CAPTION, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.p.verbatim(|| ui.text(&title, r, ty::BODY, 400, c.text));
                } else {
                    ui.p.verbatim(|| ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text));
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), ty::CAPTION, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(GAP);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, ty::BODY, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Lyrics => {
            let now = st.line();
            let seek = st.track.as_ref().is_some_and(|t| t.can_seek);
            for (i, l) in st.lyrics.iter().flat_map(|l| l.iter()).enumerate() {
                let r = a.cut_top(h);
                let words = if l.text.is_empty() { "♪" } else { &l.text };
                if i == now.unwrap_or(0) {
                    ui.out.centre = Some(r);
                }
                if seek {
                    ui.spot(r.inset(0.0, 1.0), words, 10.0, Act::Seek(l.at));
                }
                let (size, weight, color) = if now == Some(i) { (14.5, 600, c.text) } else { (13.5, 400, c.dim) };
                ui.text(words, r.inset(12.0, 0.0), size, weight, color);
            }
        }
        Tab::Notes => {
            super::pc_alerts::draw(ui, &mut a);
            let rows = st.note_rows();
            if let Some(first) = rows.iter().position(|r| r.open) {
                let n = rows.iter().filter(|r| r.open).count();
                ui.plate(rect(a.x, a.y + first as f32 * h + 1.0, a.w, n as f32 * h - 2.0), 12.0, c.card);
            }
            for row in rows {
                let n = &st.notes[row.i];
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &pair(n.whole_sender(), format!("{}. {}", n.title, n.body)), 12.0, Act::NoteOpen(n.id)).alt = super::note::about(st, n, false).unwrap_or(Act::None);
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(GAP);
                let close = r.cut_right(30.0).center(28.0, 28.0);
                if row.open || row.behind.is_empty() {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                } else {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss all"), Act::NotesDismiss(std::iter::once(n.id).chain(row.behind.iter().copied()).collect()));
                }
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), ty::CAPTION, 400, c.faint);
                ui.headline(&n.title, n.source.as_deref(), rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                let mut words = rect(r.x, r.y + 25.0, r.w, 32.0);
                if let Some(from) = row.group {
                    let b = words.cut_right(60.0);
                    let b = rect(b.x + 4.0, b.y + 3.0, 54.0, 24.0);
                    let label = if row.open { tr("Only the newest") } else { tr("Show all of them") };
                    ui.plate(b, 12.0, c.card);
                    ui.p.icon(if row.open { g::UP } else { g::DOWN }, rect(b.right() - 24.0, b.y, 20.0, b.h), 10.0, c.dim);
                    ui.right(&format!("+{}", row.behind.len()), rect(b.x, b.y, b.w - 26.0, b.h), ty::CAPTION, 600, c.dim);
                    ui.spot(b, label, 12.0, Act::Unfold(from)).detail = n.app.clone();
                }
                ui.p.text(&body, words, smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
        }
    }
}

/// `fixed`: so many weeks of the whole month, whatever is chosen for the panel of the pill.
fn calendar(ui: &mut Ui, mut a: Rect, events: usize, fixed: Option<usize>) {
    let (st, c) = (ui.st, ui.c);
    let (whole, weeks) = (fixed.is_some() || st.month, fixed.unwrap_or_else(|| weeks(st)));
    let today = st.today();
    // Reserve the event and input rows before dividing the remaining height between weeks.
    let row = ((a.h - CALENDAR_FRAME - events as f32 * EVENT) / weeks as f32).min(WEEK);
    ui.out.leaves = Some(rect(a.x, a.y, a.w, 34.0 + 22.0 + weeks as f32 * row));
    let mut head = a.cut_top(34.0);
    if fixed.is_some() {
        ui.pin(&mut head, &What::Calendar);
    }
    let step = |n: i64| Act::Day(st.leaf(n, whole));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = st.month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    if fixed.is_none() {
        ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
        ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(20.0), 10.0, c.dim);
        head.cut_left(8.0);
    }
    ui.text(&title, t, 14.0, 600, c.text);
    // What the chosen day is called in the second calendar, if that fits.
    if let Some(d) = st.second(st.day).filter(|d| ui.p.measure(&d.full, ty::SMALL, 400) <= head.w) {
        ui.text(&d.full, head, ty::SMALL, 400, c.faint);
    }

    let (from, len) = st.month_of(st.day);
    let first = if whole { from } else { st.day }.week_start(st.first_day());
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, ty::CAPTION, 400, c.faint);
    }
    for week in 0..weeks {
        for (i, r) in a.cut_top(row).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, (row - 4.0).min(36.0));
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if whole && !(0..len).contains(&(d.days() - from.days())) {
                c.faint
            } else {
                c.text
            };
            let mut number = rect(q.x, q.y - 1.0, q.w, q.h - 4.0);
            let mut dots = q.bottom() - 6.5;
            let second = st.second(d);
            // The day of the second calendar goes between the two, so that the month needs no more room.
            if let Some(o) = second.as_ref().filter(|_| row >= 36.0) {
                number.y -= 4.5;
                dots += 2.5;
                let color = if on || col == c.faint {
                    col
                } else if o.marked(st.cfg.general.second_calendar) {
                    c.accent
                } else {
                    c.dim
                };
                // The first of a month says which one it is.
                let short = if o.first() && ui.p.measure(&o.title, 9.0, 400) <= r.w { &o.title } else { &o.number };
                ui.center(short, rect(r.x, q.y + 18.0, r.w, 12.0), 9.0, 400, color);
            }
            ui.center(&st.day_number(d), number, ty::BODY, 600, col);
            let n = st.count(d, 3);
            for k in 0..n {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, dots, 1.7, if on { c.on_accent } else { c.accent });
            }
            let spot = ui.spot(q, &st.long_date(d), 12.0, Act::Day(d));
            spot.role = Role::Radio(on);
            if let Some(o) = second {
                spot.detail = o.full.clone();
            }
        }
    }
    a.cut_top(8.0);
    let list = a.cut_top(events as f32 * EVENT);
    match st.agenda(st.day).len() {
        0 if !st.calendars_read && !st.cfg.feeds.calendars.is_empty() => {
            ui.waits(list);
            ui.bones(list, 20.0, 1, 0);
        }
        0 => ui.text(tr("Nothing planned"), list.inset(4.0, 0.0), ty::BODY, 400, c.dim),
        n => ui.out.day = Some((list, n as f32 * EVENT)),
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

/// Where a row of the list of the day is.
pub fn day_row(w: f32, i: usize) -> Rect {
    rect(0.0, i as f32 * EVENT, w, EVENT)
}
/// The list of the day, which scrolls when it is long.
pub fn day(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let list = st.agenda(st.day);
    let times: Vec<(bool, String)> = list
        .iter()
        .map(|(start, end, _, _, own, _)| match part(*start, *end, st.day) {
            Part::Whole => (true, tr("All day").into()),
            // One of your own without a time is kept at midnight.
            Part::From(0) if own.is_some_and(|i| st.own[i].all_day()) => (true, tr("All day").into()),
            Part::From(m) => (false, st.clock(m)),
            Part::Until(m) => (false, format!("– {}", st.clock(m))),
        })
        .collect();
    // The titles stay in line, also behind a long time.
    let wide = times.iter().map(|t| ui.p.measure(&t.1, ty::SMALL, 600) + 8.0).fold(62.0, f32::max);
    for (i, ((_, end, title, place, own, link), (all_day, when))) in list.iter().zip(&times).enumerate() {
        let mut r = day_row(w, i).inset(0.0, 2.0);
        ui.plate(r, 11.0, c.card);
        let past = st.day < st.today() || !all_day && *end < st.now;
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        ui.text(when, r.cut_left(wide), ty::SMALL, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if let Some(link) = link.as_ref().filter(|_| !past) {
            let w = ui.p.measure(tr("Join"), ty::SMALL, 600) + 22.0;
            ui.button(r.cut_right(w + 5.0).center(w, 26.0), None, tr("Join"), Kind::Normal, Act::Join(link.clone())).detail = title.clone();
            r.cut_right(6.0);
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
    use crate::ui::tests::{screen, state, Easel};
    use smooth_core::config::Edge;
    use smooth_platform::notify::Note;

    fn notes(n: u32) -> Vec<Note> {
        (1..=n)
            .map(|id| Note { id, app: "Mail".into(), aumid: String::new(), title: "Hi".into(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false })
            .collect()
    }

    #[test]
    fn pc_alerts_do_not_bring_messages_back() {
        use smooth_core::pc_alerts::{Found, Scope, Space};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.notes.push(smooth_platform::notify::Note {
            id: 1,
            app: "Mail".into(),
            aumid: String::new(),
            title: "Private".into(),
            body: String::new(),
            at: 0,
            face: None,
            click: None,
            source: None,
            tray: None,
            asks: false,
        });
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

        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        st.tab = Tab::Notes;
        let before = size(&st, ctx).1;
        let drive = Drive { id: "one".into(), letters: vec!['D'], trouble: Some(4), ..Default::default() };
        st.pc.look(Scope::All, &Found { drives: vec![drive], system: Some(Space { letter: 'C', free: 10, total: 100 }), ..Default::default() }, 1);
        assert_eq!(st.unread(), 2);
        assert!(size(&st, ctx).1 > before);
        assert_eq!(size(&st, Ctx { h: before + 40.0, ..ctx }).1, before, "a low screen leaves the bar free");
        st.tab = Tab::Stash;
        assert_eq!(size(&st, ctx).1, before);
    }
    #[test]
    fn playlists_share_the_card_and_leave_the_calendar_in_reach() {
        let mut st = state();
        let easel = Easel::new();
        st.music.access = smooth_core::music::Access::Ready;
        st.music.open = true;
        for h in [617.0, 768.0, 1080.0] {
            let ctx = screen(h);
            let both = size(&st, ctx);
            assert!(tab(&st).is_none() && both.1 <= crate::layout::room(&st, ctx));
            let out = easel.draw(&st, ctx, both, draw);
            let (list, content) = out.body.unwrap();
            assert!(list.h <= content);
            if h == 1080.0 {
                assert_eq!(list.h, content);
            }
            assert!(out.spots.iter().any(|s| matches!(s.act, Act::Field(Field::Agenda)) && s.r.bottom() <= both.1));
            assert!(out.spots.iter().any(|s| matches!(s.act, Act::Playlists)));
        }
        st.music.open = false;
        st.tab = Tab::Notes;
        assert_eq!(tab(&st), Some(Tab::Notes));
    }
    #[test]
    fn many_notifications_do_not_push_the_button_to_clear_them_out_of_sight() {
        let easel = Easel::new();
        let mut st = state();
        st.tab = Tab::Notes;
        let clear = |out: &Out| out.spots.iter().find(|s| matches!(s.act, Act::NotesClear)).map(|s| s.r);
        let ctx = screen(1080.0);
        assert!(clear(&easel.draw(&st, ctx, size(&st, ctx), draw)).is_none(), "nothing to clear");
        st.notes = notes(5);
        let out = easel.draw(&st, ctx, size(&st, ctx), draw);
        let (list, total) = out.body.unwrap();
        assert!(clear(&out).unwrap().y >= list.bottom());
        assert!(clear(&easel.draw(&st, ctx, (list.w, total), body)).is_none(), "one is enough");
    }
    #[test]
    fn older_ones_of_a_sender_wait_behind_the_newest() {
        let easel = Easel::new();
        let (ctx, mut st) = (screen(1080.0), state());
        st.tab = Tab::Notes;
        st.notes = notes(5);
        assert_eq!(st.note_rows().len(), 5, "one sender needs no group");
        st.notes[1].app = "Clock".into();
        let shown = |st: &State| easel.draw(st, ctx, (420.0, 400.0), body).spots.iter().filter_map(|s| if let Act::NoteOpen(id) = s.act { Some(id) } else { None }).collect::<Vec<_>>();
        assert_eq!(shown(&st), [1, 2]);
        let all = easel.draw(&st, ctx, (420.0, 400.0), body).spots.into_iter().find_map(|s| if let Act::NotesDismiss(ids) = s.act { Some(ids) } else { None });
        assert_eq!(all, Some(vec![1, 3, 4, 5]), "what cannot be seen goes as well");
        st.unfolded = st.note_rows()[0].group.clone();
        assert_eq!(shown(&st), [1, 3, 4, 5, 2]);
    }
    #[test]
    fn a_typed_time_has_one_button_to_start_it() {
        let easel = Easel::new();
        let (ctx, mut st) = (screen(1080.0), state());
        st.drafts.insert(Field::Timer, smooth_core::edit::TextBox::new("1h 30"));
        let out = easel.draw(&st, ctx, size(&st, ctx), draw);
        let buttons: Vec<_> = out.spots.iter().filter(|s| s.label == tr("Set a timer") && s.role != Role::Field).map(|s| &s.act).collect();
        assert!(matches!(buttons[..], [Act::Submit(Field::Timer)]), "{} buttons", buttons.len());
    }
    #[test]
    fn the_list_grows_with_what_waits_in_it() {
        let mut st = state();
        let list = |st: &State, h: f32| parts(st, screen(h)).list.unwrap();
        let few = size(&st, screen(1080.0)).1;
        assert_eq!(list(&st, 1080.0), LIST);
        st.notes = notes(5);
        let five = 5.0 * row_height(Tab::Notes) + 34.0;
        assert_eq!((list(&st, 1080.0), size(&st, screen(1080.0)).1), (five, few + five - LIST));
        st.tab = Tab::Notes;
        assert_eq!(list(&st, 1080.0), five, "the tabs stay where they are, whichever is chosen");
        st.notes = notes(40);
        assert_eq!(list(&st, 1080.0), LIST_MOST);
        assert_eq!(list(&st, 680.0), LIST, "a low screen keeps it as it was");
    }
    #[test]
    fn every_event_of_a_full_day_can_be_reached() {
        let easel = Easel::new();
        let mut st = state();
        st.own = (8..15).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60), timed: true }).collect();
        let ctx = screen(1080.0);
        let (list, total) = easel.draw(&st, ctx, size(&st, ctx), draw).day.unwrap();
        assert_eq!((list.h, total), (4.0 * EVENT, 7.0 * EVENT));
        let rows = easel.draw(&st, ctx, (list.w, total), day).spots;
        assert_eq!(rows.iter().filter(|s| matches!(s.act, Act::EventDelete(_))).count(), 7);
    }
    #[test]
    fn home_keeps_the_calendar_in_reach_at_double_scale() {
        let easel = Easel::new();
        let mut st = state();
        let ctx = Ctx { w: 683.0, ..screen(384.0) };
        for playing in [false, true] {
            st.track = playing.then(|| crate::state::tests::track("Player", true));
            let p = parts(&st, ctx);
            let panel = size(&st, ctx);
            assert!(p.height(&st, 1) <= panel.1 && p.list.is_some() && p.timer);
            let out = easel.draw(&st, ctx, panel, draw);
            assert!(out.spots.iter().any(|s| matches!(s.act, Act::Open(What::Calendar))));
            assert_eq!(out.spots.iter().any(|s| matches!(s.act, Act::Open(What::Player))), playing);
        }
    }
    #[test]
    fn the_month_of_the_clock_keeps_its_height() {
        let easel = Easel::new();
        let mut st = state();
        for h in [1080.0, 617.0, 540.0, 384.0] {
            let ctx = screen(h);
            // Four, five and six weeks.
            let tall: Vec<f32> = [(2027, 2), (2026, 9), (2026, 8)]
                .map(|(y, m)| {
                    st.day = smooth_core::date::Date::new(y, m, 1);
                    month_size(&st, ctx).1
                })
                .into();
            assert!(tall.iter().all(|t| *t == tall[0] && *t <= crate::layout::room(&st, ctx)), "{tall:?} on {h}");
            let out = easel.draw(&st, ctx, month_size(&st, ctx), month);
            assert_eq!(out.spots.iter().filter(|s| matches!(s.role, Role::Radio(_))).count(), 42);
            assert!(out.spots.iter().any(|s| matches!(s.act, Act::Field(Field::Agenda)) && s.r.bottom() <= tall[0]));
        }
    }
    #[test]
    fn a_new_event_can_be_typed_on_a_low_screen() {
        let easel = Easel::new();
        let mut st = state();
        // Six weeks, and more on that day than is ever shown.
        st.day = smooth_core::date::Date::new(2026, 8, 14);
        st.own = (8..14).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60), timed: true }).collect();
        st.track = Some(smooth_platform::media::Track {
            app: String::new(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: false,
            position: 0.0,
            duration: 60.0,
            at: std::time::Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            source: Some(0),
            sources: 1,
        });
        // 1080 lines at 100, 125, 150, 175 and 200 %, and a small laptop.
        for h in [1080.0, 864.0, 768.0, 720.0, 617.0, 540.0] {
            for (month, floating, edge) in [false, true].into_iter().flat_map(|m| [(m, false, Edge::Bottom), (m, true, Edge::Bottom), (m, false, Edge::Left)]) {
                (st.month, st.cfg.bar.floating_panels, st.cfg.bar.edge) = (month, floating, edge);
                let ctx = screen(h);
                assert!(month || !crowded_out(&st, ctx), "only the month takes the place of the list");
                if !month && h < 730.0 {
                    continue;
                }
                let (w, tall) = size(&st, ctx);
                let field = easel.draw(&st, ctx, (w, tall), draw).spots.into_iter().find(|s| matches!(s.act, Act::Field(Field::Agenda))).unwrap().r;
                let room = crate::layout::room(&st, ctx);
                // Beside a floating bar the lowest screen cuts a little of its edge.
                assert!(field.h >= 36.0 && field.bottom() <= tall && field.bottom() - 8.0 <= room, "{field:?} in {tall} of {room} on {h}, month: {month}");
            }
        }
    }
}
