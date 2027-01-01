//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::helper;
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{floats, in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::overlay::{grows_here, Hold};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::ui::g;
use crate::update::Answer;
use crate::views::{self, bar, topic};
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Maker, Phase};
use smooth_core::batteries::Device;
use smooth_core::blink::{Blinks, REST};
use smooth_core::color::Color;
use smooth_core::config::Screens;
use smooth_core::config::{
    Agents, AppsAs, AppsOn, Backing, Config, Corner, DiskShows, Edge, Glass, GpuShows, Hide, Island, MotionSpeed, MotionStyle, Scrolling, Showing, Shows, StartButton, Symbol, TellOn, Theme, Tile,
};
use smooth_core::edit::TextBox;
use smooth_core::i18n::{comma, pair, tr};
use smooth_core::jumps::{has_recent, Group};
use smooth_core::lyrics::{self, Song};
use smooth_core::pc_alerts::{Found, Scope};
use smooth_core::prayers;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::own_icon::{self, Choice};
use smooth_platform::spotify;
use smooth_platform::{audio, badges, keyboard, keys, media, net, notify, power, stats, taskbar, tray, util, vault, wins};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Milliseconds until the computer is measured again; `None` when nobody would see it. `looks`: how often it was since somebody could see it.
fn measure_every(on_bar: bool, opened: bool, game: bool, looks: u32) -> Option<u64> {
    match () {
        _ if !on_bar && !opened => None,
        // What is there may be old. The processor's load needs two looks.
        _ if looks == 0 => Some(0),
        _ if looks == 1 => Some(250),
        _ if opened => Some(1000),
        // A game needs the computer more than the bar does.
        _ if game => Some(5000),
        _ => Some(2000),
    }
}

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Through,
    /// The pointer rests at the top, over the place of the island.
    IslandCall,
    Asleep,
    Minute,
    Second,
    /// The next second on the clock of the bar.
    Clock,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    /// The pause was more than the gap between two songs.
    Song,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    /// The room for windows has changed.
    Rooms,
    /// The pointer has rested on the preview of a window.
    Peek,
    Tip,
    /// The pointer has rested on the music in the pill.
    Keys,
    /// The next line of the song.
    Line,
    /// Ask for the words of what has been playing for a moment.
    Lyrics,
    /// A shortcut has rested over another shortcut.
    StartGroup,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// Does a banner that was put away have to come back?
    Banner,
    /// What is being dragged hangs straight again.
    Level,
    /// A list has stopped, so readers of the screen can be told where everything is now.
    Rested,
    /// Icons that blinked may have stopped.
    Blinks,
    /// What was plugged in has had time to get its letter.
    Drives,
    Reveal,
    /// A finger has rested long enough to mean the right button.
    Hold,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Refreshed,
    /// Switch night light, once the clicks have stopped.
    Night,
    /// Refresh the shared list of wireless devices.
    Devices,
    Checks,
    Heat,
    Weather,
    Calendars,
    Github,
    Limits,
    Ai,
    PlaylistScroll,
    PlayerVolume,
    Agents,
    /// Has somebody else changed the settings file?
    Reread,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    /// The sliders for the place and the size of the bar are at rest.
    Settled,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// The Start menu of Windows is there although the key is ours.
    Start,
    /// Has a program done something about the click on its message?
    Answer,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// How often painting is tried again after it failed, with twice the time in between each time: a minute in all. After
/// that it waits for something that has everything painted.
const PAINT_AGAIN: u32 = 8;
/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How long the pill of an upright bar lies there for what has just begun.
const TOLD: Duration = Duration::from_millis(3500);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

const CONFIG: &str = "config.toml";
const FIRST_CHECKS: u64 = 3 * 60_000;
const HEAT: u64 = 15 * 60_000;
const PC_ALERTS: &str = "pc-alerts.json";
const TODOS: &str = "todos.json";
const OWN: &str = "events.json";
const STASH: &str = "stash.json";
const SCREEN: &str = "screen.json";
const HABITS: &str = "habits.json";

/// Where the agents of a program come from.
#[derive(Default)]
struct AgentsOf {
    /// When these were last written.
    at: Vec<Option<(u64, SystemTime)>>,
    /// The files that tell about the sessions of GitHub Copilot.
    files: Vec<PathBuf>,
    looked: Option<Instant>,
    /// They could be read before, so what is different is news.
    known: bool,
}

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub playlists: bool,
    pub panels: bool,
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub habits: bool,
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

/// Replace the pictures of the screens. Returns whether any of them changed.
fn replace_pictures(have: &mut HashMap<isize, Rc<Bitmap>>, new: Vec<(isize, os::image::Pixels)>) -> bool {
    let same = new.len() == have.len() && new.iter().all(|(id, p)| have.get(id).is_some_and(|b| (b.w, b.h) == (p.w, p.h) && b.bgra == p.bgra));
    if !same {
        *have = new.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
    }
    !same
}

/// About the batteries of wireless devices.
struct Devices {
    /// Whether Windows tells about those that come and go.
    watched: bool,
    /// One has come since they were read.
    fresh: bool,
    /// When to read them again.
    next: Instant,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub spotify: Sender<spotify::Cmd>,
    pub media: Sender<media::Cmd>,
    pub batteries: Sender<u64>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    /// The same for the numbers on the icons.
    pub badges: Option<Sender<notify::Cmd>>,
    pub keyboard: Option<Sender<keyboard::Ask>>,
    pub desks: Option<os::desks::Watch>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<Option<stats::Ask>>,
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
    monitors: Vec<util::Monitor>,
    pub shown: Shown,
    pub dirty: u32,
    /// How many times something of the network was switched on or off.
    pub switched: u32,
    /// Whether the audio thread keeps an eye on the microphones.
    microphones: bool,
    /// What the network thread keeps an eye on.
    watched: net::Watch,
    timers: Vec<(Tick, Instant)>,
    /// What to show if no other song follows.
    next_track: Option<media::Track>,
    pub unsaved: Unsaved,
    writer: store::Writer,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// The files with limits of one's own.
    sources: Vec<(String, Option<os::files::Watch>)>,
    agents: [AgentsOf; Maker::ALL.len()],
    /// The app whose message was clicked, and the window that was in front then.
    pub unanswered: Option<(String, isize)>,
    blinks: Blinks<(isize, u32)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Another program's file or text hangs on it, over our windows.
    pub dropping: bool,
    /// The list whose edge it is at.
    pub edge: Option<(isize, Slot)>,
    /// The window that is shown whole while pointing at its preview, or 0 for the desktop.
    pub peeked: Option<isize>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Where and when a click opened the panel.
    pub opened: Option<((i32, i32), Instant)>,
    /// The screen the windows to choose from were gathered for.
    pub switch_on: isize,
    /// The finger on a touch screen.
    pub finger: Option<crate::input::Touching>,
    /// Where it was last, and when. The pointer stays behind while a finger is used.
    pub touched: Option<((i32, i32), Instant)>,
    /// The window for which the keyboard on the screen was called.
    pub keyboard: Option<isize>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    /// The wheel where a whole swipe is one step.
    pub steps: smooth_core::wheel::Steps,
    /// The window the wheel went to last, and when.
    pub flipped: Option<(isize, Instant)>,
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
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    /// The window in use lies under the bar of this screen, from here to there.
    under: Vec<(isize, (i32, i32, i32, i32))>,
    /// The screen whose island was called down from the top.
    called_down: Option<isize>,
    /// Screens with a maximised window in front.
    maxed: Vec<isize>,
    /// The bar of this screen was called back from there, and somebody was at it at that moment.
    woken: Option<(isize, Instant)>,
    /// The last click that went through the bar: when and where.
    tapped: Option<(Instant, (i32, i32))>,
    /// Whether the button is still down from it.
    tapping: bool,
    /// Includes pins waiting for a disconnected screen.
    saved_panels: Vec<store::SavedPanel>,
    pub quiet_pins: Vec<u8>,
    pub panel_click: Option<(u8, (i32, i32), Instant)>,
    pub on_pin: Option<(isize, u8)>,
    pub popup: Option<crate::popup::Popup>,
    pub revealed: Option<isize>,
    pub game: bool,
    // Quiet timers in games even if VF9 Bar keeps its shortcuts.
    fullscreen_game: bool,
    /// Windows is in Xbox mode, which has no place for a taskbar.
    xbox: bool,
    /// The taskbar of Explorer that knows of us.
    explorer: isize,
    rooms: taskbar::Rooms,
    visible: bool,
    /// How often the computer was measured since the numbers came into view.
    looks: u32,
    /// When the minute last changed, by the clock here and by UTC. What was due by then has been told.
    minute: (i64, i64),
    /// The player whose sound moves the bars.
    listening: Option<String>,
    /// Whether the volume of single programs can be seen.
    mixing: bool,
    /// Songs whose words were asked for, `None` until there is an answer.
    songs: HashMap<String, Option<Vec<Song>>>,
    /// The song to ask for next.
    wish: String,
    /// Whether somebody can see the words.
    sings: bool,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// Until when the bar is quiet for prayer, and whether it paused something then.
    prayer_quiet: Option<(i64, bool)>,
    /// How many times in a row the screens could not be set up.
    failed: u32,
    /// How often in a row not everything could be painted.
    unpainted: u32,
    /// What the pill of an upright bar has said last, see `State::pill_news`.
    told: Option<String>,
    pub tray_click: Option<(usize, Instant)>,
    pub tray_hover: tray::Hover,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    /// The windows by when they were used, the last one first. Also those that are in no list right now, because they
    /// are on another virtual desktop.
    pub recent: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// The Start menu of Windows; see `start`.
    pub theirs: crate::start::Theirs,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// Where the sound went when it was last heard of.
    output: String,
    banner: smooth_core::banner::Banner,
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    /// One of our own events that was just written down, to scroll to.
    pub written: Option<usize>,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// When the settings file was written that we know.
    config_at: Option<SystemTime>,
    checking: Option<Scope>,
    checked: Option<Instant>,
    devices: Devices,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
}

const PANELS: &str = "panels.json";

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn written(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}
/// What a song is remembered by.
fn song_key(t: &media::Track) -> String {
    format!("{}\n{}", t.title, t.artist)
}

/// The names of the apps that share a program with others, for `tasks::match_window`.
fn shared(apps: &[os::apps::App]) -> Vec<&str> {
    apps.iter().map(|a| if a.shared { a.name.as_str() } else { "" }).collect()
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load_for_bar(&file(CONFIG));
        let config_at = written(&file(CONFIG));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        crate::typeface::choose(&gfx, &cfg.look.font);
        if !run.hands_off && !run.trial {
            os::own_icon::choose(cfg.look.logo);
        }
        let mut st = State::new(cfg, look);
        st.ai = crate::ai::Known::load();
        st.music.order = store::load(&file("playlist-order.json"));
        st.user = util::user_name();
        st.pc = store::load(&file(PC_ALERTS));
        st.todos = store::load(&file(TODOS));
        st.own = store::load(&file(OWN));
        st.stash = vault::load_stash(&file(STASH));
        st.stash.most = Some(st.cfg.feeds.remember);
        st.screen = store::load(&file(SCREEN));
        st.habits = store::load(&file(HABITS));
        st.contrast = util::contrast();
        st.battery = power::battery();
        st.remote = util::remote_session();
        st.basic_graphics = os::stats::basic_graphics();
        st.claude_ready = crate::claude::ready();
        st.autostart = crate::autostart::is_on();
        media::quiet(&st.cfg.pill.quiet);
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            spotify: spotify::start(link.post(Msg::Spotify)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            batteries: os::batteries::start(link.post(Msg::Batteries)),
            net: net::start(link.post(Msg::Net), link.post(|()| Msg::Device)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            badges: st.cfg.bar.badges.then(|| badges::start(link.post(Msg::Numbers))),
            keyboard: None,
            desks: None,
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let writer = {
            let link = link.clone();
            store::Writer::new(move |p| link.send(Msg::NotSaved(p.to_path_buf())))
        };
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
            monitors: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            switched: 0,
            microphones: false,
            watched: Default::default(),
            timers: vec![],
            next_track: None,
            unsaved: Unsaved::default(),
            writer,
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            sources: vec![],
            agents: Default::default(),
            unanswered: None,
            blinks: Default::default(),
            hover: None,
            edge: None,
            dropping: false,
            peeked: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            opened: None,
            switch_on: 0,
            finger: None,
            touched: None,
            keyboard: None,
            key_used: false,
            turned: 0,
            steps: Default::default(),
            flipped: None,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            parked: None,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            under: vec![],
            called_down: None,
            maxed: vec![],
            woken: None,
            tapped: None,
            tapping: false,
            saved_panels: vec![],
            quiet_pins: vec![],
            panel_click: None,
            on_pin: None,
            popup: None,
            revealed: None,
            game: false,
            fullscreen_game: false,
            xbox: false,
            explorer: taskbar::main_bar(),
            rooms: taskbar::Rooms::now(),
            visible: true,
            looks: 0,
            minute: (util::local_now(), util::now()),
            listening: None,
            mixing: false,
            songs: HashMap::new(),
            wish: String::new(),
            sings: false,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            prayer_quiet: None,
            failed: 0,
            unpainted: 0,
            told: None,
            tray_click: None,
            tray_hover: Default::default(),
            starting: vec![],
            switch_all: vec![],
            recent: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            theirs: Default::default(),
            bubble: Default::default(),
            output: String::new(),
            banner: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            written: None,
            apps_at: None,
            apps_again: vec![],
            config_at,
            checking: None,
            checked: None,
            devices: Devices { watched: false, fresh: false, next: Instant::now() },
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            quit: false,
        };
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        crate::clips::sweep(&a.st.stash);
        a.look();
        a.windows();
        if a.st.cfg.bar.restore_panels && !run.hands_off && !run.trial {
            a.saved_panels = store::load(&file(PANELS));
        }
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        if !a.st.work.is_empty() {
            // Restored pins must yield to a full-screen app before the first paint.
            a.work_areas();
            a.look_around();
        }
        // Everything else arrives while the bar is already there.
        a.banners();
        wins::watch(a.link.post(Msg::Windows));
        wins::watch_xbox(a.link.post(Msg::Xbox));
        os::privacy::watch(a.link.post(Msg::InUse));
        if a.st.cfg.alerts.downloads {
            os::downloads::watch(a.link.post(Msg::Downloaded));
        }
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        let link = a.link.clone();
        // To the very end.
        std::mem::forget(os::files::watch(&util::data_dir(), move || link.send(Msg::DataChanged)));
        a.watch_sources();
        a.refresh_apps();
        os::wallpaper::watch(a.link.post(|()| Msg::DesktopChanged));
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Ai, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.look_at_keyboard();
        a.look_for_drives();
        a.after(Tick::Checks, FIRST_CHECKS);
        a.arrived();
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

    fn window_under(&self, s: &Overlay) -> Option<(i32, i32, i32, i32)> {
        let id = s.m.id;
        let open = self.shown.panel.as_ref().is_some_and(|p| p.monitor == id) || self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
        let busy = open || !matches!(self.grab, crate::input::Grab::None) || self.woken.is_some_and(|w| w.0 == id);
        self.under.iter().find(|u| u.0 == id && !busy).map(|u| u.1)
    }
    /// Clicks that go through the bar are not ours, so nobody tells us about them. Two in a row call the bar back.
    fn look_through(&mut self) {
        let at = self.pointer();
        let (down, since) = util::main_button();
        let pressed = !std::mem::replace(&mut self.tapping, down) && (down || since);
        if self.tapped.is_some_and(|(t, _)| t.elapsed() > tray::double_click_time()) {
            self.tapped = None;
            for s in &mut self.screens {
                s.catch(&self.st, false);
            }
        }
        let Some(id) = self.screens.iter().find(|s| s.ghost_at(at).is_some()).map(|s| s.m.id) else { return };
        if !pressed {
            return;
        }
        let again = self.tapped.is_some_and(|(t, p)| t.elapsed() <= tray::double_click_time() && (p.0 - at.0).abs().max((p.1 - at.1).abs()) < 8);
        self.tapped = (!again).then(|| (Instant::now(), at));
        if again {
            self.wake(id);
        } else if let Some(s) = self.screens.iter_mut().find(|s| s.m.id == id) {
            // The second click stays with us, so it does not reach the window below and restore or move it.
            s.catch(&self.st, true);
        }
    }
    /// Keep the bar of this screen in front until nobody has been at it for a moment.
    fn wake(&mut self, id: isize) {
        self.woken = Some((id, Instant::now()));
        self.after(Tick::Asleep, 400);
    }
    fn settle(&mut self) -> Option<Instant> {
        if self.on_pin.is_some() && !matches!(self.grab, crate::input::Grab::Panel { .. }) && self.st.field.is_none() && self.focus.is_none() && !self.focus_tray && self.shown.menu.is_none() {
            self.leave_pin(true);
        }
        // Keep the window that owns capture until button-up, even across screens.
        if !self.st.work.is_empty() && !matches!(self.grab, crate::input::Grab::Panel { .. }) {
            self.screens.retain(|s| {
                if !s.bare || self.st.pinned.iter().any(|p| p.monitor == s.m.id) || [&self.shown.panel, &self.shown.menu, &self.shown.picker].into_iter().flatten().any(|p| p.monitor == s.m.id) {
                    return true;
                }
                self.st.work.remove(&s.m.id);
                false
            });
        }
        let start_on = self.shown.panel.as_ref().filter(|p| p.what == What::Start).map(|p| p.monitor);
        if std::mem::replace(&mut self.st.start_on, start_on) != start_on {
            self.dirty |= topic::APPS;
        }
        if self.dirty != 0 {
            if self.dirty & topic::TRAY != 0 {
                self.check_tray();
            }
            self.tell();
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
            if self.renew_tip() {
                self.refresh(topic::VIEW);
            }
        }
        if self.peeked.is_some_and(|h| !self.looks_at(h)) {
            self.end_peek();
        }
        let at = self.pointer();
        for n in 0..self.screens.len() {
            let news = self.news(self.screens[n].m.id, false);
            let window = self.window_under(&self.screens[n]);
            self.screens[n].yield_to(&self.st, self.motion, window, news, at);
        }
        if self.visible && self.screens.iter().any(|s| s.yields()) && !self.waiting(Tick::Through) {
            // Often while the pointer is there, or a quick double click would be missed.
            let there = self.screens.iter().any(|s| s.ghost_at(at).is_some());
            self.after(Tick::Through, if there { 15 } else { 120 });
        }
        let now = Instant::now();
        let mut next = self.popup_tick(now);
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        // Scrolling paints on its own, without a refresh.
        self.fetch();
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    /// The pill of an upright bar says in full what has just begun, before it goes on in short.
    fn tell(&mut self) {
        let news = self.st.cfg.bar.edge.upright().then(|| self.st.pill_news()).flatten();
        if news != self.told {
            self.st.told_until = news.is_some().then(|| Instant::now() + TOLD);
            self.told = news;
        }
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        let mut whole = dirty == topic::ALL;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            (failed, whole) = (false, true);
            for s in &mut self.screens {
                failed |= s.refresh(&self.st, self.motion, &self.shown, topic::ALL).is_err();
            }
        }
        if !failed {
            // Others may have been painted while the one that failed was not asked.
            if whole {
                self.unpainted = 0;
            }
        } else if self.unpainted < PAINT_AGAIN {
            // What has changed is forgotten by now, and a page may be half done, so everything starts over.
            self.after(Tick::Restyle, 250 << self.unpainted);
            self.unpainted += 1;
        }
        // A pin moved to a different screen now has a place there.
        for k in 0..self.st.pinned.len() {
            let p = &self.st.pinned[k];
            if p.hold != Hold::Free {
                continue;
            }
            if let Some((area, r)) = self.st.pin_no(&p.what).and_then(|no| {
                let s = self.screen(p.monitor)?;
                Some((crate::layout::panel_area(&self.st, s.ctx), s.surface(Slot::Pin(no))?.rect))
            }) {
                self.st.pinned[k].hold = Hold::Placed(area.remember(r));
                self.remember_panels();
            }
        }
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if let Some(i) = self.written.take().and_then(|k| self.st.agenda(self.st.day).iter().position(|e| e.4 == Some(k))) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal_event(cx, &what, i)
                });
            }
        }
        self.check_focus();
        self.song_covers();
        self.demand();
        self.aim();
        crate::uia::publish(self);
    }

    /// Load the pictures that were missing while painting.
    fn fetch(&mut self) {
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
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
    }

    /// Can one of these islands be seen on some screen? One that found no room there cannot. Next to a game it can, on
    /// another screen.
    pub(crate) fn shows(&self, which: impl Fn(Island) -> bool) -> bool {
        self.visible
            && self.screens.iter().any(|s| {
                s.side == Side::Here
                    && s.bar.iter().any(|(i, surface)| matches!(surface.what, What::Island(_)) && self.st.cfg.bar.parts(i).iter().any(|&part| which(part) && self.st.part_on(part, s.m.id)))
            })
    }
    pub(crate) fn settings_page(&self, page: Page) -> bool {
        let Some(p) = self.shown.panel.as_ref().filter(|_| self.visible) else { return false };
        let What::Settings(current) = p.what else { return false };
        if !views::settings::finding(&self.st) {
            return current == page;
        }
        // Only pages with results have a heading in the search list.
        self.screen(p.monitor).and_then(|s| s.surface(Slot::Sheet)).is_some_and(|s| s.page.settings_result(page))
    }
    fn about_heat(&self) -> bool {
        self.panels().any(|w| *w == What::Thermometer) || self.settings_page(Page::Islands) && (self.st.helper.installed || self.st.cfg.bar.zone(Island::Cpu).is_some())
    }
    fn meter_pace(&self) -> Option<u64> {
        if !self.visible {
            return None;
        }
        let opened = self.about_heat() || Island::ALL.iter().any(|i| i.meter() && self.widget(*i));
        measure_every(self.shows(Island::meter), opened, self.game, self.looks)
    }
    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        self.ai_demand();
        if self.playlists_open() && !self.st.music.watching && self.st.music.access == smooth_core::music::Access::Ready {
            self.start_playlists(false);
        } else if self.st.music.watching && !self.playlists_open() {
            self.stop_playlists();
        }
        if !self.music_card() {
            self.reset_player();
        }
        self.media_keys();
        if let Some(ms) = self.meter_pace() {
            if !self.waiting(Tick::Stats) {
                self.after(Tick::Stats, ms);
            }
        } else {
            self.cancel(Tick::Stats);
            if std::mem::take(&mut self.looks) > 0 {
                let _ = self.to.stats.send(None);
            }
        }
        if !(self.st.cfg.status.seconds && self.st.cfg.status.shows(Symbol::Clock) && self.shows(|i| i == Island::Status) || self.st.cfg.bar.floats_home() && self.screens.iter().any(|s| !s.tucked)) {
            self.cancel(Tick::Clock);
        } else if !self.waiting(Tick::Clock) {
            self.after(Tick::Clock, 0);
        }
        self.look_at_devices();
        self.watch();
        let mixing = self.panels().any(|w| match w {
            What::Quick(Quick::Sound) => true,
            What::Quick(Quick::Main) => self.st.mixer,
            What::Home => self.st.cfg.home.media && self.st.track.is_some(),
            What::Player => true,
            _ => false,
        });
        if mixing != std::mem::replace(&mut self.mixing, mixing) {
            let _ = self.to.audio.send(audio::Cmd::Watch(mixing));
        }
        let sings = self.sings();
        if sings && !self.sings {
            self.later(Tick::Line, 0);
        } else if let Some(ms) = self.next_line().filter(|_| sings) {
            self.later(Tick::Line, ms);
        } else {
            self.cancel(Tick::Line);
        }
        self.sings = sings;
        if self.st.cfg.bar.zone(Island::Desktops).is_none() && self.st.cfg.bar.scrolling != Scrolling::Desktops {
            self.to.desks = None;
        } else if self.to.desks.is_none() {
            self.to.desks = os::desks::watch(self.link.post(Msg::Desks));
        }
        // The second hand: a running timer, or a song that is being looked at.
        let card = self.music_card();
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64;
            let up = self.st.timer.as_ref().is_some_and(|t| t.counts_up());
            self.after(
                Tick::Second,
                if up {
                    1002 - ms
                } else if ms > 988 || left.is_zero() {
                    1
                } else {
                    ms + 2
                },
            );
        } else if (card || self.progress()) && playing {
            self.after(Tick::Second, 1000);
        }
        let light = self.tells_brightness();
        smooth_platform::indicator::replace(light, || self.link.post(Msg::Brightness));
        // When does what the pill shows run out?
        let now = Instant::now();
        let st = &self.st;
        let ends = [
            st.volume_until,
            st.keyboard_until,
            st.song_until,
            st.told_until,
            st.light.map(|l| l.1),
            st.hint.as_ref().map(|h| h.until),
            st.toast.as_ref().map(|t| t.until),
            st.code.as_ref().map(|c| c.until),
            st.shot.map(|s| s.until),
            st.gives_way(),
        ];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        // Also during a game: a screen that it covers shows no wave, and the others are still looked at. While the keys of
        // the music are there, the wave is only away for a moment.
        let wave = self.st.keys.is_some() || self.screens.iter().any(|s| s.has_wave());
        let dance = self.visible && playing && !self.motion.reduced && !self.st.saving() && wave;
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

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::StartGroup => self.arm_start_group(),
            Tick::Minute => {
                self.st.look_at_clock();
                // The clock may show seconds, so `now` says nothing about the last time we were here.
                let was = std::mem::replace(&mut self.minute, (self.st.now, self.st.utc));
                let was_day = was.0.div_euclid(86_400);
                self.st.reckon_prayers(false);
                self.remind(was);
                self.tell_pc_alert();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                if self.st.now.div_euclid(86_400) != was_day {
                    self.dirty |= topic::GITHUB;
                    if !self.st.cfg.feeds.github.is_empty() {
                        self.later(Tick::Github, 0);
                    }
                }
                self.power();
                self.look_at_keyboard();
                self.screen_time();
                self.expire_clips();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Clock => {
                self.st.look_at_clock();
                self.dirty |= topic::SECOND;
                // Right when the second changes, or the clock would now and then skip one.
                let into = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
                self.after(Tick::Clock, 1005 - into as u64);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.over()) {
                    self.timer_done();
                }
                let song = self.progress() || self.music_card();
                self.dirty |= topic::TIMER | if song { topic::MEDIA } else { 0 };
            }
            Tick::Checks => {
                if self.st.cfg.pc_alerts.system_checks() {
                    if self.pc_visible() {
                        self.check(Scope::All);
                        self.after(Tick::Checks, 24 * 60 * 60_000);
                        if self.st.cfg.pc_alerts.drives {
                            self.later(Tick::Heat, HEAT);
                        }
                    } else {
                        self.after(Tick::Checks, 60_000);
                    }
                }
            }
            Tick::Heat => {
                if self.st.cfg.pc_alerts.drives {
                    self.check(Scope::Heat);
                    self.after(Tick::Heat, HEAT);
                }
            }
            Tick::Through => self.look_through(),
            Tick::IslandCall => {
                if let Some(s) = self.screens.iter().find(|s| s.tucked && !self.st.full.contains(&s.m.id) && self.at_top(s)) {
                    self.called_down = Some(s.m.id);
                    self.aside();
                    self.after(Tick::Look, 400);
                }
            }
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
            Tick::Stats => {
                if self.meter_pace().is_none() {
                    return;
                }
                self.looks = self.looks.saturating_add(1);
                let top = self
                    .panels()
                    .filter_map(|w| match w {
                        What::Widget(Island::Memory) => Some(stats::By::Memory),
                        What::Widget(Island::Cpu) => Some(stats::By::Cpu),
                        What::Widget(Island::Gpu) => Some(stats::By::Gpu),
                        _ => None,
                    })
                    .max_by_key(|by| *by == stats::By::Gpu);
                let (disk, gpu) = (self.shows(|i| i == Island::Disk), self.shows(|i| i == Island::Gpu));
                let (cpu, disks, card) = (self.widget(Island::Cpu), self.widget(Island::Disk), self.widget(Island::Gpu));
                let full = self.st.cfg.bar.show_heat();
                let ask = stats::Ask {
                    sensors: cpu || self.about_heat() || full && self.shows(|i| i == Island::Cpu),
                    clock: cpu,
                    disk_heat: if disks && self.st.cfg.bar.temperatures {
                        Some(smooth_core::config::Bar::ALL_DRIVES.into())
                    } else if disk && full {
                        Some(self.st.cfg.bar.drive.clone())
                    } else {
                        None
                    },
                    disks: disks || disk,
                    disk_activity: disks || disk && self.st.cfg.bar.disk == DiskShows::Activity,
                    network: self.shows(|i| i == Island::Network) || self.widget(Island::Network),
                    adapter: self.st.cfg.bar.adapter.clone(),
                    gpu: card || gpu,
                    card: self.st.cfg.bar.card.clone(),
                    celsius: card || gpu && (self.st.cfg.bar.gpu == GpuShows::Temperature || full),
                    top: top.map(|by| (by, self.st.wins.iter().map(|w| w.pid).collect())),
                };
                let _ = self.to.stats.send(Some(ask));
            }
            Tick::Song => {
                let t = self.next_track.take();
                self.track(t);
            }
            Tick::Pill => {
                let now = Instant::now();
                // A card stays while it is pointed at.
                if let (Some(t), Some((_, Slot::Note, _))) = (&mut self.st.toast, self.hover) {
                    t.until = t.until.max(now + Duration::from_secs(1));
                }
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Banner => {
                if self.banner.missed() {
                    wins::let_banner();
                }
            }
            Tick::Level => self.level(),
            Tick::Rested => crate::uia::publish(self),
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
            Tick::Look => {
                // Win+Shift+Arrow moves a window to another screen without a word.
                let own = self.st.bars.len() > 1 && self.st.cfg.bar.apps_on != AppsOn::Everywhere;
                if own && self.st.wins.iter().any(|w| wins::monitor_of(w.hwnd) != w.monitor) {
                    self.windows();
                }
                self.look_around();
                // Explorer does not always say so when a strip is gone.
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
                if self.to.keyboard.is_some() {
                    // Over a program that runs as administrator no keys are heard.
                    self.look_at_keyboard();
                }
                self.after(Tick::Look, self.pause());
            }
            Tick::Cover => {
                if self.owns_main() {
                    taskbar::cover_again()
                }
            }
            Tick::Tip => self.show_tip(),
            Tick::Peek => self.peek_now(),
            Tick::Line => self.dirty |= topic::MEDIA,
            Tick::Lyrics => self.ask_lyrics(),
            // Nothing may change between press and release.
            Tick::Keys if !matches!(self.grab, crate::input::Grab::None) => self.after(Tick::Keys, 140),
            Tick::Keys => {
                if let Some((monitor, width)) = self.over_music() {
                    self.st.keys = Some(Keys { monitor, width, hold: false });
                    self.dirty |= topic::PILL;
                }
            }
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                // A window may have come into the corner by now.
                self.look_around();
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hold => self.finger_held(),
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
                    jobs::files(&self.link, q, self.st.cfg.search.everything);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Refreshed => {
                if self.st.net.scanning {
                    self.after(Tick::Refreshed, 200);
                } else {
                    self.st.refresh_wifi = false;
                    self.dirty |= topic::NET;
                }
            }
            Tick::Rescan => {
                let cmd = match self.panels().find(|w| matches!(w, What::Quick(_))) {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Night => {
                if let Some(on) = self.st.night {
                    os::night::switch(on);
                }
                self.st.night = os::night::get();
                self.dirty |= topic::POWER;
            }
            Tick::Devices => {
                if let Some(ms) = self.battery_pace() {
                    self.refresh_batteries();
                    let ms = if std::mem::take(&mut self.devices.fresh) { ms.min(15_000) } else { ms };
                    self.devices.next = Instant::now() + Duration::from_millis(ms);
                    self.look_at_devices();
                }
            }
            Tick::Weather => {
                if let Some(t) = self.st.cfg.weather.at() {
                    jobs::weather(&self.link, t, self.st.cfg.weather.air);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    // On the bar it is looked at all the time.
                    let minutes = if self.st.cfg.bar.zone(Island::Github).is_some() { 15 } else { 60 };
                    self.after(Tick::Github, minutes * 60_000);
                }
            }
            Tick::Ai => self.ai_tick(),
            Tick::PlayerVolume => self.reset_player(),
            Tick::PlaylistScroll => self.drag_playlist(true),
            Tick::Limits => {
                self.st.ai.request += 1;
                jobs::limits(&self.link, &self.st.cfg.ai, self.st.ai.request);
                let seen = self.widget(Island::Ai) || self.settings_page(Page::Ai) || self.shows(|i| i == Island::Ai);
                self.after(Tick::Limits, if seen { 60_000 } else { 600_000 });
            }
            Tick::Agents => {
                Maker::ALL.into_iter().for_each(|by| self.look_at_agents(by));
                if self.st.cfg.alerts.any_agents() {
                    self.after(Tick::Agents, self.pause());
                }
            }
            Tick::Update => {
                if self.st.cfg.general.updates {
                    if !self.st.update.busy() {
                        crate::update::look(&self.link);
                    }
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.stage == Stage::Ready => self.not_updated(tr("The setup did not go through").into()),
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Reread => self.reread(),
            Tick::Restyle => self.restyle(),
            // Everything is built anew for another size, which would pull a slider from under the pointer.
            Tick::Settled if matches!(self.grab, crate::input::Grab::Slide(..)) => self.after(Tick::Settled, 300),
            Tick::Settled => {
                if let Some(size) = self.st.size.take() {
                    self.set(|c| c.general.size = size);
                }
                self.reserve();
                self.look_around();
            }
            Tick::Display => self.rebuild(),
            // Not while Explorer still has a screen to go.
            Tick::Rooms if !taskbar::calm(Duration::from_millis(100)) => self.after(Tick::Rooms, 100),
            Tick::Rooms => self.rooms.follow(),
            Tick::Drives => self.look_for_drives(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_) | What::Widget(Island::Tray))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Start => self.replace_start(),
            Tick::Answer => {
                if let Some((id, _)) = self.unanswered.take().filter(|u| u.1 == wins::foreground()) {
                    self.bring_any(&id);
                }
            }
            Tick::Blinks => {
                if self.blinks.rest(Instant::now()) {
                    self.after(Tick::Blinks, REST.as_millis() as u64);
                }
                let blinks = &self.blinks;
                self.st.blinking.retain(|_, i| blinks.on(&(i.hwnd, i.uid)));
                self.dirty |= topic::APPS;
            }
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
                if !on && self.on_pin.is_some_and(|p| p.0 == h) {
                    self.leave_pin(false);
                }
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
                // SPI_SETWORKAREA
                if what == 0x2F {
                    self.work_areas();
                    if !self.run.trial {
                        self.later(Tick::Rooms, 200);
                    }
                }
                let dark = util::all_dark();
                if std::mem::replace(&mut self.st.all_dark, dark) != dark {
                    self.dirty |= topic::POWER;
                }
                let (look, contrast) = (util::system_look(), util::contrast());
                if (look, contrast) != (self.st.look, self.st.contrast) {
                    (self.st.look, self.st.contrast) = (look, contrast);
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.region();
                self.look_at_keyboard();
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Plugged => {
                self.after(Tick::Drives, 500);
                self.device_came(2000);
            }
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.device_came(3000);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.look_at_keyboard();
                self.dirty |= topic::CLOCK;
                if on {
                    self.after(Tick::Display, 1500);
                    self.after(Tick::Look, 0);
                    if self.st.cfg.alerts.any_agents() {
                        self.after(Tick::Agents, 0);
                    }
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Saver(bit, on) => {
                let was = self.st.saving_reason();
                self.st.saver = self.st.saver & !bit | if on { bit } else { 0 };
                self.saving_changed(was);
            }
            Ev::Plan => {
                let _ = self.to.power.send(power::Pick::Refresh);
            }
            Ev::Brightness(v) => {
                let was = self.st.bright.replace(v);
                smooth_platform::indicator::told(v, was.is_some_and(|b| b != v));
                // The slider in the panel follows.
                if self.panels().any(|w| matches!(w, What::Quick(_))) && !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    let _ = self.to.light.send(power::Cmd::Refresh);
                }
                if was.is_none() {
                    self.dirty |= topic::VIEW;
                }
            }
            Ev::Explorer => {
                // Each of our windows hears this, and also when the tray asks programs for their icons. Every strip that is
                // given back and asked for again moves maximised windows and the icons of the desktop.
                let now = taskbar::main_bar();
                if now != 0 && std::mem::replace(&mut self.explorer, now) != now {
                    smooth_platform::indicator::wake();
                    // A new taskbar knows nothing about the old one, nor about our strips.
                    if self.owns_main() {
                        taskbar::cover_again();
                    }
                    for s in &mut self.screens {
                        s.forget_strip();
                    }
                    self.reserve();
                }
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save_now();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, load, at, files, pictures, text) => self.dropped(h, load, at, files, pictures, text),
            Ev::Drag(h, load, at) => self.dragged(h, load, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        /// The title or the icon of a window is another one.
        const REDRAW: u32 = 6;
        const FLASH: u32 = 0x8006;
        const LANGUAGE: u32 = 8;
        if code == LANGUAGE {
            return self.look_at_keyboard();
        }
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&self.st.icon_of(&id, h), Poke::Hop(LEAP));
                    self.flashes(&id);
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            // Nothing of ours goes above what has just taken the whole screen: a game may lose it again over that.
            let full = wins::fullscreen(wins::foreground());
            for s in self.screens.iter().filter(|s| full != Some(s.m.id)) {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        // Some programs count in their title, many times a second. A window that is not known yet cannot wait: it may have
        // had no title until now.
        let only_words = code == REDRAW && self.st.owner.contains_key(&h);
        self.after(Tick::Windows, if only_words { 500 } else { 40 });
    }
    /// How long until the next look at something that does not say when it changes. While nobody can see the screen that
    /// is seldom, but not never.
    fn pause(&self) -> u64 {
        if self.visible {
            2000
        } else {
            30_000
        }
    }
    /// One has connected or left, or may have. See to it after `ms`.
    fn device_came(&mut self, ms: u64) {
        (self.devices.next, self.devices.fresh) = (Instant::now() + Duration::from_millis(ms), true);
        self.cancel(Tick::Devices);
        self.look_at_devices();
    }
    /// Watch for arrivals and departures only while a view or an alert needs levels.
    fn look_at_devices(&mut self) {
        let pace = self.battery_pace();
        let on = pace.is_some();
        if on != self.devices.watched {
            (self.devices.watched, self.devices.next) = (on, Instant::now());
            let _ = self.to.net.send(net::Cmd::WatchDevices(on));
        }
        if let Some(ms) = pace {
            self.at(Tick::Devices, self.devices.next.min(Instant::now() + Duration::from_millis(ms)));
        } else {
            self.cancel(Tick::Devices);
        }
    }
    /// See what is plugged in, if anybody wants to know.
    fn look_for_drives(&mut self) {
        if self.st.cfg.quick.drives {
            if self.st.drive_scan == FirstScan::Idle {
                self.st.drive_scan = FirstScan::Waiting;
            }
            jobs::drives(&self.link);
        }
    }
    /// See what the window in front is typed into with, if anybody can see the answer.
    pub fn look_at_keyboard(&mut self) {
        let on = self.st.cfg.status.keyboard != Shows::Never && self.st.cfg.status.names_keyboard(&keyboard::ids());
        let seen = on && self.visible && !self.game && self.owns_main();
        let two_ways = self.st.keyboard.layouts.iter().any(|l| smooth_core::keyboard::writes_two_ways(l.id));
        keys::LANGUAGE.store(seen as u8 + (seen && two_ways) as u8, Relaxed);
        if !on {
            if self.to.keyboard.take().is_some() {
                self.st.keyboard = Default::default();
                self.dirty |= topic::KEYBOARD;
            }
            return;
        }
        if seen {
            // Our menu has the keyboard only for a moment, and is about the window behind it.
            let window = if self.shown.menu.is_some() && self.before != 0 { self.before } else { wins::foreground() };
            self.ask_keyboard(keyboard::Ask::Look(window));
        }
    }
    fn ask_keyboard(&mut self, a: keyboard::Ask) {
        let to = self.to.keyboard.get_or_insert_with(|| keyboard::start(self.link.post(Msg::Keyboard)));
        let _ = to.send(a);
    }
    /// Let a window type with another layout.
    pub fn type_with(&mut self, window: isize, id: isize) {
        self.ask_keyboard(keyboard::Ask::Choose(window, id));
    }
    /// The next one for the window in front, or the one before.
    pub fn next_layout(&mut self, by: i32) {
        self.ask_keyboard(keyboard::Ask::Next(wins::foreground(), by));
    }
    fn typed_with(&mut self, now: keyboard::Now) {
        let was = std::mem::replace(&mut self.st.keyboard, now);
        let now = &self.st.keyboard;
        // Another window may well have another language. That is no news, only a change is.
        if self.st.cfg.status.keyboard_pill && was.id != 0 && was.id != now.id && was.window == now.window {
            let name = now.layout().map_or(String::new(), |l| l.name.clone());
            self.st.hush();
            self.st.keyboard_until = Some(Instant::now() + Duration::from_millis(1500));
            crate::uia::announce(self, &name);
        }
        if self.st.keyboard.refused {
            self.say(tr("Keyboard language"), tr("That did not work"));
        }
        self.dirty |= topic::KEYBOARD;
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
    /// Tell Windows where the icons of the windows are, so that they go there when they are minimised.
    fn aim(&self) {
        let ours = self.st.cfg.general.replace_taskbar && self.owns_main() && self.visible && !self.game;
        let at = |w: &wins::Win| {
            let monitor = if self.st.cfg.bar.selection != Screens::Main { w.monitor } else { self.st.main };
            let icon = self.screens.iter().find(|s| s.m.id == monitor)?.icon(self.st.owner.get(&w.hwnd)?)?;
            Some((w.hwnd, icon))
        };
        win::aim(self.st.wins.iter().filter(|_| ours).filter_map(at).collect());
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        // It was pressed, so at least it has to come back.
        let p = if self.st.cfg.bar.hop { p } else { Poke::Up };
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
        let front = wins::foreground();
        let h = wins::root_owner(front);
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        // A window can belong to another one and still have a place of its own in the list.
        let own = self.st.wins.iter().any(|w| w.hwnd == front);
        smooth_core::tasks::used(&mut self.recent, if own { front } else { h });
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            if let Some(id) = self.st.owner.get(&h) {
                self.st.blinking.remove(id);
            }
            self.dirty |= topic::APPS;
        }
        // The time goes to the browser, not to a profile that may be gone tomorrow.
        self.used.0 = self.st.owner.get(&h).map(|id| self.st.profile(id).map_or(id, |p| &p.app).clone()).unwrap_or_default();
    }

    fn track(&mut self, t: Option<media::Track>) {
        let st = &mut self.st;
        match t.as_ref().and_then(|t| t.cover.as_ref()) {
            Some(p) if st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, p)) => {}
            Some(p) => {
                let tint = smooth_core::color::accent(&p.rgba());
                st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
            }
            None => st.cover = None,
        }
        // Whoever points at the pill sees the song, and it is not to jump under the pointer.
        if let Some(d) = st.song_news(t.as_ref()).filter(|_| st.keys.is_none()) {
            st.song_until = Some(Instant::now() + d);
            for s in &self.screens {
                s.land(Island::Pill, self.motion);
            }
        }
        st.silent = t.as_ref().filter(|t| !t.playing).map(|_| st.silent.unwrap_or_else(Instant::now));
        let changed = st.track.as_ref().map(|t| &t.app) != t.as_ref().map(|t| &t.app);
        let queue = t.as_ref().is_some_and(|new| crate::views::playlists::from_spotify(&new.app) && st.track.as_ref().is_none_or(|old| changed || old.title != new.title || old.artist != new.artist));
        st.track = t;
        if let Some((until, paused)) = &mut self.prayer_quiet {
            *paused &= prayers::still_ours(*until, util::now(), st.track.as_ref().is_some_and(|t| t.playing));
        }
        if changed {
            self.reset_player();
        }
        if queue {
            self.refresh_queue();
        }
        self.dirty |= topic::MEDIA;
        self.lyrics();

        if self.st.track.is_none() && self.panel() == Some(&What::Player) {
            self.close(false);
        }
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                let spotify = |p: &media::Player| crate::views::playlists::from_spotify(&p.app);
                let gone = st.players.iter().any(spotify) && !players.iter().any(spotify);
                st.players = players;
                if gone {
                    self.refresh_queue();
                }
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                if st.between_songs(t.as_ref(), self.shown.panel.is_some() || st.keys.is_some() || st.pinned.iter().any(|p| matches!(p.what, What::Home | What::Player))) {
                    self.next_track = t;
                    self.after(Tick::Song, 350);
                } else {
                    self.cancel(Tick::Song);
                    self.track(t);
                }
            }
            Msg::Songs(key, found) => {
                if found.is_some() {
                    self.songs.insert(key, found);
                } else {
                    self.songs.remove(&key);
                    if self.st.music().is_some_and(|t| song_key(t) == key) {
                        // Not at once, or a server in trouble would hear from us all the time.
                        self.st.lyrics_failed = true;
                        self.dirty |= topic::MEDIA;
                        self.wish = key;
                        self.later(Tick::Lyrics, 60_000);
                    }
                }
                self.lyrics();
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
            Msg::Sound(mut s) => {
                let louder = s.stepped.take().and_then(|(exe, v)| Some((st.owner.get(&st.wins.iter().find(|w| w.exe == exe)?.hwnd)?.clone(), v)));
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    // Another pair of ears, not the first look at the sound.
                    let ears = (!st.sound.device.is_empty() && st.sound.device != s.device).then(|| s.devices.iter().find(|d| d.id == s.device)).flatten().cloned();
                    smooth_platform::indicator::volume_ends(s.volume <= 0.0 || s.volume >= 1.0);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if let Some(d) = ears {
                        self.announce(if d.headphones { g::HEADPHONES } else { g::SPEAKER }, &d.name);
                    }
                    // The first news only says how things are.
                    let there = std::mem::replace(&mut self.output, self.st.sound.device.clone());
                    if let Some(d) = self.st.sound.devices.iter().find(|d| !there.is_empty() && d.id != there && d.id == self.st.sound.device) {
                        let (glyph, name) = (if d.headphones { g::HEADPHONES } else { g::SPEAKER }, d.name.clone());
                        self.hint(glyph, &name, "");
                    }
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
                if louder.is_some() {
                    self.volume_shown();
                    self.st.louder = louder;
                }
            }
            // One connection is reported many times.
            Msg::Checked(scope, found) => self.checked(scope, &found),
            Msg::Helper(n) => self.helper(n),
            Msg::Batteries((wish, receiver)) => {
                st.batteries.answered = wish;
                st.batteries.receiver = receiver;
                self.combine_batteries();
            }
            Msg::Device => self.device_came(1500),
            Msg::Brightness(v) => {
                if self.tells_brightness() {
                    self.brightness_shown(v);
                }
            }
            Msg::Net(mut n) => {
                if n.switched != self.switched {
                    n.keep_switches(&st.net);
                }
                if n.online && !st.net.online && st.meters.sample(Island::Network, true) {
                    self.dirty |= topic::VIEW;
                }
                if st.net != n {
                    let changed = st.net.devices != n.devices;
                    st.net = n;
                    self.dirty |= topic::NET;
                    if changed {
                        self.combine_batteries();
                    }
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
            Msg::Xbox(on) => {
                if self.xbox != on {
                    self.xbox = on;
                    self.reserve();
                    self.look_around();
                }
            }
            // It may still be on its way when nobody wants to know any more.
            Msg::Keyboard(now) if self.to.keyboard.is_some() => self.typed_with(now),
            Msg::Keyboard(_) => {}
            Msg::Desks(d) => {
                self.st.desks = d;
                self.dirty |= topic::APPS;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::OwnIcon(Choice::Settings) => self.open(What::Settings(Page::General), None, None),
            Msg::OwnIcon(Choice::Menu(x, y)) => self.icon_menu(x, y),
            Msg::Tray(e) => self.tray(e),
            Msg::Numbers(n) => {
                st.numbers = n;
                self.dirty |= topic::APPS;
            }
            Msg::NotSaved(p) => self.not_saved(&p),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                self.replace_start();
                self.look_at_keyboard();
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Banner) => {
                self.to.notes(notify::Cmd::Look);
                if self.banner.shown(Instant::now()) {
                    wins::let_banner();
                }
                self.later(Tick::Banner, 2500);
            }
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if self.owns_main() {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                let was = views::bar::meters(st);
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                st.gpu.next(s.gpus.iter().map(|g| (g.id, g.load)), 60);
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                if st.stats.processor.source != s.processor.source {
                    self.dirty |= topic::VIEW;
                }
                for (meter, source) in [
                    (Island::Gpu, s.gpus_read.then_some(!s.gpus.is_empty())),
                    (Island::Disk, s.disks_read.then_some(!s.disks.is_empty())),
                    (Island::Network, s.network_present),
                    (Island::Memory, Some(s.mem_total > 0)),
                    (Island::Cpu, Some(s.cpu_read)),
                ] {
                    if source.is_some_and(|ok| st.meters.sample(meter, ok)) {
                        self.dirty |= topic::VIEW;
                    }
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top_read = true;
                    st.top = t;
                }
                // A curve always moves on, and a panel shows more than the bar.
                self.dirty |= if !st.pinned.is_empty() || matches!(self.shown.panel.as_ref().map(|p| &p.what), Some(What::Widget(_) | What::Joined(_))) {
                    topic::STATS
                } else {
                    views::bar::meters(st).iter().zip(&was).filter(|(now, was)| now != was).fold(views::bar::curves(st), |all, (m, _)| all | m.0)
                };
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Brought(all, text) => self.brought(all, text),
            Msg::Downloaded(d) => self.downloaded(d),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Unheard(id) => {
                self.unanswered = None;
                self.show(&id);
            }
            Msg::NotOpened(name) => self.say(tr("That did not work"), &name),
            Msg::Dropped(all, after) => self.pin_dropped(&all, after.as_deref()),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::StartPins(v) => {
                let v = v.unwrap_or_default();
                if v.is_empty() {
                    return self.say(tr("That did not work"), tr("Windows does not tell what is pinned there"));
                }
                let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
                let shared = shared(&st.apps);
                let ids: Vec<String> = v.iter().map(|p| smooth_core::tasks::mend_pin(&p.id, &v, &apps, &shared)).collect();
                // The pins of the bar, which Start shows until it has its own, are on the bar anyway.
                self.set(|c| {
                    let pins = c.bar.start_pins.get_or_insert_default();
                    ids.iter().for_each(|id| pins.set_pin(id, true));
                });
                self.say(tr("The pins are in Start now"), "");
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone = st.apps.iter().filter(|a| !v.iter().any(|b| b.id == a.id));
                // Before Windows knew a new app there was at best the icon of its window to be had. The first list
                // is no news, though: only what could not be found comes again.
                let first = st.apps.is_empty();
                let new = v.iter().filter(|a| !st.apps.iter().any(|b| b.id == a.id));
                let new = new.filter(|a| !first || matches!(st.icons.borrow().get(&a.id), Some(None)));
                let other: Vec<String> = gone.chain(new).map(|a| a.id.clone()).collect();
                if !other.is_empty() {
                    st.icons.borrow_mut().retain(|k, _| !other.contains(k));
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            // Whoever writes may not be done yet.
            Msg::DataChanged => self.after(Tick::Reread, 300),
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&pair(tr("That did not work"), name), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let bar = st.pins().contains(&id).then(|| st.pins().to_vec());
                if st.cfg.bar.start_pins.as_ref().is_some_and(|v| v.contains(&id)) || bar.is_some() {
                    self.set(|c| {
                        if let Some(start) = &mut c.bar.start_pins {
                            start.set_pin(&id, false);
                        }
                        if let Some(mut pins) = bar {
                            pins.retain(|p| *p != id);
                            c.bar.pins = Some(pins);
                        }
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
            Msg::Fonts(turn, fonts) => {
                if jobs::DOCUMENTS.counts(turn) {
                    st.fonts_pending = false;
                    st.fonts = fonts;
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Documents(turn, files) => {
                if jobs::DOCUMENTS.counts(turn) && self.shown.menu.is_some() && !files.is_empty() {
                    st.jumps.insert(0, Group { title: tr("Recent").into(), jumps: smooth_core::jumps::documents(files) });
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Reads(yes) => {
                st.reads = Some(yes);
                self.dirty |= topic::LISTS;
            }
            Msg::Words(found) => self.words(found),
            Msg::Weather(turn, _) if !jobs::WEATHER.counts(turn) => {}
            Msg::Towns(turn, _) | Msg::Here(turn, _) if !jobs::TOWNS.counts(turn) => {}
            Msg::Events(turn, _) if !jobs::CALENDARS.counts(turn) => {}
            Msg::Github(turn, _) if !jobs::GITHUB.counts(turn) => {}
            Msg::Weather(_, w) => match w {
                Some(w) => {
                    st.weather_failed = false;
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => {
                    st.weather_failed = true;
                    self.dirty |= topic::WEATHER;
                    self.later(Tick::Weather, 60_000);
                }
            },
            Msg::Here(_, Some((lat, lon))) => {
                let town = smooth_core::feeds::Town { name: tr("Where I am").into(), region: String::new(), country: String::new(), lat, lon };
                self.set(|c| c.settle(town));
            }
            Msg::Here(..) => self.say(tr("Windows does not tell where you are"), tr("Allow location access for desktop apps")),
            Msg::Towns(_, v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(_, v) => {
                st.calendars_read = true;
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(_, None) => {
                st.github_read = true;
                self.dirty |= topic::GITHUB;
            }
            Msg::Github(_, Some(v)) => {
                if !st.github_read || st.github != v {
                    st.github_read = true;
                    st.github = v;
                    self.dirty |= topic::GITHUB;
                }
            }
            Msg::Ai(s, r) => self.ai_answer(s, r),
            Msg::AiReset(r) => self.reset_used(r),
            Msg::Warmed(account, answered, looks) => self.warmed(account, answered, looks),
            Msg::Spotify(event) => self.spotify(event),
            Msg::SkippedCover(key) => {
                st.icons.borrow_mut().remove(&key);
                self.dirty |= topic::ICONS;
            }
            Msg::Limits(accounts, found, request) => {
                if request != st.ai.request {
                    return;
                }
                if st.found.codex_since != found.codex_since {
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                    let s = usage::Service::Codex;
                    if st.ai.plan("codex").is_some_and(|p| found.codex_since.is_some_and(|t| p.seen < t)) {
                        st.ai.readings.remove(&s);
                        self.after(Tick::Ai, 0);
                    }
                }
                let st = &mut self.st;
                if !st.limits_read || st.ai.files != accounts || st.found != found {
                    (st.ai.files, st.found) = (accounts, found);
                    st.limits_read = true;
                    st.ai.gather();
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            // Not at once, as many write in pieces.
            Msg::MoreLimits => self.after(Tick::Limits, 1000),
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(setup)) => self.update(&setup),
            Msg::Updated(Err(e)) => self.not_updated(e),
            Msg::Agents(by, now, files) => {
                if st.cfg.alerts.of(by) != Agents::Off {
                    self.agents[by as usize].files = files;
                    self.agents(by, now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                let other = replace_pictures(&mut st.desktops, small);
                let glass = replace_pictures(&mut self.walls, blurred);
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                if other {
                    self.dirty |= topic::WALL;
                }
            }
            Msg::DesktopChanged => self.wallpaper(),
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
                if id == crate::views::bar::START {
                    c.bar.start_button = StartButton::Picture;
                }
            }),
            Msg::ChosenTool(t, path) => self.set(move |c| *c.tools.slot(t) = path.clone()),
            Msg::Kept(Ok(())) => self.say(tr("The settings are saved"), ""),
            Msg::Kept(Err(e)) => self.say(tr("That did not work"), &e),
            Msg::Loaded(None) => self.say(tr("That did not work"), tr("This file does not hold settings of VF9 Bar")),
            Msg::Loaded(Some(new)) => {
                // Which programs start is not for a file to say that may come from somebody else.
                self.set(|c| {
                    let general = smooth_core::config::General { welcomed: c.general.welcomed, ..new.general.clone() };
                    *c = Config { general, tools: std::mem::take(&mut c.tools), ..*new };
                });
                self.say(tr("The settings are loaded"), "");
            }
            Msg::Picked(p) => self.picked(p),
            Msg::Drives(d) => {
                if st.meters.sample(Island::Disk, true) {
                    self.dirty |= topic::VIEW;
                }
                if self.st.drive_scan != FirstScan::Ready || self.st.drives != d {
                    self.st.drive_scan = FirstScan::Ready;
                    self.st.drives = d;
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Ejected(d, done) => {
                self.st.ejecting.retain(|n| *n != d.number);
                self.dirty |= topic::POWER;
                if done {
                    self.st.drives.retain(|x| x.number != d.number);
                    self.say(tr("Safe to remove"), &d.name());
                } else {
                    self.say(tr("Could not be ejected"), &tr("Something on {} may still be open").replace("{}", &d.name()));
                }
                self.after(Tick::Drives, 500);
            }
            Msg::Recycled(what) => self.say(tr("Moved to the Recycle Bin"), &what),
        }
    }

    // The desktop around.

    /// Regional choices can change while the bar is running.
    fn region(&mut self) {
        let zero = util::zero_digit(smooth_core::i18n::language_code()).unwrap_or(smooth_core::i18n::zero());
        let week = std::mem::replace(&mut self.st.week, util::first_day());
        let us = std::mem::replace(&mut self.st.us_measurements, util::us_measurements());
        if self.gfx.shared.set_locale(smooth_core::i18n::tag(), zero) || week != self.st.week || us != self.st.us_measurements {
            self.dirty |= topic::ALL;
        }
    }
    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let sys = self.st.look;
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&self.st.cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.region();
        self.st.rtl = smooth_core::i18n::rtl();
        let cfg = &self.st.cfg;
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            // The file can say any colour, also one that would be lost on dark glass.
            c => Color::parse(c).map(|c| if dark { smooth_core::color::readable(c) } else { c }),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm || self.st.saving() { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !self.st.moves(),
        };
        let round = cfg.bar.round_icons;
        self.st.colour(dark, accent);
        let dark = self.st.pal.dark;
        if (crate::icons::LIGHT.swap(!dark, Relaxed) == dark) | (crate::icons::ROUND.swap(round, Relaxed) != round) {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.tray_pictures();
    }
    /// Without transparency in Windows there is nothing to blur, and a contrast theme wants a plain background.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.contrast.is_some() || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && (!util::live_glass() || self.st.saving()))
    }
    pub fn dress(&self, s: &mut Overlay) {
        let wall = self.walls.get(&s.m.id).filter(|_| self.wallpaper_glass());
        let _ = s.restyle(&self.st, self.motion, self.solid(), wall);
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let glass = self.wallpaper_glass();
        // The accent colour needs the main screen only.
        let n = if glass || self.st.cfg.bar.zone(Island::Wallpaper).is_some() { self.screens.len() } else { 1 };
        let v = self.screens.iter().take(n).map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect();
        jobs::wallpaper(&self.link, v, glass);
    }

    /// The screens that get a bar. Notes on the way which ones there are to choose from.
    fn monitors(&mut self) -> Vec<util::Monitor> {
        let all = util::monitors();
        let displays = Display::list(&all, &util::monitor_names());
        if self.st.displays != displays {
            self.st.displays = displays;
            self.dirty = topic::ALL;
        }
        self.monitors = all.clone();
        match self.run.screens {
            0 => self.with_bar(&self.st.cfg).into_iter().map(|n| all[n].clone()).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn with_bar(&self, c: &Config) -> Vec<usize> {
        c.bar.bars(&self.st.displays.iter().map(|d| d.key.as_str()).collect::<Vec<_>>())
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        self.st.work.clear();
        // A game that changes the resolution brings us here while it has the screen.
        let full = wins::fullscreen(wins::foreground());
        for m in self.monitors() {
            let game = self.game && taken(full.as_slice(), m.id);
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m, full == Some(m.id), game)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = if self.st.cfg.bar.selection == Screens::Others { self.st.displays.first().map_or(0, |d| d.monitor) } else { self.st.monitor };
        self.st.bars = self.screens.iter().map(|s| s.m.id).collect();
        self.restore_panels();

        // The one that told may be gone.
        self.st.told_on = None;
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
        // Connecting remotely or replacing a display driver need not change the screen size.
        let was = self.st.saving_reason();
        self.st.remote = util::remote_session();
        self.st.basic_graphics = os::stats::basic_graphics();
        self.st.meters = Default::default();
        self.dirty |= topic::VIEW;
        self.saving_changed(was);
        let same = {
            let before = self.st.displays.clone();
            let old = std::mem::take(&mut self.monitors);
            let now = self.monitors();
            before == self.st.displays && old == self.monitors && now.iter().eq(self.screens.iter().filter(|s| !s.bare).map(|s| &s.m))
        };
        if same {
            self.work_areas();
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
        self.leave_pin(false);
        self.end_peek();
        (self.shown, self.hover, self.edge, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None, None);
        self.st.keys = None;
        if matches!(self.grab, crate::input::Grab::Panel { .. }) {
            win::capture(None);
            win::cursor(false, false);
        }
        self.panel_click = None;
        self.grab = crate::input::Grab::None;
        self.st.pin_drag = None;
        self.st.start_folder = None;
        self.cancel(Tick::StartGroup);
        self.st.tray_drag = None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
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

    /// The words that go with what is playing, as far as they are known. Who skips through a list wants none of them, so
    /// nobody is asked before a song has played for a moment.
    fn lyrics(&mut self) {
        let song = self.st.music().filter(|t| self.st.cfg.pill.lyrics && t.duration > 0.0);
        let found = song.and_then(|t| Some((self.songs.get(&song_key(t))?, t.duration)));
        let lines = found.and_then(|(all, length)| Some(lyrics::pick(all.as_ref()?, length).map_or_else(|| [].into(), |s| s.lines.clone())));
        let wish = song.filter(|t| found.is_none() && t.playing && !self.run.hands_off).map(song_key).unwrap_or_default();
        if wish != self.wish {
            self.st.lyrics_failed = false;
            self.cancel(Tick::Lyrics);
            if !wish.is_empty() {
                self.after(Tick::Lyrics, 1200);
            }
            self.wish = wish;
        }
        if lines != self.st.lyrics {
            self.st.lyrics = lines;
            self.dirty |= topic::MEDIA;
        }
    }
    /// Once for each song.
    fn ask_lyrics(&mut self) {
        let key = std::mem::take(&mut self.wish);
        let Some(t) = self.st.music().filter(|t| song_key(t) == key) else { return };
        let url = lyrics::address(&t.title, &t.artist, t.duration);
        self.st.lyrics_failed = false;
        self.dirty |= topic::MEDIA;
        if self.songs.len() > 200 {
            self.songs.clear();
        }
        self.songs.insert(key.clone(), if url.is_some() { None } else { Some(vec![]) });
        if let Some(url) = url {
            jobs::songs(&self.link, key, url);
        }
        self.lyrics();
    }
    /// Whether a panel with the music card is open.
    pub fn music_card(&self) -> bool {
        self.panels().any(|p| matches!(p, What::Home | What::Player))
    }
    fn sings(&self) -> bool {
        let read = self.music_card() && self.st.tab == Tab::Lyrics;
        let shown = self.sees_music() && crate::views::singing(&self.st);
        (read || shown) && self.st.music().is_some_and(|t| t.playing)
    }
    fn next_line(&self) -> Option<u64> {
        let now = self.st.music()?.now();
        let next = self.st.lyrics.as_ref()?.iter().find(|l| l.at > now)?;
        Some(((next.at - now) * 1000.0) as u64 + 5)
    }
    /// Can music be seen in the pill of some screen? Next to a game it can, on another one.
    fn sees_music(&self) -> bool {
        self.visible && self.screens.iter().any(|s| s.shows(Island::Pill) && self.st.pill(s.m.id) == Pill::Media)
    }
    /// Whether somebody can see in the pill how far the song is.
    fn progress(&self) -> bool {
        self.st.cfg.pill.progress && self.sees_music()
    }
    /// The screen where the pointer is on music in the pill, and how wide that is. On an upright bar the pill has more to
    /// say than there is room for, whatever it is.
    fn over_music(&self) -> Option<(isize, f32)> {
        let (win, slot @ Slot::Bar(Island::Pill), _) = self.hover? else { return None };
        let s = self.screens.iter().find(|s| s.input == win)?;
        let f = s.surface(slot).filter(|f| f.what == What::Island(Island::Pill))?;
        let what = self.st.pill(s.m.id);
        if s.edge.upright() {
            return matches!(what, Pill::Media | Pill::Timer | Pill::Next(..) | Pill::Prayer(..) | Pill::Agents).then(|| (s.m.id, bar::pill_width(&self.st, &self.gfx.shared, s.ctx)));
        }
        (keys_on_pill(&self.st.cfg) && what == Pill::Media).then_some((s.m.id, f.rect.w))
    }
    /// Its keys come when the pointer rests there, not when it passes by, and go with it.
    pub fn media_keys(&mut self) {
        match (self.over_music(), self.st.keys) {
            (Some(o), Some(k)) if o.0 == k.monitor => {}
            (None, None) => self.cancel(Tick::Keys),
            (_, Some(_)) => {
                self.st.keys = None;
                self.dirty |= topic::PILL;
            }
            (Some(_), None) if !self.waiting(Tick::Keys) => self.after(Tick::Keys, 140),
            _ => {}
        }
    }
    /// Show for a moment that something small has changed.
    pub fn hint(&mut self, glyph: char, what: &str, how: &'static str) {
        if self.st.cfg.pill.changes {
            self.st.hush();
            self.st.hint = Some(Hint { glyph, what: what.into(), how, until: Instant::now() + Duration::from_millis(1800) });
            self.dirty |= topic::PILL;
        }
    }
    /// Whether the pill shows the brightness, and not Windows. That needs a bar that can be seen: on the lock screen there is none.
    fn tells_brightness(&self) -> bool {
        self.st.cfg.pill.brightness && self.st.bright.is_some() && self.visible && !self.game && self.owns_main() && !self.screens.is_empty()
    }
    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    pub fn owns_main(&self) -> bool {
        !self.run.trial && self.st.cfg.bar.selection != Screens::Others
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = self.owns_main() && !self.game;
        let win_only = self.owns_main() && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        keys::THEIR_START.store(self.st.cfg.search.windows_start, Relaxed);
        let alt_tab = self.owns_main() && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::SAME_APP.store(alt_tab && self.st.cfg.switcher.same_app, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::SEARCH.store(g.search_key, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        let locks = self.st.cfg.pill.changes;
        keys::LOCKS.store(on && locks, Relaxed);
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips || locks) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let (first, replace) = (self.owns_main(), self.st.cfg.general.replace_taskbar);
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
            self.tray_hover.end();
            self.st.tray.clear();
            self.st.badges.clear();
            self.st.progress.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        // Nothing else tells that a window was maximised by its button. A hidden bar at the top or the right has to know it
        // too, to leave the window in front its buttons.
        let follow = |h: Hide| h == Hide::Covered || h == Hide::Always && matches!(c.bar.edge, Edge::Top | Edge::Right);
        wins::FOLLOW.store(c.bar.dim || c.bar.floats_home() || c.bar.backing == Backing::Filled || self.screens.iter().any(|s| !s.bare && follow(self.st.hide_on(s.m.id))), Relaxed);
        let on = c.bar.reserve_space && c.general.replace_taskbar && !self.run.trial && !self.xbox;
        for s in &mut self.screens {
            s.reserve(&self.st, !s.bare && on && self.st.hide_on(s.m.id) == Hide::Never);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            let search = &self.st.cfg.search;
            jobs::apps(&self.link, search.folders && search.apps_as == AppsAs::List);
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
        let shared = shared(&st.apps);
        st.own_icons = crate::icons::own(&apps, &st.shortcuts);
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps, &shared);
        let bar = st.cfg.bar.pins.as_deref().map(mend);
        let mut start = st.cfg.bar.start_pins.clone();
        if let Some(pins) = &mut start {
            pins.mend(|id| smooth_core::tasks::mend_pin(id, &st.shortcuts, &apps, &shared));
        }
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Pin what was dropped between the apps to that place.
    fn pin_dropped(&mut self, all: &[smooth_core::tasks::Shortcut], after: Option<&str>) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mut ids: Vec<String> = vec![];
        for id in all.iter().map(|s| smooth_core::tasks::stands_for(s, &apps, &shared)) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        smooth_core::tasks::put(&mut st.order, &ids, after);
        let pins = st.order.iter().filter(|o| ids.contains(o) || st.pins().contains(o)).cloned().collect();
        self.set(|c| {
            c.bar.pins = Some(pins);
            c.bar.hidden_apps.retain(|h| !ids.contains(h));
        });
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let (on_bar, in_switcher) = wins::all_desktops();
        let all = self.lister.list(on_bar || in_switcher);
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let pins = st.pins().to_vec();
        let mut owner = HashMap::new();
        for (w, _) in &all {
            let was = st.owner.get(&w.hwnd).map_or("", |o| o);
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            // The profiles of a browser stay apart, as soon as they say what they are.
            let mut profile = |app: &str| {
                if smooth_core::tasks::is_profile(&w.aumid, app) && !st.profiles.contains_key(&w.aumid) {
                    st.profiles.extend(wins::profile(w.hwnd, app).map(|p| (w.aumid.clone(), p)));
                }
                st.profiles.contains_key(&w.aumid)
            };
            let id = own.unwrap_or_else(|| {
                let app = match smooth_core::tasks::match_window(&w.aumid, &w.exe, &w.title, was, &apps, &shared) {
                    Some(i) if profile(apps[i].0) => &w.aumid,
                    Some(i) => apps[i].0,
                    // A pinned program that is not in the app list goes by its path.
                    None if !w.exe.is_empty() => &w.exe,
                    None => &w.aumid,
                };
                smooth_core::tasks::pinned_as(app, &pins, &st.shortcuts).to_string()
            });
            owner.insert(w.hwnd, id);
        }
        let left_out = smooth_core::tasks::left_out(all.iter().map(|(w, aside)| (owner[&w.hwnd].as_str(), *aside)));
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        let list: Vec<wins::Win> = all.into_iter().filter(|(w, aside)| smooth_core::tasks::shown(&owner[&w.hwnd], *aside, &st.cfg.bar.always_show)).map(|w| w.0).collect();
        // From here on the others do not exist.
        owner.retain(|h, _| list.iter().any(|w| w.hwnd == *h));
        st.away = list.iter().map(|w| w.hwnd).filter(|h| !on_bar && wins::elsewhere(*h)).collect();
        let pairs: Vec<(isize, String)> = list.iter().filter(|w| !st.away.contains(&w.hwnd)).map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let mut tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        if st.cfg.bar.recent > 0 {
            for t in smooth_core::tasks::opened(&tasks, &st.tasks) {
                st.closed.retain(|c| *c != t.id);
                st.closed.insert(0, t.id.clone());
            }
            let known = |id: &&str| st.apps.iter().any(|a| a.id == **id) && !st.cfg.bar.hidden_apps.iter().any(|h| h == *id);
            let lately = st.closed.iter().map(String::as_str).chain(st.screen.lately()).filter(known);
            tasks.extend(smooth_core::tasks::recent(&tasks, lately, st.cfg.bar.recent.into()));
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        if left_out != st.left_out {
            // The settings list them.
            st.left_out = left_out;
            self.dirty |= topic::VIEW;
        }
        st.attention.retain(|h| owner.contains_key(h));
        st.opened.retain(|h| owner.contains_key(h));
        // Older windows are at the back.
        let new: Vec<isize> = list.iter().rev().map(|w| w.hwnd).filter(|h| !st.opened.contains(h)).collect();
        st.opened.extend(new);
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.recent.retain(|h| wins::exists(*h));
        for h in self.switch_all.clone() {
            if !self.st.wins.iter().any(|w| w.hwnd == h) {
                self.unlist(h);
            }
        }
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        // Nor is there anything left when all apps have room on the bar again.
        if self.panel() == Some(&What::Widget(Island::Apps)) {
            let sh = &self.gfx.shared;
            if self.screens.iter().any(|s| s.m.id == self.st.monitor && !crate::layout::more_apps(&self.st, sh, s.ctx)) {
                self.close(!self.soft);
            }
        }
        if let Some(p) = &self.passing {
            // The question of Windows about an administrator belongs to what was started, and may wait minimized.
            let asks = |w: &&wins::Win| if w.minimized { wins::is_consent(w.hwnd) } else { !p.known.contains(&w.hwnd) };
            let h = self.st.wins.iter().find(asks).map(|w| w.hwnd);
            if let Some(h) = h {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        let behind = wins::behind_desktop();
        let scaled = wins::scaled();
        let mut under = vec![];
        if (self.st.cfg.bar.dim || self.st.cfg.bar.floats_home()) && self.st.wins.iter().any(|w| w.hwnd == front) {
            if let Some(q) = wins::bounds(front) {
                let isle = self.st.cfg.bar.floats_home();
                for s in self.screens.iter().filter(|s| !s.bare && (wins::reaches(front, s.m.id, s.area(&self.st)) || isle && wins::reaches(front, s.m.id, s.top_area(&self.st)))) {
                    under.push((s.m.id, (q.left, q.top, q.right, q.bottom)));
                }
            }
        }
        // Choosing a window on the bar must not take the bar away from under the pointer.
        if let Some((id, _)) = under.iter().find(|(id, _)| !self.under.iter().any(|o| o.0 == *id) && self.screen(*id).is_some_and(|s| self.pointer.is_some_and(|p| p.0 == s.input))) {
            self.wake(*id);
        }
        self.under = under;
        // Our own windows come to the front when the island is clicked; what was below still counts.
        if !self.screens.iter().any(|s| s.input == front || s.show == front) {
            let tuck = self.st.cfg.bar.floats_home() && self.st.cfg.bar.island_tuck && wins::maximized(front);
            self.maxed = tuck.then(|| wins::monitor_of(front)).into_iter().collect();
        }
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.hide_on(s.m.id) == Hide::Covered && in_sight(&self.st.wins, &behind).any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = in_sight(&self.st.wins, &behind).find(|w| w.monitor == s.m.id).map(|w| w.hwnd);
            if self.xbox
                || scaled.contains(&s.m.id)
                || [Some(front).filter(|h| !behind.contains(h)), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id) && !wins::lies_over(h, s.input))
            {
                covered.push(s.m.id);
            }
        }
        for s in &mut self.screens {
            // What is full screen has no bar next to it.
            let filled = self.st.cfg.bar.backing == Backing::Filled && !covered.contains(&s.m.id) && self.st.wins.iter().any(|w| !w.minimized && wins::fills(w.hwnd, s.m.id));
            if std::mem::replace(&mut s.filled, filled) != filled {
                self.dirty |= topic::VIEW;
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            let large = || wins::fullscreen(front).is_some() || scaled.contains(&wins::monitor_of(front));
            self.xbox || known && large() || wins::game_running()
        };
        let front_is_shell_overlay = self.fullscreen_game && !front_is_game && wins::shell_overlay(front);
        self.fullscreen_game = step_aside_game(true, self.fullscreen_game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        let game = self.st.cfg.games.step_aside && self.fullscreen_game;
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
        for s in &mut self.screens {
            let there = matches!(s.edge, Edge::Top | Edge::Right) && self.st.hide_on(s.m.id) != Hide::Never;
            let on = there && self.st.wins.iter().any(|w| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.corner()));
            s.spare(&self.st, on);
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
        let moved = std::mem::replace(&mut self.covered, covered) != self.covered;
        if self.game || changed || moved {
            self.leave_to_game();
        }
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && self.covered.contains(&p.monitor) && wins::fullscreen(front) == Some(p.monitor)) {
            self.dismiss_panel(false);
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        let full: Vec<isize> = self.screens.iter().map(|s| s.m.id).filter(|id| if self.game { taken(&self.covered, *id) } else { self.covered.contains(id) }).collect();
        if self.st.full != full {
            self.st.full = full;
            self.dirty |= topic::VIEW;
        }
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.st.full.contains(&id);
            if self.screens[n].keep_off(&self.st, full) {
                self.dirty |= topic::CLOCK;
            }
            let s = &self.screens[n];
            if s.bare {
                let called = [&self.shown.panel, &self.shown.menu, &self.shown.picker].into_iter().flatten().any(|p| p.monitor == id);
                let side = if full && !called { Side::Gone } else { Side::Panel };
                self.screens[n].step_aside(&self.st, self.motion, side, false, None);
                continue;
            }
            let away = full || self.st.hide_on(id) == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            // As the taskbar of Windows does, until somebody has looked.
            let called = away && !full && self.st.cfg.bar.on_alert && self.st.alerts(id) && !self.quiet();
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            // A called island leaves again once the pointer is elsewhere.
            if self.called_down == Some(id) {
                if self.on_island(&self.screens[n]) {
                    self.after(Tick::Look, 400);
                } else {
                    self.called_down = None;
                }
            }
            let s = &self.screens[n];
            // The island at the top comes and goes by itself.
            let isle = self.st.cfg.bar.floats_home();
            let own = isle
                && (self.shown.panel.as_ref().is_some_and(|p| p.monitor == id && crate::overlay::panel_owner(&self.st, &p.what) == Some(Island::Pill))
                    || self.st.pinned.iter().any(|p| p.monitor == id && crate::overlay::panel_owner(&self.st, &p.what) == Some(Island::Pill)));
            let tucked = isle
                && !island_on(Isle {
                    news: self.news(id, full) || shot,
                    open: own,
                    peeked: self.called_down == Some(id),
                    full,
                    away,
                    revealed: self.revealed == Some(id),
                    stays: self.st.cfg.bar.island_stays,
                    maximised: self.maxed.contains(&id),
                    tuck: self.st.cfg.bar.island_tuck,
                });
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: called || panel == Some(false) && !shot && !own || panel.is_none() && menu,
                middle: own
                    || panel == Some(true)
                    || !full && self.st.pinned.iter().any(|p| p.monitor == id)
                    || cargo
                    || s.card(&self.st).is_some()
                    || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: !isle && (pointed || shot || self.news(id, full)),
            });
            if s.side != side || s.tucked != tucked {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, tucked, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Is the pointer on the island at the top, or close below it?
    pub fn on_island(&self, s: &Overlay) -> bool {
        let (x, y) = self.pointer();
        let Some(r) = s.island(Island::Pill).filter(|_| self.st.cfg.bar.floats_home() && util::monitor_at(x, y) == s.m.id) else { return false };
        let (px, py) = s.desktop_point(x, y);
        px >= r.x - PEEK_REACH && px <= r.right() + PEEK_REACH && py <= r.bottom() + PEEK_REACH
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume and the brightness are,
    /// unless notifications are wanted there too.
    fn news(&self, monitor: isize, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now) || st.hint.as_ref().is_some_and(|h| h.until > now);
        let song = st.music().is_some() && st.song_until.is_some_and(|t| t > now);
        let typing = st.keyboard_until.is_some_and(|t| t > now);
        let level = [st.volume_until, st.light.map(|l| l.1)].into_iter().flatten().any(|t| t > now);
        let toast = st.toast_corner() == Corner::Off && st.toast.as_ref().is_some_and(|t| t.until > now);
        let told = st.tells(monitor) && (code || toast);
        level || (!full || st.cfg.alerts.over_full) && told || !full && (shot || song || typing)
    }
    /// Where the pointer is on the desktop, or where a finger was a moment ago. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        match self.touched {
            _ if self.run.hands_off => self.last,
            Some((at, when)) if when.elapsed() < crate::input::RESTS => at,
            _ => util::cursor(),
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.off_edge((x, y)))
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.along((x, y)))
    }
    /// Is the pointer at the very top, about where the island hangs?
    pub fn at_top(&self, s: &Overlay) -> bool {
        let (x, y) = self.pointer();
        let (l, t, r, _) = s.top_area(&self.st);
        !s.bare && util::monitor_at(x, y) == s.m.id && x >= l && x < r && ((y - t) as f32) <= (6.0 * s.scale).max(4.0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        !s.bare && self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0)) && !s.spares(self.pointer())
    }
    fn near(&self, s: &Overlay) -> bool {
        // The pill of an upright bar can be much deeper than the others.
        let on_it = s.edge.upright() && matches!(self.hover, Some((w, Slot::Bar(_), _)) if w == s.input);
        on_it || self.depth(s).is_some_and(|d| (d as f32) < (72.0 + self.st.cfg.bar.distance) * s.scale)
    }

    fn saving_changed(&mut self, was: Option<smooth_core::config::SavingReason>) {
        if self.st.saving_reason() != was {
            self.look();
            self.restyle();
            self.wallpaper();
        }
    }
    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            let was = self.st.saving_reason();
            self.st.battery = b;
            self.saving_changed(was);
            self.dirty |= topic::POWER;
        }
        if let (Some(was), Some(is)) = (before, b) {
            if was.plugged != is.plugged {
                let words = if is.plugged { tr("Charging") } else { tr("On battery") };
                self.announce(bar::battery_glyph(&is), &format!("{words}  {}", smooth_core::i18n::percent(is.percent)));
            }
        }
        power_source_changed(before, b)
    }
    /// The island says for a moment what has just changed.
    fn announce(&mut self, glyph: char, words: &str) {
        if self.st.cfg.bar.floats_home() {
            self.hint(glyph, words, "");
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

    fn work_areas(&mut self) {
        for s in self.screens.iter().filter(|s| s.bare) {
            let m = &s.m;
            let Some((l, t, r, b)) = taskbar::work_area(m.id) else { continue };
            let work = rect((l - m.x) as f32 / s.scale, (t - m.y) as f32 / s.scale, (r - l) as f32 / s.scale, (b - t) as f32 / s.scale);
            if self.st.work.insert(m.id, work) != Some(work) {
                self.dirty |= topic::VIEW;
            }
        }
    }

    /// Only the displays with bars have permanent windows.
    pub fn panel_screen(&mut self, id: isize) -> Option<usize> {
        if let Some(n) = self.screens.iter().position(|s| s.m.id == id) {
            return Some(n);
        }
        let m = self.monitors.iter().find(|m| m.id == id)?;
        let mut glass = Overlay::bare(&self.gfx, &self.st, m).ok()?;
        self.dress(&mut glass);
        crate::drop::accept(glass.input);
        self.st.work.insert(id, rect(0., 0., glass.ctx.w, glass.ctx.h));
        self.screens.push(glass);
        self.work_areas();
        if self.wallpaper_glass() {
            self.wallpaper();
        }
        Some(self.screens.len() - 1)
    }

    /// Rebuild directly from local identities. Opening each page would focus it and request fresh data.
    fn restore_panels(&mut self) {
        let old = std::mem::take(&mut self.st.pinned);
        for k in 0..self.saved_panels.len() {
            let Some((mut p, no)) = self.st.returning_panel(&self.saved_panels[k]) else { continue };
            let Some(n) = self.panel_screen(p.monitor) else { continue };
            let ctx = self.screens[n].ctx;
            if p.hold == Hold::Free {
                p.home(&self.st, &self.gfx.shared, ctx);
            }
            if !old.iter().any(|p| self.st.pin_no(&p.what) == Some(no)) && !self.quiet_pins.contains(&no) {
                self.quiet_pins.push(no);
            }
            self.st.pinned.push(p);
        }
    }

    pub fn quiet_pin(&self, what: &What) -> bool {
        self.st.pin_no(what).is_some_and(|no| self.quiet_pins.contains(&no))
    }

    pub fn remember_panels(&mut self) {
        let st = &self.st;
        // A new pin of the same kind replaces one waiting for a screen.
        self.saved_panels.retain(|p| !st.displays.iter().any(|d| d.key == p.screen && self.screens.iter().any(|s| s.m.id == d.monitor)) && st.pin(&st.saved_page(p.kind)).is_none());
        self.saved_panels.extend(st.pinned.iter().filter_map(|p| {
            let screen = st.displays.iter().find(|d| d.monitor == p.monitor)?.key.clone();
            let place = match p.hold {
                Hold::Placed(a) => Some(a),
                Hold::At(r) => Some(crate::layout::panel_area(st, self.screens.iter().find(|s| s.m.id == p.monitor)?.ctx).remember(r)),
                _ => None,
            };
            Some(store::SavedPanel { screen, kind: p.what.saved()?, place })
        }));
        self.quiet_pins.retain(|&no| st.pin_index(no).is_some());
        if !self.run.trial && !self.run.hands_off {
            self.unsaved.panels = true;
            self.after(Tick::Save, 300);
        }
    }

    pub(crate) fn visible_panels(&self) -> impl Iterator<Item = &Panel> {
        self.shown.panel.iter().chain(self.st.pinned.iter().filter(|p| !self.covered.contains(&p.monitor) && !(self.game && self.covered.is_empty()))).filter(|_| self.visible)
    }
    fn panels(&self) -> impl Iterator<Item = &What> {
        self.visible_panels().map(|p| &p.what)
    }
    pub(crate) fn widget(&self, i: Island) -> bool {
        self.visible_panels().filter(|p| i != Island::Ai || !self.quiet_pin(&p.what)).any(|p| match &p.what {
            What::Widget(k) => *k == i,
            What::Joined(k) => self.st.cfg.bar.parts(k).contains(&i) && self.st.part_on(i, p.monitor),
            _ => false,
        })
    }
    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.st.bars.contains(&m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        if matches!(self.grab, crate::input::Grab::Start { .. }) {
            win::capture(None);
            self.let_go();
        }
        if what != What::Start {
            self.st.start_folder = None;
        }
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // With the last external screen unplugged the tray still opens Settings.
        if self.st.bars.is_empty() && self.st.cfg.bar.selection == Screens::Others {
            let Some(id) = self.st.displays.first().map(|d| d.monitor) else { return };
            if self.panel_screen(id).is_none() {
                return;
            }
            self.st.monitor = id;
        }
        // An unplugged screen may still be named in a pending action.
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
            self.quiet_pins.retain(|&no| self.st.pin_no(&what) != Some(no));
            self.remember_panels();
            self.prepare(&what, monitor);
            self.dirty |= topic::VIEW;
            return;
        }
        self.leave_pin(false);
        let island = match &what {
            What::Widget(i) | What::Joined(i) => self.st.cfg.bar.glass(*i),
            What::Weather | What::Calendar => Island::Status,
            What::Quick(_) => crate::overlay::panel_owner(&self.st, &what).unwrap_or(Island::Status),
            What::Start if floats(&self.st, &what) => Island::Apps,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !floats(&self.st, &what) {
                return Some(s.island(island).unwrap_or_else(|| s.anchor(&self.st)));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let Some(bar) = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill))) else { return Some(s.anchor(&self.st)) };
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        let passing = stays_soft(self.st.cfg.bar.floats_home(), was, &what);
        self.park(&what);
        self.shown.panel = Some(Panel { hold: Default::default(), what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.cover();
        // Before the keyboard: a hidden window cannot have it.
        self.leave_to_game();
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.show_focus(None);
        self.set_field(None);
        if fresh {
            if what == What::Start {
                self.theirs.opened();
            }
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        // Choosing the page that is there already ends a search for a setting.
        if fresh || was || matches!(what, What::Settings(_)) {
            self.prepare(&what, monitor);
        }
        // A detached pin can be right above the island that would grow here.
        if let Some(ctx) = self.screen(monitor).map(|s| s.ctx) {
            if let Some(p) = self.shown.panel.as_mut().filter(|p| grows_here(&self.st, p).is_some()) {
                let taken = p.neighbours(&self.st, &self.gfx.shared, ctx);
                if !taken.is_empty() && p.expansion(&self.st, &self.gfx.shared, ctx, &taken).is_none() {
                    p.hold = Hold::Preview;
                }
            }
        }
        self.dirty |= topic::VIEW;
        if passing {
            self.soft = true;
            return;
        }
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screens.iter_mut().find(|s| s.m.id == monitor).map(Overlay::show_input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                } else if self.before == 0 {
                    // The click that opened it brought us forward already.
                    self.before = self.st.active;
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
        let mut panel = Panel::new(what, monitor, from);
        if matches!(panel.what, What::Joined(_) | What::Widget(_)) {
            self.prepare(&panel.what, monitor);
            panel.hold = Hold::Preview;
        }
        self.park(&panel.what);
        self.shown.panel = Some(panel);
        if matches!(self.panel(), Some(What::Home | What::Player)) {
            self.look_for_playlists();
        }
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Say which of the tiles are being looked at. Nobody reads anything for the others.
    fn watch(&mut self) {
        let panel = self.panels().find(|w| matches!(w, What::Quick(_)));
        let main = matches!(panel, Some(What::Quick(Quick::Main)));
        let has = |t| main && self.st.cfg.quick.tiles.contains(&t);
        let microphones = has(Tile::Microphones);
        let net = net::Watch { hotspot: has(Tile::Hotspot), vpn: has(Tile::Vpn) || matches!(panel, Some(What::Quick(Quick::Vpn))) };
        if std::mem::replace(&mut self.microphones, microphones) != microphones {
            let _ = self.to.audio.send(audio::Cmd::WatchMicrophones(microphones));
        }
        if std::mem::replace(&mut self.watched, net) != net {
            let _ = self.to.net.send(net::Cmd::Watch(net));
        }
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What, monitor: isize) {
        if *w == What::Settings(Page::Islands) {
            self.st.meters = Default::default();
        }
        if matches!(w, What::Widget(Island::Batteries) | What::Quick(Quick::Bluetooth | Quick::Main) | What::Settings(Page::Islands)) {
            self.devices.next = Instant::now();
        }
        if *w == What::Home && self.st.pc.list().next().is_some() && self.checked.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
            self.later(Tick::Checks, 0);
        }
        if matches!(w, What::Quick(_)) {
            self.st.mixer = false;
        }
        if self.st.reads.is_none() && matches!(w, What::Clips | What::Shot | What::Home) {
            jobs::reads(&self.link);
        }
        if matches!(w, What::Quick(Quick::Main | Quick::Tray) | What::Widget(Island::Tray)) {
            tray::ask_again();
        }
        if matches!(w, What::Home | What::Player) {
            self.look_for_playlists();
        }
        match w {
            What::Start => {
                self.st.start_folder = None;
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.st.can_hibernate = util::session::can_hibernate();
                self.st.open_folders.clear();
                self.st.user_picture = util::account_picture();
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home | What::Calendar => {
                // Without the music card there would be no button to leave them.
                if !self.st.cfg.home.media && self.st.tab == Tab::Lyrics {
                    self.st.tab = Tab::Stash;
                }
                self.st.day = self.st.today();
                self.st.unfolded = None;
                self.st.look_at_clock();
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        self.look_for_drives();
                        self.st.all_dark = util::all_dark();
                        // Until it is written down, our own change is the newer one.
                        if !self.waiting(Tick::Night) {
                            self.st.night = os::night::get();
                        }
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Weather => self.st.forecast = 0,
            What::Joined(i) => {
                let parts = self.st.parts_on(*i, monitor);
                if parts.contains(&Island::Batteries) {
                    self.devices.next = Instant::now();
                }
                let (stats, ai, screen) = (parts.iter().any(|i| i.meter()), parts.contains(&Island::Ai), parts.contains(&Island::ScreenTime));
                if stats {
                    self.later(Tick::Stats, 0);
                }
                if ai {
                    self.after(Tick::Limits, 0);
                }
                if screen {
                    self.screen_time();
                }
            }
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(i) if i.meter() => {
                if !self.st.pinned.iter().any(|p| matches!(p.what, What::Widget(_))) {
                    self.st.top.clear();
                    self.st.top_read = false;
                }
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                self.st.helper.installed = os::sensors::installed();
                self.st.drafts.remove(&Field::Find);
                let c = &self.st.cfg;
                let (hours, times) = crate::views::settings::warm_words(&c.ai);
                for (f, t) in [
                    (Field::WarmHours, &hours),
                    (Field::WarmTimes, &times),
                    (Field::AntigravityPlan, &c.ai.antigravity_plan),
                    (Field::Name, &c.general.name),
                    (Field::Words, &c.pill.words),
                    (Field::Engine, &c.search.own),
                    (Field::Github, &c.feeds.github),
                ] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::autostart::is_on();
                self.st.claude_ready = crate::claude::ready();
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
    /// Close what is open. `back`: return the keyboard to whoever had it. The settings stay: only their X ends them
    /// (`dismiss_panel`), everything else just takes the keyboard from them.
    pub fn close(&mut self, back: bool) {
        if matches!(self.panel(), Some(What::Settings(_))) {
            self.end_peek();
            self.clear_tray_menu();
            self.close_menu();
            self.shown.tip = None;
            self.commit_field();
            self.set_field(None);
            self.show_focus(None);
            if back {
                self.hand_back();
            }
            self.before = 0;
            self.dirty |= topic::VIEW;
            return;
        }
        self.dismiss_panel(back);
        if self.shown.panel.is_none() {
            if let Some(p) = self.parked.take().filter(|p| self.screen(p.monitor).is_some()) {
                self.shown.panel = Some(p);
                self.cover();
                self.dirty |= topic::VIEW;
            }
        }
    }
    /// Close it for good, the settings too.
    pub fn dismiss_panel(&mut self, back: bool) {
        self.end_peek();
        if matches!(self.grab, crate::input::Grab::Start { .. }) {
            win::capture(None);
            self.let_go();
        }
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else {
            self.leave_pin(back);
            return;
        };
        if std::mem::take(&mut self.soft) {
            self.dirty |= topic::VIEW;
            return;
        }
        self.cover();
        if p.what == What::Thermometer && !self.st.helper.stage.busy() {
            self.st.helper.stage = Stage::Rest;
        }
        match p.what {
            What::Switcher => self.clear_switch(),
            What::Start => self.theirs.closed(),
            _ => {}
        }
        self.commit_field();
        self.set_field(None);
        self.st.start_folder = None;
        if self.st.pin(&What::Quick(Quick::Wifi)).is_none() {
            self.forget_password();
        }
        self.st.only = None;
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
            // Now they know what asks, and the pill can tell them about messages from the start.
            self.request_notes();
        }
        self.show_focus(None);
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        if back {
            self.hand_back();
        }
        self.before = 0;
        self.leave_to_game();
    }
    /// While the switcher is open a click anywhere is about it, on every screen. It has no focus to lose that would tell of
    /// a click beside it.
    fn cover(&mut self) {
        let on = self.panel() == Some(&What::Switcher);
        for s in &mut self.screens {
            s.cover(&self.st, on && !s.bare);
        }
    }
    /// On the screen of a game nothing of ours takes clicks, unless it was called there. The bar on another screen
    /// still does: a click that went through it would hit whatever is behind, and take the game's screen for nothing.
    fn leave_to_game(&mut self) {
        for s in &mut self.screens {
            let called = !self.soft && self.shown.panel.as_ref().is_some_and(|p| p.monitor == s.m.id);
            s.vanish(self.game && !called && taken(&self.covered, s.m.id));
        }
    }
    /// Pin what is open, or close what was pinned.
    pub fn pin_panel(&mut self, slot: Slot) {
        if let Slot::Pin(no) = slot {
            if let Some(k) = self.st.pin_index(no) {
                self.unpin(k);
            }
        } else if let Some(mut p) = self.shown.panel.take_if(|p| self.st.pin_no(&p.what).is_some()) {
            let grows = grows_here(&self.st, &p).map(Slot::Bar);
            let place =
                |s: &Overlay| Some(if let Some(i) = grows { Hold::Island(s.surface(i)?.rect) } else { Hold::Placed(crate::layout::panel_area(&self.st, s.ctx).remember(s.surface(Slot::Pop)?.rect)) });
            p.hold = self.screen(p.monitor).and_then(place).unwrap_or_default();
            self.commit_field();
            self.set_field(None);
            self.focus = None;
            self.soft = false;
            self.cancel(Tick::Unhover);
            self.st.pinned.push(p);
            self.dirty |= topic::VIEW;
            self.remember_panels();
            self.hand_back();
            self.cover();
            self.leave_to_game();
        }
    }
    pub fn unpin(&mut self, k: usize) {
        self.leave_pin(true);
        match self.st.pinned.remove(k).what {
            What::Quick(Quick::Wifi) => self.forget_password(),
            What::Thermometer if !self.st.helper.stage.busy() => self.st.helper.stage = Stage::Rest,
            _ => {}
        }
        self.remember_panels();
        self.shown.tip = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
    }
    /// The user left a field or a focused control in a pinned panel.
    pub fn leave_pin(&mut self, back: bool) {
        if self.on_pin.take().is_some() {
            self.commit_field();
            self.set_field(None);
            self.focus = None;
            if back {
                self.hand_back();
            }
        }
    }
    fn hand_back(&mut self) {
        let mine = wins::foreground();
        if self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd) && !wins::elsewhere(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        (self.st.wifi_ask, self.st.wifi_open, self.st.wifi_forget) = (None, None, None);
        self.st.wifi_show = false;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.show_focus(None);
            self.dirty |= topic::VIEW;
        }
    }
    /// Close the menu when nothing comes after it that would have the keyboard.
    pub fn leave_menu(&mut self) {
        self.close_menu();
        // An open panel goes on using it. One that opened by itself never had it.
        if self.on_pin.is_none() && (self.shown.panel.is_none() || self.soft) {
            self.hand_back();
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        // What was asked for another menu does not belong into this one.
        jobs::DOCUMENTS.next();
        if let What::Menu(Menu::App(id) | Menu::One(id, _)) = &what {
            self.st.jumps = if self.st.cfg.bar.jumps { smooth_platform::jumps::read(id) } else { vec![] };
            if self.st.cfg.bar.jumps && !has_recent(&self.st.jumps) && self.st.app(id).is_some() && smooth_platform::apps::opens_files(id) {
                jobs::documents(&self.link, id.clone());
            }
        }
        if let What::Menu(Menu::App(id) | Menu::One(id, _)) = &what {
            self.st.in_tray = self.windows_behind(id).is_empty() && self.icon_behind(id).is_some();
        }
        if what == What::Menu(Menu::Fonts) {
            self.st.fonts_pending = self.st.fonts.is_empty();
            jobs::fonts(&self.link, self.gfx.shared.families());
        }
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.show_focus(None);
        match what {
            What::Menu(Menu::Power) => self.st.can_hibernate = util::session::can_hibernate(),
            What::Menu(Menu::Adapter) => self.st.adapters = stats::adapters(),
            _ => {}
        }
        self.shown.menu = Some(Panel { hold: Default::default(), what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screens.iter_mut().find(|s| s.m.id == monitor).map(Overlay::show_input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                } else if self.before == 0 {
                    // The click that opened it brought us forward already.
                    self.before = self.st.active;
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    pub fn request_notes(&self) {
        if self.st.cfg.home.notifications {
            notify::request_access();
        }
    }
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
                if !new.is_empty() {
                    self.banner.told(Instant::now());
                }
                // Even from an app that is muted. The banner may be a moment behind.
                if self.st.notes.iter().any(|n| n.asks && new.contains(&n.id)) && !wins::let_banner() {
                    self.banner.asked(Instant::now());
                }
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.mutes(n)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.banners();
        self.dirty |= topic::NOTES;
    }
    /// What we show needs no banner of Windows. While we may not read it, there is only the banner.
    fn banners(&self) {
        let off = self.st.cfg.hides_banners() && !self.st.notes_denied && !self.run.trial && !self.run.hands_off;
        if wins::NO_BANNERS.swap(off, Relaxed) && !off {
            wins::let_banner();
        }
    }
    /// Do others see the screen? Asked when there is something to tell, so nobody has to watch for it.
    fn shared(&self) -> bool {
        self.st.cfg.alerts.quiet_shared && os::privacy::shared()
    }
    pub fn quiet(&self) -> bool {
        self.prayer_quiet.is_some() || self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none()) || self.shared()
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        if again && n.tray.is_some() && self.st.toast.as_ref().is_some_and(|t| self.st.same_message(&n, &t.note)) {
            // Windows was faster, but only the program itself says who wants to know about a click.
            self.st.toast.as_mut().unwrap().note.tray = n.tray.clone();
        }
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // Agents are told about by `agents`, which knows the thread. OpenCode has more to say than it writes down.
        if [Maker::T3, Maker::Copilot].iter().any(|m| self.st.cfg.alerts.of(*m) != Agents::Off && self.st.app_by(*m).is_some_and(|a| a.id == self.st.sender(&n))) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                if self.shared() {
                    return;
                }
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.st.told_on = self.teller();
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.st.told_on = self.teller();
            self.dirty |= topic::NOTES;
        }
    }
    /// Whoever only flashes says nothing, but can be named.
    fn flashes(&mut self, id: &str) {
        let told = self.st.toast.as_ref().is_some_and(|t| self.st.sender(&t.note) == id);
        let alerts = &self.st.cfg.alerts;
        if alerts.flashing && !told && !alerts.muted.iter().chain(&alerts.no_flash).any(|m| m == id) {
            let app = self.st.app_name(id);
            let body = tr("Wants your attention").into();
            self.toast(notify::Note { id: 0, app: app.clone(), aumid: id.into(), title: app, body, at: util::now(), face: None, click: None, source: None, tray: None, asks: false });
            if let Some(t) = self.st.toast.as_mut().filter(|t| t.note.aumid == id) {
                t.to = To::Flash;
            }
        }
    }
    /// An icon in the notification area went blank. Some messengers let it blink when somebody writes.
    fn blank(&mut self, i: tray::Icon) {
        self.after(Tick::Blinks, REST.as_millis() as u64);
        if !self.blinks.blank((i.hwnd, i.uid), Instant::now()) {
            return;
        }
        let id = self.app_behind(&i);
        if id.is_empty() || self.st.owner.get(&self.st.active) == Some(&id) {
            return;
        }
        self.poke(&id, Poke::Hop(LEAP));
        self.flashes(&id);
        self.st.blinking.insert(id, i);
        self.dirty |= topic::APPS;
    }
    fn app_behind(&self, i: &tray::Icon) -> String {
        self.st.app_of(util::process_path(tray::owner_pid(i)).unwrap_or_default())
    }
    /// The icon an app has in the notification area, unless it has several.
    pub fn icon_behind(&self, id: &str) -> Option<tray::Icon> {
        let mut all = self.st.tray.iter().filter(|i| i.available() && self.app_behind(i) == id);
        all.next().filter(|_| all.next().is_none()).cloned()
    }
    /// The screen that tells about what has just come; none if all of them do.
    fn teller(&self) -> Option<isize> {
        let on = match self.st.cfg.alerts.screen {
            TellOn::All => return None,
            TellOn::Main => self.st.main,
            TellOn::Used => {
                // What is in front may be the desktop, which is on all of them.
                let front = wins::foreground();
                let window = self.st.wins.iter().any(|w| w.hwnd == front) || self.screens.iter().any(|s| s.input == front);
                let at = self.pointer();
                if window {
                    wins::monitor_of(front)
                } else {
                    util::monitor_at(at.0, at.1)
                }
            }
        };
        self.st.bars.contains(&on).then_some(on)
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note {
            id: 0,
            app: smooth_core::APP.into(),
            aumid: String::new(),
            title: title.into(),
            body: body.into(),
            at: util::now(),
            face: None,
            click: None,
            source: None,
            tray: None,
            asks: false,
        };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        self.st.told_on = self.teller();
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panels().any(|w| matches!(w, What::Quick(Quick::Main) | What::Widget(Island::Tray)))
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
        self.make_way(0);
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
        self.make_way(0);
    }
    /// What a tray icon opens may lie where the bar is, and not all of it stays on top by itself. The bar goes below it, but
    /// not below a window that is there to stay.
    fn make_way(&mut self, front: isize) {
        let menu = self.tray_menu.as_ref().filter(|m| m.focus == MenuFocus::App && !wins::stays(front));
        for s in &mut self.screens {
            s.make_way(if menu.is_some_and(|m| m.input == s.input) { front } else { 0 });
        }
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
                self.make_way(front);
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

    /// Programs draw them for the taskbar of Windows, sometimes only in black or only in white.
    fn tray_pictures(&self) {
        let mut icons = self.st.icons.borrow_mut();
        icons.retain(|k, _| !k.starts_with("tray:"));
        for (i, t) in self.st.tray.iter().enumerate() {
            let b = t.image.as_ref().map(|p| {
                let lit = if self.st.pal.dark { os::image::for_dark(p) } else { os::image::for_light(p) };
                Bitmap::new(p.w, p.h, lit.map_or_else(|| p.bgra.clone(), |l| l.bgra))
            });
            icons.insert(format!("tray:{i}"), b);
        }
    }
    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(mut v) => {
                // Without words of its own, an icon goes by the name of its program.
                for i in v.iter_mut().filter(|i| i.available() && i.tip.trim().is_empty()) {
                    i.tip = self.st.app_name(&self.app_behind(i));
                }
                let blank = |i: &tray::Icon| i.image.as_ref().is_some_and(|p| p.bgra.iter().all(|b| *b == 0));
                let seen = |i: &tray::Icon| self.st.tray.iter().any(|o| (o.hwnd, o.uid) == (i.hwnd, i.uid) && !blank(o));
                let gone: Vec<_> = v.iter().filter(|i| i.available() && blank(i) && seen(i)).cloned().collect();
                self.st.tray = v;
                gone.into_iter().for_each(|i| self.blank(i));
                self.tray_pictures();
                self.dirty |= topic::TRAY;
            }
            tray::Event::Badges(all) => {
                self.st.badges = all.into_iter().map(|(w, p)| (w, Bitmap::new(p.w, p.h, p.bgra.clone()))).collect();
                self.dirty |= topic::APPS;
            }
            tray::Event::Progress(all) => {
                self.st.progress = all;
                self.dirty |= topic::APPS;
            }
            tray::Event::Balloon { hwnd, title, body, icon } => {
                // Its icon may be one from before we started, which nobody told us about.
                let id = self.st.app_of(util::process_path(tray::window_pid(hwnd)).unwrap_or_default());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, click: None, source: None, tray: icon, asks: false });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    pub(crate) fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.ai.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.ai.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Showing::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = views::widgets::window_name(&w);
                let limit = |used| views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&pair(name, tr("limit nearly used up")), &pair(&what, limit(w.used) + comma() + &tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))))
                    }
                    Turn::NearlyOut => self.say(&pair(name, tr("limit nearly used up")), &pair(&what, limit(w.used))),
                    Turn::Fresh => self.say(&pair(name, tr("limit is back")), &what),
                }
            }
        }
    }
    /// Asks for the agents of a program when it has written something, or forgets them when nobody wants to know.
    fn look_at_agents(&mut self, by: Maker) {
        /// How often to look without a sign. A session of GitHub Copilot may be new, and one of any program may have died without a word.
        const AGAIN: Duration = Duration::from_secs(15);
        let of = &mut self.agents[by as usize];
        if self.st.cfg.alerts.of(by) == Agents::Off {
            if of.looked.is_some() {
                *of = Default::default();
                self.agents(by, None);
            }
            return;
        }
        let at = match by {
            Maker::T3 => vec![os::agents::root().and_then(|r| os::agents::stamp(&r))],
            Maker::Copilot => os::copilot::stamp(&of.files),
            Maker::OpenCode => vec![os::opencode::database().and_then(|f| os::opencode::stamp(&f))],
        };
        if at != of.at || of.looked.is_none_or(|t| by != Maker::T3 && t.elapsed() > AGAIN) {
            (of.at, of.looked) = (at, Some(Instant::now()));
            jobs::agents(&self.link, by);
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at it anyway.
    fn agents(&mut self, by: Maker, now: Option<Vec<Agent>>) {
        let known = std::mem::replace(&mut self.agents[by as usize].known, now.is_some());
        let now = now.unwrap_or_default();
        let all = self.st.agents.get_or_insert_default();
        let was: Vec<Agent> = all.extract_if(.., |a| a.by == by).collect();
        all.extend(now.iter().cloned());
        all.sort_by_key(|a| a.by as u8);
        if was == now {
            return;
        }
        self.dirty |= topic::APPS | topic::PILL;
        // What was there at the first look is no news.
        if !known {
            return;
        }
        let mut news = smooth_core::agents::news(&was, &now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.of(by)));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.program(&a).map_or(String::new(), |a| a.id.clone());
        let looking = match a.within[..] {
            [] => !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app),
            _ => self.st.window(&a).is_some_and(|w| w.hwnd == self.st.active),
        };
        if looking || self.quiet() {
            return;
        }
        let body = [views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = (by.name().into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                let mut timer = Timer { total: t.total, ends: Instant::now(), paused: Some(left), focus: t.focus };
                if !t.paused {
                    timer.go_on();
                }
                self.st.timer = Some(timer);
            } else {
                let _ = std::fs::remove_file(kept);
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
        // Give setup time to finish before removing the download.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("VF9 Bar is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("VF9 Bar {} could not be installed").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    // The computer itself.

    fn check(&mut self, scope: Scope) {
        let by = self.st.cfg.pc_alerts;
        if by.system_checks() && self.pc_visible() {
            self.checking = request_check(self.checking, scope, || jobs::checks(&self.link, scope, by));
        }
    }

    fn pc_visible(&self) -> bool {
        self.visible && (self.panels().any(|w| *w == What::Home) || !self.game && self.screens.iter().any(|s| s.side == Side::Here))
    }

    pub fn refresh_batteries(&mut self) {
        if self.battery_pace().is_none() {
            return;
        }
        let _ = self.to.net.send(net::Cmd::Devices);
        let b = &mut self.st.batteries;
        b.wished += 1;
        if self.to.batteries.send(b.wished).is_err() {
            b.answered = b.wished;
            b.receiver.clear();
            self.combine_batteries();
        }
        self.dirty |= topic::NET;
    }

    fn battery_pace(&self) -> Option<u64> {
        if !self.visible {
            return None;
        }
        let cfg = &self.st.cfg;
        if self.panels().any(|w| *w == What::Quick(Quick::Bluetooth)) {
            return Some(10_000);
        }
        let panel = self.widget(Island::Batteries)
            || self.panels().any(|w| *w == What::Quick(Quick::Main)) && cfg.quick.tiles.contains(&Tile::Bluetooth)
            || self.settings_page(Page::Islands) && (cfg.bar.zone(Island::Batteries).is_some() || cfg.status.devices || cfg.pc_alerts.batteries);
        // A low-only island is deliberately absent until a battery runs low.
        let island = self.shows(|i| i == Island::Batteries)
            || views::batteries::quiet(&self.st) && self.screens.iter().any(|s| s.side == Side::Here && cfg.bar.zone(Island::Batteries).is_some() && self.st.part_on(Island::Batteries, s.m.id));
        let rings = cfg.status.devices && self.shows(|i| i == Island::Status);
        smooth_core::batteries::pace(panel, island, rings || cfg.pc_alerts.batteries && self.pc_visible())
    }

    fn combine_batteries(&mut self) {
        let cfg = &self.st.cfg;
        let b = &mut self.st.batteries;
        let (all, devices) = smooth_core::batteries::wireless(&self.st.net.devices, &b.receiver, &cfg.bar.hidden_batteries);
        b.devices = devices;
        let wanted = |d: &&Device| cfg.pc_alerts.batteries && !cfg.bar.hidden_batteries.contains(&d.id);
        let found = Found { batteries: all.iter().filter(wanted).cloned().collect(), ..Default::default() };
        b.all = Some(all);
        self.dirty |= topic::NET;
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
        if !watched || self.game || !self.covered.is_empty() || self.st.toast.is_some() {
            return;
        }
        // There may be no other screen, or the only pill may have grown into Home.
        if !free_pill(&self.st, self.shown.panel.as_ref(), self.screens.iter().filter(|s| s.side == Side::Here).map(|s| s.m.id)) {
            return;
        }
        let Some(a) = self.st.pc.tell(now) else { return };
        self.keep_pc_alerts();
        let w = crate::views::pc_alerts::words(&self.st, &a);
        self.say_long(&w.title, &w.fact, To::PcAlerts);
    }

    // The helper that reads the temperature of the processor.

    fn helper(&mut self, n: helper::News) {
        let looking = self.panels().any(|w| *w == What::Thermometer);
        self.dirty |= topic::VIEW;
        self.st.helper.stage = match &n {
            helper::News::Fetched(v) => Stage::Fetching(*v),
            helper::News::Asking => Stage::Ready,
            helper::News::Added(Err(e)) | helper::News::Removed(Err(e)) => Stage::Failed(e.clone()),
            _ => Stage::Rest,
        };
        let end = match n {
            helper::News::Fetched(_) | helper::News::Asking => return,
            helper::News::Added(r) => r,
            helper::News::Removed(r) => r.map(|()| tr("The helper was removed. PawnIO stays")),
        };
        self.st.helper.installed = os::sensors::installed();
        if self.widget(Island::Cpu) || self.about_heat() || self.shows(|i| i == Island::Cpu) {
            self.later(Tick::Stats, 0);
        }
        match end {
            Ok(text) => {
                self.say(tr("Processor temperature"), text);
                // That is where it can be seen now.
                if let Some(k) = self.st.pin(&What::Thermometer) {
                    let monitor = self.st.pinned[k].monitor;
                    self.unpin(k);
                    self.open(What::Widget(Island::Cpu), Some(monitor), None);
                } else if looking {
                    self.open(What::Widget(Island::Cpu), None, None);
                }
            }
            Err(_) if looking => {}
            // The question of Windows has closed the panel, and the reason is too long for the pill.
            Err(_) => {
                self.say(tr("That did not work"), tr("Click to see why"));
                if let Some(t) = &mut self.st.toast {
                    t.to = To::Thermometer;
                    t.until += Duration::from_secs(6);
                }
            }
        }
    }
    /// A word about a version. A click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    fn update(&mut self, setup: &std::path::Path) {
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        // Before it starts: this copy may end at any moment after that.
        self.memory.trying = v.to_string();
        let _ = store::save(&crate::update::memory_file(), &self.memory);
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
        if self.st.cfg.general.updates {
            // The only start there is when this was switched on after the program had started.
            self.later(Tick::Update, LOOK);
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
    /// Written down at once, so that it goes on after an update, a restart of Windows or a crash.
    pub fn timer_changed(&mut self) {
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        let kept = file("timer.json");
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&kept, &t);
        } else {
            let _ = std::fs::remove_file(kept);
        }
    }

    /// Tell about what will begin, for whoever wants that.
    fn remind(&mut self, (last, utc): (i64, i64)) {
        self.end_prayer_quiet(utc);
        if self.shared() {
            return;
        }
        let called = self.st.prayers_due(utc).iter().any(|p| smooth_core::date::soon(p.1, 0, last, utc));
        let (st, before) = (&self.st, self.st.cfg.home.remind_minutes * 60);
        let events = st.events.iter().filter(|e| !e.all_day).map(|e| (e.start, &e.title, e.place.as_str(), &e.link));
        // Without a time they are kept at midnight.
        let own = st.own.iter().filter(|e| !e.all_day()).map(|e| (e.start, &e.title, "", &None));
        let due = events.chain(own).filter(|e| before > 0 && smooth_core::date::soon(e.0, before, last, st.now)).min_by_key(|e| e.0);
        let event = due.map(|(start, title, place, link)| (start, title.clone(), [&st.clock(smooth_core::date::minutes(start)), place].join("  "), To::Event(link.clone())));
        let prayers =
            st.prayers_due(utc).into_iter().map(|(p, at)| (util::to_local(at), tr(p.name()).into(), format!("{}  {}", views::prayers::clock(st, at), views::prayers::away(at - st.utc)), To::Prayer));
        let mut due: Vec<_> = event.into_iter().chain(prayers).collect();
        due.sort_by_key(|x| x.0);
        let mut due = due.into_iter();
        let Some((_, title, mut when, mut to)) = due.next() else { return };
        // There is only one place to tell all of them. The click goes where something can be joined.
        for (_, other, then, leads) in due {
            when = format!("{} · {other} {then}", when.trim_end());
            if matches!(leads, To::Event(Some(_))) {
                to = leads;
            }
        }
        if !self.quiet() && !self.fullscreen_game {
            let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK) };
        }
        self.say_long(&title, when.trim_end(), to);
        if called && self.st.cfg.prayers.hush {
            let paused = self.play_or_pause(true);
            self.prayer_quiet = Some((utc + prayers::HUSH, paused));
        }
    }
    fn end_prayer_quiet(&mut self, utc: i64) {
        let Some((until, paused)) = self.prayer_quiet else { return };
        // Switched off while quiet: the bar speaks again, and what was paused stays paused.
        let on = self.st.cfg.prayers.hush && self.st.cfg.prays();
        let resume = if on { prayers::hush_over(until, utc) } else { Some(false) };
        let Some(resume) = resume else { return };
        self.prayer_quiet = None;
        if paused && resume {
            self.play_or_pause(false);
        }
    }
    /// Pause what plays, or play what is paused. Whether there was anything to do.
    fn play_or_pause(&mut self, pause: bool) -> bool {
        if !self.st.track.as_ref().is_some_and(|t| t.playing == pause) {
            return false;
        }
        let _ = self.to.media.send(media::Cmd::Toggle);
        true
    }
    /// Say something that somebody who has just left the desk should still find.
    fn say_long(&mut self, title: &str, body: &str, to: To) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            (t.to, t.until) = (to, t.until.max(Instant::now() + Duration::from_secs(20)));
        }
    }
    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        let sound = self.st.cfg.home.timer_sound(self.quiet(), self.fullscreen_game);
        match sound {
            Some(true) => audio::ring(true),
            Some(false) => {
                let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK) };
            }
            None => {}
        }
        let rest = if t.focus { self.st.cfg.home.break_minutes * 60 } else { 0 };
        let mut body = smooth_core::i18n::exact(t.total);
        if rest > 0 {
            self.st.timer = Some(Timer::new(rest, false));
            body = pair(tr("Break"), smooth_core::i18n::exact(rest));
        }
        // Nothing was said of them while they came.
        let since = util::now() - t.total;
        let missed = self.st.notes.iter().filter(|n| t.focus && n.at >= since && !self.st.mutes(n));
        let missed = smooth_core::toast::callers(&missed.map(|n| n.app.as_str()).collect::<Vec<_>>());
        if !missed.is_empty() {
            body = tr("Meanwhile: {}").replace("{}", &missed);
            self.st.music.open = false;
            self.st.tab = Tab::Notes;
        }
        self.say_long(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &body, To::Timer { focus: t.focus, quiet: sound.is_none() });
        self.timer_changed();
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.changed(was);
    }
    /// Apart from `set`, or the program would hold a copy of all this for every one of its callers.
    fn changed(&mut self, was: Config) {
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language || was.bar.round_icons != now.bar.round_icons {
            if was.look.logo != now.look.logo && !self.run.hands_off && !self.run.trial {
                os::own_icon::choose(now.look.logo);
            }
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if (was.look.glass, was.look.saving) != (now.look.glass, now.look.saving) {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.bar.joined != now.bar.joined {
            self.leave_pin(false);
            let mut seen = std::collections::HashSet::new();
            for mut p in std::mem::take(&mut self.st.pinned) {
                if let What::Joined(i) = p.what {
                    p.what = now.bar.group(i).map_or(What::Widget(i), |g| What::Joined(g[0]));
                }
                if seen.insert(self.st.pin_no(&p.what)) {
                    self.st.pinned.push(p);
                }
            }
        }
        if was.bar.joined != now.bar.joined || was.bar.restore_panels != now.bar.restore_panels {
            self.remember_panels();
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.selection != now.bar.selection || self.with_bar(&was) != self.with_bar(&now) {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            let hides: Vec<Hide> = self.st.displays.iter().map(|d| c.bar.hide_on(&d.key)).collect();
            let keys = (g.win_key, c.search.windows_start, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, g.search_key);
            (hides, g.replace_taskbar, keys, c.home.notifications, c.bar.reserve_space, c.bar.hide, c.bar.backing, c.bar.selection, c.bar.dim)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        } else if was.pill.changes != now.pill.changes {
            self.take_keys();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.pill.quiet != now.pill.quiet {
            media::quiet(&now.pill.quiet);
            let _ = self.to.media.send(media::Cmd::Sessions);
        }
        if was.alerts.downloads != now.alerts.downloads {
            os::downloads::stop();
            if now.alerts.downloads {
                os::downloads::watch(self.link.post(Msg::Downloaded));
            }
        }
        if was.pill != now.pill {
            self.lyrics();
        }
        self.st.stash.most = Some(now.feeds.remember);
        if (&was.weather.town, &was.prayers) != (&now.weather.town, &now.prayers) {
            self.st.reckon_prayers(true);
        }
        if was.weather.town != now.weather.town {
            self.st.towns.clear();
            // What is still on its way is about the town before.
            jobs::TOWNS.next();
        }
        if was.weather.at() != now.weather.at() {
            if now.weather.at().is_none() {
                self.st.pinned.retain(|p| p.what != What::Weather);
                if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Weather) {
                    self.close(false);
                }
                self.saved_panels.retain(|p| p.kind != store::PanelKind::Weather);
                self.remember_panels();
            }
            self.st.weather_failed = false;
            self.st.weather = None;
            jobs::WEATHER.next();
            self.later(Tick::Weather, 0);
        }
        if was.weather.air != now.weather.air {
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.st.calendars_read = false;
            jobs::CALENDARS.next();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        self.banners();
        if was.bar.badges != now.bar.badges {
            if let Some(old) = self.to.badges.take() {
                let _ = old.send(notify::Cmd::Stop);
            }
            self.to.badges = now.bar.badges.then(|| badges::start(self.link.post(Msg::Numbers)));
            self.st.numbers.clear();
        }
        if was.status.keyboard != now.status.keyboard {
            self.look_at_keyboard();
        }
        if (was.search.folders, was.search.apps_as) != (now.search.folders, now.search.apps_as) {
            self.apps_at = None;
            self.refresh_apps();
        }
        if Maker::ALL.iter().any(|m| was.alerts.of(*m) != now.alerts.of(*m)) {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.ai_changed();
            self.watch_sources();
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.st.github_read = false;
            jobs::GITHUB.next();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps || was.bar.always_show != now.bar.always_show || was.bar.recent != now.bar.recent {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.pc_alerts != now.pc_alerts {
            self.st.pc.keep(&now.pc_alerts);
            self.dirty |= topic::NOTES;
            self.later(Tick::Checks, 500);
        }
        if was.bar.hidden_batteries != now.bar.hidden_batteries || was.pc_alerts.batteries != now.pc_alerts.batteries {
            self.combine_batteries();
            self.devices.next = Instant::now();
        }
        if was.bar.adapter != now.bar.adapter {
            self.st.traffic.clear();
            self.later(Tick::Stats, 0);
        }
        let shows = |c: &Config, i| c.bar.zone(i).map(|_| (c.bar.disk, c.bar.gpu, c.bar.card.clone()));
        if [Island::Disk, Island::Gpu].into_iter().any(|i| shows(&now, i).is_some() && shows(&now, i) != shows(&was, i)) {
            self.looks = 0;
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.growth != now.bar.growth || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        if now.bar.zone(Island::Wallpaper).is_some() && was.bar.zone(Island::Wallpaper).is_none() {
            self.wallpaper();
        }
        self.dirty = topic::ALL;
    }

    fn watch_sources(&mut self) {
        let files: Vec<&String> = self.st.cfg.ai.sources.iter().filter(|s| !s.starts_with("https://")).collect();
        self.sources.retain(|w| files.contains(&&w.0));
        for f in files {
            if !self.sources.iter().any(|w| w.0 == *f) {
                self.sources.push((f.clone(), jobs::watch_source(&self.link, f)));
            }
        }
    }
    /// Take over what somebody else wrote into the settings file, and leave the file as it is. What was changed in the program
    /// and is not written yet comes first.
    fn reread(&mut self) {
        let path = file(CONFIG);
        if self.unsaved.config || written(&path) == self.config_at {
            return;
        }
        // Not what is about to be replaced by our own newer one.
        self.writer.finish();
        let at = written(&path);
        if at.is_none() {
            return;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { return self.after(Tick::Reread, 1000) };
        self.config_at = at;
        if let Some(c) = Config::changed(&text) {
            self.set(|now| *now = c);
            self.unsaved.config = false;
        }
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let (st, to) = (&self.st, &self.writer);
        let mut ok = true;
        if u.config {
            ok &= st.cfg.text().and_then(|t| to.write(file(CONFIG), t.into_bytes(), |b| b)).is_ok();
        }
        if u.panels {
            let panels = if st.cfg.bar.restore_panels { self.saved_panels.as_slice() } else { &[] };
            ok &= to.save(file(PANELS), &panels).is_ok();
        }
        if u.playlists {
            ok &= to.save(file("playlist-order.json"), &st.music.order).is_ok();
        }
        if u.todos {
            ok &= to.save(file(TODOS), &st.todos).is_ok();
        }
        if u.own {
            ok &= to.save(file(OWN), &st.own).is_ok();
        }
        if u.stash {
            ok &= serde_json::to_vec(&st.stash).is_ok_and(|b| to.write(file(STASH), b, vault::seal).is_ok());
        }
        if u.screen {
            ok &= to.save(file(SCREEN), &st.screen).is_ok();
        }
        if u.habits {
            ok &= to.save(file(HABITS), &st.habits).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }
    /// The same for a file that could not be written on the other thread.
    fn not_saved(&mut self, path: &Path) {
        let u = &mut self.unsaved;
        match path.file_name().and_then(|n| n.to_str()) {
            Some(CONFIG) => u.config = true,
            Some(PANELS) => u.panels = true,
            Some("playlist-order.json") => u.playlists = true,
            Some(TODOS) => u.todos = true,
            Some(OWN) => u.own = true,
            Some(STASH) => u.stash = true,
            Some(SCREEN) => u.screen = true,
            Some(HABITS) => u.habits = true,
            _ => return,
        }
        self.after(Tick::Save, 30_000);
    }
    /// Save, and wait for the disk: the program or the computer may be gone in a moment.
    pub fn save_now(&mut self) {
        self.save();
        self.writer.finish();
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.end_peek();
        wins::let_banner();
        // From now on nobody is told that this copy is running, so another one can take its place.
        win::destroy(self.host);
        self.screen_time();
        self.save_now();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        own_icon::stop();
        smooth_platform::indicator::stop();
        self.tray_hover.end();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
            self.rooms.clone().follow_soon();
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

/// Whether VF9 Bar should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening VF9 Bar's bar and Start menu underneath it.
/// How far from the island the pointer may go before it leaves again.
const PEEK_REACH: f32 = 40.0;
/// What decides whether the island at the top is there.
#[derive(Clone, Copy, Default)]
struct Isle {
    news: bool,
    open: bool,
    peeked: bool,
    full: bool,
    away: bool,
    revealed: bool,
    stays: bool,
    maximised: bool,
    tuck: bool,
}
fn island_on(i: Isle) -> bool {
    i.news || i.open || i.peeked || !(i.full || i.away && !i.revealed && !i.stays || i.maximised && i.tuck)
}
/// Another page of an island that was only pointed at still leaves with the pointer. Where one types, it stays.
fn keys_on_pill(cfg: &smooth_core::config::Config) -> bool {
    // The island at the top opens into its controls; buttons on it would only lie over what it says.
    cfg.pill.keys && !cfg.bar.floats_home()
}
fn stays_soft(isle: bool, was: bool, w: &What) -> bool {
    isle && was && matches!(w, What::Home | What::Lists | What::Quick(_))
}
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

fn free_pill(st: &State, panel: Option<&Panel>, mut screens: impl Iterator<Item = isize>) -> bool {
    let taken = panel.filter(|p| grows_here(st, p) == Some(Island::Pill));
    screens.any(|id| {
        st.tells(id)
            && taken.is_none_or(|p| p.monitor != id)
            && !st.pinned.iter().any(|p| p.monitor == id && matches!(p.hold, Hold::Island(_)) && crate::overlay::panel_owner(st, &p.what) == Some(Island::Pill))
            && !matches!(st.pill(id), Pill::Shot | Pill::Volume | Pill::Keyboard | Pill::Light | Pill::Hint | Pill::Code)
    })
}

fn request_check(running: Option<Scope>, scope: Scope, start: impl FnOnce() -> bool) -> Option<Scope> {
    match running {
        None => start().then_some(scope),
        Some(Scope::All) => Some(Scope::All),
        Some(Scope::Heat | Scope::Batteries) => Some(scope),
    }
}

/// Does a game have this screen? One that is not seen on any may have them all.
fn taken(covered: &[isize], screen: isize) -> bool {
    covered.is_empty() || covered.contains(&screen)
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

/// The windows that can cover something. `behind`: those the desktop was raised over.
fn in_sight<'a>(wins: &'a [wins::Win], behind: &'a [isize]) -> impl Iterator<Item = &'a wins::Win> {
    wins.iter().filter(|w| !w.minimized && !behind.contains(&w.hwnd) && !wins::elsewhere(w.hwnd))
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;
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
        st.cfg.bar.floating_panels = false;
        st.pinned.push(Panel { hold: Hold::Island(Rect::default()), ..home });
        assert!(!free_pill(&st, None, [1].into_iter()));
        assert!(free_pill(&st, None, [1, 2].into_iter()));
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
    fn a_bar_next_to_a_game_is_still_measured() {
        assert_eq!(measure_every(true, false, true, 30), Some(5000));
        assert_eq!(measure_every(true, false, false, 30), Some(2000));
        assert_eq!(measure_every(false, true, true, 30), Some(1000));
        assert_eq!(measure_every(false, false, true, 30), None);
    }
    /// Such as when Win brings the bar back over a game.
    #[test]
    fn old_numbers_are_replaced_at_once() {
        assert_eq!(measure_every(true, false, true, 0), Some(0));
        assert_eq!(measure_every(true, false, true, 1), Some(250));
        assert_eq!(measure_every(true, false, true, 2), Some(5000));
    }

    #[test]
    fn every_screen_has_its_own_wallpaper() {
        let picture = |c: u8| os::image::Pixels { w: 1, h: 1, bgra: vec![c, c, c, 255] };
        let mut have = HashMap::new();
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 20));
        assert!(!replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]), "nothing to draw again");
        // A slideshow changes one of them, then a screen is unplugged.
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(30))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 30));
        assert!(replace_pictures(&mut have, vec![(1, picture(10))]) && !have.contains_key(&2));
    }

    #[test]
    fn a_game_behind_the_desktop_covers_nothing() {
        let win = |hwnd, minimized| wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 1 };
        let all = [win(1, true), win(2, false), win(3, false)];
        let seen = |behind: &[isize]| in_sight(&all, behind).map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((seen(&[]), seen(&[2])), (vec![2, 3], vec![3]));
    }

    #[test]
    fn turning_a_page_of_a_pointed_at_island_does_not_pin_it_open() {
        assert!(stays_soft(true, true, &What::Lists));
        assert!(!stays_soft(true, false, &What::Lists), "clicked open stays open");
        assert!(!stays_soft(false, true, &What::Home));
        assert!(!stays_soft(true, true, &What::Clips), "the search field needs the keyboard");
    }
    #[test]
    fn a_closed_island_never_grows_transport_buttons() {
        let mut cfg = smooth_core::config::Config::default();
        assert!(keys_on_pill(&cfg), "the pill of a plain bar keeps them");
        cfg.bar.island = true;
        assert!(!keys_on_pill(&cfg), "the island is controlled from inside");
        cfg.pill.keys = false;
        cfg.bar.island = false;
        assert!(!keys_on_pill(&cfg));
    }
    #[test]
    fn the_island_stays_unless_something_wants_the_top() {
        let rest = Isle { stays: true, ..Default::default() };
        assert!(island_on(rest));
        assert!(island_on(Isle { away: true, ..rest }), "it stays while the bar below hides");
        assert!(!island_on(Isle { away: true, stays: false, ..rest }));
        assert!(island_on(Isle { away: true, revealed: true, stays: false, ..rest }));
        assert!(!island_on(Isle { full: true, ..rest }), "full screen has the top");
        assert!(island_on(Isle { full: true, news: true, ..rest }), "the volume still shows");
        assert!(island_on(Isle { maximised: true, ..rest }));
        assert!(!island_on(Isle { maximised: true, tuck: true, ..rest }));
        assert!(island_on(Isle { maximised: true, tuck: true, peeked: true, ..rest }));
        assert!(island_on(Isle { full: true, open: true, ..rest }));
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
    fn a_game_has_only_the_screens_it_covers() {
        assert!(taken(&[1], 1) && !taken(&[1], 2));
        assert!(taken(&[], 1) && taken(&[], 2));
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
