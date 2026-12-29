//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use crate::usage::Service;
use serde::{Deserialize, Serialize};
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
choice!(Edge { Bottom, Top });
// What stands in the middle of the screen: home, or the bar as a whole. `Auto` takes the bar on a wide screen.
choice!(Centre { Auto, Home, Bar });
choice!(
    /// Which screens have a bar. With `Others` the main one keeps the taskbar of Windows, and Windows keeps the keys.
    Screens { All, Others, Main }
);
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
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
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI usage stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI usage the bar shows: only rings, or also words.
    Detail { Numbers, Rings, Names }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// When the five hours of an AI account are started with a short message, see `warmup`.
    Warm { Off, ByHand, AfterReset, AtTimes }
);
choice!(Logo { Clear, Dark, Blue, Aurora, Bird, Light });
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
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
    Disk,
    Network,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
    /// The user's sets of apps, one button each.
    Groups,
    Ai,
    Batteries,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
        Island::Groups,
        Island::Ai,
        Island::Batteries,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
    pub fn joinable(self) -> bool {
        self.measured() || matches!(self, Island::Ai | Island::ScreenTime | Island::Batteries)
    }
    /// Shows figures that have to be measured again and again.
    pub fn measured(self) -> bool {
        matches!(self, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub pc_alerts: PcAlerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub prayer: Prayer,
    pub groups: Groups,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prayer {
    pub on: bool,
    /// Also ten minutes before.
    pub remind: bool,
    pub sound: bool,
    /// At the call: pause what plays and keep the bar quiet for a while.
    pub hush: bool,
    /// Minutes added to each of the five prayers.
    pub adjust: [i64; 5],
}
impl Default for Prayer {
    fn default() -> Self {
        Self { on: false, remind: false, sound: true, hush: false, adjust: [0; 5] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    /// On the bar.
    pub seconds: bool,
    pub week_starts_monday: bool,
    /// Ask GitHub once a day whether there is a new version.
    /// Saved under a new name: 1.3 wrote `updates = false` into every settings file.
    #[serde(rename = "auto_update")]
    pub updates: bool,
    pub welcomed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub logo: Logo,
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    pub shadows: bool,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    /// Home as an island at the top, while the rest stays at the bottom.
    pub island: bool,
    /// Below the top edge like the pieces of the bar, instead of attached to it.
    pub island_floating: bool,
    /// Opens with a click instead of by pointing at it.
    pub island_click: bool,
    /// What the resting island says next to the time.
    pub island_date: bool,
    pub island_battery: bool,
    pub island_prayer: bool,
    /// Stays on screen while the bar hides.
    pub island_stays: bool,
    /// Steps aside over a maximised window, until the pointer rests at the top edge.
    pub island_tuck: bool,
    pub order: Vec<Island>,
    /// The first member keeps its place and its glass.
    pub joined: Vec<Vec<Island>>,
    pub screens: Screens,
    /// Only with a bar on more than the main screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// Step back while the window in use lies under the bar.
    pub dim: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// The logo of Smooth on the Start button instead of the logo of the program.
    pub start_squares: bool,
    pub centre: Centre,
    pub middle_click_closes: bool,
    pub labels: bool,
    /// Show the language of the keyboard when there are several.
    pub language: bool,
    pub disk: DiskShows,
    /// Next to the load of the processor and the graphics card, where there is one to read.
    pub temperatures: bool,
    pub batteries: BatteryShows,
    /// Devices whose battery nobody wants to see, by `batteries::Device::id`.
    pub hidden_batteries: Vec<String>,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn group(&self, i: Island) -> Option<&[Island]> {
        self.joined.iter().find(|g| g.contains(&i)).map(Vec::as_slice)
    }

    pub fn parts<'a>(&'a self, i: &'a Island) -> &'a [Island] {
        self.group(*i).unwrap_or(std::slice::from_ref(i))
    }

    pub fn glass(&self, i: Island) -> Island {
        self.parts(&i)[0]
    }

    /// With the whole bar at the top there is nothing to take up there.
    pub fn floats_home(&self) -> bool {
        self.island && self.edge == Edge::Bottom
    }

    pub fn glasses(&self) -> Vec<Island> {
        self.order.iter().copied().filter(|&i| self.glass(i) == i).collect()
    }

    /// Join whole groups, keeping the order within each.
    pub fn join(&mut self, a: Island, b: Island) {
        if self.glass(a) == self.glass(b) || ![a, b].iter().all(|i| i.joinable() && self.order.contains(i)) {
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

    /// After a drag, splitting the glass should leave its parts where it landed.
    pub fn order_before(&self, i: Island, next: Option<Island>) -> Vec<Island> {
        let parts = self.parts(&i);
        let mut order = self.order.clone();
        order.retain(|o| !parts.contains(o));
        let at = next.and_then(|k| order.iter().position(|o| *o == k)).unwrap_or(order.len());
        order.splice(at..at, parts.iter().copied());
        order
    }

    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    /// The playlists of Spotify, next to what was copied.
    pub playlists: bool,
    pub playlist_order: PlaylistOrder,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub seconds: u32,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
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
        self.drives || self.space || self.refresh_rate || self.memory || self.blue_screens || self.restart || self.batteries
    }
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
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// A service removed from BirdBar must not re-enable the others.
    #[serde(deserialize_with = "disabled_services")]
    pub off: Vec<Service>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
    /// By account; the others are left alone.
    pub warm: BTreeMap<String, Warm>,
    /// Between these minutes of the day a new window may be started by itself. The same twice is all day long.
    pub warm_from: i64,
    pub warm_to: i64,
    /// Minutes of the day.
    pub warm_times: Vec<i64>,
    /// Which plan of Antigravity it is. Its tool does not say.
    pub antigravity_plan: String,
}
impl Ai {
    /// The name of the plan of an account, if anybody knows it.
    pub fn plan_name<'a>(&'a self, p: &'a crate::usage::Plan) -> &'a str {
        if p.plan.is_empty() && p.maker == Service::Antigravity.name() {
            &self.antigravity_plan
        } else {
            &p.plan
        }
    }
}

fn disabled_services<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Service>, D::Error> {
    let ids = Vec::<toml::Value>::deserialize(d)?;
    Ok(ids.into_iter().filter_map(|id| id.try_into().ok()).collect())
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            seconds: false,
            week_starts_monday: true,
            updates: crate::release::LOOKS,
            welcomed: false,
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
            shadows: true,
            accent: "#3ea0ff".into(),
            font: "VF9 Brand Sans".into(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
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
            island: false,
            island_floating: false,
            island_click: false,
            island_date: false,
            island_battery: true,
            island_prayer: true,
            island_stays: true,
            island_tuck: false,
            order: vec![Memory, Cpu, Status, Pill, Apps],
            joined: vec![],
            screens: Screens::All,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            dim: true,
            icon_size: 26.0,
            magnify: true,
            start_squares: false,
            centre: Centre::Auto,
            middle_click_closes: false,
            labels: true,
            language: true,
            disk: DiskShows::Free,
            temperatures: true,
            batteries: BatteryShows::Lowest,
            hidden_batteries: vec![],
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, playlists: true, playlist_order: PlaylistOrder::Spotify, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, seconds: 6, shots: true, muted: vec![] }
    }
}
impl Default for PcAlerts {
    fn default() -> Self {
        Self { drives: true, space: true, refresh_rate: true, memory: true, blue_screens: true, restart: false, batteries: true }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { calendars: vec![], clipboard: true }
    }
}
impl Default for Ai {
    fn default() -> Self {
        Self {
            off: vec![],
            number: Number::Fullest,
            count: Count::Left,
            detail: Detail::Numbers,
            warn: true,
            accounts: BTreeMap::new(),
            warm: BTreeMap::new(),
            warm_from: 8 * 60,
            warm_to: 24 * 60,
            warm_times: vec![],
            antigravity_plan: String::new(),
        }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
    pub fn warm(&self, account: &str) -> Warm {
        self.warm.get(account).copied().unwrap_or_default()
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            pc_alerts: section(&t, "pc_alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            prayer: section(&t, "prayer"),
            groups: section(&t, "groups"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        // Only a group that survives can claim a member.
        self.bar.joined.retain_mut(|g| {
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
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.prayer.adjust = self.prayer.adjust.map(|m| m.clamp(-30, 30));
        self.groups.list.retain(|g| !g.apps.is_empty());
        self.groups.list.truncate(Group::MOST);
        for g in &mut self.groups.list {
            g.name = g.name.trim().chars().take(20).collect::<String>().trim_end().into();
            g.apps.truncate(20);
        }
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        let ai = &mut self.ai;
        (ai.warm_from, ai.warm_to) = (ai.warm_from.clamp(0, 1440), ai.warm_to.clamp(0, 1440));
        ai.warm_times.retain(|t| (0..1440).contains(t));
        ai.warm_times.sort_unstable();
        ai.warm_times.dedup();
        ai.warm_times.truncate(crate::warmup::TIMES);
        ai.antigravity_plan = ai.antigravity_plan.trim().chars().take(24).collect();
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        b.order = b.order_before(Cpu, Some(Apps));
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
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        assert_eq!(Config::parse("[look]\ntheme = \"dark\"").look.logo, Logo::Clear);
        c.look.logo = Logo::Bird;
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nscreens = \"main\"").bar.floating_panels);
        c.bar.floating_panels = true;
        (c.general.seconds, c.look.shadows, c.bar.temperatures) = (true, false, false);
        (c.pc_alerts.space, c.pc_alerts.restart) = (false, true);
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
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
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ar"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        let c = Config::parse("[pc_alerts]\ndrives = 7\nmemory = false\n").pc_alerts;
        assert_eq!((c.drives, c.memory, c.restart, c.any()), (true, false, false, true));
        assert_eq!(Config::parse("not toml ["), Config::default());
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
    fn old_ai_settings_keep_the_rest_of_the_file() {
        let text = r#"
[general]
name = "Ola"
[look]
glass = "solid"
[ai]
off = ["kiro", "t3", "copilot"]
sources = []
count = "used"
warn = false
[ai.accounts]
codex = "hidden"
[ai.warm]
claude = "after-reset"
"#;
        let mut expected = Config::default();
        expected.general.name = "Ola".into();
        expected.look.glass = Glass::Solid;
        expected.ai.count = Count::Used;
        expected.ai.warn = false;
        expected.ai.accounts.insert("codex".into(), Seat::Hidden);
        expected.ai.warm.insert("claude".into(), Warm::AfterReset);
        assert_eq!(Config::parse(text), expected);
        let mixed = text.replace("kiro", "codex");
        expected.ai.off.push(Service::Codex);
        assert_eq!(Config::parse(&mixed), expected);
        assert!(!toml::to_string(&expected).unwrap().contains("sources"));
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
        let mut c = Config::default();
        assert!(!c.bar.order.contains(&Island::Ai) && c.ai.warm("claude") == Warm::Off);
        c.ai.off.push(Service::Codex);
        c.ai.warm.insert("claude".into(), Warm::AfterReset);
        c.ai.accounts.insert("antigravity-3p".into(), Seat::Hidden);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        let named = ai("[ai]\nantigravity_plan = \"  Pro \"\n");
        let of = |maker: &str, plan: &str| named.plan_name(&crate::usage::Plan { maker: maker.into(), plan: plan.into(), ..Default::default() }).to_string();
        assert_eq!((of("Antigravity", ""), of("Antigravity", "Ultra"), of("Claude", "")), ("Pro".into(), "Ultra".into(), String::new()));
        let odd = ai("[ai]\nwarm_times = [500, 9000, 60, 500, 1, 2, 3]\nwarm_to = -5\ncount = \"both\"\n[ai.warm]\nclaude = \"always\"\n");
        assert_eq!((odd.warm_times, odd.warm_to, odd.count, odd.warm.len()), (vec![1, 2, 3, 60], 0, Count::Left, 0));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
#[cfg(test)]
mod updates {
    #[test]
    fn an_old_settings_file_does_not_keep_updates_off() {
        assert!(super::Config::parse("[general]
updates = false
").general.updates);
        assert!(!super::Config::parse("[general]
auto_update = false
").general.updates);
    }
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

#[cfg(test)]
mod groups {
    use super::*;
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
    fn empty_and_surplus_groups_are_dropped() {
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
}
