//! Playlists, their songs and what plays next, as Spotify's own command-line tool tells them.
use crate::config::PlaylistOrder;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// What the tool can do at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    /// Spotify is not on this computer, or too old to have the tool.
    #[default]
    None,
    /// Spotify is not running. Looking must not start it.
    Closed,
    SignedOut,
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Playlist,
}

/// A playlist, or a folder of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub uri: String,
    pub name: String,
    pub kind: Kind,
    /// The folder it is in; empty at the top.
    pub parent: String,
    /// Where its picture is.
    pub cover: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub uri: String,
    pub name: String,
    pub artist: String,
}

/// What is looked at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    #[default]
    Top,
    Folder(String),
    Playlist(String),
    Queue,
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_string()
}
/// Nothing else is ever handed back to the tool, or it could be taken for one of its switches.
pub fn is_uri(s: &str) -> bool {
    let punctuation = if s.starts_with("spotify:local:") { ":-_.%+" } else { ":-_.%" };
    s.strip_prefix("spotify:").is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_alphanumeric() || punctuation.contains(c)))
}
/// Pictures come from the servers of Spotify only.
pub fn is_cover(url: &str) -> bool {
    let host = url.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or_default();
    [".scdn.co", ".spotifycdn.com"].iter().any(|d| host.ends_with(d)) && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}

pub fn access(json: &str) -> Option<Access> {
    let v: Value = serde_json::from_str(json).ok()?;
    let is = |k: &str| v.get(k).and_then(Value::as_bool);
    Some(match (is("running")?, is("logged_in")) {
        (false, _) => Access::Closed,
        (true, Some(true)) => Access::Ready,
        _ => Access::SignedOut,
    })
}

/// Spotify Connect can also list a phone. Only change the desktop player.
pub fn volume(json: &str) -> Option<u8> {
    let v: Value = serde_json::from_str(json).ok()?;
    let here = v.get("devices")?.as_array()?.iter().find(|d| d["is_active"] == true && d["is_self"] == true)?;
    here.get("volume")?.as_u64().filter(|n| *n <= 100).map(|n| n as u8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub percent: u8,
    pub muted: bool,
    pub spotify: bool,
}
impl Level {
    fn step(self, by: i32) -> Self {
        Self { percent: (i32::from(self.percent) + by).clamp(0, 100) as u8, muted: self.muted && by <= 0, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adjustment {
    Read,
    Set(Level),
    Verify,
}

/// The UI can get several turns ahead of a single call to Spotify.
#[derive(Default)]
pub struct Volume {
    pub shown: Option<Level>,
    confirmed: Option<Level>,
    waiting: Option<Adjustment>,
    steps: i32,
}
impl Volume {
    pub fn busy(&self) -> bool {
        self.waiting.is_some()
    }
    pub fn turn(&mut self, by: i32, stale: bool) -> Option<Adjustment> {
        if stale && !self.busy() {
            self.shown = None;
            self.confirmed = None;
        }
        if let Some(level) = self.shown {
            self.shown = Some(level.step(by));
        } else {
            self.steps += by;
        }
        if self.busy() {
            return None;
        }
        self.waiting = match self.shown {
            None => Some(Adjustment::Read),
            Some(v) if Some(v) != self.confirmed => Some(Adjustment::Set(v)),
            _ => None,
        };
        self.waiting
    }
    pub fn answer(&mut self, actual: Option<Level>) -> Option<Adjustment> {
        let call = self.waiting.take()?;
        match call {
            Adjustment::Read => {
                self.shown = actual.map(|v| v.step(self.steps));
                self.steps = 0;
            }
            Adjustment::Set(sent) => {
                if actual.is_none() && sent.spotify {
                    if self.shown == Some(sent) {
                        self.shown = self.confirmed;
                    }
                    self.waiting = Some(Adjustment::Verify);
                    return self.waiting;
                }
                if self.shown == Some(sent) {
                    self.shown = actual;
                }
            }
            Adjustment::Verify => {
                if self.shown == self.confirmed || actual.is_none() {
                    self.shown = actual.or(self.confirmed);
                }
            }
        }
        self.confirmed = actual;
        if actual.is_none() {
            if call != Adjustment::Verify {
                self.shown = None;
            }
            return None;
        }
        self.turn(0, false)
    }
}

/// Both volume controls take two percentage points per notch.
pub fn wheel(remainder: &mut i32, delta: i32) -> i32 {
    *remainder += delta;
    let by = *remainder / 60;
    *remainder %= 60;
    by
}

pub fn matches_player(app: &str, exe: &str) -> bool {
    if app.is_empty() || exe.is_empty() {
        return false;
    }
    let file = exe.rsplit('\\').next().unwrap_or(exe);
    if app.contains('\\') {
        return exe.eq_ignore_ascii_case(app);
    }
    let stem = file.rsplit_once('.').filter(|(_, ext)| ext.eq_ignore_ascii_case("exe")).map_or(file, |(stem, _)| stem);
    app.eq_ignore_ascii_case(file) || app.eq_ignore_ascii_case(stem) || stem.len() > 2 && app.split(['.', '!', '_', '-']).any(|part| part.eq_ignore_ascii_case(stem))
}

/// Everything in the order of Spotify, folders with what is in them.
pub fn library(json: &str) -> Option<Vec<Item>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let list = v.get("items")?.as_array()?;
    let root = v.get("root").map(|r| text(r, "uri")).unwrap_or_default();
    // The depth tells the folder as well, should it not be named.
    let mut above: Vec<(i64, String)> = vec![];
    let mut out: Vec<Item> = vec![];
    for i in list {
        let kind = match text(i, "type").as_str() {
            "folder" => Kind::Folder,
            "playlist" => Kind::Playlist,
            _ => continue,
        };
        let (uri, name) = (text(i, "uri"), text(i, "name"));
        if !is_uri(&uri) || name.is_empty() || uri == root {
            continue;
        }
        let depth = i.get("depth").and_then(Value::as_i64).unwrap_or(1);
        above.retain(|a| a.0 < depth);
        let told = text(i, "parent_uri");
        let parent = if told == root { String::new() } else { Some(told).filter(|t| !t.is_empty()).or_else(|| above.last().map(|a| a.1.clone())).unwrap_or_default() };
        if kind == Kind::Folder {
            above.push((depth, uri.clone()));
        }
        out.push(Item { uri, name, kind, parent, cover: None });
    }
    // One whose folder is missing would never be seen.
    let folders: std::collections::HashSet<String> = out.iter().filter(|i| i.kind == Kind::Folder).map(|i| i.uri.clone()).collect();
    for i in &mut out {
        if !folders.contains(&i.parent) || i.parent == i.uri {
            i.parent.clear();
        }
    }
    Some(out)
}

/// The pictures of some of them.
pub fn covers(json: &str) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    let all = v.get("entities").and_then(Value::as_array).into_iter().flatten();
    all.map(|e| (text(e, "uri"), text(e, "image_url"))).filter(|(_, u)| is_cover(u)).collect()
}

/// The first row is the header. Include three songs beyond either edge.
pub fn cover_range(scroll: f32, height: f32, row: f32, count: usize) -> std::ops::Range<usize> {
    let first = (scroll / row).floor() as usize;
    let end = ((scroll + height) / row).ceil() as usize;
    first.saturating_sub(4).min(count)..end.saturating_add(2).min(count)
}

/// Fetch a shared cover once, even when the two lists overlap. Never request the gap between them.
pub fn cover_rows(views: impl Iterator<Item = (f32, f32)>, row: f32, count: usize) -> Vec<usize> {
    let mut rows: Vec<_> = views.flat_map(|(scroll, height)| cover_range(scroll, height, row, count)).collect();
    rows.sort_unstable();
    rows.dedup();
    rows
}

#[test]
fn two_playlist_views_can_overlap_or_be_far_apart() {
    let rows = |offset| cover_rows([(offset, 50.0), (0.0, 50.0)].into_iter(), 10.0, 100);
    assert_eq!(rows(20.0), (0..9).collect::<Vec<_>>());
    assert_eq!(rows(970.0), (0..7).chain(93..100).collect::<Vec<_>>());
}

/// Keep misses too. Many songs share a cover, and some never have one.
#[derive(Default)]
pub struct Covers {
    known: HashMap<String, Option<String>>,
    recent: std::collections::VecDeque<String>,
}

impl Covers {
    pub fn get(&self, uri: &str) -> Option<&String> {
        self.known.get(uri)?.as_ref()
    }
    pub fn missing<'a>(&self, uris: impl Iterator<Item = &'a str>, limit: usize) -> Vec<&'a str> {
        let mut seen = HashSet::new();
        uris.filter(|u| !self.known.contains_key(*u) && !u.starts_with("spotify:local:") && is_uri(u) && seen.insert(*u)).take(limit).collect()
    }
    pub fn remember(&mut self, asked: &[&str], json: &str) {
        let mut found: HashMap<_, _> = covers(json).into_iter().collect();
        for &uri in asked {
            if self.known.insert(uri.into(), found.remove(uri)).is_none() {
                self.recent.push_back(uri.into());
            }
            if self.recent.len() > 512 {
                if let Some(old) = self.recent.pop_front() {
                    self.known.remove(&old);
                }
            }
        }
    }
}

fn song(v: &Value) -> Option<Song> {
    let (uri, name) = (text(v, "uri"), text(v, "name"));
    let artist = match v.get("artists").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string).or_else(|| Some(text(x, "name")))).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
        None => text(v, "artist"),
    };
    (is_uri(&uri) && !name.is_empty()).then_some(Song { uri, name, artist })
}
/// Where the last page of a playlist begins, when the first one does not hold it all.
pub fn last_page(json: &str, page: usize) -> Option<usize> {
    let all = serde_json::from_str::<Value>(json).ok()?.get("track_count")?.as_u64()? as usize;
    all.checked_sub(page).filter(|&from| from > 0)
}
/// The songs of a playlist. Spotify lists the oldest first and does not tell how the app sorts them.
pub fn songs(json: &str) -> Option<Vec<Song>> {
    let v: Value = serde_json::from_str(json).ok()?;
    Some(v.get("tracks")?.as_array()?.iter().filter_map(song).collect())
}
/// What plays next.
pub fn queue(json: &str) -> Option<Vec<Song>> {
    let v: Value = serde_json::from_str(json).ok()?;
    Some(v.get("next_tracks")?.as_array()?.iter().filter_map(song).collect())
}

/// The addresses of the song and, when given, what it is played from.
pub fn playing(json: &str) -> Option<(String, String)> {
    let v: Value = serde_json::from_str(json).ok()?;
    let on = v.get("currently_playing").filter(|p| p.is_object())?;
    Some((text(on, "uri"), text(on, "context_description")))
}

/// Whether what is on is played from this playlist. The tool only gives its name, which says nothing if another one has the same.
pub fn same(names: &std::collections::HashMap<String, String>, uri: &str, name: &str) -> bool {
    names.get(uri).is_some_and(|n| n == name) && names.values().filter(|n| *n == name).count() == 1
}

/// What stands in a place, in the order of Spotify.
pub fn inside<'a, 'b>(all: &'a [Item], folder: &'b str) -> impl Iterator<Item = &'a Item> + use<'a, 'b> {
    all.iter().filter(move |i| i.parent == folder)
}
impl Place {
    pub fn folder(&self) -> Option<&str> {
        match self {
            Self::Top => Some(""),
            Self::Folder(f) => Some(f),
            _ => None,
        }
    }
}

/// Compare runs of digits by length first, so even long numbers need no conversion.
fn by_name(mut a: &str, mut b: &str) -> std::cmp::Ordering {
    fn number<'a>(s: &mut &'a str) -> &'a str {
        let (n, rest) = s.split_at(s.bytes().take_while(u8::is_ascii_digit).count());
        *s = rest;
        n.trim_start_matches('0')
    }
    loop {
        let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else { return a.cmp(b) };
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let (i, j) = (number(&mut a), number(&mut b));
            if i != j {
                return (i.len(), i).cmp(&(j.len(), j));
            }
        } else if x != y {
            return x.cmp(&y);
        } else {
            a = &a[x.len_utf8()..];
            b = &b[y.len_utf8()..];
        }
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Order {
    /// What stands in each folder, as it was dragged.
    folders: BTreeMap<String, Vec<String>>,
    /// The playlists that show their oldest song first.
    oldest_first: BTreeSet<String>,
}

impl Order {
    pub fn list<'a>(&self, all: &'a [Item], folder: &str, mode: PlaylistOrder) -> Vec<&'a Item> {
        let mut rows: Vec<_> = inside(all, folder).collect();
        match mode {
            PlaylistOrder::Spotify => {}
            PlaylistOrder::Name => {
                let mut named: Vec<_> = rows.into_iter().map(|i| (i.kind == Kind::Playlist, crate::search::plain(&i.name), i)).collect();
                named.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| by_name(&a.1, &b.1)));
                rows = named.into_iter().map(|(_, _, i)| i).collect();
            }
            PlaylistOrder::Own => {
                if let Some(saved) = self.folders.get(folder) {
                    let rank: HashMap<_, _> = saved.iter().enumerate().map(|(n, u)| (u, n)).collect();
                    // Stable sort leaves all newcomers first, in Spotify's order.
                    rows.sort_by_key(|i| rank.get(&i.uri).copied());
                }
            }
        }
        rows
    }

    pub fn move_to(&mut self, all: &[Item], folder: &str, mode: PlaylistOrder, uri: &str, to: usize) -> bool {
        let mut rows = self.list(all, folder, mode);
        let Some(from) = rows.iter().position(|i| i.uri == uri) else { return false };
        if from == to || to >= rows.len() {
            return false;
        }
        crate::layout::move_item(&mut rows, from, to);
        let here: HashSet<_> = all.iter().map(|i| (&i.parent, &i.uri)).collect();
        self.folders.retain(|parent, items| {
            items.retain(|u| here.contains(&(parent, u)));
            !items.is_empty()
        });
        self.folders.insert(folder.into(), rows.iter().map(|i| i.uri.clone()).collect());
        true
    }

    pub fn newest_first(&self, playlist: &str) -> bool {
        !self.oldest_first.contains(playlist)
    }
    /// Whether that changed anything. Playlists that are gone are forgotten.
    pub fn set_newest_first(&mut self, all: &[Item], playlist: &str, newest: bool) -> bool {
        if newest == self.newest_first(playlist) {
            return false;
        }
        self.oldest_first.retain(|u| all.iter().any(|i| i.uri == *u));
        if newest {
            self.oldest_first.remove(playlist);
        } else {
            self.oldest_first.insert(playlist.into());
        }
        true
    }
}

/// One step back.
pub fn above(all: &[Item], from: &Place) -> Place {
    let parent = match from {
        Place::Folder(u) | Place::Playlist(u) => all.iter().find(|i| i.uri == *u).map(|i| i.parent.clone()).unwrap_or_default(),
        _ => String::new(),
    };
    if parent.is_empty() {
        Place::Top
    } else {
        Place::Folder(parent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TREE: &str = r#"{"root":{"uri":"spotify:user:me:rootlist","name":"","type":"root","depth":0},"items":[
        {"uri":"spotify:playlist:1","name":"Night","type":"playlist","depth":1},
        {"uri":"spotify:user:me:folder:a","name":"Work","type":"folder","depth":1,"parent_uri":"spotify:user:me:rootlist"},
        {"uri":"spotify:playlist:2","name":"Focus","type":"playlist","depth":2,"parent_uri":"spotify:user:me:folder:a"},
        {"uri":"spotify:playlist:3","name":"Deep","type":"playlist","depth":2},
        {"uri":"spotify:playlist:4","name":"Lost","type":"playlist","depth":1,"parent_uri":"spotify:user:me:folder:gone"},
        {"uri":"--help","name":"Bad","type":"playlist","depth":1},
        {"uri":"spotify:album:9","name":"An album","type":"album","depth":1}],"total_items":7}"#;
    #[test]
    fn order_starts_from_the_view_and_stays_in_its_folder() {
        use PlaylistOrder::*;
        let mut all = library(TREE).unwrap();
        let mut order = Order::default();
        let folder = all[1].uri.clone();
        let names = |order: &Order, all: &[Item], mode| order.list(all, "", mode).iter().map(|i| i.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&order, &all, Name), ["Work", "Lost", "Night"]);
        assert!(!order.move_to(&all, "", Name, &all[2].uri, 0));
        assert!(order.move_to(&all, "", Name, &all[0].uri, 1));
        assert_eq!(names(&order, &all, Own), ["Work", "Night", "Lost"]);
        assert_eq!(names(&order, &all, Spotify), ["Night", "Work", "Lost"]);
        all.pop();
        for n in [10, 2] {
            all.push(Item { uri: format!("spotify:playlist:{n}x"), name: format!("mix {n}"), ..all[0].clone() });
        }
        assert_eq!(names(&order, &all, Own), ["mix 10", "mix 2", "Work", "Night"]);
        assert_eq!(names(&order, &all, Name), ["Work", "mix 2", "mix 10", "Night"]);
        assert!(order.move_to(&all, &folder, Spotify, &all[3].uri, 0));
        assert_eq!(order.folders[""].len(), 2);
        assert_eq!(order.list(&all, &folder, Own)[0].name, "Deep");
        all[4].name = "MIX 02".into();
        assert_eq!(names(&order, &all, Name), ["Work", "MIX 02", "mix 2", "Night"]);
        all[4].name = all[5].name.clone();
        assert!(order.move_to(&all, "", Name, &all[5].uri, 1));
        assert_eq!(order.list(&all, "", Own)[1].uri, all[5].uri);
    }
    #[test]
    fn songs_start_with_the_newest_unless_told_otherwise() {
        let all = library(TREE).unwrap();
        let (night, focus) = ("spotify:playlist:1", "spotify:playlist:2");
        let mut order = Order::default();
        assert!(order.newest_first(night) && !order.set_newest_first(&all, night, true));
        assert!(order.set_newest_first(&all, night, false) && !order.set_newest_first(&all, night, false));
        assert!(order.move_to(&all, "", PlaylistOrder::Spotify, night, 1));
        let mut order: Order = serde_json::from_str(&serde_json::to_string(&order).unwrap()).unwrap();
        assert!(!order.newest_first(night) && order.newest_first(focus));
        assert_eq!(order.list(&all, "", PlaylistOrder::Own)[1].uri, night);
        assert!(order.set_newest_first(&all[1..], focus, false));
        assert!(order.newest_first(night) && !order.newest_first(focus), "a playlist that is gone is forgotten");
        assert!(order.set_newest_first(&all, focus, true) && order.newest_first(focus));
    }
    #[test]
    fn long_playlists_have_a_last_page() {
        for (count, from) in [("153", None), ("500", None), ("501", Some(1)), ("1200", Some(700)), ("-1", None), ("null", None)] {
            assert_eq!(last_page(&format!(r#"{{"track_count":{count},"tracks":[]}}"#), 500), from);
        }
        assert_eq!((last_page("{}", 500), last_page("oops", 500)), (None, None));
    }
    #[test]
    fn order_setting_uses_spotify_unless_chosen() {
        use crate::config::Config;
        for (word, mode) in [("spotify", PlaylistOrder::Spotify), ("name", PlaylistOrder::Name), ("own", PlaylistOrder::Own), ("unknown", PlaylistOrder::Spotify)] {
            let cfg = Config::parse(&format!("[home]\nplaylist_order = '{word}'\nmedia = false"));
            assert_eq!(cfg.home.playlist_order, mode);
            assert!(!cfg.home.media);
        }
    }
    #[test]
    fn broken_order_falls_back_to_spotify() {
        let p = std::env::temp_dir().join(format!("vf9bar-order-{}.json", std::process::id()));
        std::fs::write(&p, "{oops").unwrap();
        let order: Order = crate::store::load(&p);
        std::fs::remove_file(p.with_extension("bad")).unwrap();
        let all = library(TREE).unwrap();
        assert_eq!(order.list(&all, "", PlaylistOrder::Own), inside(&all, "").collect::<Vec<_>>());
    }
    #[test]
    fn playlists_stay_in_their_folders() {
        let all = library(TREE).unwrap();
        let names = |f: &str| inside(&all, f).map(|i| i.name.clone()).collect::<Vec<_>>().join(" ");
        assert_eq!(names(""), "Night Work Lost");
        assert_eq!(names("spotify:user:me:folder:a"), "Focus Deep", "by name or by depth");
        assert_eq!(above(&all, &Place::Playlist("spotify:playlist:2".into())), Place::Folder("spotify:user:me:folder:a".into()));
        assert_eq!(above(&all, &Place::Folder("spotify:user:me:folder:a".into())), Place::Top);
        assert_eq!((above(&all, &Place::Queue), above(&all, &Place::Playlist("x".into()))), (Place::Top, Place::Top));
    }
    #[test]
    fn volume_waits_for_a_local_level_and_only_sends_the_last_turn() {
        use Adjustment::*;
        assert_eq!(volume(r#"{"devices":[{"volume":12,"is_active":true,"is_self":false},{"volume":39,"is_active":true,"is_self":true}]}"#), Some(39));
        for json in ["{}", r#"{"devices":[{"volume":101,"is_active":true,"is_self":true}]}"#, r#"{"devices":[{"volume":50,"is_self":true}]}"#] {
            assert_eq!(volume(json), None);
        }
        let level = |percent| Level { percent, muted: false, spotify: true };
        let mut v = Volume::default();
        assert_eq!(v.turn(2, true), Some(Read));
        assert_eq!(v.turn(2, true), None);
        assert_eq!(v.answer(Some(level(39))), Some(Set(level(43))));
        assert_eq!(v.turn(-2, false), None);
        assert_eq!(v.turn(-2, false), None);
        assert_eq!(v.shown, Some(level(39)));
        assert_eq!(v.answer(Some(level(43))), Some(Set(level(39))));
        assert_eq!(v.answer(None), Some(Verify));
        assert_eq!(v.answer(Some(level(42))), None);
        assert_eq!(v.shown, Some(level(42)));
        assert_eq!(v.turn(2, true), Some(Read));
        assert_eq!(v.answer(None), None);
        assert_eq!(v.shown, None);
    }
    #[test]
    fn turns_during_a_refused_write_are_kept() {
        let mut v = Volume::default();
        let level = |percent| Level { percent, muted: false, spotify: true };
        assert_eq!(v.turn(2, false), Some(Adjustment::Read));
        assert_eq!(v.answer(Some(level(50))), Some(Adjustment::Set(level(52))));
        assert_eq!(v.turn(2, false), None);
        assert_eq!(v.answer(None), Some(Adjustment::Verify));
        assert_eq!(v.turn(2, false), None);
        assert_eq!(v.answer(Some(level(50))), Some(Adjustment::Set(level(56))));
        assert_eq!(v.answer(Some(level(56))), None);
        assert_eq!(v.shown, Some(level(56)));
    }
    #[test]
    fn fine_wheels_and_muted_players() {
        let mut rest = 0;
        assert_eq!([30, 30, 120, -90, -30].map(|d| wheel(&mut rest, d)), [0, 1, 2, -1, -1]);
        let mut v = Volume::default();
        let level = Level { percent: 100, muted: true, spotify: false };
        assert_eq!(v.turn(2, false), Some(Adjustment::Read));
        assert_eq!(v.answer(Some(level)), Some(Adjustment::Set(Level { muted: false, ..level })));
        assert!(matches_player("Chrome", r"C:\Apps\chrome.exe"));
        assert!(matches_player("SpotifyAB.SpotifyMusic_xyz!Spotify", r"C:\Apps\Spotify.exe"));
        assert!(!matches_player("OtherChrome", r"C:\Apps\chrome.exe"));
        assert!(!matches_player("Chrome", ""));
    }
    #[test]
    fn looking_tells_closed_from_signed_out() {
        assert_eq!(access(r#"{"running":true,"logged_in":true}"#), Some(Access::Ready));
        assert_eq!(access(r#"{"running":true,"logged_in":false}"#), Some(Access::SignedOut));
        assert_eq!(access(r#"{"running":false}"#), Some(Access::Closed));
        assert_eq!((access("{}"), access("playlist get failed")), (None, None));
    }
    #[test]
    fn songs_of_a_playlist_and_of_the_queue() {
        let list =
            songs(r#"{"tracks":[{"uri":"spotify:track:1","name":"One","artists":["A","B"],"album":"x"},{"uri":"","name":"Gone"},{"uri":"spotify:track:2","name":"Two","artists":[{"name":"C"}]}]}"#)
                .unwrap();
        assert_eq!(list.iter().map(|s| (s.name.as_str(), s.artist.as_str())).collect::<Vec<_>>(), [("One", "A, B"), ("Two", "C")]);
        let next =
            queue(r#"{"currently_playing":{"uri":"spotify:track:0"},"next_tracks":[{"uri":"spotify:track:1","name":"One","artist":"A","provider":"context"}],"revision":123456789012345678901}"#)
                .unwrap();
        assert_eq!(next, [Song { uri: "spotify:track:1".into(), name: "One".into(), artist: "A".into() }]);
        assert_eq!((songs("{}"), queue("[]")), (None, None));
    }
    #[test]
    fn a_name_two_playlists_have_says_nothing() {
        let names = [("a", "Night"), ("b", "Night"), ("c", "Work")].map(|(u, n)| (u.to_string(), n.to_string())).into();
        assert!(same(&names, "c", "Work") && !same(&names, "c", "Night") && !same(&names, "a", "Night") && !same(&names, "x", ""));
    }
    #[test]
    fn knows_what_is_on() {
        let json = r#"{"currently_playing":{"description":"One by A","uri":"spotify:track:1","context_description":"Night ","is_playing":true}}"#;
        assert_eq!(playing(json), Some(("spotify:track:1".into(), "Night".into())));
        assert_eq!((playing(r#"{"currently_playing":null}"#), playing("")), (None, None));
    }
    #[test]
    fn only_addresses_of_spotify_go_back_to_the_tool() {
        assert!(is_uri("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M") && is_uri("spotify:user:some.one:folder:69df"));
        assert!(!is_uri("spotify:") && !is_uri("--play") && !is_uri("spotify:a b") && !is_uri("https://open.spotify.com/x") && !is_uri("spotify:x\" --y"));
    }
    #[test]
    fn pictures_stay_near_the_visible_songs() {
        let range = |start, count| cover_range(start, 230.0, 46.0, count);
        assert_eq!(range(0.0, 500), 0..7);
        assert_eq!(range(460.0, 500), 6..17);
        assert_eq!(range(460.5, 500), 6..18);
        assert_eq!(range(496.0 * 46.0, 500), 492..500);
        assert_eq!(range(0.0, 0), 0..0);
        assert!(is_uri("spotify:local:Artist:Album:Song+Name:123"));
    }
    #[test]
    fn lookup_skips_local_repeated_and_known_songs() {
        let mut cache = Covers::default();
        let rows = ["spotify:local:x", "spotify:track:a", "spotify:track:a", "spotify:track:b", "--help"];
        let ask = cache.missing(rows.into_iter(), 40);
        assert_eq!(ask, ["spotify:track:a", "spotify:track:b"]);
        cache.remember(&ask, r#"{"entities":[{"uri":"spotify:track:a","image_url":"https://i.scdn.co/x"},{"uri":"spotify:track:b","image_url":"https://example.org/x"}]}"#);
        assert!(cache.missing(rows.into_iter(), 40).is_empty());
        assert!(cache.get(rows[1]).is_some() && cache.get(rows[3]).is_none());
        for n in 0..520 {
            cache.remember(&[&format!("spotify:track:{n}")], r#"{"entities":[]}"#);
        }
        assert_eq!(cache.known.len(), 512);
        assert_eq!(cache.missing(rows.into_iter(), 1), ["spotify:track:a"]);
    }
    #[test]
    fn covers_come_from_spotify_only() {
        let json = r#"{"entities":[{"uri":"spotify:playlist:1","image_url":"https://mosaic.scdn.co/640/ab"},{"uri":"b","image_url":"http://i.scdn.co/x"},{"uri":"c","image_url":"https://scdn.co.example.com/x"},{"uri":"d"}]}"#;
        assert_eq!(covers(json), [("spotify:playlist:1".to_string(), "https://mosaic.scdn.co/640/ab".to_string())]);
        assert!(is_cover("https://image-cdn-fa.spotifycdn.com/image/x") && !is_cover("https://evil.com/.scdn.co") && !is_cover("https://a@b.scdn.co/") && !is_cover("https://evil.com#.scdn.co"));
        assert!(covers("nope").is_empty());
    }
}
