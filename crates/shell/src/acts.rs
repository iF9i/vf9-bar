//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Panel, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::config::{Group, Island};
use smooth_core::edit::TextBox;
use smooth_core::i18n::{self, tr};
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, warmup, Rect};
use smooth_platform::{apps, audio, clipboard, layouts, media, net, notify, power, spotify, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.shown.panel.as_ref().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if let Some(k) = self.st.pin(&w).filter(|k| self.st.pinned[*k].monitor == at.monitor) {
                    self.unpin(k)
                } else if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (panel_owner(&self.st, &w).is_some() && grows_from(&self.st, &Panel::new(w.clone(), at.monitor, at.from)).is_none()
                        || matches!(w, What::Widget(smooth_core::config::Island::Apps)))
                    .then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close if matches!(self.panel(), Some(What::Settings(_))) => self.dismiss_panel(true),
            Act::Close => self.close(true),
            Act::PinPanel => self.pin_panel(at.slot),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::OpenGroup(n) => self.open_group(n),
            Act::SaveMode(m) => self.save_group(m),
            Act::ModeWallpaper(n) => self.mode_wallpaper(n),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                // The file dialog needs the screen; the first run comes back after it.
                self.back_to_welcome = matches!(self.panel(), Some(What::Welcome(_)));
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id, shown) => {
                let (close, pids) = self.st.end_targets(&id, at.monitor, &shown);
                for h in close {
                    wins::close(h);
                }
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProgram(exe) => {
                let pids = smooth_platform::util::pids_of(&exe);
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&exe));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::CloseWindow(h) => {
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus if self.st.timer.is_some() && at.slot != Slot::Menu => self.open_menu(What::Menu(Menu::ReplaceTimer), at.monitor, at.x, at.y),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Page(t) => {
                self.set_field(None);
                let w = self.st.page(t);
                self.dirty |= topic::VIEW;
                if !self.showing(&w) {
                    self.open(w, Some(at.monitor), None);
                }
            }
            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Playlists => {
                self.set_field(None);
                self.st.whole_day = false;
                self.st.music.open ^= true;
                self.dirty |= topic::MEDIA | topic::VIEW;
                self.look_for_playlists();
            }
            Act::MovePlaylist(uri, to) => self.move_playlist(&uri, to),
            Act::OrderSongs(newest) => self.order_songs(newest),
            Act::Browse(place) => self.browse(place),
            Act::PlayMusic(uri) => {
                let _ = self.to.spotify.send(spotify::Cmd::Play(uri));
            }
            Act::PlaySong(uri) => {
                let _ = self.to.spotify.send(spotify::Cmd::Song(uri, self.st.music.place.clone()));
            }
            Act::OpenSpotify => {
                self.start_playlists(true);
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::PcAlerts => {
                self.st.toast = None;
                let w = self.st.home_for(Tab::Notes);
                self.open(w, Some(at.monitor), None);
                self.dirty |= topic::NOTES;
            }
            Act::PcDismiss(key) => {
                self.st.pc.dismiss(&key);
                self.keep_pc_alerts();
            }
            Act::NotesClear if !self.st.cfg.home.notifications => {}
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }

            Act::WholeDay => {
                self.set_field(None);
                self.st.music.open = false;
                self.st.whole_day ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Day(d) => {
                self.st.whole_day = false;
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::Hibernate => util::session::hibernate(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => {
                self.press_refresh(Asked::Wifi);
                self.after(Tick::Rescan, 0)
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    if let (Slot::Pin(no), Some(h)) = (at.slot, self.screen(at.monitor).map(|s| s.input)) {
                        self.type_in(h, no);
                    }
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),
            Act::Keyboard(id) => {
                layouts::choose(id);
                // A panel that made room for the menu has already forgotten whose keyboard it was.
                if let Some(h) = [self.before(), self.st.active].into_iter().find(|h| wins::exists(*h)) {
                    wins::front(h);
                    layouts::ask(h, id);
                }
                self.later(Tick::Keyboard, 120);
            }

            Act::Wallpaper(p) => {
                util::thread("set wallpaper", move || {
                    wallpaper::set(&p);
                });
            }
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::RetryTown => {
                self.st.clear_towns();
                self.later(Tick::Towns, 0);
                self.dirty |= topic::VIEW;
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| (f.0)(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::autostart::set(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::autostart::is_on();
                self.dirty |= topic::VIEW;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::CheckForUpdates => {
                self.look_for_update();
                self.bring_up(What::Update)
            }
            Act::Update => {
                let Some(r) = self.st.update.newer().cloned() else { return };
                if self.run.trial || !crate::update::installed() {
                    return self.act(Act::Url(r.page), at);
                }
                if !self.st.update.busy() {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r);
                }
            }
            Act::AiRefresh => {
                self.press_refresh(Asked::Ai);
                self.ai_look(0)
            }
            Act::FindSetting(words) => {
                self.open(What::Settings(Page::Bar), Some(at.monitor), None);
                self.st.drafts.insert(Field::Settings, TextBox::new(words));
                self.dirty |= topic::VIEW;
            }
            Act::BatteryRefresh => {
                self.press_refresh(Asked::Batteries);
                self.look_at_batteries()
            }
            Act::WarmUp(account) => self.warm_by_hand(account),
            Act::UseReset => self.use_reset(),
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => {
                util::thread("explorer", || {
                    let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                    pids.dedup();
                    for p in pids {
                        wins::end(p);
                    }
                    // Windows usually starts it again by itself.
                    std::thread::sleep(Duration::from_secs(3));
                    if taskbar::explorer_bars().is_empty() {
                        util::run("explorer.exe", "", false);
                    }
                });
            }
        }
    }

    pub fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    /// Start what is not running yet; if all of it is, bring it forward.
    fn open_group(&mut self, n: usize) {
        let Some(g) = self.st.cfg.groups.list.get(n).cloned() else { return };
        let open: Vec<String> = self.st.tasks.iter().filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()).collect();
        let missing = g.missing(&open);
        self.close(false);
        self.set(|c| c.mode_quiet(g.quiet));
        if !g.wallpaper.is_empty() {
            let path = g.wallpaper.clone();
            util::thread("set wallpaper", move || {
                wallpaper::set(&path);
            });
        }
        if missing.is_empty() {
            // Back to front, so the first of the group ends up on top.
            for id in g.apps.iter().rev() {
                if let Some(w) = self.st.tasks.iter().find(|t| t.id == *id).and_then(|t| t.windows.first()) {
                    wins::activate(*w);
                }
            }
            return;
        }
        self.expect();
        for id in &missing {
            self.starts(id);
        }
        util::thread("group", move || {
            for id in missing {
                apps::launch(&id, false);
            }
        });
    }
    /// Give a mode the wallpaper there is now, or take away the one it has.
    fn mode_wallpaper(&mut self, n: usize) {
        let Some(g) = self.st.cfg.groups.list.get(n) else { return };
        let file = match wallpaper::current(0, 0) {
            _ if !g.wallpaper.is_empty() => String::new(),
            wallpaper::Picture::File(f) if !f.is_empty() => f,
            _ => return self.say(tr("Your background is a plain colour"), tr("Choose a picture as the background first")),
        };
        self.set(|c| c.groups.list[n].wallpaper = file);
    }
    /// Keep what is open now as one of the ready modes.
    fn save_group(&mut self, mode: Mode) {
        let apps: Vec<String> = self.st.tasks.iter().filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()).collect();
        if apps.is_empty() {
            return self.say(tr("Open the programs first"), "");
        }
        let had = self.st.cfg.groups.list.iter().position(|g| i18n::means(&g.name, mode.name()));
        if had.is_none() && self.st.cfg.groups.list.len() >= Group::MOST {
            return self.say(tr("Six groups at most. Remove one first."), "");
        }
        self.set(|c| {
            // Saved again under its name, it takes the new programs and keeps the rest.
            match had.and_then(|n| c.groups.list.get_mut(n)) {
                Some(g) => g.apps = apps,
                None => c.groups.list.push(Group { name: tr(mode.name()).into(), apps, quiet: mode != Mode::Work, ..Default::default() }),
            }
            if !c.bar.order.contains(&Island::Groups) {
                let at = c.bar.order.iter().position(|i| *i == Island::Apps).map_or(c.bar.order.len(), |i| i + 1);
                c.bar.order.insert(at, Island::Groups);
            }
        });
    }
    /// Files were dropped on an app: it opens them.
    pub fn open_files(&mut self, id: String, files: Vec<String>) {
        self.expect();
        self.close(false);
        self.starts(&id);
        let exe = self.st.wins.iter().find(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.exe.clone()).unwrap_or_default();
        let (link, name) = (self.link.clone(), self.st.app_name(&id));
        util::thread("open", move || {
            if !apps::open_files(&id, &exe, &files) {
                link.send(jobs::Msg::NotOpened(name));
            }
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, RECT { left, top, right, bottom });
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Settings => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)), timed: m.is_some() });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                } else if !text.trim().is_empty() {
                    self.say(tr("How long?"), tr("Write 10, 1h 30m or 1:30"));
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.as_ref().and_then(|v| v.as_ref().ok()?.first()).cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Accent => {
                let hex = if text.starts_with('#') { text.to_string() } else { format!("#{text}") };
                if hex.len() == 7 && smooth_core::color::Color::parse(&hex).is_some() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.look.accent = hex);
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Name | Field::Font | Field::AntigravityPlan | Field::WarmHours | Field::WarmTimes => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::AntigravityPlan => self.set(|c| c.ai.antigravity_plan = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::WarmHours | Field::WarmTimes => {
                match (f, warmup::hours(&t), warmup::times(&t)) {
                    (Field::WarmHours, Some(h), _) => self.set(|c| (c.ai.warm_from, c.ai.warm_to) = h),
                    (Field::WarmTimes, _, Some(v)) => self.set(|c| c.ai.warm_times = v),
                    (Field::WarmHours, ..) => self.say(tr("Which hours?"), tr("Write 8:00-24:00")),
                    _ => self.say(tr("When?"), tr("Write up to 4 times: 8:00, 13:30")),
                }
                let (hours, times) = crate::views::settings::warm_words(&self.st.cfg.ai);
                self.st.drafts.insert(f, TextBox::new(if f == Field::WarmHours { &hours } else { &times }));
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
