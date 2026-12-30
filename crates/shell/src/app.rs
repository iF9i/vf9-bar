//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{button_of, grows_from, in_the_middle, island_on, panel_owner, Hold, Isle, Overlay, Panel, Scene, Shown, Side, Slot, PEEK_REACH};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::batteries::Device;
use smooth_core::color::Palette;
use smooth_core::config::{Config, DiskShows, Edge, Glass, Hide, Island, MotionSpeed, MotionStyle, Screens, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::prayer::Due;
use smooth_core::pc_alerts::{Found, Scope};
use smooth_core::release::{Memory, News, Version};
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::own_icon::{self, Choice};
use smooth_platform::{audio, keys, layouts, media, net, notify, power, spotify, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    PlaylistScroll,
    PlayerVolume,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer rests where an island that stepped aside was.
    Peek,
    /// The pointer left a preview.
    Unhover,
    /// The seconds on the bar.
    Clock,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Something from another program is held over an app: bring its window.
    Bring,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    /// Is there a new version?
    Update,
    /// The batteries of wireless devices.
    Batteries,
    /// A Refresh that was over at once has been seen.
    Refreshed,
    /// Is something wrong with the computer itself?
    Checks,
    /// Are its drives too warm?
    Heat,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// See which language the keyboard has.
    Keyboard,
    /// Has it changed? Asked only while no hook tells us about the keys.
    Language,
    /// What does the pointer do where the bar lets it through?
    Through,
    /// Is anybody still at the bar that was called back?
    Asleep,
    /// Ask for AI usage, or start the 5 hours of an account.
    Ai,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// How often to ask for a new version, and to look at the computer itself.
const LOOK: u64 = 24 * 60 * 60_000;
/// The first look at it: by then everything has started.
const FIRST_CHECKS: u64 = 3 * 60_000;
const HEAT: u64 = 15 * 60_000;
/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub playlists: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub spotify: Sender<spotify::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<os::stats::Ask>,
    pub batteries: Sender<u64>,
    pub clips: Sender<()>,
    pub loader: Loader,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

/// Is a click here and now the second half of a double click that began `since` ago at `first`?
fn second_click(since: Duration, first: (i32, i32), at: (i32, i32), double: Duration) -> bool {
    since <= double && (first.0 - at.0).abs().max((first.1 - at.1).abs()) < 8
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    /// The minute a prayer was last called, so it is called once.
    prayed: i64,
    /// Until when the bar is quiet for prayer, and whether it paused something then.
    hush: Option<(i64, bool)>,
    pub back_to_welcome: bool,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// The settings, while another panel has their place. They come back when it closes.
    parked: Option<Panel>,
    /// The window and the pinned panel whose field has the keyboard.
    pub on_pin: Option<(isize, u8)>,
    /// The volume of each program is on show.
    mixing: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// Where the window in use is, and on which screen: what of the bar lies over it steps back.
    under: Option<(isize, (i32, i32, i32, i32))>,
    /// The bar of this screen was called back from there, and somebody was at it at that moment.
    woken: Option<(isize, Instant)>,
    /// The last click that went through the bar: when and where.
    pub(crate) tapped: Option<(Instant, (i32, i32))>,
    /// Whether the button is still down from it.
    tapping: bool,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// The screen whose tucked island the pointer called back.
    peeked: Option<isize>,
    /// Screens whose front window is maximised.
    maxed: Vec<isize>,
    pub game: bool,
    pub popup: Option<crate::popup::Popup>,
    visible: bool,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// The widest scope asked for while a check is running. Never start two at once.
    checking: Option<Scope>,
    checked: Option<Instant>,
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub mru: Vec<isize>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// The app or the window that something from another program is held over.
    pub held_over: Option<crate::input::Under>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// Asked to show itself on the only screen, although it is meant for the others.
    called: bool,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
}

/// Which alerts about the computer were told and dismissed.
const PC_ALERTS: &str = "pc-alerts.json";

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

/// How long Refresh says at least that it works.
const SEEN: Duration = Duration::from_millis(600);
const REFRESH: u32 = topic::AI | topic::BATTERIES | topic::NET;

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        crate::typeface::choose(&gfx, &cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.music.order = store::load(&file("playlist-order.json"));
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = crate::clips::load();
        st.ai = crate::ai::Known::load();
        st.screen = store::load(&file("screen.json"));
        st.pc = store::load(&file(PC_ALERTS));
        st.battery = power::battery();
        st.autostart = crate::autostart::is_on();
        st.can_hibernate = util::session::can_hibernate();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            spotify: spotify::start(link.post(Msg::Spotify)),
            net: net::start(link.post(Msg::Net)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            batteries: os::batteries::start(link.post(Msg::Batteries)),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let mut memory: Memory = store::load(&crate::update::memory_file());
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            prayed: 0,
            hush: None,
            back_to_welcome: false,
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            parked: None,
            on_pin: None,
            mixing: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            under: None,
            woken: None,
            tapped: None,
            tapping: false,
            revealed: None,
            peeked: None,
            maxed: vec![],
            game: false,
            popup: None,
            visible: true,
            listening: None,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            checking: None,
            checked: None,
            failed: 0,
            tray_click: None,
            starting: vec![],
            mru: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            bubble: Default::default(),
            sketch: None,
            taking: None,
            held_over: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            called: std::mem::take(&mut memory.called),
            memory,
            pins_were: vec![],
            quit: false,
        };
        a.tidy();
        a.look();
        a.windows();
        a.build()?;
        own_icon::choose(a.st.cfg.look.logo);
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        a.later(Tick::Keyboard, 0);
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Look] {
            a.at(t, now);
        }
        // By then the network is there, too.
        a.after(Tick::Ai, 30_000);
        a.arrived();
        a.after(Tick::Checks, FIRST_CHECKS);
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// The window in use that the bar of this screen has to make way for, if nobody needs the bar right now.
    fn window_under(&self, s: &Overlay) -> Option<(i32, i32, i32, i32)> {
        let id = s.m.id;
        let open = self.shown.panel.as_ref().is_some_and(|p| p.monitor == id) || self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
        let busy = open || !matches!(self.grab, crate::input::Grab::None) || self.woken.is_some_and(|w| w.0 == id);
        self.under.filter(|u| self.st.cfg.bar.dim && u.0 == id && !busy).map(|u| u.1)
    }
    /// Clicks that go through the bar are not ours, so nobody tells us about them. Two in a row call the bar back.
    fn look_through(&mut self) {
        let at = self.pointer();
        let (down, since) = util::main_button();
        let pressed = !std::mem::replace(&mut self.tapping, down) && (down || since);
        let id = self.screens.iter().find(|s| s.ghost_at(at).is_some()).map(|s| s.m.id);
        let tapped = |t: Option<(Instant, (i32, i32))>| t.is_some_and(|(t, p)| second_click(t.elapsed(), p, at, util::double_click()));
        // A click that is ours arrives at our own window, which sees to it.
        if let Some(id) = id.filter(|id| pressed && !self.screens.iter().any(|s| s.m.id == *id && s.catching())) {
            let again = tapped(self.tapped);
            self.tapped = (!again).then(|| (Instant::now(), at));
            if again {
                self.wake(id);
            }
        }
        // The click after the first one stays here, or it lands on the title bar below and restores the window.
        if !down {
            let wait = tapped(self.tapped);
            for s in &mut self.screens {
                s.catch(&self.st, wait && id == Some(s.m.id));
            }
        }
    }
    /// Keep the bar of this screen in front until nobody has been at it for a moment.
    pub(crate) fn wake(&mut self, id: isize) {
        self.woken = Some((id, Instant::now()));
        self.after(Tick::Asleep, 400);
    }
    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        self.answered();
        if !self.showing(&What::Home) {
            self.reset_player();
        }
        if self.st.music.watching && !self.playlists_open() {
            self.stop_playlists();
        }
        let start_on = self.shown.panel.as_ref().filter(|p| p.what == What::Start).map(|p| p.monitor);
        if self.st.start_on != start_on {
            self.st.start_on = start_on;
            self.dirty |= topic::APPS;
        }
        // Whoever had the keyboard gets it back once nothing here needs it.
        let menu = self.shown.menu.is_some() || self.tray_menu.is_some();
        if self.on_pin.is_some() && self.st.field.is_none() && self.focus.is_none() && !self.focus_tray && !menu {
            self.leave_pin(true);
        }
        let ours = self.shown.panel.is_some() || self.on_pin.is_some() || menu;
        if self.before != 0 && !ours && matches!(self.grab, crate::input::Grab::None) {
            self.give_back(true);
        }
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        self.song_covers();
        let (at, news) = (self.pointer(), self.news(false));
        for n in 0..self.screens.len() {
            let window = self.window_under(&self.screens[n]);
            self.screens[n].yield_to(&self.st, self.motion, window, news, at);
        }
        if self.visible && self.screens.iter().any(|s| s.yields()) && !self.waiting(Tick::Through) {
            // Often while the pointer is there, or a quick double click would be missed.
            let there = self.screens.iter().any(|s| s.ghost_at(at).is_some());
            self.after(Tick::Through, if there { 15 } else { 120 });
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        let menu = self.popup_tick(now);
        self.timers.iter().map(|t| t.1).chain(next).chain(menu).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// While a game has one screen, the bar of another one goes on as usual.
    pub fn bar_seen(&self) -> bool {
        self.visible && self.screens.iter().any(|s| s.side == Side::Here)
    }
    /// The island can be out while the rest of the bar is away.
    fn island_seen(&self) -> bool {
        self.visible && self.st.cfg.bar.floats_home() && self.screens.iter().any(|s| s.shows(Island::Pill))
    }
    /// A narrow screen can leave a whole glass out of the row.
    pub fn on_bar(&self, i: Island) -> bool {
        let glass = self.st.cfg.bar.glass(i);
        self.visible && self.screens.iter().any(|s| s.side == Side::Here && s.island(glass).is_some())
    }

    /// The islands whose panels are open.
    pub fn widgets(&self) -> Vec<Island> {
        let parts = |w: &What| match w {
            What::Widget(i) => vec![*i],
            What::Joined(i) => self.st.cfg.bar.parts(i).to_vec(),
            _ => vec![],
        };
        self.open_panels().flat_map(|p| parts(&p.what)).collect()
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.bar_seen();
        let measuring = self.widgets().iter().any(|i| i.measured());
        let stats = measuring || self.about_heat() || bar && self.st.cfg.bar.order.iter().any(|i| i.measured() && self.on_bar(*i));
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if measuring {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        self.ai_demand();
        match self.battery_pace() {
            Some(ms) => self.after(Tick::Batteries, if self.st.batteries.all.is_none() { 1000 } else { ms }),
            None => self.cancel(Tick::Batteries),
        }
        let mixing = self.showing(&What::Quick(Quick::Sound)) || self.st.mixer && self.showing(&What::Quick(Quick::Main));
        if std::mem::replace(&mut self.mixing, mixing) != mixing {
            let _ = self.to.audio.send(audio::Cmd::Watch(mixing));
        }
        if self.st.cfg.general.seconds && (bar || self.island_seen()) {
            // Just after each full second, so none is left out.
            let past = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis() as u64);
            self.after(Tick::Clock, 1010 - past);
        } else {
            self.cancel(Tick::Clock);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.showing(&What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing {
            self.after(Tick::Second, 1000);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.live.as_ref().map(|l| l.0), self.st.volume_until, self.st.toast.as_ref().map(|t| t.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = (self.bar_seen() || self.island_seen()) && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    /// Something is open that says where the temperature of the processor comes from.
    fn about_heat(&self) -> bool {
        matches!(self.panel(), Some(What::Settings(Page::Bar)))
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::PlayerVolume => {
                self.st.music.volume.display = None;
                self.dirty |= topic::MEDIA;
            }
            Tick::PlaylistScroll => self.drag_playlist(true),
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.pray();
                self.tell_pc_alert();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Clock => {
                self.st.now = util::local_now();
                self.dirty |= topic::SECONDS;
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER | if self.showing(&What::Home) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let cfg = &self.st.cfg.bar;
                let widgets = self.widgets();
                let open = |i| widgets.contains(&i);
                let on_bar = |i| self.on_bar(i);
                let ask = os::stats::Ask {
                    disks: open(Island::Disk) || on_bar(Island::Disk),
                    disk_heat: open(Island::Disk) && cfg.temperatures,
                    disk_activity: open(Island::Disk) || on_bar(Island::Disk) && cfg.disk == DiskShows::Activity,
                    sensors: open(Island::Cpu) || self.about_heat() || on_bar(Island::Cpu) && cfg.temperatures,
                    clock: open(Island::Cpu),
                    gpu: open(Island::Gpu) || on_bar(Island::Gpu),
                    // Only the full panels have these lists.
                    top_memory: self.showing(&What::Widget(Island::Memory)),
                    top_processor: self.showing(&What::Widget(Island::Cpu)),
                    top_gpu: self.showing(&What::Widget(Island::Gpu)),
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Bring => self.bring(),
            Tick::Look => {
                self.look_around();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Peek => {
                let at = self.pointer();
                if let Some(s) = self.screens.iter().find(|s| s.at_top(at) && !self.covered.contains(&s.m.id)) {
                    self.peeked = Some(s.m.id);
                    self.aside();
                }
            }
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 && !jobs::towns(&self.link, self.st.town_query, &q) {
                    self.st.towns = Some(Err(()));
                    self.dirty |= topic::VIEW;
                }
            }
            Tick::Rescan => {
                let cmd = if self.showing(&What::Quick(Quick::Wifi)) {
                    net::Cmd::Scan
                } else if self.showing(&What::Quick(Quick::Bluetooth)) {
                    net::Cmd::Devices
                } else {
                    return;
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    self.after(Tick::Calendars, 30 * 60_000);
                }
                if !jobs::calendars(&self.link, urls) {
                    self.st.calendar_loaded.resize(self.st.cfg.feeds.calendars.len(), false);
                }
                self.dirty |= topic::VIEW;
            }
            Tick::Update => {
                if self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Checks => {
                self.check(Scope::All);
                if self.st.cfg.pc_alerts.any() {
                    self.after(Tick::Checks, LOOK);
                    self.later(Tick::Heat, HEAT);
                }
            }
            Tick::Heat => {
                if self.st.cfg.pc_alerts.drives {
                    self.check(Scope::Heat);
                    self.after(Tick::Heat, HEAT);
                }
            }
            Tick::Clean => {
                if self.st.update.stage == Stage::Ready {
                    // The setup should have asked this copy to end long ago.
                    self.not_updated(tr("The setup did not go through").into());
                }
                if !self.st.update.busy() {
                    crate::update::clean();
                }
            }
            Tick::Ai => self.ai_tick(),
            // The next look at everything sees to it.
            Tick::Refreshed => {}
            Tick::Batteries if self.battery_pace().is_some() => self.wish_for_batteries(),
            Tick::Batteries => {}
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.open_panels().next().is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Keyboard => self.keyboard_language(),
            Tick::Through => self.look_through(),
            Tick::Asleep => {
                if let Some((id, t)) = self.woken {
                    let on = |p: &(isize, f32, f32)| self.screens.iter().any(|s| s.m.id == id && s.input == p.0);
                    let open = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
                    if open || self.pointer.as_ref().is_some_and(on) {
                        self.wake(id);
                    } else if t.elapsed() > Duration::from_millis(1500) {
                        self.woken = None;
                    } else {
                        self.after(Tick::Asleep, 400);
                    }
                }
            }
            Tick::Language => {
                let now = layouts::of(wins::foreground());
                if now.is_some_and(|k| k != self.st.keyboard) {
                    self.later(Tick::Keyboard, 0);
                } else {
                    self.watch_language();
                }
            }
        }
    }
    /// Where Windows keeps the keys there is no hook, and Windows tells nobody else that the language has changed.
    fn watch_language(&mut self) {
        if self.st.keyboards.len() > 1 && self.st.cfg.bar.language && self.bar_seen() && !keys::running() {
            self.after(Tick::Language, 400);
        }
    }
    /// Look again at the languages of the keyboard, and at the one in use.
    fn keyboard_language(&mut self) {
        self.watch_language();
        // While a menu is open the keyboard is ours, and it is about the window behind.
        if self.shown.menu.is_some() {
            return;
        }
        let (all, now) = (layouts::list(), layouts::of(wins::foreground()).unwrap_or(self.st.keyboard));
        if (&all, now) != (&self.st.keyboards, self.st.keyboard) {
            (self.st.keyboards, self.st.keyboard) = (all, now);
            self.dirty |= topic::KEYBOARD;
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        let Some(e) = self.popup_event(e) else { return };
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                if !on && !self.soft && here(&self.shown.panel) && !self.panel().is_some_and(in_the_middle) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                    if self.on_pin.is_some_and(|p| p.0 == h) {
                        self.leave_pin(false);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Ai] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
                if on {
                    self.after(Tick::Display, 1500);
                    self.after(Tick::Batteries, 3000);
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::PowerScheme => self.refresh_power(),
            // A cable, a receiver. The device needs a moment.
            Ev::Devices => self.later(Tick::Batteries, 2000),
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.bring_up(What::Settings(Page::General)),
            Ev::Drop(h, at, files, text) => self.dropped(h, at, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const DESTROYED: u32 = 2;
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == DESTROYED {
            self.mru.retain(|&x| x != h);
        }
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            self.later(Tick::Keyboard, 120);
            if wins::capturing().is_none() {
                for s in &self.screens {
                    // A tray app's own popup must be free to appear over Quick settings.
                    if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                        s.raise();
                    }
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        smooth_core::tasks::record_mru(&mut self.mru, h);
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                // Closing Spotify may leave another player in front, with no new Spotify track.
                let spotify = |p: &media::Player| crate::views::playlists::from_spotify(&p.app);
                let gone = st.players.iter().any(spotify) && !players.iter().any(spotify);
                st.players = players;
                self.dirty |= topic::PLAYERS;
                if gone {
                    self.refresh_queue();
                }
            }
            Msg::Spotify(e) => self.spotify(e),
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                let next = t.as_ref().is_some_and(|new| {
                    crate::views::playlists::from_spotify(&new.app)
                        && st.track.as_ref().is_none_or(|old| !crate::views::playlists::from_spotify(&old.app) || old.title != new.title || old.artist != new.artist)
                });
                let changed = st.track.as_ref().map(|t| &t.app) != t.as_ref().map(|t| &t.app);
                st.track = t;
                if let Some((until, paused)) = &mut self.hush {
                    *paused &= smooth_core::prayer::still_ours(*until, util::local_now(), st.track.as_ref().is_some_and(|t| t.playing));
                }
                if changed {
                    self.reset_player();
                }
                self.dirty |= topic::MEDIA;
                if next {
                    self.refresh_queue();
                }
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    // Another pair of ears, not the first look at the sound.
                    let ears = (!st.sound.device.is_empty() && st.sound.device != s.device).then(|| s.devices.iter().find(|d| d.id == s.device)).flatten().cloned();
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if let Some(d) = ears {
                        let glyph = if d.headphones { crate::ui::g::HEADPHONES } else { crate::ui::g::SPEAKER };
                        self.announce(glyph, d.name);
                    }
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                if self.game {
                    self.after(Tick::Windows, 40);
                }
                // Something in full screen gets its screen at once, not with the next look around.
                self.after(Tick::Look, 60);
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    self.after(Tick::Cover, 20);
                }
            }
            Msg::Stats(ask, s, top) => {
                if let Some(screen) = self.screens.first() {
                    crate::layout::keep_widths(st, &self.gfx.shared, screen.ctx, ask);
                }
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                match &s.gpu {
                    Some(g) => st.gpu.push_back(g.load),
                    None => st.gpu.clear(),
                }
                while st.gpu.len() > 60 {
                    st.gpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                if st.stats.processor.source != s.processor.source {
                    self.dirty |= topic::VIEW;
                }
                st.stats = s;
                st.top = top;
                self.dirty |= topic::STATS;
            }
            Msg::Batteries((wish, all)) => self.batteries(wish, all),
            Msg::Checked(scope, found) => self.checked(scope, &found),
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::OwnIcon(Choice::Settings) => self.bring_up(What::Settings(Page::General)),
            Msg::OwnIcon(Choice::Menu(x, y)) => self.icon_menu(x, y),
            Msg::Taken(yes) => self.taken(yes),
            Msg::NotOpened(name) => self.say(tr("That did not work"), &name),
            Msg::SkippedCover(k) => {
                self.to.loader.done(&k);
                st.icons.borrow_mut().remove(&k);
                self.dirty |= topic::ICONS;
            }
            Msg::Icon(k, p) => {
                self.to.loader.done(&k);
                // Whatever is still in use will be asked for again.
                let pending = self.to.loader.pending();
                if st.icons.borrow().len() > 500 + pending.len() {
                    // A missing picture and one still on its way both have a blank entry.
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:") || pending.contains(k));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                // A new app may have been open before Windows knew it, when there was no icon to be had.
                let gone = st.apps.iter().filter(|a| !v.iter().any(|b| b.id == a.id));
                let new = v.iter().filter(|a| !st.apps.iter().any(|b| b.id == a.id));
                let other: Vec<String> = gone.chain(new).map(|a| a.id.clone()).collect();
                if !other.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &other {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(id, v) => {
                if st.town_reply(id, v) {
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Events(from, v, loaded) => {
                // Asked for before the settings changed: the next answer is the right one.
                if from == st.cfg.feeds.calendars {
                    st.events = v;
                    st.calendar_loaded = loaded;
                    self.dirty |= topic::AGENDA | topic::VIEW;
                }
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(setup)) => self.update(&setup),
            Msg::Updated(Err(e)) => self.not_updated(e),
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => {
                if let Some(path) = path {
                    self.set(move |c| {
                        c.bar.icons.insert(id.clone(), path.clone());
                    });
                }
                if std::mem::take(&mut self.back_to_welcome) {
                    self.open(What::Welcome(1), None, None);
                }
            }
            Msg::Picked(p) => self.picked(p),
            Msg::Ai(s, r) => self.ai_answer(s, r),
            Msg::Warmed(account, answered, looks) => self.warmed(account, answered, looks),
            Msg::AiReset(r) => self.reset_used(r),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = self.st.accent(&cfg.look.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        let mut screens = std::mem::take(&mut self.screens);
        screens.iter_mut().for_each(|s| self.dress(s));
        self.screens = screens;
        self.dirty = topic::ALL;
    }
    /// Give a screen the glass that was chosen.
    pub fn dress(&self, s: &mut Overlay) {
        let wall = self.walls.get(&s.m.id).filter(|_| self.wallpaper_glass());
        let _ = s.restyle(&self.st, self.motion, self.solid(), wall);
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 => match self.st.cfg.bar.screens {
                Screens::All => all,
                Screens::Main => all.into_iter().take(1).collect(),
                Screens::Others if self.called => all,
                Screens::Others => all.into_iter().skip(1).collect(),
            },
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        self.st.monitors = util::monitors().len();
        if self.st.monitors > 1 {
            self.called = false;
        }
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
                s.settle();
            }
            return;
        }
        self.start_over();
        // The screens may still be waking up.
        self.after(Tick::Display, 2000);
    }
    pub fn start_over(&mut self) {
        // What is held or typed belongs to a window that is about to go.
        self.let_go();
        self.leave_pin(false);
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        let first = self.first();
        if self.build().is_ok() {
            // When the other screens are back, the main one gets the taskbar of Windows back.
            if self.failed >= GIVE_BACK || first != self.first() {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
            // Pinned panels follow when their screen is gone.
            let ids: Vec<_> = self.screens.iter().map(|s| s.m.id).collect();
            if let Some(first) = ids.first() {
                self.st.pinned.iter_mut().filter(|p| !ids.contains(&p.monitor)).for_each(|p| (p.monitor, p.hold) = (*first, Hold::Free));
            }
            for w in self.st.pinned.iter().map(|p| p.what.clone()).collect::<Vec<_>>() {
                self.resume(&w);
            }
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    /// Next to the taskbar of Windows on the main screen, the keys and the tray icons stay with Windows too.
    fn first(&self) -> bool {
        !self.run.trial && (self.st.cfg.bar.screens != Screens::Others || self.called)
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let ours = self.first();
        let on = ours && !self.game;
        let win_only = ours && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = ours && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let (first, replace) = (self.first(), self.st.cfg.general.replace_taskbar);
        // Whoever is at the main screen has nothing of ours there otherwise.
        if self.run.trial || first {
            own_icon::stop();
        } else {
            own_icon::start(self.link.post(Msg::OwnIcon));
        }
        if !self.run.trial {
            taskbar::others(first || !replace);
        }
        if first && replace {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if !self.run.trial {
            tray::stop();
            taskbar::give_back_main();
            self.st.tray.clear();
            self.st.badges.clear();
        }
        self.later(Tick::Keyboard, 0);
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered || c.bar.dim, Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        st.own_icons = crate::icons::own(&apps, &st.shortcuts);
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let pins = st.pins().to_vec();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let id = match own {
                Some(id) => id,
                None => {
                    let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
                    let resolved = app().unwrap_or_else(|| {
                        // A pinned program that is not in the app list goes by its path.
                        if !w.exe.is_empty() {
                            w.exe.clone()
                        } else {
                            w.aumid.clone()
                        }
                    });
                    smooth_core::tasks::reconcile_pin(&resolved, &pins, &st.shortcuts).to_string()
                }
            };
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        if let Some(h) = wins::capturing() {
            self.screens.iter().for_each(|s| s.lower(h));
        }
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        self.maxed.clear();
        // Anywhere on a screen: which islands lie over it is for that screen to see, the one at the top too.
        let under = self.screens.iter().find(|s| wins::reaches(front, s.m.id, (s.m.x, s.m.y, s.m.x + s.m.w, s.m.y + s.m.h))).map(|s| s.m.id);
        let under = under.filter(|_| self.st.wins.iter().any(|w| w.hwnd == front)).and_then(|id| wins::seen(front).map(|q| (id, q)));
        if under != self.under {
            // It does not step back from under the pointer: that is where the window was just chosen.
            if let Some((id, _)) = under.filter(|u| self.screens.iter().any(|s| s.m.id == u.0 && self.pointer.is_some_and(|p| p.0 == s.input))) {
                self.wake(id);
            }
        }
        self.under = under;
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if in_front(&self.st.wins, front, s.m.id).is_some_and(wins::maximized) {
                self.maxed.push(s.m.id);
            }
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        let changed = game != self.game;
        if changed {
            self.game = game;
            if game {
                self.parked = None;
                self.dismiss_panel(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && (self.near(s) || self.on_island(s)));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        if self.game || changed {
            self.make_way();
        }
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.dismiss_panel(false);
        }
        self.aside();
    }
    /// A game has the screen it covers to itself, unless a panel was called up there. Other screens go on as usual.
    fn make_way(&mut self) {
        for s in &mut self.screens {
            let lost = self.game && (self.covered.is_empty() || self.covered.contains(&s.m.id));
            s.vanish(lost && self.shown.panel.as_ref().is_none_or(|p| p.monitor != s.m.id));
        }
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        let mut free = vec![];
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            if self.screens[n].keep_off(&self.st, full) {
                self.dirty |= topic::VIEW;
                if !full {
                    free.push(id);
                }
            }
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // What the island itself opened keeps it, and does not call the rest of the bar back.
            let own = self.st.cfg.bar.floats_home() && self.shown.panel.as_ref().is_some_and(|p| p.monitor == id && grows_from(&self.st, p) == Some(Island::Pill));
            let pinned = !full && self.st.pinned.iter().any(|p| p.monitor == id);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let news = pointed || shot || self.news(full);
            let revealed = self.revealed == Some(id);
            let island = self.st.cfg.bar.floats_home()
                && island_on(Isle {
                    news,
                    open: own,
                    peeked: self.peeked == Some(id),
                    full,
                    away,
                    revealed,
                    stays: self.st.cfg.bar.island_stays,
                    maximised: self.maxed.contains(&id),
                    tuck: self.st.cfg.bar.island_tuck,
                });
            let side = Side::of(Scene {
                away,
                revealed,
                used: panel == Some(false) && !shot && !own || panel.is_none() && menu,
                middle: panel == Some(true) || pinned || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: news || island,
            });
            let tucked = self.st.cfg.bar.floats_home() && !island;
            if (s.side, s.tucked) != (side, tucked) {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, tucked, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
            if self.peeked == Some(id) {
                // Called back for as long as the pointer stays with it.
                let s = &self.screens[n];
                let (x, y) = self.pointer();
                let (x, y) = s.desktop_point(x, y);
                if s.island(Island::Pill).is_some_and(|r| r.inset(-PEEK_REACH, -PEEK_REACH).contains(x, y)) {
                    self.after(Tick::Look, 400);
                } else {
                    self.peeked = None;
                    self.after(Tick::Look, 60);
                }
            }
        }
        // What pinned panels show has not been looked at in the meantime.
        for w in self.st.pinned.iter().filter(|p| free.contains(&p.monitor)).map(|p| p.what.clone()).collect::<Vec<_>>() {
            self.resume(&w);
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now) || !full && (st.live.as_ref().is_some_and(|l| l.0 > now) || shot || st.toast.as_ref().is_some_and(|t| t.until > now))
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }
    /// The island is far from the edge the bar is at. A bar that was called back stays while the pointer is on it.
    fn on_island(&self, s: &Overlay) -> bool {
        let (x, y) = self.pointer();
        let (x, y) = s.desktop_point(x, y);
        self.st.cfg.bar.floats_home() && s.island(Island::Pill).is_some_and(|r| r.inset(-40.0, -40.0).contains(x, y))
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        if let (Some(was), Some(is)) = (before, b) {
            if was.plugged != is.plugged {
                let words = if is.plugged { tr("Charging") } else { tr("On battery") };
                self.announce(crate::views::bar::battery_glyph(&is), format!("{words}  {}", smooth_core::i18n::percent(is.percent)));
            }
        }
        power_source_changed(before, b)
    }
    /// The island comes out for a moment to say what has just changed.
    fn announce(&mut self, glyph: char, words: String) {
        if self.st.cfg.bar.floats_home() {
            self.st.live = Some((Instant::now() + Duration::from_millis(2500), glyph, words));
            self.dirty |= topic::VIEW;
        }
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The open one, and those that are pinned, unless something full screen covers them.
    pub fn open_panels(&self) -> impl Iterator<Item = &Panel> {
        let seen = |p: &&Panel| self.screen(p.monitor).is_some_and(|s| !s.is_kept_off());
        self.shown.panel.iter().chain(self.st.pinned.iter().filter(seen))
    }
    pub fn showing(&self, w: &What) -> bool {
        self.open_panels().any(|p| p.what == *w)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }
    fn screen_mut(&mut self, id: isize) -> Option<&mut Overlay> {
        self.screens.iter_mut().find(|s| s.m.id == id)
    }

    /// Open something from outside the bar.
    pub fn bring_up(&mut self, what: What) {
        if self.screens.is_empty() {
            // The other screens are gone. Whoever calls the program now wants to see it, until one of them is back.
            self.called = self.st.cfg.bar.screens == Screens::Others;
            self.start_over();
            if !self.screens.is_empty() {
                self.take_over();
            }
        }
        self.open(what, None, None)
    }
    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        if let Some(k) = self.st.pin(&what) {
            // It shows this page now, and follows to another screen.
            let before = self.before;
            self.close(false);
            let mut p = self.st.pinned.remove(k);
            if p.what != what {
                // The field that was typed in is on the other page.
                self.leave_pin(false);
            }
            self.before = before;
            let at = if p.monitor == monitor { k } else { self.st.pinned.len() };
            if p.monitor != monitor {
                p.hold = Hold::Free;
            }
            (p.what, p.monitor) = (what.clone(), monitor);
            self.st.pinned.insert(at, p);
            self.prepare(&what);
            self.dirty |= topic::VIEW;
            return;
        }
        // Next to a pinned panel it floats, even if it usually grows out of the bar.
        let floats = panel_owner(&self.st, &what).is_some() && grows_from(&self.st, &Panel::new(what.clone(), monitor, Rect::default())).is_none();
        let island = if floats && what == What::Start { Island::Apps } else { button_of(&self.st, &what) };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !floats {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let Some(bar) = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill))) else { return s.island(island) };
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        let fresh = self.panel() != Some(&what);
        if matches!(what, What::Settings(_)) {
            self.st.drafts.remove(&Field::Settings);
        }
        let was = std::mem::take(&mut self.soft);
        let passing = was && self.st.cfg.bar.floats_home() && matches!(what, What::Home | What::Lists | What::Quick(_));
        self.park(&what);
        self.shown.panel = Some(Panel::new(what.clone(), monitor, from.unwrap_or_default()));
        self.on_pin = None;
        self.make_way();
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        if passing {
            self.soft = true;
            return;
        }
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen_mut(monitor).map(|s| s.show_input()) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        if self.st.pin(&what).is_some() {
            return;
        }
        if let What::Joined(i) = what {
            self.prepare_group(i);
        }
        self.park(&what);
        self.shown.panel = Some(Panel::new(what, monitor, from));
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    fn prepare_group(&mut self, i: Island) {
        let parts = self.st.cfg.bar.parts(&i);
        let (screen, batteries) = (parts.contains(&Island::ScreenTime), parts.contains(&Island::Batteries));
        if parts.iter().any(|i| i.measured()) {
            self.later(Tick::Stats, 0);
        }
        if screen {
            self.screen_time();
        }
        if batteries {
            self.look_at_batteries();
        }
    }
    /// A pinned panel can be seen again: go on measuring and looking, and leave what was chosen in it as it is.
    fn resume(&mut self, w: &What) {
        match w {
            What::Home => self.look_for_playlists(),
            What::Quick(_) => {
                self.refresh_power();
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.after(Tick::Rescan, 0);
            }
            What::Joined(i) => self.prepare_group(*i),
            What::Widget(Island::ScreenTime) => self.screen_time(),
            What::Widget(Island::Batteries) => self.look_at_batteries(),
            What::Widget(i) if i.measured() => self.later(Tick::Stats, 0),
            _ => {}
        }
    }
    /// Have ready what a panel is going to show.
    pub fn prepare(&mut self, w: &What) {
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home | What::Lists => {
                self.st.day = self.st.today();
                self.st.whole_day = false;
                self.st.now = util::local_now();
                self.look_for_playlists();
                // What is in the list may have been solved in the meantime.
                if self.st.pc.list().next().is_some() && self.checked.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
                    self.later(Tick::Checks, 0);
                }
            }
            What::Quick(q) => {
                self.st.mixer = false;
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Joined(i) => self.prepare_group(*i),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Batteries) => self.look_at_batteries(),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(i) if i.measured() => {
                match i {
                    Island::Memory => drop(self.st.top.remove(&os::stats::Top::Memory)),
                    Island::Cpu => drop(self.st.top.remove(&os::stats::Top::Processor)),
                    Island::Gpu => drop(self.st.top.remove(&os::stats::Top::Gpu)),
                    _ => {}
                }
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                let (hours, times) = crate::views::settings::warm_words(&c.ai);
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::AntigravityPlan, &c.ai.antigravity_plan), (Field::WarmHours, &hours), (Field::WarmTimes, &times)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::autostart::is_on();
            }
            _ => {}
        }
    }
    /// Before `next` takes the place of what is open.
    fn park(&mut self, next: &What) {
        if matches!(next, What::Settings(_)) {
            self.parked = None;
        } else if matches!(self.panel(), Some(What::Settings(_))) {
            self.commit_field();
            self.parked = self.shown.panel.take();
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it. Pinned panels stay, and so do the settings: only
    /// their X ends them (`dismiss_panel`), everything else just takes the keyboard from them.
    pub fn close(&mut self, back: bool) {
        if matches!(self.panel(), Some(What::Settings(_))) {
            self.clear_tray_menu();
            self.close_menu();
            self.shown.tip = None;
            self.commit_field();
            self.set_field(None);
            self.focus = None;
            self.dirty |= topic::VIEW;
            return self.give_back(back);
        }
        self.dismiss_panel(back);
        if self.shown.panel.is_none() {
            if let Some(p) = self.parked.take().filter(|p| self.screen(p.monitor).is_some()) {
                self.shown.panel = Some(p);
                self.dirty |= topic::VIEW;
            }
        }
    }
    pub fn dismiss_panel(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return self.leave_pin(back) };
        if std::mem::take(&mut self.soft) {
            // It never had the keyboard, and somebody may be typing in a pinned panel.
            self.dirty |= topic::VIEW;
            self.later(Tick::Trim, 5000);
            return self.make_way();
        }
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        if !self.st.pinned.iter().any(|p| p.what == What::Quick(Quick::Wifi)) {
            self.forget_password();
        }
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        self.focus = None;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        self.give_back(back);
        self.make_way();
    }
    /// Pin what is open, or close what was pinned.
    pub fn pin_panel(&mut self, slot: Slot) {
        if let Slot::Pin(no) = slot {
            if let Some(k) = self.st.pinned.iter().position(|p| self.st.pin_no(&p.what) == Some(no)) {
                self.unpin(k);
            }
        } else if let Some(mut p) = self.shown.panel.take_if(|p| self.st.pin_no(&p.what).is_some()) {
            let grows = grows_from(&self.st, &p).map(Slot::Bar);
            let place = |s: &Overlay| Some(if let Some(i) = grows { Hold::Island(s.surface(i)?.rect) } else { Hold::At(s.surface(Slot::Pop)?.rect) });
            p.hold = self.screen(p.monitor).and_then(place).unwrap_or_default();
            self.commit_field();
            self.set_field(None);
            self.focus = None;
            self.soft = false;
            self.cancel(Tick::Unhover);
            self.st.pinned.push(p);
            self.dirty |= topic::VIEW;
            self.give_back(true);
            self.make_way();
        }
    }
    pub fn unpin(&mut self, k: usize) {
        self.leave_pin(true);
        self.st.pinned.remove(k);
        self.shown.tip = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
    }
    /// A field in a pinned panel had the keyboard. Nothing else in one takes it.
    pub fn leave_pin(&mut self, back: bool) {
        if self.on_pin.take().is_some() {
            self.commit_field();
            self.set_field(None);
            self.focus = None;
            self.give_back(back);
        }
    }
    fn give_back(&mut self, back: bool) {
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.retain(|f, _| !f.secret());
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel::new(what, monitor, rect(x, y, 0.0, 0.0)));
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen_mut(monitor).map(|s| s.show_input()) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.hush.is_some() || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Badges(v) => {
                self.st.badges = v.into_iter().map(|(w, p)| (w, Bitmap::new(p.w, p.h, p.bgra.clone()))).collect();
                self.dirty |= topic::APPS;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None });
                }
            }
        }
    }

    // The computer itself.

    fn check(&mut self, scope: Scope) {
        let by = self.st.cfg.pc_alerts;
        if by.any() {
            self.checking = request_check(self.checking, scope, || jobs::checks(&self.link, scope, by));
        }
    }
    /// Somebody has pressed Refresh.
    pub fn press_refresh(&mut self, what: Asked) {
        self.st.asked[what as usize] = Some(Instant::now());
        self.dirty |= REFRESH;
        self.later(Tick::Refreshed, SEEN.as_millis() as u64);
    }
    /// It is over when the answer is here, but not before anybody could see that something happened.
    fn answered(&mut self) {
        for what in Asked::ALL {
            if self.st.asked[what as usize].is_some_and(|since| since.elapsed() >= SEEN) && !self.st.waits(what) {
                self.st.asked[what as usize] = None;
                self.dirty |= REFRESH;
            }
        }
    }
    pub fn look_at_batteries(&mut self) {
        self.wish_for_batteries();
        self.dirty |= topic::BATTERIES;
    }
    fn wish_for_batteries(&mut self) {
        let wish = self.st.batteries.wished + 1;
        self.st.batteries.wished = wish;
        if self.to.batteries.send(wish).is_err() {
            // Nobody is there to look.
            self.batteries(wish, vec![]);
        }
    }
    /// How often to look at them, in milliseconds. Nobody disturbs devices during a game.
    fn battery_pace(&self) -> Option<u64> {
        if self.game || !self.visible {
            None
        } else if self.widgets().contains(&Island::Batteries) {
            Some(15_000)
        } else if self.st.cfg.bar.order.contains(&Island::Batteries) {
            Some(2 * 60_000)
        } else {
            self.st.cfg.pc_alerts.batteries.then_some(10 * 60_000)
        }
    }
    fn batteries(&mut self, wish: u64, all: Vec<Device>) {
        self.dirty |= topic::BATTERIES;
        let cfg = &self.st.cfg;
        let wanted = |d: &&Device| cfg.pc_alerts.batteries && !cfg.bar.hidden_batteries.contains(&d.id);
        let found = Found { batteries: all.iter().filter(wanted).cloned().collect(), ..Default::default() };
        (self.st.batteries.all, self.st.batteries.answered) = (Some(all), wish);
        self.judge(Scope::Batteries, &found);
    }
    fn checked(&mut self, scope: Scope, found: &Found) {
        let requested = self.checking.take();
        if scope == Scope::All {
            self.checked = Some(Instant::now());
        } else if requested == Some(Scope::All) {
            self.check(Scope::All);
        }
        self.judge(scope, found);
    }
    fn judge(&mut self, scope: Scope, found: &Found) {
        let before: Vec<_> = self.st.pc.list().cloned().collect();
        let news = self.st.pc.look(scope, found, util::now());
        self.st.pc.keep(&self.st.cfg.pc_alerts);
        if news {
            self.keep_pc_alerts();
        }
        if !self.st.pc.list().eq(&before) {
            self.dirty |= topic::NOTES;
        }
        self.tell_pc_alert();
    }
    pub fn keep_pc_alerts(&mut self) {
        // If it cannot be written now, the worst that comes of it is an alert told twice.
        let _ = store::save(&file(PC_ALERTS), &self.st.pc);
        self.dirty |= topic::NOTES;
    }
    /// Say the next one, unless somebody wants quiet, plays or watches something, or is not there. Then it is tried again every minute.
    fn tell_pc_alert(&mut self) {
        let now = util::now();
        if !self.st.pc.has_news(now) || !self.st.cfg.alerts.in_pill || self.quiet() {
            return;
        }
        let watched = self.visible && util::idle_seconds() < 60;
        if !watched || self.game || !self.covered.is_empty() || self.st.toast.is_some() || matches!(self.st.pill(), Pill::Shot | Pill::Volume) {
            return;
        }
        // There may be no other screen, or the only pill may have grown into Home.
        if !free_pill(&self.st, self.shown.panel.as_ref(), self.screens.iter().map(|s| s.m.id)) {
            return;
        }
        let Some(a) = self.st.pc.tell(now) else { return };
        self.keep_pc_alerts();
        let w = crate::views::pc_alerts::words(&self.st, &a);
        self.say_more(&w.title, &w.fact, To::PcAlerts);
    }

    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the setup has ended.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("VF9 Bar is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("VF9 Bar {} could not be installed").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say_more(title, body, To::Update);
    }
    /// A message of our own that leads somewhere, and stays a little longer.
    fn say_more(&mut self, title: &str, body: &str, to: To) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = to;
            t.until += Duration::from_secs(6);
        }
    }
    /// The setup takes over. It asks this copy to end, as somebody at the keyboard would.
    fn update(&mut self, setup: &std::path::Path) {
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        // Before it starts: this copy may end at any moment after that.
        (self.memory.trying, self.memory.called) = (v.to_string(), self.called);
        let _ = store::save(&crate::update::memory_file(), &self.memory);
        self.keep_timer();
        match crate::update::install(setup) {
            Ok(()) => {
                self.st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.later(Tick::Clean, 90_000);
            }
            Err(e) => self.not_updated(e),
        }
    }
    fn not_updated(&mut self, why: String) {
        let _ = std::fs::remove_file(file("timer.json"));
        if !std::mem::take(&mut self.memory.trying).is_empty() {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        if self.panel() != Some(&What::Update) {
            self.say(tr("That did not work"), &why);
        }
        self.st.update.stage = Stage::Failed(why);
        self.dirty |= topic::UPDATE;
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("VF9 Bar {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    /// Work out today's prayers again, and call to the one that begins now.
    fn pray(&mut self) {
        let offset = (self.st.now - util::now() + 30).div_euclid(60);
        self.st.praying = Praying::of(&self.st.cfg, self.st.now, offset);
        self.dirty |= topic::CLOCK;
        self.end_hush();
        let minute = self.st.now.div_euclid(60);
        if self.prayed == minute {
            return;
        }
        let Some(p) = &self.st.praying else { return };
        let Some(due) = smooth_core::prayer::due(&p.times, smooth_core::date::minutes(self.st.now), self.st.cfg.prayer.remind) else { return };
        self.prayed = minute;
        if self.st.cfg.prayer.sound {
            unsafe {
                let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
            }
        }
        let (title, i) = match due {
            Due::Now(i) => (tr("It is time for prayer"), i),
            Due::Soon(i) => (tr("Prayer in ten minutes"), i),
        };
        let body = format!("{} {}", prayer_name(i), self.st.clock(p.times[i]));
        self.say(title, &body);
        if self.st.cfg.prayer.hush && matches!(due, Due::Now(_)) {
            let paused = self.play_or_pause(true);
            self.hush = Some((self.st.now + smooth_core::prayer::HUSH, paused));
        }
    }

    fn end_hush(&mut self) {
        let Some((until, paused)) = self.hush else { return };
        // Switched off while quiet: the bar speaks again, and what was paused stays paused.
        if !(self.st.cfg.prayer.on && self.st.cfg.prayer.hush) {
            self.hush = None;
            return;
        }
        let Some(resume) = smooth_core::prayer::hush_over(until, self.st.now) else { return };
        self.hush = None;
        if paused && resume {
            self.play_or_pause(false);
        }
    }

    /// Pause what plays, or play what is paused. Whether there was anything to do.
    fn play_or_pause(&mut self, pause: bool) -> bool {
        let Some(t) = self.st.track.as_mut().filter(|t| t.playing == pause) else { return false };
        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !pause);
        self.dirty |= topic::MEDIA;
        let _ = self.to.media.send(media::Cmd::Toggle);
        true
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.groups != now.groups {
            self.dirty |= topic::APPS | topic::VIEW;
        }
        if was.prayer != now.prayer || was.weather.town != now.weather.town {
            self.pray();
        }
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.logo != now.look.logo {
                own_icon::choose(now.look.logo);
            }
            if was.look.font != now.look.font {
                crate::typeface::choose(&self.gfx, &now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.screens != now.bar.screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide, c.bar.screens, c.bar.dim)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.feeds.clipboard && !now.feeds.clipboard {
            let gone = self.st.stash.clear();
            self.forget_pictures(gone);
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            if now.weather.town.is_none() {
                self.st.pinned.retain(|p| p.what != What::Weather);
            }
            self.st.clear_towns();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            // The next Remove button can take the same place.
            self.show_focus(None);
            self.st.events.clear();
            self.st.calendar_loaded.clear();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.ai != now.ai {
            self.ai_changed();
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.pc_alerts != now.pc_alerts {
            self.st.pc.keep(&now.pc_alerts);
            self.later(Tick::Checks, 500);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        let other_figures = was.bar.order != now.bar.order || was.bar.disk != now.bar.disk || was.bar.temperatures != now.bar.temperatures;
        let batteries = |c: &Config| (c.bar.order.contains(&Island::Batteries), c.bar.hidden_batteries.clone(), c.pc_alerts.batteries);
        if batteries(&was) != batteries(&now) {
            self.later(Tick::Batteries, 0);
        }
        if other_figures || was.bar.joined != now.bar.joined {
            self.st.hidden_widths.clear();
            // Panels of islands that were joined have become one.
            let mut kept: Vec<Panel> = vec![];
            for p in std::mem::take(&mut self.st.pinned) {
                if kept.iter().all(|k| self.st.pin_no(&k.what) != self.st.pin_no(&p.what)) {
                    kept.push(p);
                }
            }
            self.st.pinned = kept;
        }
        if other_figures && now.bar.order.iter().any(|i| i.measured()) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.start_squares != now.bar.start_squares || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.playlists {
            ok &= store::save(&file("playlist-order.json"), &st.music.order).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= crate::clips::save(&st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.screen_time();
        self.save();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        own_icon::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Whether BirdBar should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening BirdBar's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

fn free_pill(st: &State, panel: Option<&Panel>, mut screens: impl Iterator<Item = isize>) -> bool {
    let taken = panel.filter(|p| grows_from(st, p) == Some(Island::Pill));
    screens.any(|id| taken.is_none_or(|p| p.monitor != id))
}

fn request_check(running: Option<Scope>, scope: Scope, start: impl FnOnce() -> bool) -> Option<Scope> {
    match running {
        None => start().then_some(scope),
        Some(Scope::All) => Some(Scope::All),
        Some(Scope::Heat | Scope::Batteries) => Some(scope),
    }
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

/// The window in front on a screen. The list keeps the order it was last read in, which switching windows does not
/// change, so whoever has the keyboard comes first.
fn in_front(list: &[wins::Win], front: isize, monitor: isize) -> Option<isize> {
    let here = |w: &&wins::Win| w.monitor == monitor && !w.minimized;
    list.iter().filter(here).find(|w| w.hwnd == front).or_else(|| list.iter().find(here)).map(|w| w.hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_in_front_counts_whatever_the_list_says() {
        let win = |hwnd, monitor, minimized| wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 0, minimized, monitor };
        let list = [win(1, 1, true), win(2, 1, false), win(3, 1, false), win(4, 2, false)];
        assert_eq!(in_front(&list, 3, 1), Some(3), "switched to, though the list is still in the old order");
        assert_eq!(in_front(&list, 4, 1), Some(2), "in front on another screen");
        assert_eq!(in_front(&list, 0, 2), Some(4));
        assert_eq!(in_front(&list, 0, 3), None);
    }

    #[test]
    fn pc_alert_needs_a_free_pill() {
        let look = util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.floating_panels = false;
        let home = Panel::new(What::Home, 1, Rect::default());
        assert!(!free_pill(&st, None, [].into_iter()));
        assert!(!free_pill(&st, Some(&home), [1].into_iter()));
        assert!(free_pill(&st, Some(&home), [1, 2].into_iter()));
        st.cfg.bar.floating_panels = true;
        assert!(free_pill(&st, Some(&home), [1].into_iter()));
    }

    #[test]
    fn pc_checks_wait_for_a_running_job_but_never_for_a_failed_start() {
        assert_eq!(request_check(None, Scope::All, || false), None);
        let heat = request_check(None, Scope::Heat, || true);
        assert_eq!(heat, Some(Scope::Heat));
        let all = request_check(heat, Scope::All, || unreachable!());
        assert_eq!(all, Some(Scope::All));
        assert_eq!(request_check(all, Scope::Heat, || unreachable!()), all);
    }

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}

#[cfg(test)]
mod catch_tests {
    use super::*;
    #[test]
    fn a_second_click_is_one_that_is_soon_and_near() {
        let d = Duration::from_millis(500);
        assert!(second_click(Duration::from_millis(200), (100, 10), (103, 12), d));
        assert!(!second_click(Duration::from_millis(600), (100, 10), (100, 10), d));
        assert!(!second_click(Duration::from_millis(200), (100, 10), (120, 10), d));
    }
}
