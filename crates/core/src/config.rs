//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::agents::Maker;
use crate::color::Color;
use crate::feeds::Town;
use crate::stash::Stash;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(PlaylistOrder { Spotify, Name, Own });
choice!(Warm { Off, ByHand, AfterReset, AtTimes });
choice!(
    /// Where on the screen the bar is. At the left and the right it stands upright.
    Edge { Bottom, Top, Left, Right }
);
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// An app with several windows: a click goes to the next one, shows all to choose from, or each has its own icon.
    Several { Next, Show, Apart }
);
choice!(
    /// Which apps show their windows while somebody points at them.
    Previews { Always, Several, Never }
);
choice!(
    /// What is under the icon of an open app. Without marks there is still one when the app wants attention.
    Marks { Dots, Lines, None }
);
choice!(
    /// What the wheel does over an app of the bar: nothing, go through its windows, or change how loud it is.
    Wheel { Nothing, Windows, Volume }
);
choice!(
    /// Where on the bar an island is: in the row in the middle of the screen, or in one of those at its ends.
    Zone { Middle, Left, Right }
);
choice!(
    /// Ready-made places for the islands: all in the middle, or Start and the apps on the left and the clock on the right.
    Layout { Middle, Windows }
);
choice!(
    /// Whether the bar lies on one strip of glass from side to side: never, while a window fills the screen, or always.
    Backing { Off, Filled, Always }
);
choice!(
    /// Where Alt+Tab opens.
    SwitcherAt { Middle, Bar }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which screens tell about something new: all with a bar, the main one, or the one that is worked on.
    TellOn { All, Main, Used }
);
choice!(
    /// The corner of the screen where notifications have a card of their own, if any.
    Corner { Off, TopLeft, TopRight, BottomLeft, BottomRight }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other or side by side, or also numbers, with symbols or names.
    Detail { Rings, Apart, Numbers, Marks, Names }
);
choice!(
    /// Which news of the agents in a program the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Showing { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// Which devices the battery island shows.
    BatteryShows { Lowest, All, Low }
);
choice!(
    /// What the island of the graphics card tells.
    GpuShows { Load, Memory, Temperature }
);
choice!(
    /// How much the meters say: all, a ring with one number, or only the number.
    Meters { Full, Compact, Number }
);
choice!(
    /// What the pill shows while nothing is going on. `Weather` is the date until there is a forecast. `Nothing`: the pill is not on
    /// the bar until there is something to say.
    AtRest { Greeting, Date, Weather, Prayers, Words, Dot, Nothing }
);
choice!(
    /// How the virtual desktops look on their island.
    Desks { Dots, Numbers }
);
choice!(
    /// What the wheel does over the bar: change the volume, over the pill and the status, or go to another virtual desktop.
    Scrolling { Volume, Desktops }
);
choice!(
    /// When the status island names the language of the keyboard. `Auto`: when there is something to choose from.
    Shows { Auto, Always, Never }
);
choice!(
    /// What the status island shows, unless it is hidden. The microphone and the camera only while they are in use.
    Symbol { Clock, Weather, Network, Sound, Battery, Microphone, Camera }
);
choice!(
    /// When the battery has its percentage next to it.
    Percentage { Always, Low, Never }
);
choice!(
    /// The date on the bar: `Thu 14`, the short one of Windows, or that one with the day of the week in front.
    DateShows { Day, Windows, Full, Off }
);
choice!(Screens { All, Others, Main });
choice!(Logo { Clear, Dark, Blue, Aurora, Bird, Light });
choice!(Glass { Live, Wallpaper, Solid });
choice!(
    /// The thin line around the glass.
    Border { Normal, Clear, Off }
);
choice!(Theme { Dark, Light, Auto });
choice!(
    /// Whether things move: as Windows is told to, in any case, or not at all.
    Animations { Windows, On, Off }
);
choice!(MotionStyle { Springy, Calm });
choice!(
    /// Whether to go easy on the battery: while Windows does, in any case, or never.
    Saving { Windows, Always, Never }
);
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(
    /// The day a week begins with. `Auto`: the one Windows has for the region.
    Week { Auto, Monday, Saturday, Sunday }
);
choice!(
    /// The calendars a day can be shown in. `Off` is only for the second one.
    Calendar { Off, Gregorian, Persian, Islamic, Hebrew, Chinese, Vietnamese, Korean }
);
impl Calendar {
    /// Those whose months can be the ones on show.
    pub const MAIN: [Self; 4] = [Self::Gregorian, Self::Persian, Self::Islamic, Self::Hebrew];
}
choice!(
    /// Whose way it is to work out the prayer times, most of them by the country of the authority. `Auto`: by where the town is.
    /// `League`: the Muslim World League.
    Method {
        Auto,
        League,
        SaudiArabia,
        Egypt,
        Jordan,
        Kuwait,
        Qatar,
        Emirates,
        Turkey,
        Morocco,
        Algeria,
        Tunisia,
        Iran,
        Jafari,
        Pakistan,
        Malaysia,
        Singapore,
        Indonesia,
        France,
        Russia,
        UnitedStates
    }
);
choice!(
    /// Whether to ask for the weather in the town. `Auto`: until a town is chosen for the prayer times, which need no internet.
    Forecast { Auto, On, Off }
);
choice!(Units { Auto, Celsius, Fahrenheit });
impl Units {
    pub fn fahrenheit(self, us: bool) -> bool {
        self == Self::Fahrenheit || self == Self::Auto && us
    }
}
choice!(
    /// How Start shows all apps: as tiles, or as a list under letters.
    AppsAs { Grid, List }
);
choice!(
    /// Where Start opens: out of the pill, in the middle of the screen, or at its button.
    StartAt { Pill, Middle, Button }
);
choice!(
    /// What the Start button looks like. `Picture`: the one chosen for it under `icons`.
    StartButton { VF9Bar, Squares, Picture, Hidden }
);
choice!(StartSize { Small, Normal, Large });
choice!(Engine { Google, DuckDuckGo, Bing, Brave, Qwant, Startpage, Ecosia, Kagi, Own });

impl Engine {
    /// Those with an address of their own.
    pub const KNOWN: [(Engine, &str, &str); 8] = [
        (Engine::Google, "Google", "https://www.google.com/search?q=%s"),
        (Engine::DuckDuckGo, "DuckDuckGo", "https://duckduckgo.com/?q=%s"),
        (Engine::Bing, "Bing", "https://www.bing.com/search?q=%s"),
        (Engine::Brave, "Brave", "https://search.brave.com/search?q=%s"),
        (Engine::Qwant, "Qwant", "https://www.qwant.com/?q=%s"),
        (Engine::Startpage, "Startpage", "https://www.startpage.com/do/search?q=%s"),
        (Engine::Ecosia, "Ecosia", "https://www.ecosia.org/search?q=%s"),
        (Engine::Kagi, "Kagi", "https://kagi.com/search?q=%s"),
    ];
}

/// The site of an address to search with, which has `%s` where the words go.
pub fn site(address: &str) -> Option<&str> {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"))?;
    let (host, path) = rest.split_at(rest.find(['/', '?', '#'])?);
    let plain = |s: &str| !s.contains(|c: char| c.is_whitespace() || c.is_control());
    (!host.is_empty() && !host.contains(['%', '@']) && path.contains("%s") && plain(rest)).then(|| host.strip_prefix("www.").unwrap_or(host))
}

impl SearchCfg {
    /// What searches the web, and its address for `q`. Without a usable address of one's own it is the first of the known ones.
    pub fn web(&self, q: &str) -> (&str, String) {
        let known = Engine::KNOWN.iter().find(|k| k.0 == self.engine).map(|k| (k.1, k.2));
        let own = || site(&self.own).map(|name| (name, self.own.as_str()));
        let (name, address) = known.or_else(own).unwrap_or((Engine::KNOWN[0].1, Engine::KNOWN[0].2));
        (name, address.replace("%s", &crate::search::encode(q)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Gpu,
    Batteries,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Prayers,
    Wallpaper,
    Tray,
    Desktops,
    ShowDesktop,
    /// The user's sets of apps, one button each.
    Groups,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Batteries,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Prayers,
        Island::Wallpaper,
        Island::Tray,
        Island::Desktops,
        Island::ShowDesktop,
        Island::Groups,
    ];
    /// Those that measure the computer.
    pub fn meter(self) -> bool {
        matches!(self, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network)
    }
    pub fn joinable(self) -> bool {
        self.meter() || matches!(self, Island::Ai | Island::ScreenTime | Island::Batteries | Island::Prayers)
    }
    /// The pill, the apps and the clock are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

/// A tile of quick settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tile {
    Network,
    Bluetooth,
    Sound,
    Power,
    Vpn,
    Quiet,
    Focus,
    Theme,
    Screenshot,
    ColourPicker,
    NightLight,
    DarkMode,
    Airplane,
    Hotspot,
    BatterySaver,
    Microphones,
    Cast,
    Project,
    Accessibility,
}

impl Tile {
    pub const ALL: &'static [Tile] = &[
        Tile::Network,
        Tile::Bluetooth,
        Tile::Sound,
        Tile::Power,
        Tile::Vpn,
        Tile::Quiet,
        Tile::Focus,
        Tile::Theme,
        Tile::Screenshot,
        Tile::ColourPicker,
        Tile::NightLight,
        Tile::DarkMode,
        Tile::Airplane,
        Tile::Hotspot,
        Tile::BatterySaver,
        Tile::Microphones,
        Tile::Cast,
        Tile::Project,
        Tile::Accessibility,
    ];
    /// The wide ones come first, and also say how things stand.
    pub fn wide(self) -> bool {
        matches!(self, Tile::Network | Tile::Bluetooth | Tile::Sound | Tile::Power | Tile::Vpn)
    }
}

/// A list without the names that this version does not know. They come from a newer one, or are typos.
fn known<'a, D: Deserializer<'a>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<toml::Value>::deserialize(d)?.into_iter().filter_map(|v| v.try_into().ok()).collect())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub switcher: Switcher,
    pub quick: QuickCfg,
    pub status: Status,
    pub pill: PillCfg,
    pub home: Home,
    pub weather: WeatherCfg,
    pub prayers: Prayers,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub pc_alerts: PcAlerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub tools: Tools,
    pub groups: Groups,
    /// Settings of features this build does not know yet.
    #[serde(skip)]
    pub other: Other,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Other {
    keys: toml::Table,
    /// Unknown islands still have a place in the row after a save.
    islands: Vec<(usize, String)>,
    joined: Vec<toml::Value>,
}

/// Apps that are opened together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub name: String,
    pub apps: Vec<String>,
    /// Opening it holds the bar's notifications.
    pub quiet: bool,
    /// The wallpaper it brings; empty leaves the one there is.
    pub wallpaper: String,
}

impl Group {
    pub const MOST: usize = 6;
    /// Those of its apps that have no window yet.
    pub fn missing(&self, open: &[String]) -> Vec<String> {
        self.apps.iter().filter(|a| !open.contains(a)).cloned().collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Groups {
    pub list: Vec<Group>,
    /// "Do not disturb" is on because a mode switched it on, so the next mode may switch it off.
    pub quieted: bool,
}

impl Config {
    /// "Do not disturb" switched by hand, which makes it yours and no mode's.
    pub fn toggle_do_not_disturb(&mut self) {
        self.alerts.do_not_disturb ^= true;
        self.groups.quieted = false;
    }
    /// A mode opens. It switches off only the quiet a mode switched on.
    pub fn mode_quiet(&mut self, quiet: bool) {
        let ours = self.groups.quieted || !self.alerts.do_not_disturb;
        if quiet {
            self.alerts.do_not_disturb = true;
        } else if self.groups.quieted {
            self.alerts.do_not_disturb = false;
        }
        self.groups.quieted = quiet && ours;
    }
}

/// Something of Windows another program can stand in for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    TaskManager,
    Files,
    Settings,
}
/// Those programs. Empty is the one of Windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    pub task_manager: String,
    pub file_manager: String,
    /// Gets the address of the page, such as `ms-settings:display`.
    pub settings: String,
}
impl Tools {
    pub fn slot(&mut self, t: Tool) -> &mut String {
        match t {
            Tool::TaskManager => &mut self.task_manager,
            Tool::Files => &mut self.file_manager,
            Tool::Settings => &mut self.settings,
        }
    }
    /// The path of the program that was chosen. "Copy as path" puts quotes around it.
    pub fn chosen(&self, t: Tool) -> Option<&str> {
        let p = match t {
            Tool::TaskManager => &self.task_manager,
            Tool::Files => &self.file_manager,
            Tool::Settings => &self.settings,
        };
        Some(p.trim().trim_matches('"').trim()).filter(|p| !p.is_empty())
    }
}
impl Tool {
    /// Whose work it is to open this, and the words the program gets for it.
    pub fn of(target: &str, folder: bool) -> Option<(Tool, String)> {
        let low = target.to_lowercase();
        if low.starts_with("ms-settings:") {
            return Some((Tool::Settings, target.to_owned()));
        }
        match low.rsplit('\\').next() {
            Some("taskmgr.exe") => Some((Tool::TaskManager, String::new())),
            Some("explorer.exe") => Some((Tool::Files, String::new())),
            // After a single backslash the quote would belong to the path, as in "D:\".
            _ if folder => Some((Tool::Files, format!("\"{target}{}\"", if target.ends_with('\\') { "\\" } else { "" }))),
            _ => None,
        }
    }
}

/// Up to 0.6 there were four sizes, and they had names.
fn percent<'a, D: serde::Deserializer<'a>>(d: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Size {
        Number(f32),
        Name(String),
    }
    Ok(match Size::deserialize(d)? {
        Size::Number(n) => n,
        Size::Name(n) if n == "small" => 88.0,
        Size::Name(n) if n == "large" => 114.0,
        Size::Name(n) if n == "larger" => 130.0,
        Size::Name(_) => 100.0,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    /// Of everything VF9 Bar shows, in per cent.
    #[serde(deserialize_with = "percent")]
    pub size: f32,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Win+S opens our search, not that of Windows.
    pub search_key: bool,
    pub clock: Clock,
    pub week: Week,
    /// What months, days and years are counted by.
    pub calendar: Calendar,
    /// Another one, whose days stand below those of the month.
    pub second_calendar: Calendar,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

/// Alt+Tab, unless it is left to Windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Switcher {
    pub place: SwitcherAt,
    /// Pointing at a window does not choose it.
    pub by_click: bool,
    /// Leave out the windows on other screens.
    pub this_screen: bool,
    /// Alt and the key above Tab goes through the windows of the app in front.
    pub same_app: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub logo: Logo,
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// How dark the shadows are, in per cent. At 0 there are none.
    pub shadows: f32,
    /// How round the corners of islands and panels are, in per cent. At 0 they are square.
    pub corners: f32,
    pub border: Border,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub animations: Animations,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub saving: Saving,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    /// The islands in the middle, and those at the two ends of the screen, each from left to right. None is there twice.
    pub order: Vec<Island>,
    pub left: Vec<Island>,
    pub right: Vec<Island>,
    /// Neither islands nor apps can be dragged to another place.
    pub locked: bool,
    /// The island of the pill hangs at the top, the rest stays on the bar below. Only with the bar at the bottom.
    pub island: bool,
    /// A gap between the top of the screen and that island.
    pub island_floating: bool,
    /// Closed, it is a small capsule with the cover, the time and the sound wave, and nothing else.
    pub island_simple: bool,
    /// It opens with a click, not by pointing at it.
    pub island_click: bool,
    /// Network, sound and battery are up on the island, not on the bar below.
    pub island_controls: bool,
    pub island_date: bool,
    pub island_battery: bool,
    pub island_prayer: bool,
    /// It stays while the bar below hides.
    pub island_stays: bool,
    /// It hides from a maximised window too.
    pub island_tuck: bool,
    pub joined: Vec<Vec<Island>>,
    pub dim: bool,
    #[serde(rename = "screens")]
    pub selection: Screens,
    /// What is different on single screens, by a name that stays the same when the computer starts again.
    #[serde(rename = "displays")]
    pub screens: BTreeMap<String, OnScreen>,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    /// Reopen pinned panels on their own screens at startup.
    pub restore_panels: bool,
    /// Leave out the island of a pinned panel that is somewhere else.
    pub hide_pinned: bool,
    pub hide: Hide,
    /// The edge lights up under the pointer that calls the bar.
    pub edge_glow: bool,
    /// A thin line stays at the edge while the bar is hidden.
    pub line: bool,
    /// It comes out while a program wants the user.
    pub on_alert: bool,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// How far the bar is from the edge of the screen, in units of the interface.
    pub distance: f32,
    pub backing: Backing,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// How many times its size an icon has under the pointer.
    pub growth: f32,
    /// Icons hop on a click, while an app starts and when it wants attention.
    pub hop: bool,
    /// Icons that are full squares, such as those of many games, get round corners.
    pub round_icons: bool,
    /// Behind the apps.
    pub recycle_bin: bool,
    pub middle_click_closes: bool,
    pub several: Several,
    pub wheel: Wheel,
    pub marks: Marks,
    /// So many apps that were used lately stay at the end.
    pub recent: u8,
    /// Their titles next to the icons, when each window has its own.
    pub titles: bool,
    pub labels: bool,
    /// The menu of an app has what the app offers there: recent folders, things to do.
    pub jumps: bool,
    /// The numbers and small pictures programs put on their icons, such as unread messages.
    pub badges: bool,
    pub previews: Previews,
    /// Show a window whole while pointing at its preview.
    pub peek: bool,
    pub meters: Meters,
    pub disk: DiskShows,
    /// Which drive the disk island is about, by its letter. Empty is the first one, `all` all of them together.
    pub drive: String,
    /// The id of the network adapter to measure. Empty is the one that leads to the internet.
    pub adapter: String,
    /// Speeds as those who sell connections tell them, in bits.
    pub bits: bool,
    pub desktops: Desks,
    pub scrolling: Scrolling,
    pub gpu: GpuShows,
    pub temperatures: bool,
    pub batteries: BatteryShows,
    pub hidden_batteries: Vec<String>,
    /// The name of the graphics card to measure. Empty is the busiest one.
    pub card: String,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    /// Apps whose windows are shown even if they ask to be left out.
    pub always_show: Vec<String>,
    pub icons: BTreeMap<String, String>,
    /// The profiles of browsers among the pins and `hidden_apps`, for when they have no window to ask.
    pub profiles: BTreeMap<String, Profile>,
    /// Start follows the bar until its first edit.
    pub start_button: StartButton,
    pub start_pins: Option<crate::start::StartPins>,
    /// Persistent notification icon identities, in the order they were pinned: `guid:…`, or what `tray_key` says.
    pub tray_pins: Vec<String>,
    /// The others the way somebody has put them. New ones come last.
    pub tray_order: Vec<String>,
    /// Apps that are brought back by their icon in the notification area while they have no window. Starting them again would
    /// give a second one.
    pub by_tray: Vec<String>,
    /// Those that nobody wants to see.
    pub tray_hidden: Vec<String>,
    /// An arrow next to the pinned ones opens the others, instead of the quick settings.
    pub tray_arrow: bool,
}

/// Where a screen differs from the others. What is not said here follows the settings for all of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnScreen {
    /// There is no bar on it.
    pub off: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide: Option<Hide>,
    /// Islands that are left out there.
    pub without: Vec<Island>,
}

impl Bar {
    /// Only the full horizontal meter has room for a second number.
    pub fn show_heat(&self) -> bool {
        self.temperatures && !self.edge.upright() && self.meters == Meters::Full
    }
    pub const ALL_DRIVES: &'static str = "all";
    /// The drives the disk island is about. One that is not there may come back; until then it is the first.
    pub fn drives<'a, T>(&self, all: &'a [T], letter: impl Fn(&T) -> char) -> &'a [T] {
        Self::selected_drives(&self.drive, all, letter)
    }
    pub fn selected_drives<'a, T>(drive: &str, all: &'a [T], letter: impl Fn(&T) -> char) -> &'a [T] {
        let one = |d: &T| drive.len() == 1 && drive.starts_with(letter(d));
        match all.iter().find(|d| one(d)) {
            Some(d) => std::slice::from_ref(d),
            None if drive == Self::ALL_DRIVES => all,
            None => &all[..all.len().min(1)],
        }
    }
    pub fn group(&self, i: Island) -> Option<&[Island]> {
        self.joined.iter().find(|g| g.contains(&i)).map(Vec::as_slice)
    }

    /// The island at the top has no place of its own on a bar that is not at the bottom.
    pub fn floats_home(&self) -> bool {
        self.island && self.edge == Edge::Bottom
    }
    pub fn parts<'a>(&'a self, i: &'a Island) -> &'a [Island] {
        self.group(*i).unwrap_or(std::slice::from_ref(i))
    }

    pub fn glass(&self, i: Island) -> Island {
        self.parts(&i)[0]
    }

    pub fn glasses(&self) -> Vec<Island> {
        self.islands().filter(|&i| self.glass(i) == i).collect()
    }

    /// Join whole groups, keeping the order within each.
    pub fn join(&mut self, a: Island, b: Island) {
        if self.glass(a) == self.glass(b) || ![a, b].iter().all(|i| i.joinable() && self.zone(*i).is_some()) {
            return;
        }
        let mut parts = vec![];
        for i in [a, b] {
            parts.extend_from_slice(self.parts(&i));
            self.split(i);
        }
        self.joined.push(parts);
    }

    pub fn take_out(&mut self, i: Island) {
        self.joined.retain_mut(|g| {
            g.retain(|&part| part != i);
            g.len() >= 2
        });
    }

    pub fn split(&mut self, i: Island) {
        self.joined.retain(|g| !g.contains(&i));
    }

    /// With only a Windows taskbar the tray icon still opens Settings.
    pub fn bars(&self, all: &[&str]) -> Vec<usize> {
        let first = usize::from(self.selection == Screens::Others);
        let v: Vec<_> = (first..all.len()).filter(|&n| self.selection != Screens::Main && self.screens.get(all[n]).is_none_or(|s| !s.off)).collect();
        if v.is_empty() {
            (first..(first + 1).min(all.len())).collect()
        } else {
            v
        }
    }
    /// Give a screen a bar or take it away. The last one stays.
    pub fn toggle_screen(&mut self, screen: &str, all: &[&str]) {
        let on = self.bars(all);
        // One that only stood in for the others has a bar of its own from here on.
        for n in &on {
            self.on_screen(all[*n], |s| s.off = false);
        }
        let has = on.iter().any(|n| all[*n] == screen);
        self.on_screen(screen, |s| s.off = has && on.len() > 1);
    }
    /// Change what is different on one screen. Nothing is kept of a screen that is like all the others.
    pub fn on_screen(&mut self, screen: &str, f: impl FnOnce(&mut OnScreen)) {
        let mut s = self.screens.remove(screen).unwrap_or_default();
        f(&mut s);
        if s != OnScreen::default() {
            self.screens.insert(screen.to_owned(), s);
        }
    }
    pub fn hide_on(&self, screen: &str) -> Hide {
        self.screens.get(screen).and_then(|s| s.hide).unwrap_or(self.hide)
    }
    /// Whether an island that is on the bar is on that of this screen too.
    pub fn is_on(&self, i: Island, screen: &str) -> bool {
        self.screens.get(screen).is_none_or(|s| !s.without.contains(&i))
    }
    /// The rows of the bar, in the order in which they are on the screen.
    pub const ZONES: [Zone; 3] = [Zone::Left, Zone::Middle, Zone::Right];
    pub fn row(&self, z: Zone) -> &Vec<Island> {
        match z {
            Zone::Left => &self.left,
            Zone::Middle => &self.order,
            Zone::Right => &self.right,
        }
    }
    fn row_mut(&mut self, z: Zone) -> &mut Vec<Island> {
        match z {
            Zone::Left => &mut self.left,
            Zone::Middle => &mut self.order,
            Zone::Right => &mut self.right,
        }
    }
    /// Every island that is switched on, from left to right.
    pub fn islands(&self) -> impl Iterator<Item = Island> + '_ {
        Self::ZONES.into_iter().flat_map(|z| self.row(z).iter().copied())
    }
    /// Which row an island is in, if it is on the bar at all.
    pub fn zone(&self, i: Island) -> Option<Zone> {
        Self::ZONES.into_iter().find(|z| self.row(*z).contains(&i))
    }
    /// The next prayer is told in one place: on the island at the top, or on the bar.
    pub fn prayer_up(&self) -> bool {
        self.island_prayer && self.zone(Island::Prayers).is_none()
    }
    pub fn put_prayer(&mut self, up: bool) {
        self.island_prayer = up;
        self.put(Island::Prayers, (!up).then_some(Zone::Middle));
    }
    /// Show an island in that row, or take it off the bar. A new one joins on the side of the middle, so that
    /// whatever is in the corner stays there. Only the button for the desktop belongs into the corner itself.
    pub fn put(&mut self, i: Island, to: Option<Zone>) {
        if let Some(z) = to.filter(|_| self.group(i).is_some()) {
            let after = self.row(z).iter().rev().find(|k| !self.parts(&i).contains(k) && **k != Island::ShowDesktop).copied();
            if self.zone(self.glass(i)) != to {
                self.move_to(i, z, after);
            }
            return;
        }
        if self.zone(i) == to {
            return;
        }
        for z in Self::ZONES {
            self.row_mut(z).retain(|x| *x != i);
        }
        let Some(z) = to else { return };
        let row = self.row_mut(z);
        row.insert(if z == Zone::Right && i != Island::ShowDesktop { 0 } else { row.len() }, i);
    }
    /// Move an island into a row, behind another one there, or to its beginning.
    pub fn move_to(&mut self, i: Island, to: Zone, after: Option<Island>) {
        let parts = self.parts(&i).to_vec();
        for z in Self::ZONES {
            self.row_mut(z).retain(|x| !parts.contains(x));
        }
        let row = self.row_mut(to);
        let at = after.and_then(|a| row.iter().position(|x| *x == a)).map_or(0, |n| n + 1);
        row.splice(at..at, parts);
    }
    /// Which of the ready-made layouts this is, in whatever order the islands are.
    pub fn layout(&self) -> Option<Layout> {
        if self.left.is_empty() && self.right.iter().all(|i| *i == Island::ShowDesktop) {
            return Some(Layout::Middle);
        }
        let at = [Island::Apps, Island::Pill, Island::Status].map(|i| self.zone(i));
        (at == [Some(Zone::Left), Some(Zone::Middle), Some(Zone::Right)]).then_some(Layout::Windows)
    }
    /// Put the islands that are there into the places of a ready-made layout. Nothing changes if it is this one already.
    pub fn arrange(&mut self, to: Layout) {
        if self.layout() == Some(to) {
            return;
        }
        use Island::*;
        let is = |i: &Island| self.zone(*i).is_some();
        let widgets = || self.islands().filter(|i| !i.fixed() && !matches!(i, Tray | ShowDesktop));
        let status = [Tray, Status].into_iter().filter(is);
        (self.left, self.order, self.right) = match to {
            Layout::Middle => {
                // As at the beginning: the limits come after the apps, all the others before the clock.
                let row = widgets().filter(|i| *i != Ai).chain(status).chain([Pill, Apps]).chain(widgets().filter(|i| *i == Ai));
                (vec![], row.collect(), [ShowDesktop].into_iter().filter(is).collect())
            }
            Layout::Windows => (vec![Apps], vec![Pill], widgets().chain(status).chain([ShowDesktop]).collect()),
        };
    }
    /// The islands of the beginning in their places. What was pinned to the bar stays pinned.
    pub fn reset_layout(&mut self) {
        self.joined.clear();
        let new = Bar::default();
        (self.left, self.order, self.right) = (new.left, new.order, new.right);
        self.place_tray();
        for s in self.screens.values_mut() {
            s.without.clear();
        }
    }
    /// Whether there is something for the island of the tray.
    pub fn has_tray(&self) -> bool {
        self.tray_arrow || !self.tray_pins.is_empty()
    }
    /// What is pinned needs an island. It starts next to the clock, wherever that is.
    pub fn place_tray(&mut self) {
        if self.zone(Island::Tray).is_none() && self.has_tray() {
            let row = self.row_mut(self.zone(Island::Status).unwrap_or_default());
            let at = row.iter().position(|i| *i == Island::Status).unwrap_or(0);
            row.insert(at, Island::Tray);
        }
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.drop_tray(key, &TrayDrop::Pin(None));
        }
    }
    pub fn toggle_tray_hidden(&mut self, key: &str) {
        if self.tray_hidden.iter().any(|k| k == key) {
            self.tray_hidden.retain(|k| k != key);
        } else {
            self.tray_pins.retain(|k| k != key);
            self.tray_hidden.push(key.to_owned());
        }
    }
    /// What letting go of a dragged tray icon does to the pins. The order in the panels is up to `tray_order`.
    pub fn drop_tray(&mut self, key: &str, to: &TrayDrop) {
        match to {
            TrayDrop::Keep | TrayDrop::Among(_) => return,
            TrayDrop::Pin(Some(before)) if before == key => return,
            _ => self.tray_pins.retain(|k| k != key),
        }
        if let TrayDrop::Pin(before) = to {
            let at = before.as_ref().and_then(|b| self.tray_pins.iter().position(|k| k == b)).unwrap_or(self.tray_pins.len());
            self.tray_pins.insert(at, key.to_owned());
            self.tray_hidden.retain(|k| k != key);
            self.place_tray();
        }
    }
    fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        // Who puts an island at one end by hand need not take it out of the middle.
        for z in [Zone::Left, Zone::Right, Zone::Middle] {
            self.row_mut(z).retain(|i| seen.insert(*i));
        }
        for (must, at) in [(Island::Pill, self.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !seen.contains(&must) {
                self.order.insert(at.min(self.order.len()), must);
            }
        }
        // Only a group that survives can claim a member.
        self.joined.retain_mut(|g| {
            let mut unique = std::collections::HashSet::new();
            g.retain(|i| i.joinable() && seen.contains(i) && unique.insert(*i));
            if g.len() < 2 {
                return false;
            }
            for i in g {
                seen.remove(i);
            }
            true
        });
        for s in self.screens.values_mut() {
            // The pill is what comes out when the rest of the bar is hidden.
            s.without.retain(|i| *i != Island::Pill);
        }
        self.screens.retain(|_, s| *s != OnScreen::default());
        let (pins, hidden, start) = (&self.pins, &self.hidden_apps, &self.start_pins);
        self.profiles.retain(|id, _| pins.iter().flatten().chain(hidden).any(|p| p == id) || start.as_ref().is_some_and(|s| s.contains(id)));
        for keys in [&mut self.tray_pins, &mut self.tray_order, &mut self.tray_hidden] {
            let mut seen = std::collections::HashSet::new();
            *keys = keys.iter().map(|k| lasting(k)).filter(|k| seen.insert(k.clone())).collect();
        }
        self.tray_hidden.retain(|k| !self.tray_pins.contains(k));
        self.distance = if self.distance.is_finite() { self.distance.clamp(0.0, Bar::DISTANCE_MAX).round() } else { 8.0 };
        self.growth = if self.growth.is_finite() { self.growth.clamp(Bar::GROWTH_MIN, Bar::GROWTH_MAX) } else { 1.4 };
        self.recent = self.recent.min(Bar::RECENT_MAX);
        self.icon_size = if self.icon_size.is_finite() { self.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
    }
}

/// How a tray icon without a GUID is remembered: by its owner, such as `app:chat`, and the number it has there. Some programs take
/// the handle of a window or an address in memory for that number, and have another one after every start. Nobody counts that
/// far, so a large number is left out.
pub fn tray_key(owner: &str, number: u32) -> String {
    if number > 0xFFFF {
        format!("{owner}:any")
    } else {
        format!("{owner}:{number}")
    }
}
/// The same for one that was written down with such a number.
fn lasting(key: &str) -> String {
    let named = !key.starts_with("guid:");
    key.rsplit_once(':').filter(|_| named).and_then(|(owner, n)| Some(tray_key(owner, n.parse().ok()?))).unwrap_or_else(|| key.into())
}

/// Where a tray icon on the pointer would go.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TrayDrop {
    /// Letting go changes nothing.
    #[default]
    Keep,
    /// Onto the bar, before that pin or last.
    Pin(Option<String>),
    /// Off the bar.
    Out,
    /// In a panel, to the place of that one.
    Among(String),
}

/// A browser as one of its profiles, in the words of the windows of that profile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// The browser.
    pub app: String,
    pub name: String,
    /// The file of its icon, if it has one.
    pub icon: String,
    /// The command line that opens a window of this profile.
    pub command: String,
}

impl Profile {
    /// The program that opens it, and what to tell it.
    pub fn start(&self) -> (String, String) {
        crate::removal::split(&self.command, |p| Path::new(p).is_file())
    }
}

impl Bar {
    pub const DISTANCE_MAX: f32 = 24.0;
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    pub const GROWTH_MIN: f32 = 1.1;
    pub const GROWTH_MAX: f32 = 1.8;
    pub const RECENT_MAX: u8 = 5;

    /// Whether panels open beside the bar and leave the islands where they are. Next to an upright one they always do: most
    /// are so high that hardly an island would keep its place.
    pub fn floats(&self) -> bool {
        self.floating_panels || self.edge.upright()
    }
    /// How far an icon really grows: big ones have less room before they lie on their neighbours.
    pub fn grows(&self) -> f32 {
        self.growth.min(47.0 / self.icon_size)
    }
}

/// What the island with the clock shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub seconds: bool,
    pub date: DateShows,
    /// The date goes below the time.
    pub two_lines: bool,
    /// A click on the clock opens the calendar, and not all that the pill has.
    pub calendar: bool,
    pub hidden: Vec<Symbol>,
    pub battery_percent: Percentage,
    /// A ring for the battery of each Bluetooth device that is connected.
    pub devices: bool,
    pub keyboard: Shows,
    /// The pill names the new language when it changes.
    pub keyboard_pill: bool,
}
impl Status {
    /// With so much left a battery is low.
    pub const LOW: u8 = 20;
    pub fn shows(&self, s: Symbol) -> bool {
        !self.hidden.contains(&s)
    }
    pub fn show(&mut self, s: Symbol, on: bool) {
        self.hidden.retain(|x| *x != s);
        if !on {
            self.hidden.push(s);
        }
    }
    /// Is the language of the keyboard worth a place, with these layouts to choose from? One that writes in two ways is
    /// enough.
    pub fn names_keyboard(&self, layouts: &[isize]) -> bool {
        match self.keyboard {
            Shows::Auto => layouts.len() > 1 || layouts.iter().any(|l| crate::keyboard::writes_two_ways(*l)),
            Shows::Always => true,
            Shows::Never => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PillCfg {
    pub at_rest: AtRest,
    /// For `AtRest::Words`. Empty: the greeting.
    pub words: String,
    /// Show the brightness, and not the bubble of Windows.
    pub brightness: bool,
    /// Caps Lock, Num Lock and another sound output show for a moment.
    pub changes: bool,
    pub music: bool,
    /// Players whose music it leaves out, by the names Windows has for them.
    pub quiet: Vec<String>,
    /// Keys for the music while it is pointed at.
    pub keys: bool,
    /// A line that shows how far the song is.
    pub progress: bool,
    /// A click on the music opens the player alone, not all of Home.
    pub player: bool,
    /// The words of the song, line by line. They come from the internet.
    pub lyrics: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickCfg {
    /// Those that are shown, in their order.
    #[serde(deserialize_with = "known")]
    pub tiles: Vec<Tile>,
    /// Write on the sliders how far they are.
    pub percent: bool,
    /// The brightness slider sets every screen, and not only the one it is on.
    pub all_screens: bool,
    /// Play the sound of Windows when the volume slider is let go.
    pub chime: bool,
    /// What can be pulled out, while there is something.
    pub drives: bool,
}

impl QuickCfg {
    pub fn toggle(&mut self, t: Tile) {
        if self.tiles.contains(&t) {
            self.tiles.retain(|x| *x != t);
        } else {
            self.tiles.push(t);
        }
    }
    /// Change places with the one before or after it. Wide ones and small ones stand apart.
    pub fn step(&mut self, t: Tile, back: bool) {
        let alike: Vec<usize> = (0..self.tiles.len()).filter(|i| self.tiles[*i].wide() == t.wide()).collect();
        let Some(n) = alike.iter().position(|i| self.tiles[*i] == t) else { return };
        if let Some(to) = if back { n.checked_sub(1) } else { Some(n + 1) }.and_then(|m| alike.get(m)) {
            self.tiles.swap(alike[n], *to);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub playlists: bool,
    pub playlist_order: PlaylistOrder,
    /// The pill shows a new song for a moment, whatever else it has to say.
    pub new_songs: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// The break that starts by itself afterwards; 0 for none.
    pub break_minutes: i64,
    /// Minutes on the two buttons for a timer.
    pub timers: [i64; 2],
    /// So many minutes before an event the pill tells; 0 for never.
    pub remind_minutes: i64,
    /// Ring when a timer ends, instead of a short sound.
    pub ring: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    /// The prayer times are those of this town too.
    pub town: Option<Town>,
    pub show: Forecast,
    pub units: Units,
    /// How clean the air is, too.
    pub air: bool,
}

impl WeatherCfg {
    /// The town whose weather is wanted.
    pub fn at(&self) -> Option<&Town> {
        self.town.as_ref().filter(|_| self.show != Forecast::Off)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prayers {
    pub method: Method,
    /// Asr by the longer shadow.
    pub hanafi: bool,
    /// The pill tells when it is time, and so many minutes before. 0: only then. -1: not at all.
    pub remind_minutes: i64,
    /// Minutes to add to each of the five, for a mosque with times of its own.
    pub adjust: [i8; 5],
    /// At the call: pause what plays and keep the bar quiet for a while.
    pub hush: bool,
}
impl Prayers {
    pub const ADJUST_MAX: i8 = 30;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    /// The address of a search of one's own, with `%s` in it.
    pub own: String,
    pub files: bool,
    /// Ask the program Everything for them while it is running.
    pub everything: bool,
    /// The Windows key and the button open the Start menu of Windows.
    pub windows_start: bool,
    pub start_at: StartAt,
    pub start_size: StartSize,
    pub pinned: bool,
    pub recent: bool,
    /// Buttons for the user's own folders at the bottom of Start.
    pub places: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    pub apps_as: AppsAs,
    /// The list has the folders of the Start menu of Windows.
    pub folders: bool,
    /// App ids that are not among them; the search still finds those.
    pub hidden: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    /// Quiet while others can see the screen.
    pub quiet_shared: bool,
    /// New ones show by themselves.
    pub in_pill: bool,
    /// On a card there instead of in the pill.
    pub card: Corner,
    /// Keep the banners of Windows off the screen meanwhile.
    pub only_ours: bool,
    /// Tell about a window that flashes, too.
    pub flashing: bool,
    /// Where, while the bar is on every screen.
    pub screen: TellOn,
    pub codes: bool,
    /// Also over a video or a game.
    pub over_full: bool,
    pub seconds: u32,
    /// Those of T3 Code.
    pub agents: Agents,
    /// The sessions of GitHub Copilot, and those of OpenCode.
    pub copilot: Agents,
    pub opencode: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    /// So do files that were downloaded.
    pub downloads: bool,
    pub muted: Vec<String>,
    /// Apps whose flashing means nothing. Their notifications still count.
    pub no_flash: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    /// Leave out what looks like a key, a token or a private key.
    pub skip_secrets: bool,
    /// Days after which it is forgotten, except for what is kept; 0 for never.
    pub forget_days: u32,
    /// How many texts and files are remembered; pictures are fewer, see `Stash::pictures`.
    pub remember: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Ask Claude Code itself, which starts it for a moment. The same for Codex.
    pub ask_claude: bool,
    pub ask_codex: bool,
    pub antigravity: bool,
    /// By account; the others are left alone.
    pub warm: BTreeMap<String, Warm>,
    /// Between these minutes of the day a new window may be started by itself. The same twice is all day long.
    pub warm_from: i64,
    pub warm_to: i64,
    /// Minutes of the day.
    pub warm_times: Vec<i64>,
    /// Which plan of Antigravity it is. Its tool does not say.
    pub antigravity_plan: String,
    /// Read what Orca writes down.
    pub orca: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    /// The session and the week next to each other, whatever `number` says.
    pub both: bool,
    pub count: Count,
    pub detail: Detail,
    /// In the panel one card for each service, with its accounts in short lines.
    pub grouped: bool,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Showing>,
}

impl General {
    pub const SIZE_MIN: f32 = 70.0;
    pub const SIZE_MAX: f32 = 150.0;
    /// The size for a place on the slider. It moves in steps, so that a whole number is easy to hit.
    pub fn size_at(v: f32) -> f32 {
        ((Self::SIZE_MIN + (Self::SIZE_MAX - Self::SIZE_MIN) * v) / 5.0).round() * 5.0
    }
}
impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: 100.0,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            search_key: true,
            clock: Clock::Auto,
            week: Week::Auto,
            calendar: Calendar::Gregorian,
            second_calendar: Calendar::Off,
            welcomed: false,
            updates: true,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavingReason {
    Remote,
    BasicGraphics,
    Power,
}

impl Look {
    pub fn saving_reason(&self, remote: bool, basic: bool, saver: bool) -> Option<SavingReason> {
        match self.saving {
            Saving::Never => None,
            _ if remote => Some(SavingReason::Remote),
            _ if basic => Some(SavingReason::BasicGraphics),
            Saving::Always => Some(SavingReason::Power),
            Saving::Windows if saver => Some(SavingReason::Power),
            _ => None,
        }
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            logo: Logo::Clear,
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            shadows: 100.0,
            corners: 100.0,
            border: Border::Normal,
            accent: "#3ea0ff".into(),
            font: "VF9 Brand Sans".into(),
            animations: Animations::Windows,
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            saving: Saving::Windows,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Memory, Cpu, Status, Pill, Apps],
            left: vec![],
            right: vec![],
            locked: false,
            island: false,
            island_floating: false,
            island_simple: false,
            island_click: false,
            island_controls: false,
            island_date: false,
            island_battery: true,
            island_prayer: true,
            island_stays: true,
            island_tuck: false,
            joined: vec![],
            dim: false,
            selection: Screens::All,
            screens: BTreeMap::new(),
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            restore_panels: true,
            hide_pinned: true,
            hide: Hide::Never,
            edge_glow: true,
            line: false,
            on_alert: false,
            reserve_space: true,
            distance: 8.0,
            backing: Backing::Off,
            icon_size: 26.0,
            magnify: true,
            growth: 1.4,
            hop: true,
            round_icons: false,
            recycle_bin: false,
            middle_click_closes: false,
            several: Several::Next,
            wheel: Wheel::Nothing,
            marks: Marks::Dots,
            recent: 0,
            titles: false,
            labels: true,
            jumps: true,
            badges: true,
            previews: Previews::Always,
            peek: false,
            meters: Meters::Full,
            disk: DiskShows::Free,
            drive: String::new(),
            adapter: String::new(),
            bits: false,
            desktops: Desks::Dots,
            scrolling: Scrolling::Volume,
            gpu: GpuShows::Load,
            temperatures: true,
            batteries: BatteryShows::Lowest,
            hidden_batteries: vec![],
            card: String::new(),
            pins: None,
            hidden_apps: vec![],
            always_show: vec![],
            icons: BTreeMap::new(),
            start_button: StartButton::VF9Bar,
            profiles: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            tray_order: vec![],
            by_tray: vec![],
            tray_hidden: vec![],
            tray_arrow: false,
        }
    }
}
impl Default for QuickCfg {
    fn default() -> Self {
        use Tile::*;
        Self {
            tiles: vec![Network, Bluetooth, Sound, Power, Quiet, Focus, Theme, Screenshot, ColourPicker, NightLight, Cast, Accessibility],
            percent: false,
            all_screens: false,
            chime: false,
            drives: true,
        }
    }
}
impl Default for Status {
    fn default() -> Self {
        Self {
            seconds: false,
            date: DateShows::Day,
            two_lines: false,
            calendar: false,
            hidden: vec![],
            battery_percent: Percentage::Always,
            devices: false,
            keyboard: Shows::Auto,
            keyboard_pill: true,
        }
    }
}
impl Default for PillCfg {
    fn default() -> Self {
        Self { at_rest: AtRest::Greeting, words: String::new(), brightness: true, changes: false, music: true, quiet: vec![], keys: true, progress: false, player: false, lyrics: false }
    }
}
impl Home {
    /// A timer still tells the pill when its sound would interrupt someone.
    pub fn timer_sound(&self, quiet: bool, game: bool) -> Option<bool> {
        (!quiet && !game).then_some(self.ring)
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            media: true,
            playlists: true,
            playlist_order: PlaylistOrder::Spotify,
            new_songs: false,
            timer: true,
            stash: true,
            todo: true,
            notifications: true,
            calendar: true,
            focus_minutes: 25,
            break_minutes: 0,
            timers: [5, 15],
            remind_minutes: 10,
            ring: true,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, show: Forecast::Auto, units: Units::Auto, air: false }
    }
}
impl Default for Prayers {
    fn default() -> Self {
        Self { method: Method::Auto, hanafi: false, remind_minutes: 0, adjust: [0; 5], hush: false }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self {
            engine: Engine::Google,
            own: String::new(),
            files: true,
            everything: false,
            windows_start: false,
            start_at: StartAt::Pill,
            start_size: StartSize::Normal,
            pinned: true,
            recent: true,
            places: false,
            all_apps: true,
            apps_as: AppsAs::Grid,
            folders: false,
            hidden: vec![],
        }
    }
}
impl Alerts {
    pub fn of(&self, by: Maker) -> Agents {
        match by {
            Maker::T3 => self.agents,
            Maker::Copilot => self.copilot,
            Maker::OpenCode => self.opencode,
        }
    }
    pub fn any_agents(&self) -> bool {
        Maker::ALL.iter().any(|m| self.of(*m) != Agents::Off)
    }
}
/// What to tell about the computer itself.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PcAlerts {
    /// One reports a problem, or is hotter than it should be.
    pub drives: bool,
    /// The one Windows is on is almost full.
    pub space: bool,
    /// A screen can do a higher refresh rate.
    pub refresh_rate: bool,
    /// The memory can run faster.
    pub memory: bool,
    pub blue_screens: bool,
    /// Windows has waited for a restart for over a day.
    pub restart: bool,
    /// Of wireless devices.
    pub batteries: bool,
}
impl PcAlerts {
    pub fn any(&self) -> bool {
        self.system_checks() || self.batteries
    }
    pub fn system_checks(&self) -> bool {
        self.drives || self.space || self.refresh_rate || self.memory || self.blue_screens || self.restart
    }
}

impl Default for PcAlerts {
    fn default() -> Self {
        Self { drives: true, space: true, refresh_rate: true, memory: true, blue_screens: true, restart: false, batteries: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            quiet_shared: true,
            in_pill: true,
            card: Corner::Off,
            only_ours: false,
            flashing: false,
            screen: TellOn::All,
            codes: true,
            over_full: false,
            seconds: 6,
            agents: Agents::Off,
            copilot: Agents::Off,
            opencode: Agents::Off,
            shots: true,
            downloads: false,
            muted: vec![],
            no_flash: vec![],
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, skip_secrets: true, forget_days: 0, remember: Stash::OTHERS }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self {
            t3: true,
            claude: true,
            codex: true,
            ask_claude: true,
            ask_codex: true,
            antigravity: true,
            warm: BTreeMap::new(),
            warm_from: 8 * 60,
            warm_to: 24 * 60,
            warm_times: vec![],
            antigravity_plan: String::new(),
            orca: false,
            sources: vec![],
            number: Number::Fullest,
            both: false,
            count: Count::Left,
            detail: Detail::Marks,
            grouped: false,
            warn: true,
            accounts: BTreeMap::new(),
        }
    }
}
impl Ai {
    pub fn asks(&self, service: crate::usage::Service) -> bool {
        use crate::usage::Service;
        match service {
            Service::Claude => self.claude && self.ask_claude,
            Service::Codex => self.codex && self.ask_codex,
            Service::Antigravity => self.antigravity,
        }
    }
    /// The name of the plan of an account, if anybody knows it.
    pub fn plan_name<'a>(&'a self, p: &'a crate::usage::Plan) -> &'a str {
        if p.plan.is_empty() && p.maker == crate::usage::Service::Antigravity.name() {
            &self.antigravity_plan
        } else {
            &p.plan
        }
    }
    pub fn warm(&self, account: &str) -> Warm {
        self.warm.get(account).copied().unwrap_or_default()
    }
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// Before 1.6 VF9 Bar wrote all settings but no version. Recognise its old names,
    /// leaving a hand-written list of current keys alone.
    fn upgrade(t: &mut toml::Table) -> bool {
        use crate::release::Version;
        let old = match t.get("version") {
            Some(v) => v.as_str().and_then(Version::parse).is_some_and(|v| v < Version(1, 6, 0)),
            None => t.get("general").is_some_and(|g| g.get("week_starts_monday").is_some() || g.get("size").is_some_and(|s| s.is_str())) || t.get("ai").is_some_and(|a| a.get("off").is_some()),
        };
        if !old {
            return false;
        }
        // An update does not change the week or the degrees somebody is used to. Only the dimming that was on for everybody goes.
        if let Some(bar) = t.get_mut("bar").and_then(toml::Value::as_table_mut) {
            bar.remove("dim");
        }
        true
    }

    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(mut t) = text.parse::<toml::Table>() else { return Config::default() };
        Self::upgrade(&mut t);
        Self::from_table(t)
    }
    fn from_table(mut t: toml::Table) -> Config {
        // Keep VF9 Bar’s screen selection and read Smooth’s table of overrides under its new name.
        if let Some(bar) = t.get_mut("bar").and_then(toml::Value::as_table_mut) {
            if bar.get("screens").is_some_and(toml::Value::is_table) {
                let screens = bar.remove("screens").unwrap();
                bar.insert("displays".into(), screens);
            }
            if let Some(all) = bar.remove("all_screens").and_then(|v| v.as_bool()) {
                bar.entry("screens").or_insert_with(|| if all { "all" } else { "main" }.into());
            }
        }
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest. A list only loses the entries that do not.
            let one = |k: &str, v: &toml::Value| toml::Value::Table(toml::Table::from_iter([(k.to_string(), v.clone())]));
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let fits = |v: &toml::Value| one(key, v).try_into::<T>().is_ok();
                let mut val = val.clone();
                if !fits(&val) {
                    match &mut val {
                        toml::Value::Array(a) => a.retain(|x| fits(&toml::Value::Array(vec![x.clone()]))),
                        toml::Value::Table(t) => t.retain(|k, x| fits(&one(k, x))),
                        _ => continue,
                    }
                    // With nothing left it says nothing.
                    if val.as_array().is_some_and(|a| a.is_empty()) || !fits(&val) {
                        continue;
                    }
                }
                good.insert(key.clone(), val);
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let t_prayer = t.get("prayer").filter(|_| !t.contains_key("prayers")).and_then(|v| v.as_table()).cloned();
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            switcher: section(&t, "switcher"),
            quick: section(&t, "quick"),
            status: section(&t, "status"),
            pill: section(&t, "pill"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            prayers: section(&t, "prayers"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            pc_alerts: section(&t, "pc_alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            tools: section(&t, "tools"),
            groups: section(&t, "groups"),
            other: Other::default(),
        };
        // Up to 0.6 there was one row, and at its end the button for the desktop went to the corner by itself.
        if t.get("bar").is_some_and(|b| b.get("right").is_none()) && c.bar.order.last() == Some(&Island::ShowDesktop) {
            c.bar.put(Island::ShowDesktop, Some(Zone::Right));
        }
        // Up to 0.6 a week began on Monday or on Sunday, whatever Windows said.
        if let Some(monday) = t.get("general").filter(|g| g.get("week").is_none()).and_then(|g| g.get("week_starts_monday")?.as_bool()) {
            c.general.week = if monday { Week::Monday } else { Week::Sunday };
        }
        if let Some(seconds) = t.get("general").and_then(|g| g.get("seconds")?.as_bool()).filter(|_| t.get("status").and_then(|s| s.get("seconds")).is_none()) {
            c.status.seconds = seconds;
        }
        if let Some(on) = t.get("look").and_then(|l| l.get("shadows")?.as_bool()) {
            c.look.shadows = if on { 100.0 } else { 0.0 };
        }
        if let Some(bar) = t.get("bar") {
            if bar.get("language").and_then(|v| v.as_bool()) == Some(false) && t.get("status").and_then(|s| s.get("keyboard")).is_none() {
                c.status.keyboard = Shows::Never;
            }
            if let Some(order) = bar.get("order").and_then(|v| v.as_array()) {
                c.other.islands = order
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| {
                        let name = v.as_str()?;
                        v.clone().try_into::<Island>().is_err().then(|| (i, name.into()))
                    })
                    .collect();
            }
            if let Some(groups) = bar.get("joined").and_then(|v| v.as_array()) {
                c.other.joined = groups.iter().filter(|g| g.as_array().is_some_and(|parts| parts.iter().any(|v| v.is_str() && v.clone().try_into::<Island>().is_err()))).cloned().collect();
            }
        }
        if let Some(ai) = t.get("ai") {
            if let Some(off) = ai.get("off").and_then(|v| v.as_array()) {
                // VF9 Bar 1.5 put a logo inside each ring, including the numbers view.
                if ai.get("ask_codex").is_none() && ai.get("ask_claude").is_none() {
                    c.ai.detail = match c.ai.detail {
                        Detail::Rings => Detail::Apart,
                        Detail::Numbers => Detail::Marks,
                        d => d,
                    };
                }
                for (key, enabled) in [("claude", &mut c.ai.claude), ("codex", &mut c.ai.codex), ("t3", &mut c.ai.t3), ("antigravity", &mut c.ai.antigravity)] {
                    if ai.get(key).is_none() && off.iter().any(|s| s.as_str() == Some(key)) {
                        *enabled = false;
                    }
                }
            }
        }
        // Keep unknown sections and keys, never stale values inside a known map such as pins or accounts.
        if let Ok(known) = toml::Table::try_from(&c) {
            t.retain(|section, value| {
                let Some(keys) = value.as_table_mut() else { return false };
                let Some(part) = known.get(section) else { return true };
                keys.retain(|key, _| {
                    part.get(key).is_none()
                        && !matches!((section, key), ("general", "seconds" | "week_starts_monday") | ("bar", "language" | "pins" | "start_pins") | ("weather", "town") | ("ai", "off"))
                });
                !keys.is_empty()
            });
            c.other.keys = t;
        }
        c.carry_prayer(&t_prayer);
        c.repair();
        c
    }
    /// VF9 Bar up to 1.8 kept the prayer times under `[prayer]`. Once `[prayers]` is written, it rules.
    fn carry_prayer(&mut self, old: &Option<toml::Table>) {
        let Some(old) = old else { return };
        let is = |k: &str| old.get(k).and_then(|v| v.as_bool()) == Some(true);
        if !is("on") {
            return;
        }
        self.prayers.remind_minutes = if is("remind") { 10 } else { 0 };
        self.prayers.hush = is("hush");
        if let Some(by) = old.get("adjust").and_then(|v| v.as_array()) {
            for (to, m) in self.prayers.adjust.iter_mut().zip(by) {
                *to = m.as_integer().unwrap_or(0).clamp(-(Prayers::ADJUST_MAX as i64), Prayers::ADJUST_MAX as i64) as i8;
            }
        }
        self.bar.put(Island::Prayers, Some(Zone::Middle));
    }
    /// Without ours, those of Windows are all there is.
    pub fn hides_banners(&self) -> bool {
        self.alerts.in_pill && self.alerts.only_ours
    }
    /// Are the prayer times on show anywhere? Then the pill tells of them too.
    pub fn prays(&self) -> bool {
        let on_island = self.bar.floats_home() && self.bar.prayer_up();
        on_island || self.bar.zone(Island::Prayers).is_some() || self.pill.at_rest == AtRest::Prayers
    }
    /// Take a town. The first one of somebody who only shows the prayer times does not bring the weather along.
    pub fn settle(&mut self, town: Town) {
        if self.weather.town.is_none() && self.weather.show == Forecast::Auto && self.prays() && self.pill.at_rest != AtRest::Weather {
            self.weather.show = Forecast::Off;
        }
        self.weather.town = Some(town);
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        self.groups.list.retain(|g| !g.apps.is_empty());
        self.groups.list.truncate(Group::MOST);
        for g in &mut self.groups.list {
            g.name = g.name.trim().chars().take(20).collect::<String>().trim_end().into();
            g.apps.truncate(20);
        }
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        if !Calendar::MAIN.contains(&self.general.calendar) {
            self.general.calendar = Calendar::Gregorian;
        }
        let size = &mut self.general.size;
        *size = if size.is_finite() { size.clamp(General::SIZE_MIN, General::SIZE_MAX).round() } else { 100.0 };
        let ai = &mut self.ai;
        for (old, new) in [("antigravity:gemini", "antigravity"), ("antigravity:3p", crate::usage::OTHERS)] {
            if let Some(show) = ai.accounts.remove(old) {
                ai.accounts.entry(new.into()).or_insert(show);
            }
        }
        (ai.warm_from, ai.warm_to) = (ai.warm_from.clamp(0, 1440), ai.warm_to.clamp(0, 1440));
        ai.warm_times.retain(|t| (0..1440).contains(t));
        ai.warm_times.sort_unstable();
        ai.warm_times.dedup();
        ai.warm_times.truncate(crate::warmup::TIMES);
        ai.antigravity_plan = ai.antigravity_plan.trim().chars().take(24).collect();
        self.bar.repair();
        let mut seen = std::collections::HashSet::new();
        self.quick.tiles.retain(|t| seen.insert(*t));
        if let Some(pins) = &mut self.bar.start_pins {
            pins.repair();
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        for part in [&mut self.look.shadows, &mut self.look.corners] {
            *part = if part.is_finite() { part.clamp(0.0, 100.0).round() } else { 100.0 };
        }
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.home.break_minutes = self.home.break_minutes.clamp(0, 60);
        self.home.remind_minutes = self.home.remind_minutes.clamp(0, 24 * 60);
        self.prayers.remind_minutes = self.prayers.remind_minutes.clamp(-1, 60);
        self.prayers.adjust = self.prayers.adjust.map(|m| m.clamp(-Prayers::ADJUST_MAX, Prayers::ADJUST_MAX));
        self.home.timers = self.home.timers.map(|m| m.clamp(1, 180));
        self.feeds.remember = self.feeds.remember.clamp(10, 1000);
    }
    /// The settings after somebody else changed the file. `None` while it is not whole: an editor may be halfway through, and a slip
    /// must not throw away what is in use.
    pub fn changed(text: &str) -> Option<Config> {
        let t = text.trim_start_matches('\u{feff}');
        (!t.trim().is_empty() && t.parse::<toml::Table>().is_ok()).then(|| Config::parse(t))
    }
    /// Settings from a file that the user picked. `None` if there are none in it, so that a wrong file does not reset everything.
    pub fn given(text: &str) -> Option<Config> {
        let t: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
        let ours = toml::Table::try_from(Config::default()).ok()?;
        t.iter().any(|(k, v)| v.is_table() && ours.contains_key(k)).then(|| Config::parse(text.trim_start_matches('\u{feff}')))
    }
    /// The same with one thing changed, written like `status.date="full"`.
    pub fn with(&self, change: &str) -> Option<Config> {
        let mut t = self.table().ok()?;
        let new = change.parse::<toml::Table>().ok()?;
        for (section, keys) in new {
            t.get_mut(&section)?.as_table_mut()?.extend(keys.try_into::<toml::Table>().ok()?);
        }
        Some(Config::parse(&t.to_string()))
    }
    /// The same with these keys as they are at first. They are written like `bar.hide`.
    pub fn reset(&self, keys: &[&str]) -> Config {
        let (Ok(mut t), Ok(first)) = (self.table(), toml::Table::try_from(Config::default())) else { return self.clone() };
        for (section, key) in keys.iter().filter_map(|k| k.split_once('.')) {
            let Some(part) = t.get_mut(section).and_then(|s| s.as_table_mut()) else { continue };
            match first.get(section).and_then(|s| s.get(key)) {
                Some(v) => part.insert(key.into(), v.clone()),
                None => part.remove(key),
            };
        }
        let mut c = Config::parse(&t.to_string());
        if keys.contains(&"bar.order") {
            // What is pinned stays, and has to be somewhere.
            c.bar.place_tray();
        }
        c
    }
    pub fn load(path: &Path) -> Config {
        Self::read(path).0
    }
    /// Only the running bar writes an upgrade. The watchdog and other readers must never race it.
    pub fn load_for_bar(path: &Path) -> Config {
        let (c, upgrade) = Self::read(path);
        if upgrade {
            let _ = c.save(path);
        }
        c
    }
    fn read(path: &Path) -> (Config, bool) {
        let Some(text) = crate::store::read(path) else { return Default::default() };
        let Ok(mut t) = text.parse::<toml::Table>() else {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
            return Default::default();
        };
        let upgrade = Self::upgrade(&mut t);
        (Self::from_table(t), upgrade)
    }
    fn table(&self) -> Result<toml::Table, toml::ser::Error> {
        let mut t = toml::Table::try_from(self)?;
        t.insert("version".into(), env!("CARGO_PKG_VERSION").into());
        for (section, value) in &self.other.keys {
            if let Some(part) = t.get_mut(section).and_then(toml::Value::as_table_mut) {
                if let Some(keys) = value.as_table() {
                    part.extend(keys.clone());
                }
            } else {
                t.insert(section.clone(), value.clone());
            }
        }
        if let Some(groups) = t.get_mut("bar").and_then(|b| b.get_mut("joined")).and_then(toml::Value::as_array_mut) {
            groups.extend(self.other.joined.clone());
        }
        if let Some(order) = t.get_mut("bar").and_then(|b| b.get_mut("order")).and_then(toml::Value::as_array_mut) {
            for (i, name) in &self.other.islands {
                order.insert((*i).min(order.len()), name.clone().into());
            }
        }
        Ok(t)
    }
    /// What the settings file says.
    pub fn text(&self) -> std::io::Result<String> {
        self.table().and_then(|t| toml::to_string_pretty(&t)).map_err(std::io::Error::other)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::store::write_atomic(path, self.text()?.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_start_follows_windows() {
        let c = Config::default();
        assert_eq!((c.general.week, c.weather.units), (Week::Auto, Units::Auto));
        assert!(!c.bar.dim && c.general.updates && c.feeds.clipboard);
        assert!(c.weather.town.is_none() && c.feeds.calendars.is_empty() && c.feeds.github.is_empty());
        assert!(c.ai.sources.is_empty() && c.ai.warm.is_empty() && !c.pill.lyrics);
        assert!(crate::usage::Service::ALL.iter().all(|s| c.ai.asks(*s)));
        assert_eq!((c.home.ring, c.home.remind_minutes), (true, 10));
        assert!(c.bar.pins.is_none() && c.bar.start_pins.is_none());
        assert_eq!(Config::parse(&c.text().unwrap()), c);
    }

    #[test]
    fn only_old_files_take_new_defaults_once() {
        let p = std::env::temp_dir().join(format!("vf9bar-defaults-{}.toml", std::process::id()));
        let old = "general.week_starts_monday=true\ngeneral.updates=false\nbar.dim=true\nweather.units='celsius'\nfeeds.clipboard=false\nbar.pins=['mail']\n";
        std::fs::write(&p, old).unwrap();
        let mut c = Config::load_for_bar(&p);
        assert!(!c.bar.dim && !c.general.updates && !c.feeds.clipboard);
        assert_eq!((c.general.week, c.weather.units, c.home.ring, c.home.remind_minutes), (Week::Monday, Units::Celsius, true, 10));
        assert_eq!(c.bar.pins.as_ref().unwrap(), &["mail"]);
        let saved = std::fs::read_to_string(&p).unwrap().parse::<toml::Table>().unwrap();
        assert_eq!(saved["version"].as_str(), Some(env!("CARGO_PKG_VERSION")));
        c.bar.dim = true;
        (c.home.ring, c.home.remind_minutes) = (false, 0);
        c.save(&p).unwrap();
        assert_eq!(Config::load_for_bar(&p), c);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn edits_and_newer_files_keep_explicit_values() {
        let fields = "general.week='monday'\nbar.dim=true\nweather.units='celsius'\nhome.ring=false\nhome.remind_minutes=0\n";
        for header in ["", "version='1.6.0'\n", "version='1.10.0'\n", "version='2.0.0'\n", "version='unknown'\n"] {
            let c = Config::changed(&format!("{header}{fields}")).unwrap();
            assert_eq!((c.general.week, c.bar.dim, c.weather.units, c.home.ring, c.home.remind_minutes), (Week::Monday, true, Units::Celsius, false, 0));
        }
        for version in ["1.5.0", "1.4.9"] {
            let c = Config::given(&format!("version='{version}'\n{fields}")).unwrap();
            assert_eq!((c.general.week, c.bar.dim, c.weather.units, c.home.ring), (Week::Monday, false, Units::Celsius, false));
            let c = Config::parse(&format!("version='{version}'\nweather.units='fahrenheit'\ngeneral.week='saturday'\nhome.remind_minutes=15\nbar.dim='oops'"));
            assert_eq!((c.weather.units, c.general.week, c.home.remind_minutes), (Units::Fahrenheit, Week::Saturday, 15));
        }
    }

    #[test]
    fn quiet_timers_neither_ring_nor_beep() {
        for ring in [true, false] {
            let home = Home { ring, ..Home::default() };
            assert_eq!(home.timer_sound(false, false), Some(ring));
            assert_eq!(home.timer_sound(true, false), None);
            assert_eq!(home.timer_sound(false, true), None);
        }
    }

    #[test]
    fn glass_and_motion_follow_conditions_without_changing_preferences() {
        use SavingReason::*;
        let look = Look::default();
        assert_eq!(look.saving_reason(false, false, false), None);
        assert_eq!(look.saving_reason(true, false, false), Some(Remote));
        assert_eq!(look.saving_reason(false, true, false), Some(BasicGraphics));
        assert_eq!(look.saving_reason(false, false, true), Some(Power));
        assert_eq!((look.glass, look.style), (Glass::Live, MotionStyle::Springy));
        assert_eq!(Look { saving: Saving::Never, ..look.clone() }.saving_reason(true, true, true), None);
        assert_eq!(Look { saving: Saving::Always, ..look }.saving_reason(false, false, false), Some(Power));
    }

    #[test]
    fn wallpaper_glass_survives_a_15_upgrade_and_remote_session() {
        let c = Config::parse("version='1.5.0'\n[look]\nglass='wallpaper'\n[bar]\nscreens='others'");
        assert_eq!(c.look.glass, Glass::Wallpaper);
        assert_eq!(c.look.saving_reason(true, false, false), Some(SavingReason::Remote));
        let saved = Config::parse(&c.text().unwrap());
        assert_eq!((saved.look.glass, saved.bar.selection), (Glass::Wallpaper, Screens::Others));
    }

    #[test]
    fn vf9bar_15_keeps_settings_and_islands_through_an_edit() {
        let c = Config::parse(
            r#"
[general]
size = "larger"
seconds = true
week_starts_monday = false
[look]
shadows = false
logo = "aurora"
font = "VF9 Brand Sans"
[bar]
screens = "others"
order = ["cpu", "batteries", "status", "pill", "apps"]
joined = [["cpu","batteries"]]
language = false
dim = false
temperatures = false
batteries = "low"
hidden_batteries = ["mouse"]
pins = ["app"]
tray_pins = ["chat"]
[home]
playlists = true
playlist_order = "own"
[pc_alerts]
memory = false
[ai]
off = ["codex", "antigravity"]
warm_times = [30, 600]
[ai.accounts]
work = "hidden"
[ai.warm]
work = "by-hand"
"#,
        );
        assert_eq!((c.general.size, c.general.week, c.status.seconds, c.status.keyboard, c.look.shadows), (130.0, Week::Sunday, true, Shows::Never, 0.0));
        assert_eq!((c.look.logo, c.look.font.as_str()), (Logo::Aurora, "VF9 Brand Sans"));
        assert!(!c.bar.temperatures && c.bar.zone(Island::Batteries).is_some());
        assert_eq!(c.bar.batteries, BatteryShows::Low);
        assert_eq!(c.bar.joined, [vec![Island::Cpu, Island::Batteries]]);
        assert_eq!(c.bar.hidden_batteries, ["mouse"]);
        assert!(!c.pc_alerts.memory);
        let by = Config::parse("[pc_alerts]\ndrives = 7\nmemory = false\n").pc_alerts;
        assert_eq!((by.drives, by.memory, by.restart, by.any()), (true, false, false, true));
        assert!(!c.ai.codex && !c.ai.antigravity && c.ai.claude);
        assert_eq!(c.ai.accounts["work"], Showing::Hidden);
        let mut c = c.with("status.seconds=false").unwrap().reset(&["look.tint"]);
        c.bar.screens.insert("tv".into(), OnScreen { off: true, ..Default::default() });
        let text = c.text().unwrap();
        let t = text.parse::<toml::Table>().unwrap();
        assert_eq!(t["bar"]["screens"].as_str(), Some("others"));
        assert_eq!(t["bar"]["order"][1].as_str(), Some("batteries"));
        assert_eq!(t["bar"]["joined"][0][1].as_str(), Some("batteries"));
        assert_eq!(t["pc_alerts"]["memory"].as_bool(), Some(false));
        assert_eq!(t["ai"]["warm"]["work"].as_str(), Some("by-hand"));
        assert_eq!(t["home"]["playlist_order"].as_str(), Some("own"));
        assert_eq!(t["bar"]["hidden_batteries"][0].as_str(), Some("mouse"));
        assert_eq!(c, Config::parse(&text));
        assert!(!c.status.seconds && Config::parse("[bar]\nscreens='main'").bar.selection == Screens::Main);
    }
    #[test]
    fn a_reset_touches_only_what_it_names() {
        let mut c = Config::default();
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.tray_pins = vec!["vpn".into()];
        (c.bar.hide, c.bar.icon_size, c.look.tint) = (Hide::Always, 30.0, 0.9);
        let new = c.reset(&["bar.hide", "look.tint"]);
        assert_eq!(new, Config { look: Look { tint: Look::default().tint, ..c.look.clone() }, bar: Bar { hide: Bar::default().hide, ..c.bar.clone() }, ..c.clone() });
        assert_eq!(c.reset(&["bar.pins", "bar.none", "none.at_all"]).bar.pins, None);
        assert_eq!((c.bar.zone(Island::Tray), c.reset(&["bar.order"]).bar.zone(Island::Tray)), (None, Some(Zone::Middle)));
    }
    #[test]
    fn timers_of_ones_own_stay_sensible() {
        let c = Config::parse("[home]\nbreak_minutes = 999\ntimers = [0, 45]\n");
        assert_eq!((c.home.break_minutes, c.home.timers, c.home.focus_minutes), (60, [1, 45], 25));
    }
    #[test]
    fn tiles_from_another_version_do_not_take_the_others_along() {
        use Tile::*;
        let c = Config::parse("[quick]\ntiles = [\"sound\", \"teleport\", \"night-light\", 7, \"sound\"]");
        assert_eq!(c.quick.tiles, [Sound, NightLight]);
        assert_eq!(Config::parse("[quick]\ntiles = []").quick.tiles, []);
        assert_eq!(Config::parse("[quick]\ntiles = 3").quick, QuickCfg::default());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn a_tile_changes_places_only_with_its_like() {
        use Tile::*;
        let mut q = QuickCfg { tiles: vec![Network, Quiet, Sound, Focus], ..Default::default() };
        q.step(Sound, true);
        assert_eq!(q.tiles, [Sound, Quiet, Network, Focus]);
        q.step(Quiet, false);
        assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        // The first and the last have nobody there, and one that is not shown has no place.
        for (t, back) in [(Sound, true), (Network, false), (Quiet, false), (Cast, true)] {
            q.step(t, back);
            assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        }
        q.toggle(Focus);
        q.toggle(Cast);
        assert_eq!(q.tiles, [Sound, Network, Quiet, Cast]);
    }
    #[test]
    fn only_the_full_meter_asks_for_extra_heat() {
        let mut bar = Bar::default();
        assert!(bar.show_heat());
        bar.meters = Meters::Compact;
        assert!(!bar.show_heat());
        bar.meters = Meters::Number;
        assert!(!bar.show_heat());
        bar.meters = Meters::Full;
        bar.edge = Edge::Left;
        assert!(!bar.show_heat());
    }
    #[test]
    fn a_drive_that_is_gone_can_come_back() {
        let shown = |bar: &str, all: &'static str| {
            let bar = Config::parse(&format!("[bar]\ndrive = '{bar}'")).bar;
            bar.drives(&all.chars().collect::<Vec<_>>(), |d| *d).iter().collect::<String>()
        };
        assert_eq!([shown("", "ACD"), shown("D", "ACD"), shown("all", "ACD")], ["A", "D", "ACD"]);
        assert_eq!([shown("X", "ACD"), shown("Data", "CD"), shown("D", ""), shown("", "")], ["A", "C", "", ""]);
    }
    #[test]
    fn a_program_stands_in_for_one_of_windows() {
        let all = [Tool::TaskManager, Tool::Files, Tool::Settings];
        assert!(all.iter().all(|t| Config::default().tools.chosen(*t).is_none()));
        let mut c = Config::parse("[tools]\ntask_manager = ' \"C:\\Tools\\Tasks.exe\" '\nfile_manager = '\"\"'\nsettings = 5");
        assert_eq!(all.map(|t| c.tools.chosen(t)), [Some(r"C:\Tools\Tasks.exe"), None, None]);
        *c.tools.slot(Tool::Settings) = r"D:\Set.exe".into();
        assert_eq!(c.tools.chosen(Tool::Settings), Some(r"D:\Set.exe"));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn knows_what_a_program_can_stand_in_for() {
        let of = |t, folder| Tool::of(t, folder).unzip();
        assert_eq!(of("ms-settings:display", false), (Some(Tool::Settings), Some("ms-settings:display".into())));
        assert_eq!(of(r"C:\Windows\System32\Taskmgr.exe", false), (Some(Tool::TaskManager), Some(String::new())));
        assert_eq!(of(r"C:\Windows\explorer.exe", false), (Some(Tool::Files), Some(String::new())));
        assert_eq!(of(r"C:\My things", true).1.as_deref(), Some(r#""C:\My things""#));
        assert_eq!(of(r"D:\", true).1.as_deref(), Some(r#""D:\\""#));
        for other in ["https://example.org/explorer.exe?", "ms-settings-connectabledevices:devicediscovery", r"C:\a.txt", "ms-gamebar:"] {
            assert_eq!(Tool::of(other, false), None, "{other}");
        }
    }
    #[test]
    fn one_thing_is_changed_and_the_rest_stays() {
        let c = Config::default().with("status.date = \"full\"").unwrap();
        assert_eq!(c.status, Status { date: DateShows::Full, ..Default::default() });
        assert_eq!((c.bar, c.general), Default::default());
        assert!(Config::default().with("nothing.date = 1").is_none() && Config::default().with("full").is_none());
    }
    #[test]
    fn symbols_stay_until_they_are_hidden() {
        let mut c = Config::parse("[status]\nseconds = true");
        assert!(Symbol::ALL.iter().all(|s| c.status.shows(*s)));
        c.status.show(Symbol::Sound, false);
        c.status.show(Symbol::Clock, false);
        c.status.show(Symbol::Clock, true);
        let c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((c.status.hidden, c.status.seconds), (vec![Symbol::Sound], true));
        assert_eq!(Config::parse("[status]\nhidden = [\"toaster\"]\nseconds = true").status, Status { seconds: true, ..Default::default() });
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn a_file_that_is_not_whole_changes_nothing() {
        for t in ["", " \n", "[bar", "[bar]\nhide = "] {
            assert_eq!(Config::changed(t), None, "{t:?}");
        }
        assert_eq!(Config::changed("\u{feff}[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
        let c = Config::default();
        assert_eq!(Config::changed(&toml::to_string_pretty(&c).unwrap()), Some(c));
    }

    #[test]
    fn a_week_follows_windows_unless_another_day_was_chosen() {
        let week = |t: &str| Config::parse(t).general.week;
        assert_eq!([week(""), week("[general]\nweek_starts_monday = true"), week("[general]\nweek_starts_monday = false")], [Week::Auto, Week::Monday, Week::Sunday]);
        assert_eq!(week("[general]\nweek_starts_monday = true\nweek = \"saturday\""), Week::Saturday, "what was chosen since counts");
    }
    #[test]
    fn a_town_for_the_prayer_times_does_not_bring_the_weather() {
        let town = || Town { name: "Amman".into(), region: String::new(), country: "JO".into(), lat: 31.95, lon: 35.93 };
        let mut c = Config::default();
        c.settle(town());
        assert!(c.weather.at().is_some() && !c.prays());
        let mut c = Config::default();
        c.bar.put(Island::Prayers, Some(Zone::Middle));
        c.settle(town());
        assert!(c.prays() && c.weather.town.is_some() && c.weather.at().is_none());
        // Whoever has switched it on keeps it with the next town, for which the old one has to go first.
        c.weather.show = Forecast::On;
        c.weather.town = None;
        c.settle(town());
        assert!(c.weather.at().is_some());
        let mut c = Config::default();
        c.bar.put(Island::Prayers, Some(Zone::Middle));
        c.pill.at_rest = AtRest::Weather;
        c.settle(town());
        assert!(c.weather.at().is_some());
    }
    #[test]
    fn towns_of_older_settings_stay_and_wrong_corrections_do_not() {
        let c = Config::parse("version='1.6.3'\n[weather.town]\nname = 'Rome'\nregion = ''\nlat = 41.9\nlon = 12.5\n[prayers]\nmethod = 'umm'\nremind_minutes = 999\nadjust = [99, 0, 0, 0, -99]");
        assert_eq!(c.weather.at().map(|t| (t.name.as_str(), t.country.as_str())), Some(("Rome", "")));
        assert_eq!((c.prayers.method, c.prayers.remind_minutes, c.prayers.adjust), (Method::Auto, 60, [30, 0, 0, 0, -30]));
    }
    #[test]
    fn not_every_calendar_can_be_the_main_one() {
        let of = |main: &str| Config::parse(&format!("[general]\ncalendar = \"{main}\"\nsecond_calendar = \"chinese\"")).general;
        let read = ["persian", "chinese", "off", "maya"].map(|c| (of(c).calendar, of(c).second_calendar));
        assert_eq!(read, [Calendar::Persian, Calendar::Gregorian, Calendar::Gregorian, Calendar::Gregorian].map(|c| (c, Calendar::Chinese)));
    }
    #[test]
    fn a_file_of_another_program_holds_no_settings() {
        for t in ["", "[package]\nname = \"smooth\"", "bar = 3", "[bar"] {
            assert_eq!(Config::given(t), None, "{t:?}");
        }
        assert_eq!(Config::given("[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), country: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.always_show.push("chat".into());
        c.bar.profiles.insert("a".into(), Profile { name: "Work".into(), command: "\"C:\\b.exe\" --profile=2".into(), ..Default::default() });
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        assert!(Config::parse("[bar]\nfloating_panels = true").bar.restore_panels);
        assert!(!Config::parse("[bar]\nrestore_panels = false").bar.restore_panels);
        assert!(Config::parse("[bar]\nrestore_panels = false").bar.hide_pinned);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.pins = Some(vec![]);
        assert!(Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.profiles.is_empty(), "nobody needs it any more");
    }

    #[test]
    fn the_pill_greets_unless_told_otherwise() {
        assert_eq!(Config::parse("[pill]\nat_rest = \"fireworks\"").pill.at_rest, AtRest::Greeting);
        let mut c = Config::default();
        (c.pill.at_rest, c.pill.words) = (AtRest::Words, "Back at two".into());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn tray_icons_stay_where_they_are_dropped() {
        let mut b = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]").bar;
        let before = |k: &str| TrayDrop::Pin(Some(k.into()));
        b.drop_tray("a", &TrayDrop::Pin(None));
        assert!(b.tray_pins == ["a"] && b.zone(Island::Tray).is_some());
        b.drop_tray("b", &before("a"));
        b.drop_tray("c", &before("a"));
        b.drop_tray("a", &before("b"));
        assert_eq!(b.tray_pins, ["a", "b", "c"], "a pin moves");
        for nothing in [TrayDrop::Keep, before("c"), TrayDrop::Among("a".into())] {
            b.drop_tray("c", &nothing);
        }
        b.drop_tray("x", &TrayDrop::Out);
        assert_eq!(b.tray_pins, ["a", "b", "c"]);
        b.drop_tray("a", &TrayDrop::Out);
        assert_eq!(b.tray_pins, ["b", "c"]);
    }
    #[test]
    fn a_tray_icon_is_pinned_or_hidden() {
        let mut b = Config::default().bar;
        b.toggle_tray_pin("a");
        b.toggle_tray_pin("b");
        b.toggle_tray_hidden("a");
        assert!(b.tray_pins == ["b"] && b.tray_hidden == ["a"]);
        b.toggle_tray_pin("a");
        assert!(b.tray_pins == ["b", "a"] && b.tray_hidden.is_empty(), "whoever pins it wants to see it");
    }
    #[test]
    fn a_tray_icon_is_known_again_after_a_restart() {
        assert_eq!(tray_key("app:chat", 1), "app:chat:1");
        assert_eq!(tray_key("app:chat", 0xFFFF), "app:chat:65535");
        assert_eq!(tray_key("app:synth", 0x000A_04D2), tray_key("app:synth", 0x0021_0B3C), "the handle of a window");
        // What earlier versions have written down, with a number for every start.
        let c = Config::parse(
            r#"[bar]
            tray_pins = ["app:synth:656594", "app:chat:1", "guid:00000000000000000000000000656594", "app:synth:2165564"]
            tray_order = ["app:chat:2", "class:Some:Window:7340038"]
            tray_hidden = ["app:synth:99999", "app:chat:2", "app:old:88888"]"#,
        );
        assert_eq!(c.bar.tray_pins, ["app:synth:any", "app:chat:1", "guid:00000000000000000000000000656594"]);
        assert_eq!(c.bar.tray_order, ["app:chat:2", "class:Some:Window:any"]);
        assert_eq!(c.bar.tray_hidden, ["app:chat:2", "app:old:any"], "what is pinned is not hidden");
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn an_island_is_in_one_row_only() {
        use Island::*;
        let mut c = Config::parse("[bar]\nleft = ['disk', 'disk', 'tray']\nright = ['tray', 'status']\norder = ['disk', 'pill', 'status', 'apps', 'cpu']").bar;
        assert_eq!((&c.left[..], &c.order[..], &c.right[..]), (&[Disk, Tray][..], &[Pill, Apps, Cpu][..], &[Status][..]));
        assert_eq!(c.islands().collect::<Vec<_>>(), [Disk, Tray, Pill, Apps, Cpu, Status]);
        c.put(Github, Some(Zone::Right));
        c.put(ShowDesktop, Some(Zone::Right));
        c.put(Memory, Some(Zone::Right));
        assert_eq!(c.right, [Memory, Github, Status, ShowDesktop], "the corner keeps what is in it");
        c.put(Disk, Some(Zone::Middle));
        c.put(Disk, Some(Zone::Middle));
        c.put(Cpu, None);
        assert_eq!((&c.left[..], &c.order[..], c.zone(Cpu)), (&[Tray][..], &[Pill, Apps, Disk][..], None));
        c.move_to(Pill, Zone::Left, None);
        c.move_to(Apps, Zone::Left, Some(Tray));
        assert_eq!((&c.left[..], &c.order[..]), (&[Pill, Tray, Apps][..], &[Disk][..]));
        // What the bar cannot do without comes back into the middle.
        c.left.clear();
        c.repair();
        assert_eq!(c.order, [Pill, Disk, Apps]);
        let all = Config { bar: c, ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string_pretty(&all).unwrap()), all);
    }
    #[test]
    fn the_button_for_the_desktop_keeps_its_corner() {
        use Island::*;
        let old = Config::parse("[bar]\norder = ['status', 'pill', 'apps', 'show-desktop']").bar;
        assert_eq!((&old.order[..], &old.right[..]), (&[Status, Pill, Apps][..], &[ShowDesktop][..]));
        // Elsewhere it was one of the row, and so it is wherever somebody has put it since.
        let old = Config::parse("[bar]\norder = ['show-desktop', 'status', 'pill', 'apps']").bar;
        assert_eq!((old.order[0], old.right.len()), (ShowDesktop, 0));
        assert_eq!(Config::parse("[bar]\nright = []\norder = ['status', 'pill', 'apps', 'show-desktop']").bar.order[3], ShowDesktop);
    }
    #[test]
    fn a_ready_made_layout_moves_what_is_there() {
        use Island::*;
        let mut b = Bar::default();
        assert_eq!(b.layout(), Some(Layout::Middle));
        b.order = vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai];
        b.put(Github, Some(Zone::Middle));
        b.toggle_tray_pin("app:chat:1");
        b.arrange(Layout::Windows);
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[Apps][..], &[Pill][..], &[Disk, Memory, Cpu, Ai, Github, Tray, Status, ShowDesktop][..]));
        // Choosing it again leaves alone what was moved since.
        b.right.swap(0, 1);
        b.arrange(Layout::Windows);
        assert_eq!((b.layout(), b.right[0]), (Some(Layout::Windows), Memory));
        b.arrange(Layout::Middle);
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[][..], &[Memory, Disk, Cpu, Github, Tray, Status, Pill, Apps, Ai][..], &[ShowDesktop][..]));
        b.put(Status, Some(Zone::Right));
        assert_eq!(b.layout(), None);
        b.reset_layout();
        assert_eq!((&b.left[..], &b.order[..], &b.right[..]), (&[][..], &[Memory, Cpu, Tray, Status, Pill, Apps][..], &[][..]));
    }
    #[test]
    fn joined_glasses_keep_the_first_place_and_move_together() {
        use Island::*;
        let mut b = Bar { order: vec![Memory, Cpu, Status, Pill, Apps, Gpu, Network], ..Bar::default() };
        b.join(Cpu, Gpu);
        b.join(Network, Memory);
        assert_eq!(b.glasses(), [Cpu, Status, Pill, Apps, Network]);
        b.join(Gpu, Memory);
        b.join(Cpu, Network);
        b.join(Cpu, Ai);
        b.join(Cpu, Pill);
        assert_eq!(b.joined, [vec![Cpu, Gpu, Network, Memory]]);
        b.move_to(Cpu, Zone::Middle, Some(Pill));
        assert_eq!(b.glasses(), [Status, Pill, Cpu, Apps]);
        b.take_out(Cpu);
        assert_eq!(b.glass(Memory), Gpu);
        b.split(Network);
        assert_eq!(b.glasses(), [Status, Pill, Cpu, Gpu, Network, Memory, Apps]);
    }

    #[test]
    fn only_enabled_parts_of_real_groups_stay_joined() {
        use Island::*;
        let mut c = Config::default();
        c.bar.order.extend([Gpu, Disk, ScreenTime, Ai, Tray, Wallpaper, ShowDesktop]);
        c.bar.joined = vec![vec![Cpu, Cpu, Status, Pill, Apps, Tray, Wallpaper, ShowDesktop, Network], vec![Cpu, Gpu, Cpu], vec![Cpu, Memory], vec![Memory, Disk, Ai, ScreenTime]];
        c.repair();
        assert_eq!(c.bar.joined, [vec![Cpu, Gpu], vec![Memory, Disk, Ai, ScreenTime]]);
        c.bar.order.retain(|i| !matches!(i, Cpu | Ai));
        c.repair();
        c.bar.order.extend([Cpu, Ai]);
        c.repair();
        assert_eq!(c.bar.joined, [vec![Memory, Disk, ScreenTime]]);
        assert_eq!(c.bar.glass(Ai), Ai);
        c.bar.take_out(Disk);
        c.bar.take_out(Memory);
        assert!(c.bar.joined.is_empty());
    }

    #[test]
    fn joining_keeps_the_old_order_readable() {
        #[derive(Deserialize)]
        struct OldBar {
            order: Vec<Island>,
            magnify: bool,
        }
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(c.bar.joined.is_empty());
        c.bar.join(Island::Memory, Island::Cpu);
        let saved = toml::to_string_pretty(&c).unwrap();
        assert_eq!(Config::parse(&saved), c);
        let old: OldBar = saved.parse::<toml::Table>().unwrap()["bar"].clone().try_into().unwrap();
        assert_eq!(old.order, c.bar.order);
        assert!(!old.magnify);
    }

    #[test]
    fn other_screens_and_joined_groups_survive_edits() {
        use Island::*;
        let mut c = Config::parse("[bar]\nscreens='others'\njoined=[['memory','cpu']]\ndim=false\n[bar.displays.tv]\noff=true");
        assert!(!c.bar.dim);
        assert_eq!(c.bar.bars(&["main", "desk", "tv"]), [1]);
        assert!(c.bar.bars(&["main"]).is_empty());
        c.bar.move_to(Cpu, Zone::Right, None);
        assert_eq!(c.bar.right, [Memory, Cpu]);
        c.bar.put(Cpu, Some(Zone::Left));
        assert_eq!(c.bar.left, [Memory, Cpu]);
        assert_eq!(Config::parse(&c.text().unwrap()), c);
        assert_eq!(Config::parse("[bar]\nall_screens=false").bar.selection, Screens::Main);
        assert!(Config::parse("[bar.screens.tv]\noff=true").bar.screens["tv"].off);
    }
    #[test]
    fn a_bar_on_some_screens() {
        let all = ["main", "left", "strip"];
        let mut b = Config::parse("[bar]\nmagnify = false").bar;
        assert_eq!(b.bars(&all), [0, 1, 2], "as before there was a choice");
        b.toggle_screen("strip", &all);
        assert_eq!((b.bars(&all), b.bars(&["main", "strip", "new"])), (vec![0, 1], vec![0, 2]));
        b.toggle_screen("main", &all);
        b.toggle_screen("left", &all);
        assert_eq!(b.bars(&all), [1], "the last one stays");
        // The only one with a bar is unplugged, so the main one stands in, until another is chosen beside it.
        assert_eq!(b.bars(&["main", "strip"]), [0]);
        b.toggle_screen("strip", &["main", "strip"]);
        assert_eq!((b.bars(&["main", "strip"]), b.screens.len()), (vec![0, 1], 0));
        b.selection = Screens::Main;
        assert_eq!(b.bars(&all), [0]);
        assert!(b.bars(&[]).is_empty());
    }
    #[test]
    fn a_screen_differs_only_where_it_was_told_to() {
        let mut c = Config::parse("[bar]\nhide = 'covered'");
        c.bar.on_screen("tv", |s| s.hide = Some(Hide::Always));
        c.bar.on_screen("desk", |s| s.without = vec![Island::Disk, Island::Pill]);
        c.repair();
        let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        c.bar.hide = Hide::Never;
        assert_eq!((c.bar.hide_on("tv"), c.bar.hide_on("desk"), c.bar.hide_on("new")), (Hide::Always, Hide::Never, Hide::Never));
        assert_eq!((c.bar.is_on(Island::Disk, "desk"), c.bar.is_on(Island::Pill, "desk"), c.bar.is_on(Island::Disk, "tv")), (false, true, true));
        c.bar.on_screen("tv", |s| s.hide = None);
        assert!(!c.bar.screens.contains_key("tv"));
        c.bar.reset_layout();
        c.repair();
        assert!(c.bar.screens.is_empty());
        // One value of a newer version does not lose the others.
        assert!(Config::parse("[bar]\nedge = 'top'\n[bar.screens.tv]\nhide = 'later'").bar.edge == Edge::Top);
    }
    #[test]
    fn a_size_with_a_name_is_understood() {
        for (raw, is) in
            [("'small'", 88.0), ("'normal'", 100.0), ("'large'", 114.0), ("'larger'", 130.0), ("'huge'", 100.0), ("85", 85.0), ("92.4", 92.0), ("7", 70.0), ("900", 150.0), ("true", 100.0)]
        {
            assert_eq!(Config::parse(&format!("[general]\nsize = {raw}")).general.size, is, "size = {raw}");
        }
        assert_eq!([0.0, 0.374, 0.38, 1.0].map(General::size_at), [70.0, 100.0, 100.0, 150.0]);
    }
    #[test]
    fn the_distance_stays_sane() {
        for (raw, is) in [("20", 20.0), ("-4.0", 0.0), ("90.0", 24.0), ("7.6", 8.0), ("nan", 8.0), ("'lots'", 8.0)] {
            assert_eq!(Config::parse(&format!("[bar]\ndistance = {raw}")).bar.distance, is, "distance = {raw}");
        }
    }
    #[test]
    fn the_tray_starts_next_to_the_clock() {
        use Island::*;
        let mut b = Config::parse("[bar]\nright = ['cpu', 'status', 'show-desktop']").bar;
        b.toggle_tray_pin("app:chat:1");
        assert_eq!(b.right, [Cpu, Tray, Status, ShowDesktop]);
        b.put(Tray, Some(Zone::Left));
        b.toggle_tray_pin("app:mail:1");
        assert_eq!(b.zone(Tray), Some(Zone::Left), "moved away later, it stays there");
    }
    #[test]
    fn the_language_of_the_keyboard_is_named_when_there_is_a_choice() {
        let status = |s: &str| Config::parse(s).status;
        let (pl, en, zh) = (0x0415_0415, 0x0409_0409, 0x0804_0804);
        let auto = status("");
        assert_eq!([auto.names_keyboard(&[pl]), auto.names_keyboard(&[pl, en]), auto.names_keyboard(&[zh])], [false, true, true]);
        assert!(status("[status]\nkeyboard = \"always\"").names_keyboard(&[pl]));
        let never = status("[status]\nkeyboard = \"never\"\nkeyboard_pill = 7");
        assert!(!never.names_keyboard(&[pl, en]) && never.keyboard_pill);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", 100.0));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn one_unknown_entry_does_not_cost_the_list() {
        // An island of a newer version, after going back to this one.
        let c = Config::parse("[bar]\norder = [\"tray\", \"status\", \"from-tomorrow\", \"apps\", \"pill\"]\npins = [\"a\", 7, \"b\"]\n");
        assert_eq!(c.bar.order, [Island::Tray, Island::Status, Island::Apps, Island::Pill]);
        assert_eq!(c.bar.pins, Some(vec!["a".into(), "b".into()]));
        let c = Config::parse("[ai.accounts]\nclaude = \"hidden\"\ncodex = \"somewhere\"\n");
        assert_eq!(c.ai.accounts, BTreeMap::from([("claude".into(), Showing::Hidden)]));
        // Nothing in it makes sense, or it is only whole with all its parts.
        assert_eq!(Config::parse("[bar]\norder = [\"x\", 1]\n").bar.order, Bar::default().order);
        assert_eq!(Config::parse("[weather.town]\nname = \"Rome\"\nregion = \"\"\nlat = \"x\"\nlon = 1.0\n").weather.town, None);
    }
    #[test]
    fn old_ai_settings_keep_the_rest_of_the_file() {
        for (old, now) in [("numbers", Detail::Marks), ("rings", Detail::Apart), ("names", Detail::Names)] {
            let c = Config::parse(&format!("[ai]\noff=[]\ndetail='{old}'"));
            assert_eq!(c.ai.detail, now);
            assert_eq!(Config::parse(&c.text().unwrap()), c);
        }
        assert_eq!(Config::parse("[ai]\ndetail='numbers'\nask_codex=false").ai.detail, Detail::Numbers);
        let c = Config::parse(
            r#"[home]
playlists=false
playlist_order="own"
[ai]
off=["kiro","codex","t3"]
warn=false
count="used"
[ai.accounts]
"antigravity:3p"="hidden"
[ai.warm]
claude="after-reset"
"#,
        );
        assert!(!c.ai.asks(crate::usage::Service::Codex) && !c.ai.t3 && !c.ai.warn);
        assert!(c.ai.asks(crate::usage::Service::Claude));
        assert_eq!(c.ai.accounts["antigravity-3p"], Showing::Hidden);
        assert_eq!((c.ai.count, c.ai.warm("claude"), c.home.playlists, c.home.playlist_order), (Count::Used, Warm::AfterReset, false, PlaylistOrder::Own));
        assert_eq!(Config::parse(&c.text().unwrap()), c);
    }
    #[test]
    fn vf9bar_asks_by_default_and_respects_explicit_opt_outs() {
        let ai = |s: &str| Config::parse(s).ai;
        assert!(ai("[ai]\ncodex = false\n").ask_claude && ai("").ask_codex && !ai("[ai]\nask_codex = false\n").ask_codex && !ai("").orca && ai("[ai]\nask_codex = true\n").ask_codex);
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        let mut c = Config::default();
        assert!(!c.bar.order.contains(&Island::Ai) && c.ai.warm("claude") == Warm::Off);
        c.ai.codex = false;
        c.ai.warm.insert("claude".into(), Warm::AfterReset);
        c.ai.accounts.insert("antigravity-3p".into(), Showing::Hidden);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        let named = ai("[ai]\nantigravity_plan = \"  Pro \"\n");
        let of = |maker: &str, plan: &str| named.plan_name(&crate::usage::Plan { maker: maker.into(), plan: plan.into(), ..Default::default() }).to_string();
        assert_eq!((of("Antigravity", ""), of("Antigravity", "Ultra"), of("Claude", "")), ("Pro".into(), "Ultra".into(), String::new()));
        let odd = ai("[ai]\nwarm_times = [500, 9000, 60, 500, 1, 2, 3]\nwarm_to = -5\ncount = \"both\"\n[ai.warm]\nclaude = \"always\"\n");
        assert_eq!((odd.warm_times, odd.warm_to, odd.count, odd.warm.len()), (vec![1, 2, 3, 60], 0, Count::Left, 0));
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn the_web_is_searched_with_what_was_chosen() {
        assert_eq!(SearchCfg::default().web("a b"), ("Google", "https://www.google.com/search?q=a%20b".into()));
        let own = |address: &str| SearchCfg { engine: Engine::Own, own: address.into(), ..Default::default() };
        assert_eq!(own("https://www.find.example/s?q=%s&l=en").web("50%s"), ("find.example", "https://www.find.example/s?q=50%25s&l=en".into()));
        for wrong in ["", "find.example/?q=%s", "https://find.example/", "https://%s/", "javascript:alert('%s')", "file:///c:/%s", "https://find.example/? %s", "https://me@find.example/?%s"] {
            assert_eq!(own(wrong).web("x").0, "Google", "{wrong}");
        }
        assert!(Engine::KNOWN.iter().all(|k| site(k.2).is_some()));
        assert_eq!(Engine::KNOWN.len() + 1, Engine::ALL.len());
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        for (key, part) in [("shadows", (|l| l.shadows) as fn(&Look) -> f32), ("corners", |l| l.corners)] {
            let of = |v: &str| part(&Config::parse(&format!("[look]\n{key} = {v}")).look);
            assert_eq!(["0", "35.4", "-3", "1000.0", "nan", "\"dark\""].map(of), [0.0, 35.0, 0.0, 100.0, 100.0, 100.0]);
        }
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}

#[cfg(test)]
mod older_vf9_tests {
    use super::*;

    #[test]
    fn prayer_settings_of_vf9_bar_1_8_are_kept() {
        let c = Config::parse("[prayer]\non = true\nremind = true\nhush = true\nadjust = [1, 0, 0, 0, 99]\n");
        assert_eq!((c.prayers.remind_minutes, c.prayers.hush, c.prayers.adjust), (10, true, [1, 0, 0, 0, 30]));
        assert!(c.prays());
    }

    #[test]
    fn newer_prayer_settings_win_over_the_old_ones() {
        let c = Config::parse("[prayer]\non = true\nhush = true\n[prayers]\nhush = false\n");
        assert!(!c.prayers.hush && !c.prays());
    }
}

#[cfg(test)]
mod group_tests {
    use super::*;
    #[test]
    fn a_prayer_told_on_the_island_still_rings() {
        let mut c = Config::default();
        assert!(!c.prays());
        c.bar.island = true;
        c.bar.put_prayer(true);
        assert!(c.prays(), "the reminder and the pause at the adhan stay");
        c.bar.put_prayer(false);
        assert!(c.prays());
        c.bar.put_prayer(true);
        c.bar.island = false;
        assert!(!c.prays(), "without the island nothing shows them");
    }
    #[test]
    fn the_next_prayer_is_told_in_one_place() {
        let mut c = Config::default();
        c.bar.put_prayer(false);
        assert!(!c.bar.prayer_up() && c.bar.zone(Island::Prayers).is_some());
        c.bar.put_prayer(true);
        assert!(c.bar.prayer_up() && c.bar.zone(Island::Prayers).is_none());
        // Added to the bar by hand, it leaves the island.
        c.bar.put(Island::Prayers, Some(Zone::Middle));
        assert!(!c.bar.prayer_up());
    }
    #[test]
    fn a_mode_never_switches_off_the_quiet_you_switched_on() {
        let mut c = Config::default();
        c.toggle_do_not_disturb();
        c.mode_quiet(true);
        c.mode_quiet(false);
        assert!(c.alerts.do_not_disturb);
        let mut c = Config::default();
        c.mode_quiet(true);
        c.mode_quiet(true);
        c.mode_quiet(false);
        assert!(!c.alerts.do_not_disturb);
        c.mode_quiet(true);
        c.toggle_do_not_disturb();
        c.toggle_do_not_disturb();
        c.mode_quiet(false);
        assert!(c.alerts.do_not_disturb);
    }
    #[test]
    fn a_group_opens_only_what_is_not_open() {
        let g = Group { name: "Work".into(), apps: vec!["a".into(), "b".into()], ..Default::default() };
        assert_eq!(g.missing(&["b".into()]), ["a".to_string()]);
    }
    #[test]
    fn empty_and_surplus_groups_are_dropped_and_the_rest_are_kept() {
        let mut c = Config::default();
        c.groups.list.push(Group::default());
        for _ in 0..9 {
            c.groups.list.push(Group { name: " x ".repeat(20), apps: vec!["a".into()], ..Default::default() });
        }
        c.repair();
        assert_eq!(c.groups.list.len(), Group::MOST);
        assert!(c.groups.list[0].name.chars().count() <= 20);
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).groups, c.groups);
    }
    #[test]
    fn modes_saved_by_1_8_are_still_there() {
        let c = Config::parse("[[groups.list]]\nname = \"Work\"\napps = [\"a\"]\n[bar]\norder = [\"pill\", \"apps\", \"groups\", \"status\"]\n");
        assert_eq!(c.groups.list[0].apps, ["a".to_string()]);
        assert_eq!(c.bar.zone(Island::Groups), Some(Zone::Middle));
    }
}
