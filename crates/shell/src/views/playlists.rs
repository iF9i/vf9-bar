//! The playlists of Spotify, which open out of the player in Home: folders, playlists, their songs, and what plays next.
use super::bar::music_color;
use crate::icons::COVER;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::music::{Access, Item, Kind as Is, Place, Song};
use smooth_core::{rect, Rect};

/// How many rows stand in for songs that are still on their way.
const WAITING: usize = 5;
pub const ROW: f32 = 46.0;
/// The line that opens them while nothing plays.
pub const HEAD: f32 = 52.0;

/// Whether there is a Spotify to ask.
pub fn there(st: &State) -> bool {
    st.cfg.home.playlists && st.music.access != Access::None
}
pub fn open(st: &State) -> bool {
    st.music.open && there(st)
}
/// Opens them out of the player, and closes them again.
pub fn button(ui: &mut Ui, r: Rect) {
    let on = open(ui.st);
    if on {
        ui.p.fill(r, r.h / 2.0, ui.c.track);
    }
    ui.icon_button(r, g::LIST, tr("Playlists"), Act::Playlists).role = Role::Toggle(on);
}
pub fn head(ui: &mut Ui, r: Rect) {
    let on = open(ui.st);
    ui.spot(r, tr("Your playlists in Spotify"), round::CARD, Act::Playlists).role = Role::Toggle(on);
    let mut a = r.inset(12.0, 0.0);
    ui.p.icon(g::LIST, a.cut_left(28.0), 16.0, ui.c.text);
    a.cut_left(8.0);
    ui.p.icon(if on { g::UP } else { g::DOWN }, a.cut_right(28.0), 11.0, ui.c.dim);
    ui.text(tr("Your playlists in Spotify"), a, ty::BODY, 600, ui.c.text);
}

/// The app says who it is in a different way for each way to install it.
pub fn from_spotify(app: &str) -> bool {
    app.to_ascii_lowercase().contains("spotify")
}

pub fn choices(st: &State) -> [(&'static str, bool, Change); 3] {
    use smooth_core::config::PlaylistOrder::*;
    [(tr("Like Spotify"), Spotify), (tr("A to Z"), Name), (tr("My order"), Own)]
        .map(|(label, order)| (label, st.cfg.home.playlist_order == order, std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.home.playlist_order = order) as Change))
}

pub fn list(st: &State) -> Vec<&Item> {
    let m = &st.music;
    let mut rows = m.place.folder().map_or_else(Vec::new, |f| m.order.list(&m.library, f, st.cfg.home.playlist_order));
    let query = st.draft(Field::PlaylistSearch);
    if !query.is_empty() {
        rows.retain(|i| smooth_core::search::mentions(query, &[&i.name]));
    }
    rows
}

pub fn songs_found(st: &State) -> Vec<&Song> {
    let q = st.draft(Field::PlaylistSearch);
    st.music.songs.iter().flatten().filter(|s| q.is_empty() || smooth_core::search::mentions(q, &[&s.name, &s.artist])).collect()
}
pub fn height(st: &State) -> f32 {
    match rows(st) {
        0 if st.music.loading => WAITING as f32 * ROW,
        0 => 150.0,
        n => 34.0 + GAP + n as f32 * ROW,
    }
}
pub fn panel(ui: &mut Ui, mut r: Rect) {
    if ui.st.music.access == Access::Ready && !ui.st.music.loading {
        ui.field(r.cut_top(34.0), Field::PlaylistSearch, tr("Search"), Some(g::SEARCH), 13.0);
        r.cut_top(GAP);
    }
    match rows(ui.st) {
        0 => empty(ui, r),
        n => ui.out.body = Some((r, n as f32 * ROW)),
    }
}

/// With the line at the top: what plays next, or the way back.
pub fn rows(st: &State) -> usize {
    let m = &st.music;
    if m.access != Access::Ready || m.loading {
        return 0;
    }
    1 + match &m.place {
        Place::Top if m.library.is_empty() => 3,
        Place::Top | Place::Folder(_) => list(st).len().max(1),
        // Room for a word when there are none.
        Place::Playlist(_) | Place::Queue if m.songs.is_none() && !m.failed => WAITING,
        Place::Playlist(_) | Place::Queue => songs_found(st).len().max(1),
    }
}

/// Rows until the first playlists or songs are there.
fn first(ui: &mut Ui, mut a: Rect) {
    ui.waits(a);
    for n in 0..(a.h / ROW) as usize {
        ui.bones(a.cut_top(ROW), 34.0, 2, n);
    }
}

/// When there is nothing to list.
pub fn empty(ui: &mut Ui, r: Rect) {
    let m = &ui.st.music;
    if m.loading {
        if m.opening {
            ui.say(r, tr("Spotify is starting").into());
        }
        return first(ui, r);
    }
    let (title, sub, open) = match m.access {
        Access::Closed | Access::None => (tr("Spotify is closed"), tr("Open it to see your playlists"), Some(tr("Open Spotify"))),
        Access::SignedOut => (tr("Nobody is signed in to Spotify"), tr("Sign in there to see your playlists"), Some(tr("Open Spotify"))),
        Access::Ready => (tr("No playlists yet"), tr("Those you make in Spotify show up here"), None),
    };
    if r.h < 78.0 + if open.is_some() { 40.0 } else { 0.0 } {
        if let Some(label) = open {
            ui.button(r.center(ui.button_width(label), r.h.min(32.0)), None, label, Kind::Normal, Act::OpenSpotify);
        } else {
            ui.center(title, r, ty::BODY, 600, ui.c.dim);
        }
        return;
    }
    let Some(label) = open else { return ui.empty(r, g::LIST, title, sub) };
    ui.empty(rect(r.x, r.y, r.w, r.h - 40.0), g::LIST, title, sub);
    let w = ui.button_width(label);
    ui.button(rect(r.cx() - w / 2.0, r.bottom() - 44.0, w, 32.0), None, label, Kind::Normal, Act::OpenSpotify);
}

pub fn body(ui: &mut Ui, mut a: Rect, player: bool) {
    let st = ui.st;
    let m = &st.music;
    if rows(st) == 0 {
        return;
    }
    let mut first = a.cut_top(ROW);
    let order = match m.place {
        Place::Top | Place::Folder(_) => Some(Menu::PlaylistOrder),
        Place::Playlist(_) => Some(Menu::SongOrder),
        Place::Queue => None,
    };
    if let Some(menu) = order {
        ui.icon_button(first.cut_right(36.0).center(30.0, 30.0), g::SORT, tr("Order"), Act::Open(What::Menu(menu)));
    }
    match &m.place {
        Place::Top => {
            let mut r = line(ui, first, tr("Next up"), Act::Browse(Place::Queue));
            tile(ui, &mut r, g::NEXT);
            ui.p.icon(g::RIGHT, r.cut_right(30.0), 11.0, ui.c.faint);
            ui.text(tr("Next up"), r, ty::BODY, 400, ui.c.text);
            if m.library.is_empty() {
                empty(ui, a.cut_top(3.0 * ROW));
            } else {
                paint_list(ui, a, player);
            }
        }
        Place::Folder(f) => {
            back(ui, first, name(st, f), None);
            paint_list(ui, a, player);
        }
        Place::Playlist(p) => {
            back(ui, first, name(st, p), Some(p));
            songs(ui, a);
        }
        Place::Queue => {
            back(ui, first, tr("Next up"), None);
            songs(ui, a);
        }
    }
}
fn name<'a>(st: &'a State, uri: &str) -> &'a str {
    st.music.library.iter().find(|i| i.uri == uri).map_or("", |i| &i.name)
}

#[test]
fn next_up_is_available_even_without_playlists() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    st.music.access = Access::Ready;
    st.music.loading = true;
    assert_eq!(rows(&st), 0);
    st.music.loading = false;
    assert!(rows(&st) > 0);
}

/// A row to click, and what is left of it for its content.
fn line(ui: &mut Ui, mut r: Rect, label: &str, act: Act) -> Rect {
    ui.spot(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), label, round::SMALL, act);
    r.cut_left(6.0);
    r
}
fn tile(ui: &Ui, r: &mut Rect, glyph: char) {
    let q = r.cut_left(34.0).center(34.0, 34.0);
    ui.p.fill(q, round::SMALL, ui.c.track);
    ui.p.icon(glyph, q, 14.0, ui.c.dim);
    r.cut_left(GAP);
}
fn play(ui: &mut Ui, r: &mut Rect, uri: &str, what: &str) {
    let b = r.cut_right(34.0).center(30.0, 30.0);
    ui.icon_button(b, g::PLAY, &format!("{}: {what}", tr("Play")), Act::PlayMusic(uri.into()));
}
/// Where one is, and the way back.
fn back(ui: &mut Ui, mut r: Rect, title: &str, plays: Option<&str>) {
    let to = smooth_core::music::above(&ui.st.music.library, &ui.st.music.place);
    ui.icon_button(r.cut_left(34.0).center(30.0, 30.0), g::BACK, tr("Back"), Act::Browse(to));
    r.cut_left(8.0);
    if let Some(uri) = plays {
        play(ui, &mut r, uri, title);
    }
    ui.text(title, r, 14.0, 600, ui.c.text);
}

fn paint_list(ui: &mut Ui, mut a: Rect, player: bool) {
    let st = ui.st;
    let mut rows = list(st);
    if rows.is_empty() {
        return ui.center(tr("Nothing here"), a.cut_top(ROW), ty::BODY, 400, ui.c.dim);
    }
    let held = st.music.dragging.as_ref().filter(|d| d.player == player).and_then(|d| {
        let from = rows.iter().position(|i| i.uri == d.uri)?;
        smooth_core::layout::move_item(&mut rows, from, d.to);
        Some((d, *rows.get(d.to)?))
    });
    for (n, i) in rows.into_iter().enumerate() {
        let r = a.cut_top(ROW);
        if !held.is_some_and(|(d, _)| d.to == n) {
            row(ui, r, i);
        }
    }
    if let Some((d, i)) = held {
        let r = rect(a.x, d.y, a.w, ROW);
        ui.p.fill(r, 10.0, ui.c.track);
        row(ui, r, i);
    }
}

fn row(ui: &mut Ui, r: Rect, i: &Item) {
    let start = ui.out.spots.len();
    let to = match i.kind {
        Is::Folder => Place::Folder(i.uri.clone()),
        Is::Playlist => Place::Playlist(i.uri.clone()),
    };
    let mut r = line(ui, r, &i.name, Act::Browse(to));
    picture(ui, &mut r, i.cover.as_ref(), if i.kind == Is::Folder { g::FOLDER } else { g::LIST });
    match i.kind {
        Is::Folder => ui.p.icon(g::RIGHT, r.cut_right(30.0), 11.0, ui.c.faint),
        Is::Playlist => play(ui, &mut r, &i.uri, &i.name),
    }
    ui.text(&i.name, r, ty::BODY, 400, ui.c.text);
    if !ui.st.draft(Field::PlaylistSearch).is_empty() {
        return;
    }
    for spot in &mut ui.out.spots[start..] {
        spot.drag = Some(i.uri.clone());
        spot.alt = Act::Open(What::Menu(Menu::MovePlaylist(i.uri.clone())));
    }
}

fn picture(ui: &Ui, r: &mut Rect, url: Option<&String>, fallback: char) {
    match url.filter(|_| ui.p.sees(*r)).and_then(|u| ui.st.icon(&format!("{COVER}{u}"))) {
        Some(b) => {
            ui.p.image(&b, r.cut_left(34.0).center(34.0, 34.0), round::SMALL, 1.0);
            r.cut_left(GAP);
        }
        None => tile(ui, r, fallback),
    }
}

fn songs(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let word = match &st.music.songs {
        Some(s) if s.is_empty() => tr("Nothing here"),
        None if st.music.failed => tr("Spotify did not answer"),
        None => return first(ui, a.cut_top(WAITING as f32 * ROW)),
        Some(_) => "",
    };
    if !word.is_empty() {
        return ui.center(word, a.cut_top(ROW), ty::BODY, 400, c.faint);
    }
    let on = st.track.as_ref().filter(|t| from_spotify(&t.app));
    // Its own card has the same colour, and light glass leaves little between the two.
    let tint = music_color(st).mix(c.text, if c.dark { 0.0 } else { 0.5 });
    let songs = songs_found(st);
    if songs.is_empty() {
        return ui.center(tr("Nothing here"), a.cut_top(ROW), ty::BODY, 400, c.faint);
    }
    for s in songs {
        let Song { uri, name, artist } = s;
        let r = a.cut_top(ROW);
        let mut r = line(ui, r, &format!("{}: {name}. {artist}", tr("Play")), Act::PlaySong(uri.clone()));
        picture(ui, &mut r, st.music.covers.get(uri), g::LIST);
        r.cut_right(8.0);
        // By its name: the player does not tell which one of Spotify's it is.
        let playing = on.is_some_and(|t| t.title == *name && (t.artist.is_empty() || artist.contains(&t.artist) || t.artist.contains(artist.as_str())));
        ui.text(name, rect(r.x, r.y + 5.0, r.w, 20.0), 13.0, if playing { 600 } else { 400 }, if playing { tint } else { c.text });
        ui.text(artist, rect(r.x, r.y + 24.0, r.w, 16.0), ty::CAPTION, 400, c.dim);
    }
}

#[test]
fn search_matches_the_displayed_list_and_songs() {
    let mut st = crate::ui::tests::state();
    st.music.access = Access::Ready;
    st.music.library = ["Night drive", "Focus"].map(|s| Item { uri: s.into(), name: s.into(), parent: String::new(), kind: Is::Playlist, cover: None }).into();
    st.drafts.insert(Field::PlaylistSearch, smooth_core::edit::TextBox::new("nigh"));
    assert_eq!(list(&st)[0].name, "Night drive");
    assert_eq!(rows(&st), 2);
    st.music.place = Place::Queue;
    st.music.songs = Some(["Quiet", "Night"].map(|s| Song { uri: s.into(), name: s.into(), artist: "Ava".into() }).into());
    st.drafts.insert(Field::PlaylistSearch, smooth_core::edit::TextBox::new("ava nigh"));
    assert_eq!(songs_found(&st).len(), 1);
    assert_eq!(songs_found(&st)[0].name, "Night");
}
