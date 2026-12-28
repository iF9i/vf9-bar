//! Playlists of Spotify, through `spotify_cli.exe`, which comes with the app. It asks the running app, so there is nothing to sign in to here,
//! and it works without Premium. What it says is taken apart in `smooth_core::music`.
use crate::tool;
use crate::Post;
use smooth_core::music::{self, Access, Adjustment, Item, Kind, Level, Place, Song};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Is Spotify there, and what playlists has it got?
    Look(u64, bool),
    Stop,
    Volume(u64, String, bool, Adjustment),
    StopVolume,
    /// The songs of a place. A playlist can start with its newest.
    Songs(u64, Place, bool),
    Covers(u64, Vec<String>),
    /// A playlist from its beginning.
    Play(String),
    /// One song of a place, and then the rest of it.
    Song(String, Place),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Access(u64, Access),
    Library(u64, Vec<Item>),
    /// `None` when Spotify would not say.
    Songs(u64, Option<Vec<Song>>),
    Covers(u64, HashMap<String, String>),
    Lost(u64, Access),
    NotPlayed,
    Volume(u64, Option<Level>),
}

const LIMIT: Duration = Duration::from_secs(10);
/// So many songs of one playlist are listed.
const SONGS: usize = 500;
/// So many pictures are asked for at once.
const COVERS: usize = 40;

/// Whether this Spotify brings the tool. Only looks at the disk.
pub fn there() -> bool {
    exe().is_some()
}
fn exe() -> Option<PathBuf> {
    tool::find("spotify_cli", &[PathBuf::from(std::env::var_os("APPDATA")?).join(r"Spotify\spotify_cli.exe")])
}
fn ask(args: &[&str]) -> Option<String> {
    let mut all = args.to_vec();
    all.extend(["--format", "json"]);
    tool::run(&exe()?, &all, LIMIT)
}
fn access() -> Access {
    if !there() {
        return Access::None;
    }
    ask(&["status"]).and_then(|t| music::access(&t)).unwrap_or(Access::Closed)
}
fn songs(place: &Place, newest: bool) -> Option<Vec<Song>> {
    match place {
        Place::Queue => music::queue(&ask(&["queue", "list"])?),
        Place::Playlist(uri) if music::is_uri(uri) => {
            let page = |from: usize| ask(&["playlist", "get", uri, "--limit", &SONGS.to_string(), "--offset", &from.to_string()]);
            let mut json = page(0)?;
            if let Some(from) = music::last_page(&json, SONGS).filter(|_| newest) {
                json = page(from)?;
            }
            let mut all = music::songs(&json)?;
            if newest {
                all.reverse();
            }
            Some(all)
        }
        _ => None,
    }
}

fn adjust(app: &str, spotify: bool, call: Adjustment) -> Option<Level> {
    let read = || {
        let percent = music::volume(&ask(&["devices", "list"])?)?;
        Some(Level { percent, muted: false, spotify: true })
    };
    match call {
        Adjustment::Read => spotify.then(read).flatten().or_else(|| crate::audio::player(app, None)),
        Adjustment::Verify => read(),
        Adjustment::Set(v) if v.spotify => {
            let value = format!("{:.2}", f32::from(v.percent) / 100.0);
            tool::run(&exe()?, &["volume", &value], LIMIT).map(|_| v)
        }
        Adjustment::Set(v) => crate::audio::player(app, Some(v)),
    }
}

fn lookup(cache: &mut music::Covers, uris: &[&str]) {
    if !uris.is_empty() {
        let mut args = vec!["lookup"];
        args.extend_from_slice(uris);
        if let Some(json) = ask(&args) {
            cache.remember(uris, &json);
        }
    }
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("spotify", move || {
        let mut covers = music::Covers::default();
        let mut pictures = None;
        let mut volume = None;
        let mut names: HashMap<String, String> = HashMap::new();
        let mut session = 0;
        let mut work = None;
        let mut paused = None;
        let mut read = None;
        loop {
            // Give clicks a turn between calls to the tool. Only the last place is still on show.
            let wait = match (&read, &work) {
                _ if pictures.is_some() || volume.is_some() => rx.try_recv().ok(),
                (None, None) => match rx.recv() {
                    Ok(cmd) => Some(cmd),
                    Err(_) => break,
                },
                (None, Some(Work::Check(1..))) => match rx.recv_timeout(Duration::from_secs(1)) {
                    Ok(cmd) => Some(cmd),
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => None,
                },
                _ => rx.try_recv().ok(),
            };
            if let Some(cmd) = wait {
                if matches!(cmd, Cmd::Look(..) | Cmd::Stop | Cmd::Songs(..)) {
                    pictures = None;
                }
                match cmd {
                    Cmd::Volume(id, app, spotify, call) => volume = Some((id, app, spotify, call)),
                    Cmd::StopVolume => volume = None,
                    Cmd::Covers(id, uris) => pictures = Some((id, uris)),
                    Cmd::Look(id, open) => {
                        session = id;
                        paused = None;
                        read = None;
                        work = Some(if open { Work::Open } else { Work::Check(0) });
                    }
                    Cmd::Stop => (work, read, paused) = (None, None, None),
                    Cmd::Songs(id, place, newest) => {
                        read = place.folder().is_none().then_some((id, Some((place, newest))));
                        // Album covers have the worker to themselves while songs are on show.
                        if read.is_some() && matches!(work, Some(Work::Covers(..))) {
                            paused = work.take();
                        } else if read.is_none() && paused.is_some() {
                            work = paused.take();
                        }
                    }
                    Cmd::Play(uri) => {
                        if !play(&uri) {
                            post(Event::NotPlayed);
                        }
                    }
                    Cmd::Song(uri, place) => {
                        if !song(&uri, &place, &names) {
                            post(Event::NotPlayed);
                        }
                    }
                }
                continue;
            }
            if let Some((id, app, spotify, call)) = volume.take() {
                post(Event::Volume(id, adjust(&app, spotify, call)));
            } else if let Some((id, place)) = read.take() {
                if let Some((place, newest)) = place {
                    let found = songs(&place, newest);
                    let failed = found.is_none();
                    post(Event::Songs(id, found));
                    if failed {
                        // Check the sign-in unless a click has already taken us elsewhere.
                        read = Some((id, None));
                    }
                } else {
                    let now = access();
                    if now != Access::Ready {
                        post(Event::Lost(id, now));
                        work = None;
                    }
                }
            } else if let Some((id, uris)) = pictures.take() {
                let missing = covers.missing(uris.iter().map(String::as_str), COVERS);
                lookup(&mut covers, &missing);
                post(Event::Covers(id, uris.into_iter().filter_map(|u| Some((u.clone(), covers.get(&u)?.clone()))).collect()));
            } else if let Some(step) = work.take() {
                work = step.run(session, &post, &mut covers, &mut names);
            }
        }
    });
    tx
}

fn play(uri: &str) -> bool {
    music::is_uri(uri) && ask(&["play", uri]).is_some()
}
/// Told to play a song, Spotify goes on with suggestions of its own afterwards. Put in the queue and skipped to, it leaves the playlist
/// going behind it.
fn song(uri: &str, place: &Place, names: &HashMap<String, String>) -> bool {
    if !music::is_uri(uri) {
        return false;
    }
    let on = || ask(&["now-playing"]).and_then(|t| music::playing(&t));
    let there = match place {
        Place::Playlist(p) => ask(&["queue", "add", uri]).is_some() && (on().is_some_and(|o| music::same(names, p, &o.1)) || play(p)) && ask(&["next"]).is_some(),
        Place::Queue => ask(&["queue", "add", uri]).is_some() && ask(&["next"]).is_some(),
        _ => false,
    };
    if there {
        // The answer comes before the song does.
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(200));
            if on().is_some_and(|o| o.0 == uri) {
                return true;
            }
        }
    }
    // Other songs were waiting in the queue.
    play(uri)
}

enum Work {
    Open,
    Check(u8),
    Library,
    Covers(Vec<Item>, usize),
}
impl Work {
    fn run(self, id: u64, post: &Post<Event>, covers: &mut music::Covers, names: &mut HashMap<String, String>) -> Option<Self> {
        match self {
            Self::Open => {
                let _ = ask(&["open"]);
                return Some(Self::Check(20));
            }
            Self::Check(left) => match access() {
                Access::Ready => return Some(Self::Library),
                _ if left > 1 => return Some(Self::Check(left - 1)),
                now => post(Event::Access(id, now)),
            },
            Self::Library => {
                let Some(mut all) = ask(&["folder", "list", "--recursive"]).and_then(|t| music::library(&t)) else {
                    post(Event::Access(id, Access::Closed));
                    return None;
                };
                for i in &mut all {
                    i.cover = covers.get(&i.uri).cloned();
                }
                *names = all.iter().map(|i| (i.uri.clone(), i.name.clone())).collect();
                post(Event::Library(id, all.clone()));
                return Some(Self::Covers(all, 0));
            }
            Self::Covers(mut all, start) => {
                let end = (start + COVERS).min(all.len());
                let missing = covers.missing(all[start..end].iter().filter(|i| i.kind == Kind::Playlist && i.cover.is_none()).map(|i| i.uri.as_str()), COVERS);
                let asked = !missing.is_empty();
                if asked {
                    lookup(covers, &missing);
                    for i in &mut all[start..end] {
                        i.cover = covers.get(&i.uri).cloned();
                    }
                }
                if end < all.len() {
                    return Some(Self::Covers(all, end));
                }
                if start > 0 || asked {
                    post(Event::Library(id, all));
                }
            }
        }
        None
    }
}
