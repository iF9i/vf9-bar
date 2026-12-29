//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{AppsOn, Config, Island, Logo, Screens};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::music::{Access, Item, Place, Song};
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    /// The to-dos and the notifications, on a page of their own in the island.
    Lists,
    Start,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Joined(Island),
    Weather,
    Prayer,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Of our icon next to the clock of Windows.
    Icon,
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    /// Asks first: what was not saved is lost.
    EndProgram(String),
    ConfirmSession(Session),
    ReplaceTimer,
    /// Asks first, too: what was copied is not kept anywhere else.
    Clear,
    /// Asks first as well: a saved reset of Codex can be used only once.
    UseReset,
    File(String),
    Bar,
    Join(Island),
    Power,
    Keyboard,
    PlaylistOrder,
    SongOrder,
    MovePlaylist(String),
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Feeds,
    Ai,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Feeds, Page::Ai, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Calendar,
    Accent,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The search in the settings.
    Settings,
    /// Between which hours, and when, the 5 hours of an AI account may be started.
    WarmHours,
    WarmTimes,
    AntigravityPlan,
}
impl Field {
    /// What is typed here is shown to nobody.
    pub fn secret(self) -> bool {
        self == Field::WifiPassword
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
#[derive(Clone)]
pub struct Change(pub Rc<dyn Fn(&mut Config)>);

impl Change {
    pub fn new(f: impl Fn(&mut Config) + 'static) -> Self {
        Self(Rc::new(f))
    }
}

impl PartialEq for Change {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What happens when something is clicked.
#[derive(Clone, PartialEq)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    OpenGroup(usize),
    /// Keep what is open now as one of the ready modes.
    SaveMode(Mode),
    ModeWallpaper(usize),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String, Vec<isize>),
    EndProcess(u32),
    /// Every process of the program at this path.
    EndProgram(String),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    /// Open them under the player, or close them.
    Playlists,
    /// Look into a playlist, a folder of them, or at what plays next.
    Browse(Place),
    MovePlaylist(String, usize),
    /// Pin this panel, or close it if it is pinned.
    PinPanel,
    /// The playlist that is looked at, from its newest song or its oldest.
    OrderSongs(bool),
    PlayMusic(String),
    /// A song of what is looked at.
    PlaySong(String),
    OpenSpotify,
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// The island's page for a list.
    Page(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    NoteDismiss(u32),
    NotesClear,
    /// Show what there is to say about the computer itself.
    PcAlerts,
    PcDismiss(String),
    Day(Date),
    Month,
    WholeDay,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    /// Another language for the keyboard.
    Keyboard(isize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    RetryTown,
    Set(Change),
    Autostart(bool),
    /// Ask for a new version now.
    LookForUpdate,
    /// The same, and show what comes of it.
    CheckForUpdates,
    Update,
    /// Ask the AI services again.
    AiRefresh,
    /// The settings with this already looked for.
    FindSetting(&'static str),
    /// Look at the batteries of wireless devices now.
    BatteryRefresh,
    /// Start the 5 hours of this AI account.
    WarmUp(String),
    UseReset,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    Update,
    PcAlerts,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// Its setup has started, and this copy is about to end.
    Ready,
    Failed(String),
}
impl Stage {
    pub fn busy(&self) -> bool {
        matches!(self, Stage::Fetching(_) | Stage::Ready)
    }
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        self.stage.busy()
    }
}

#[derive(Default)]
pub struct PlayerVolume {
    pub id: u64,
    pub source: String,
    pub turned: i32,
    pub level: smooth_core::music::Volume,
    pub known: Option<Instant>,
    pub display: Option<u8>,
}

pub struct PlaylistDrag {
    pub uri: String,
    pub to: usize,
    pub y: f32,
}

/// What Spotify has told about its playlists.
#[derive(Default)]
pub struct Music {
    pub session: u64,
    pub request: u64,
    pub watching: bool,
    pub loading: bool,
    /// Open under the player.
    pub open: bool,
    pub access: Access,
    pub library: Vec<Item>,
    pub volume: PlayerVolume,
    pub order: smooth_core::music::Order,
    pub dragging: Option<PlaylistDrag>,
    pub place: Place,
    /// Those of the place; none until they arrive.
    pub songs: Option<Vec<Song>>,
    pub covers: HashMap<String, String>,
    pub visible: Option<std::ops::Range<usize>>,
    pub picture_request: u64,
    /// Spotify did not tell what is in the place.
    pub failed: bool,
    /// It has been told to start.
    pub opening: bool,
}

/// What somebody has pressed Refresh for. Whatever is refreshed by itself does so quietly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Ai,
    Batteries,
    Wifi,
}
impl Asked {
    pub const ALL: [Asked; 3] = [Asked::Ai, Asked::Batteries, Asked::Wifi];
}

/// The batteries of wireless devices.
#[derive(Clone, Debug, Default)]
pub struct Batteries {
    /// `None` until the first look.
    pub all: Option<Vec<smooth_core::batteries::Device>>,
    /// The last wish for a look, and the last one that was answered.
    pub wished: u64,
    pub answered: u64,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Work,
    Games,
    Study,
}
impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Work => "Work",
            Mode::Games => "Games",
            Mode::Study => "Study",
        }
    }
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    Volume,
    /// The charger or another pair of ears, for a moment.
    Live,
    Toast,
    Shot,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}
impl Pill {
    /// Whether pointing at the island may open Home over it: not over what is there to be clicked.
    pub fn opens_home(&self) -> bool {
        !matches!(self, Pill::Toast | Pill::Volume | Pill::Shot)
    }
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    /// What programs put on their taskbar buttons, by window.
    pub badges: HashMap<isize, Rc<Bitmap>>,
    pub update: Update,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    logos: [OnceCell<Option<Rc<Bitmap>>>; Logo::ALL.len()],
    pub own_icons: Vec<String>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub music: Music,
    /// The panels that stay until they are unpinned, at most one of each kind.
    pub pinned: Vec<crate::overlay::Panel>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub batteries: Batteries,
    /// Since when, by `Asked`.
    pub asked: [Option<Instant>; 3],
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    pub keyboards: Vec<os::layouts::Layout>,
    /// The one of the window in front.
    pub keyboard: isize,

    pub stats: os::stats::Stats,
    pub hidden_widths: HashMap<Island, f32>,
    pub cpu: VecDeque<f32>,
    pub gpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: os::stats::Tops,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    /// Alerts about the computer itself.
    pub pc: smooth_core::pc_alerts::Watch,
    pub toast: Option<Toast>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    /// What the island has just noticed: until when, its sign and its words.
    pub live: Option<(Instant, char, String)>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub town_query: u64,
    pub towns: Option<Result<Vec<Town>, ()>>,
    /// Today's prayers, when they are wanted and a town is chosen.
    pub praying: Option<Praying>,
    pub events: Vec<Event>,
    /// In settings order. No answer yet while loading.
    pub calendar_loaded: Vec<bool>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,
    pub ai: crate::ai::Known,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub whole_day: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// How many screens there are, with a bar or without.
    pub monitors: usize,
    /// The main one of the screens with a bar.
    pub main: isize,
    /// The screen on which Start is open.
    pub start_on: Option<isize>,
    pub autostart: bool,
    pub can_hibernate: bool,
}

impl State {
    /// The swatches and the glass must agree, even when Windows has no accent.
    pub fn accent(&self, choice: &str) -> Color {
        match choice {
            "windows" => self.look.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            hex => Color::parse(hex),
        }
        .unwrap_or(self.accent)
    }

    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            badges: Default::default(),
            update: Update::default(),
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            logos: Default::default(),
            own_icons: crate::icons::own(&[], &[]),
            wanted: Default::default(),
            track: None,
            players: vec![],
            music: Music::default(),
            pinned: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            batteries: Default::default(),
            asked: [None; 3],
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            keyboards: vec![],
            keyboard: 0,
            stats: Default::default(),
            hidden_widths: HashMap::new(),
            cpu: Default::default(),
            gpu: Default::default(),
            traffic: Default::default(),
            top: Default::default(),
            notes: vec![],
            notes_denied: false,
            pc: Default::default(),
            toast: None,
            shot: None,
            volume_until: None,
            live: None,
            tray: vec![],
            weather: None,
            town_query: 0,
            towns: None,
            praying: None,
            events: vec![],
            calendar_loaded: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            ai: Default::default(),
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            whole_day: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            monitors: 1,
            start_on: None,
            autostart: false,
            can_hibernate: false,
        }
    }
    /// A shortcut to a tab also puts away whatever covers it.
    pub fn show_tab(&mut self, tab: Tab) {
        self.music.open = false;
        self.whole_day = false;
        self.month = false;
        self.tab = tab;
    }
    /// Where a shortcut to a tab goes: Home, or the island's page for it.
    pub fn home_for(&mut self, tab: Tab) -> What {
        self.show_tab(tab);
        match tab {
            _ if !self.cfg.bar.floats_home() => What::Home,
            _ => What::Lists,
        }
    }
    /// A tap on the island's strip. The panel may already be the one for the lists.
    pub fn page(&mut self, tab: Tab) -> What {
        self.show_tab(tab);
        What::Lists
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    /// The one on the bar, and as wide as it can get.
    pub fn bar_clock(&self) -> (String, String) {
        use smooth_core::date::{minutes, with_seconds};
        if self.cfg.general.seconds {
            (with_seconds(self.now, self.h24()), with_seconds(20 * 3600, self.h24()))
        } else {
            (self.clock(minutes(self.now)), self.clock(20 * 60))
        }
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    pub fn logo(&self, logo: Logo) -> Option<Rc<Bitmap>> {
        self.logos[logo as usize].get_or_init(|| os::own_icon::picture(logo).map(|i| Bitmap::new(i.w, i.h, i.bgra))).clone()
    }
    /// AI services that have not said anything yet.
    pub fn unheard(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.ai.readings.iter().filter(|(_, r)| r.busy && r.plans.is_empty() && r.trouble.is_none()).map(|(s, _)| s.name())
    }
    pub fn refreshing(&self, what: Asked) -> bool {
        self.asked[what as usize].is_some()
    }
    /// Whether an answer is still on its way.
    pub fn waits(&self, what: Asked) -> bool {
        match what {
            Asked::Ai => self.ai.readings.values().any(|r| r.busy),
            Asked::Batteries => self.batteries.answered < self.batteries.wished,
            Asked::Wifi => self.net.scanning,
        }
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        if self.own_icons.iter().any(|id| id.eq_ignore_ascii_case(key)) {
            return self.logo(self.cfg.look.logo);
        }
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    /// The icon of an AI service, if its app is here.
    pub fn ai_icon(&self, maker: &str) -> Option<IconRef> {
        let id = smooth_core::usage::app(maker, self.apps.iter().map(|a| (a.id.as_str(), a.name.as_str())))?;
        // Claude is known by the mark alone.
        let key = if maker == smooth_core::usage::Service::Claude.name() { format!("{}{id}", crate::icons::MARK) } else { id.into() };
        Some(IconRef::App(if self.pal.dark { key } else { format!("{}{key}", crate::icons::INK) }))
    }
    pub fn app_name(&self, id: &str) -> String {
        // What makes a sound goes by its path.
        if let Some(a) = self.app(id).or_else(|| self.apps.iter().find(|a| !a.target.is_empty() && a.target.eq_ignore_ascii_case(id))) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// A number for each kind of panel that can be pinned. The pages of one panel share it.
    pub fn pin_no(&self, w: &What) -> Option<u8> {
        Some(match w {
            What::Home | What::Lists => 0,
            What::Quick(_) => 1,
            What::Weather => 2,
            What::Widget(i) | What::Joined(i) if *i != Island::Apps => {
                let glass = self.cfg.bar.glass(*i);
                3 + Island::ALL.iter().position(|x| *x == glass)? as u8
            }
            _ => return None,
        })
    }
    pub fn pin(&self, w: &What) -> Option<usize> {
        let no = self.pin_no(w)?;
        self.pinned.iter().position(|p| self.pin_no(&p.what) == Some(no))
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.screens != Screens::Main && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// A process shared with another button must be asked to close just these windows.
    pub fn end_targets(&self, id: &str, monitor: isize, shown: &[isize]) -> (Vec<isize>, Vec<u32>) {
        // Activation can fall back to another screen. End task must never do that.
        let mut windows = self.windows_on(id, monitor);
        windows.retain(|w| shown.contains(&w.hwnd) && (!self.own_only(monitor) || w.monitor == monitor));
        let mut close = Vec::new();
        let mut end = Vec::new();
        for w in &windows {
            if self.wins.iter().any(|other| other.pid == w.pid && !windows.iter().any(|own| own.hwnd == other.hwnd)) {
                close.push(w.hwnd);
            } else if !end.contains(&w.pid) {
                end.push(w.pid);
            }
        }
        (close, end)
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if self.live.as_ref().is_some_and(|l| l.0 > now) {
            Pill::Live
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// The badge of an app is that of its first window that has one.
    pub fn badge(&self, t: &Task) -> Option<Rc<Bitmap>> {
        t.windows.iter().find_map(|w| self.badges.get(w)).cloned()
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w))
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        let own = self.own.iter().filter(|e| !e.all_day()).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn clear_towns(&mut self) {
        // A reply may arrive even before the next search goes out.
        self.town_query += 1;
        self.towns = None;
    }
    pub fn town_reply(&mut self, id: u64, towns: Option<Vec<Town>>) -> bool {
        if id != self.town_query {
            return false;
        }
        self.towns = Some(towns.ok_or(()));
        true
    }
    /// A PC alert can show this tab even when only the pill may show messages.
    pub fn home_notes(&self) -> &[os::notify::Note] {
        if self.cfg.home.notifications {
            &self.notes
        } else {
            &[]
        }
    }
    pub fn unread(&self) -> usize {
        self.home_notes().len() + self.pc.list().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointing_at_the_island_never_covers_what_it_is_showing() {
        assert!([Pill::Idle, Pill::Timer, Pill::Live].iter().all(Pill::opens_home));
        assert!(![Pill::Toast, Pill::Volume, Pill::Shot].iter().any(Pill::opens_home));
    }

    #[test]
    fn a_pin_holds_for_the_pages_of_a_panel() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let (cpu, gpu) = (Island::Cpu, Island::Gpu);
        assert_eq!(st.pin_no(&What::Quick(Quick::Main)), st.pin_no(&What::Quick(Quick::Wifi)));
        assert_ne!(st.pin_no(&What::Widget(cpu)), st.pin_no(&What::Widget(gpu)));
        assert_eq!([What::Start, What::Clips, What::Switcher, What::Settings(Page::Bar), What::Widget(Island::Apps)].map(|w| st.pin_no(&w)), [None; 5]);
        st.pinned = [What::Quick(Quick::Wifi), What::Widget(gpu)].map(|what| crate::overlay::Panel::new(what, 1, Default::default())).into();
        assert_eq!([What::Quick(Quick::Main), What::Widget(gpu), What::Widget(cpu), What::Home].map(|w| st.pin(&w)), [Some(0), Some(1), None, None]);
        st.cfg.bar.order = vec![cpu, gpu];
        st.cfg.bar.join(cpu, gpu);
        assert_eq!([What::Joined(cpu), What::Widget(gpu)].map(|w| st.pin(&w)), [Some(1), Some(1)]);
    }
    #[test]
    fn our_app_and_pins_follow_the_logo_even_with_a_cached_icon() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let exe = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let pin = smooth_core::tasks::Shortcut { id: "pin".into(), program: exe.clone(), file: "pin.lnk".into() };
        st.own_icons = crate::icons::own(&[("app", &exe), ("other", r"C:\Other\birdbar.exe")], &[pin]);
        let clear = Bitmap::new(1, 1, vec![0; 4]);
        let dark = Bitmap::new(1, 1, vec![1; 4]);
        assert!(st.logos[Logo::Clear as usize].set(Some(clear.clone())).is_ok());
        assert!(st.logos[Logo::Dark as usize].set(Some(dark.clone())).is_ok());
        st.icons.borrow_mut().insert("app".into(), Some(clear.clone()));
        assert!(Rc::ptr_eq(&st.icon("app").unwrap(), &clear));
        st.cfg.look.logo = Logo::Dark;
        for key in ["app", "pin", "pin.lnk", &exe] {
            assert!(Rc::ptr_eq(&st.icon(key).unwrap(), &dark));
        }
        assert!(st.icon("other").is_none());
    }

    #[test]
    fn accent_sources_are_independent_of_the_selected_colour() {
        let look = os::util::SystemLook { dark: false, transparency: true, animations: true, h24: true, language: "en", accent: Some(0xffcc99) };
        let mut st = State::new(Config::default(), look);
        assert_eq!(st.accent(""), st.accent);
        assert_eq!(st.accent("windows"), smooth_core::color::rgb(0xffcc99));
        st.look.accent = None;
        assert_eq!(st.accent("windows"), st.accent);
    }

    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        st.wins[2].pid = 3;
        assert_eq!(st.end_targets("a", 2, &[11]), (vec![11], vec![]));
        st.wins[1].pid = 2;
        assert_eq!(st.end_targets("a", 2, &[11]), (vec![], vec![2]));
        assert_eq!(st.end_targets("b", 2, &[12]), (vec![], vec![]), "moved to the other screen");
        assert_eq!(st.end_targets("a", 2, &[]), (vec![], vec![]), "opened after the menu");
        // With a single bar nothing may go missing.
        st.cfg.bar.screens = Screens::Main;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn an_app_wears_the_badge_of_one_of_its_windows() {
        let look = os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let task = |windows: &[isize]| Task { id: "a".into(), windows: windows.to_vec(), pinned: true };
        let b = Bitmap::new(1, 1, vec![255; 4]);
        st.badges.insert(11, b.clone());
        assert!(st.badge(&task(&[10, 11])).is_some_and(|x| Rc::ptr_eq(&x, &b)));
        assert!(st.badge(&task(&[10])).is_none() && st.badge(&task(&[])).is_none());
    }
    #[test]
    fn town_answers_belong_to_one_search() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let id = st.town_query;
        assert!(st.town_reply(id, Some(vec![])));
        assert_eq!(st.towns, Some(Ok(vec![])));
        st.clear_towns();
        assert!(!st.town_reply(id, None));
        assert_eq!(st.towns, None);
        assert!(st.town_reply(st.town_query, None));
        assert_eq!(st.towns, Some(Err(())));
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start, timed: true };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![OwnEvent { title: "Birthday".into(), start: d.add(1).at(0), timed: false }];
        assert_eq!(st.next_event(), None);
        st.own.push(OwnEvent { title: "Midnight".into(), start: d.add(1).at(0), timed: true });
        assert_eq!(st.next_event(), Some((d.add(1).at(0), "Midnight")));
    }
}

/// Today's prayers for the chosen town.
#[derive(Clone, Debug)]
pub struct Praying {
    pub times: smooth_core::prayer::Times,
    pub tomorrow_fajr: i64,
    pub hijri: Option<(i32, u8, u8)>,
}
impl Praying {
    /// `offset` is the clock's distance from UTC in minutes. The town is taken to be on the clock of this PC.
    pub fn of(cfg: &smooth_core::config::Config, now: i64, offset: i64) -> Option<Praying> {
        let town = cfg.weather.town.as_ref().filter(|_| cfg.prayer.on)?;
        let at = |day: smooth_core::date::Date| {
            let hijri = smooth_platform::util::hijri(day.y, day.m, day.d);
            Some((smooth_core::prayer::times(day, town.lat, town.lon, offset, hijri.is_some_and(|h| h.1 == 9))?, hijri))
        };
        let today = smooth_core::date::Date::of(now);
        let (times, hijri) = at(today)?;
        let by = cfg.prayer.adjust;
        let times = smooth_core::prayer::adjusted(times, by);
        let tomorrow_fajr = smooth_core::prayer::adjusted(at(today.add(1))?.0, by)[0];
        Some(Praying { times, tomorrow_fajr, hijri })
    }
}
pub fn prayer_name(i: usize) -> &'static str {
    use smooth_core::i18n::tr;
    [tr("Fajr"), tr("Dhuhr"), tr("Asr"), tr("Maghrib"), tr("Isha")][i.min(4)]
}
pub fn hijri_text(h: (i32, u8, u8)) -> String {
    use smooth_core::i18n::tr;
    let months = [tr("Muharram"), tr("Safar"), tr("Rabi I"), tr("Rabi II"), tr("Jumada I"), tr("Jumada II"), tr("Rajab"), tr("Shaban"), tr("Ramadan"), tr("Shawwal"), tr("Dhu al-Qadah"), tr("Dhu al-Hijjah")];
    format!("{} {} {}", h.2, months[usize::from(h.1.clamp(1, 12)) - 1], h.0)
}
