//! What the app does with the playlists of Spotify.
use crate::app::{App, Tick};
use crate::overlay::Slot;
use crate::state::*;
use crate::views::{playlists, topic};
use smooth_core::i18n::tr;
use smooth_core::music::{Access, Adjustment, Place};
use smooth_platform::spotify::{self, Cmd, Event};
use std::time::{Duration, Instant};

impl Music {
    /// Only a playlist can be turned around.
    pub fn newest_first(&self) -> bool {
        matches!(&self.place, Place::Playlist(p) if self.order.newest_first(p))
    }
    fn accepts(&self, event: &Event) -> bool {
        match event {
            Event::Volume(id, _) => *id == self.volume.id,
            Event::NotPlayed => true,
            Event::Access(id, _) | Event::Library(id, _) => self.watching && *id == self.session,
            Event::Covers(id, _) => self.watching && self.visible.is_some() && *id == self.picture_request,
            Event::Songs(id, _) | Event::Lost(id, _) => self.watching && *id == self.request,
        }
    }
}

impl App {
    pub fn reset_player(&mut self) {
        let v = &mut self.st.music.volume;
        if !v.source.is_empty() || v.turned != 0 {
            if v.level.busy() {
                let _ = self.to.spotify.send(Cmd::StopVolume);
            }
            *v = PlayerVolume { id: v.id + 1, ..Default::default() };
            self.cancel(Tick::PlayerVolume);
            self.dirty |= topic::MEDIA;
        }
    }

    pub fn player_volume(&mut self, by: i32) {
        let Some(track) = self.st.track.as_ref() else { return };
        if track.app.is_empty() {
            return;
        }
        let v = &mut self.st.music.volume;
        v.source.clone_from(&track.app);
        let stale = v.known.is_none_or(|t| t.elapsed() >= Duration::from_secs(4));
        let call = v.level.turn(by, stale);
        self.show_player_volume(call);
    }

    fn show_player_volume(&mut self, call: Option<Adjustment>) {
        let v = &mut self.st.music.volume;
        if let Some(call) = call {
            let source = &v.source;
            let mut windows = self.st.wins.iter().filter_map(|w| Some((self.st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
            let app = smooth_core::tasks::media_owner(source, windows.clone()).and_then(|owner| windows.find(|(id, _, exe)| *id == owner && !exe.is_empty()).map(|(_, _, exe)| exe)).unwrap_or(source);
            let _ = self.to.spotify.send(Cmd::Volume(v.id, app.into(), playlists::from_spotify(source), call));
        }
        let shown = v.level.shown.map(|l| l.percent);
        let changed = v.display != shown;
        v.display = shown;
        let busy = v.level.busy();
        self.cancel(Tick::PlayerVolume);
        if let Some(level) = shown {
            if !busy {
                self.after(Tick::PlayerVolume, 1500);
            }
            if changed {
                crate::uia::announce(self, &format!("{} {}", tr("Volume"), smooth_core::i18n::percent(level)));
            }
        }
        if changed {
            self.dirty |= topic::MEDIA
        }
    }

    pub fn move_playlist(&mut self, uri: &str, to: usize) {
        let m = &mut self.st.music;
        let Some(folder) = m.place.folder() else { return };
        if m.watching && m.order.move_to(&m.library, folder, self.st.cfg.home.playlist_order, uri, to) {
            self.unsaved.playlists = true;
            self.after(Tick::Save, 400);
            self.set(|c| c.home.playlist_order = smooth_core::config::PlaylistOrder::Own);
            self.dirty |= topic::MEDIA;
        }
    }

    pub fn order_songs(&mut self, newest: bool) {
        let m = &mut self.st.music;
        let Place::Playlist(p) = &m.place else { return };
        if m.watching && m.order.set_newest_first(&m.library, p, newest) {
            self.unsaved.playlists = true;
            self.after(Tick::Save, 400);
            // The old list stays until the new one is there.
            self.request_songs();
            self.dirty |= topic::MEDIA | topic::VIEW;
        }
    }

    pub fn song_covers(&mut self) {
        if !self.playlists_open() || self.st.music.songs.is_none() {
            return;
        }
        let songs = playlists::songs_found(&self.st);
        let views = self.home_at().filter_map(|(n, slot)| {
            let (area, scroll, _) = self.screens[n].surface(slot)?.page.viewport()?;
            Some((scroll, area.h))
        });
        let rows = smooth_core::music::cover_rows(views, playlists::ROW, songs.len());
        if rows.is_empty() || self.st.music.visible.as_ref() == Some(&rows) {
            return;
        }
        let uris = rows.iter().map(|&i| songs[i].uri.clone()).collect();
        let m = &mut self.st.music;
        m.visible = Some(rows);
        m.picture_request += 1;
        let _ = self.to.spotify.send(Cmd::Covers(m.picture_request, uris));
    }

    pub fn playlists_open(&self) -> bool {
        self.visible_panels().any(|p| matches!(p.what, What::Home | What::Player) && !self.quiet_pin(&p.what)) && playlists::open(&self.st)
    }
    /// Home and the player share a playlist, but each has its own scroll position.
    pub fn home_at(&self) -> impl Iterator<Item = (usize, Slot)> + '_ {
        self.visible_panels().filter(|p| matches!(p.what, What::Home | What::Player)).filter_map(|p| {
            let n = self.screens.iter().position(|s| s.m.id == p.monitor)?;
            let slot = if self.st.pin(&p.what).is_some() { Slot::Pin(self.st.pin_no(&p.what)?) } else { crate::overlay::grows_here(&self.st, p).map_or(Slot::Pop, Slot::Bar) };
            self.screens[n].surface(slot).filter(|s| s.what == p.what).map(|_| (n, slot))
        })
    }
    /// Spotify is asked only while its playlists are on show.
    pub fn look_for_playlists(&mut self) {
        if !self.st.cfg.home.playlists {
            return;
        }
        let m = &mut self.st.music;
        match (m.access, spotify::there()) {
            (Access::None, true) => m.access = Access::Closed,
            (_, false) => m.access = Access::None,
            _ => {}
        }
        if self.playlists_open() && !self.st.music.watching {
            self.start_playlists(false);
        }
    }
    pub fn start_playlists(&mut self, open: bool) {
        let m = &mut self.st.music;
        m.session += 1;
        m.request += 1;
        (m.watching, m.loading, m.opening) = (true, true, open);
        // Someone else may have signed in while Home was closed.
        m.library.clear();
        (m.songs, m.failed) = (None, false);
        let _ = self.to.spotify.send(Cmd::Look(m.session, open));
        self.dirty |= topic::MEDIA | topic::VIEW;
    }
    pub fn stop_playlists(&mut self) {
        let m = &mut self.st.music;
        (m.watching, m.loading, m.opening) = (false, false, false);
        m.dragging = None;
        m.visible = None;
        m.covers.clear();
        self.cancel(Tick::PlaylistScroll);
        self.to.loader.stop_covers();
        let _ = self.to.spotify.send(Cmd::Stop);
    }
    fn request_songs(&mut self) {
        let m = &mut self.st.music;
        // Going back to the same place must not bring an earlier answer back with it.
        m.request += 1;
        let _ = self.to.spotify.send(Cmd::Songs(m.request, m.place.clone(), m.newest_first()));
    }
    pub fn browse(&mut self, place: Place) {
        self.set_field(None);
        self.st.drafts.remove(&Field::PlaylistSearch);
        let m = &mut self.st.music;
        (m.songs, m.failed) = (None, false);
        self.to.loader.stop_covers();
        m.visible = None;
        m.covers.clear();
        m.place = place;
        self.request_songs();
        self.dirty |= topic::MEDIA | topic::VIEW;
    }
    pub fn refresh_queue(&mut self) {
        if self.st.music.place == Place::Queue && !self.st.music.loading && self.playlists_open() {
            self.request_songs();
        }
    }
    pub fn spotify(&mut self, e: Event) {
        let m = &mut self.st.music;
        if !m.accepts(&e) {
            return;
        }
        match e {
            Event::Volume(_, actual) => {
                if !self.music_card() {
                    return;
                }
                let v = &mut self.st.music.volume;
                v.known = actual.map(|_| Instant::now());
                let call = v.level.answer(actual);
                self.show_player_volume(call);
                return;
            }
            Event::NotPlayed => self.say(tr("Spotify did not play it"), ""),
            Event::Access(_, a) | Event::Lost(_, a) => {
                (m.access, m.opening, m.loading) = (a, false, false);
                m.library.clear();
                (m.place, m.songs) = (Place::Top, None);
                self.stop_playlists();
            }
            Event::Library(_, all) => {
                // It may be gone since.
                let there = |u: &String| all.iter().any(|i| i.uri == *u);
                if matches!(&m.place, Place::Folder(u) | Place::Playlist(u) if !there(u)) {
                    (m.place, m.songs) = (Place::Top, None);
                }
                m.library = all;
                let first = m.loading;
                (m.access, m.opening, m.loading) = (Access::Ready, false, false);
                if first && matches!(m.place, Place::Playlist(_) | Place::Queue) {
                    self.request_songs();
                }
            }
            Event::Covers(_, found) => m.covers = found,
            Event::Songs(_, found) => {
                m.visible = None;
                let changed = m.place == Place::Queue && m.songs != found;
                m.failed = found.is_none();
                m.songs = found;
                if changed && self.focus.is_some_and(|(w, slot, p)| self.screens.iter().find(|s| s.input == w).and_then(|s| s.spot(slot, p)).is_some_and(|(s, _)| matches!(s.act, Act::PlaySong(_)))) {
                    self.show_focus(None);
                }
            }
        }
        self.dirty |= topic::MEDIA | topic::VIEW;
    }
}

#[test]
fn playlists_ignore_late_answers() {
    let mut m = Music { watching: true, session: 2, request: 5, place: Place::Queue, ..Default::default() };
    assert!(!m.accepts(&Event::Library(1, vec![])));
    assert!(!m.accepts(&Event::Songs(3, Some(vec![]))));
    m.visible = Some((6..17).collect());
    m.picture_request = 4;
    assert!(!m.accepts(&Event::Covers(3, Default::default())));
    assert!(m.accepts(&Event::Covers(4, Default::default())));
    assert!(!m.accepts(&Event::Lost(4, Access::Closed)));
    assert!(m.accepts(&Event::Songs(5, None)));
    m.watching = false;
    assert!(!m.accepts(&Event::Songs(5, None)));
    assert!(!m.accepts(&Event::Library(2, vec![])));
}
