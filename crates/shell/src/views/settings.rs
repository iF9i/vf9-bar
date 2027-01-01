//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::prayers;
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{capital, english, percent, plural, tr, weekday_alone};
use smooth_core::prayers::Prayer;
use smooth_core::release::Version;
use smooth_core::search::mentions;
use smooth_core::stash::Stash;
use smooth_core::tasks::Aside;
use smooth_core::usage::seats;
use smooth_core::usage::{Service, Trouble};
use smooth_core::warmup;
use smooth_core::{rect, Rect};
use smooth_platform::sensors::Source;
use std::rc::Rc;

pub const W: f32 = 904.0;
pub const H: f32 = 620.0;
const NAV: f32 = 240.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = round::CONTROL;
/// A row without and with a second line.
const ROW: (f32, f32) = (46.0, 58.0);
const GROUP_GAP: f32 = 8.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::BAR, tr("Bar")),
        Page::Islands => (g::ISLANDS, tr("Islands")),
        Page::Status => (g::CLOCK, island_name(Island::Status)),
        Page::Pill => (g::PILL, island_name(Island::Pill)),
        Page::Apps => (g::APPS, tr("Apps and windows")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Quick => (g::SLIDERS, tr("Quick settings")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI usage")),
        Page::Feeds => (g::GLOBE, tr("Weather and calendars")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(46.0).center(48.0, 48.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, ty::HEAD, 600, c.text);
    nav.cut_top(4.0);
    ui.field(nav.cut_top(36.0), Field::Find, tr("Find a setting"), Some(g::SEARCH), 13.0);
    nav.cut_top(8.0);
    let step = (nav.h / Page::ALL.len() as f32).min(40.0);
    let finding = finding(ui.st);
    for x in Page::ALL {
        let r = nav.cut_top(step).inset(0.0, 1.0);
        let on = x == p && !finding;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        // Leave enough room for the same label when it becomes bold.
        let size = (ty::BODY * (q.w - 1.0) / ui.p.measure(name, ty::BODY, 600)).clamp(ty::CAPTION, ty::BODY);
        ui.text(name, q, size, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(if finding { tr("Found settings") } else { page(p).1 }, head, ty::TITLE, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = 1e5 - fill(ui, rect(0.0, 0.0, a.w, 1e5), p);
    if finding && h == 0.0 {
        ui.empty(a, g::SEARCH, tr("Nothing found"), ui.st.draft(Field::Find));
    }
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    List::paint(ui, a, |l| l.fill(p));
}

/// Whether something is looked for, instead of a page being shown.
pub fn finding(st: &State) -> bool {
    !st.draft(Field::Find).trim().is_empty()
}
/// The rows of a page, or those of all pages that have to do with what is looked for. Returns the height that is left.
fn fill(ui: &mut Ui, a: Rect, p: Page) -> f32 {
    let mut l = List::new(ui, a, true);
    l.fill(p);
    l.a.h
}

pub(super) fn selector(ui: &mut Ui, r: Rect, title: &str, label: &str, menu: Menu) {
    // In contrast themes the button is opaque. Keep both the label and the arrow above it.
    let c = ui.c;
    ui.plate(r, round::CONTROL, c.track);
    ui.center(label, r.inset(30.0, 0.0), ty::BODY, 600, c.text);
    ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, c.dim);
    ui.spot(r, label, round::CONTROL, Act::Open(What::Menu(menu))).detail = title.into();
}

/// Welcome shows the same switches without filtering them by a settings search.
pub(super) fn switches<'a>(ui: &mut Ui, a: Rect, rows: impl IntoIterator<Item = (&'a str, &'a str, bool, Act)>) {
    let rows: Vec<_> = rows.into_iter().collect();
    List::paint(ui, a, |l| {
        for (title, sub, on, act) in &rows {
            l.switch(title, sub, *on, act.clone());
        }
    });
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// What the next row says below its title is a warning.
    warn: bool,
    /// The islands without room on the screen the settings are on, once somebody has asked.
    lost: Option<Vec<Island>>,
    /// Set while only the rows are wanted that have to do with what is looked for.
    find: Option<Find>,
    group: Option<Rect>,
    groups: Vec<Rect>,
    waits: bool,
}
struct Find {
    /// The first match on a page gets a link back to it.
    page: Page,
    headed: bool,
    section: &'static str,
}

type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, a: Rect, dry: bool) -> Self {
        List { ui, a, dry, warn: false, lost: None, find: None, group: None, groups: vec![], waits: false }
    }
    fn fill(&mut self, p: Page) {
        if !finding(self.ui.st) {
            return rows(self, p);
        }
        for p in Page::ALL {
            self.find = Some(Find { page: p, headed: false, section: "" });
            rows(self, p);
        }
    }
    /// The cards lie below their rows, and how tall they are shows only at the end: so everything is laid out once before.
    fn paint(ui: &'u mut Ui<'a, 'p>, a: Rect, rows: impl Fn(&mut Self)) {
        let mut l = List::new(ui, a, true);
        rows(&mut l);
        l.end_group();
        for g in std::mem::take(&mut l.groups) {
            l.ui.plate(g, ROW_RADIUS, l.ui.c.card);
        }
        (l.a, l.dry, l.find) = (a, false, None);
        rows(&mut l);
    }
    /// Room for the next row.
    fn place(&mut self, h: f32) -> Rect {
        let r = self.a.cut_top(h);
        match &mut self.group {
            Some(g) => {
                g.h += h;
                if !self.dry {
                    self.ui.p.fill(rect(r.x + ROW_PAD, r.y, r.w - 2.0 * ROW_PAD, 1.0), 0.0, self.ui.c.line);
                }
            }
            None => self.group = Some(r),
        }
        r
    }
    fn end_group(&mut self) {
        if let Some(g) = self.group.take() {
            if self.dry {
                self.groups.push(g);
            }
            self.a.cut_top(GROUP_GAP);
        }
    }

    fn section(&mut self, s: &'static str) {
        if let Some(f) = &mut self.find {
            f.section = s;
            return;
        }
        self.end_group();
        let r = self.a.cut_top(30.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), ty::SMALL, 600, self.ui.c.dim);
        }
    }
    /// Whether this row has to do with what is looked for. Above the first one of a page goes the name of the page.
    fn wanted(&mut self, title: &str, sub: &str, more: &[&str]) -> bool {
        let Some(f) = &mut self.find else { return true };
        // Those who read about a setting in English find it in every language.
        let texts: Vec<_> = [title, sub, f.section, page(f.page).1].into_iter().chain(more.iter().copied()).flat_map(|t| [t, english(t).unwrap_or("")]).collect();
        if !mentions(self.ui.st.draft(Field::Find), &texts) {
            return false;
        }
        if !std::mem::replace(&mut f.headed, true) {
            let p = f.page;
            self.end_group();
            let r = self.a.cut_top(28.0);
            if !self.dry {
                let (name, c) = (page(p).1, self.ui.c);
                let w = self.ui.p.measure(name, ty::SMALL, 600) + 30.0;
                let r = rect(r.x - 4.0, r.y, w, r.h);
                self.ui.spot(r, name, 9.0, Act::Open(What::Settings(p)));
                self.ui.text(name, r.inset(8.0, 0.0), ty::SMALL, 600, c.dim);
                self.ui.p.icon(g::RIGHT, rect(r.right() - 20.0, r.y, 12.0, r.h), 9.0, c.dim);
            }
        }
        true
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.control(title, sub, ctl, &[])
    }
    fn control(&mut self, title: &str, sub: &str, ctl: f32, more: &[&str]) -> Option<Rect> {
        self.card(title, sub, ctl, more).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32, more: &[&str]) -> Option<Rect> {
        let warn = std::mem::take(&mut self.warn);
        let waits = std::mem::take(&mut self.waits);
        if !self.wanted(title, sub, more) {
            return None;
        }
        // Away from its page a row says where it belongs. There is a network island and a symbol for the network.
        let sub = self.find.as_ref().filter(|_| sub.is_empty()).map_or(sub, |f| f.section);
        let w = (self.a.w - 2.0 * ROW_PAD - ctl - GAP).max(1.0);
        // Use the same wrapped widths when measuring the page and when drawing its rows.
        let height = |s: &str, size, min: f32| {
            if self.ui.p.measure(s, size, 400) <= w - 1.0 {
                min
            } else {
                self.ui.p.shared().measure(s, size, 400, Some(w)).1.ceil().max(min)
            }
        };
        let title_h = height(title, ty::BODY, 20.0);
        let sub_h = if sub.is_empty() && !waits { 0.0 } else { height(sub, ty::SMALL, 18.0) };
        let h = if sub_h == 0.0 { ROW.0 + title_h - 20.0 } else { ROW.1 + title_h + sub_h - 38.0 };
        let r = self.place(h);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        let y = r.cy() - (title_h + sub_h) / 2.0;
        let line = rect(r.x + ROW_PAD, y, w, title_h);
        let draw = |s: &str, line: Rect, size, ink| {
            if self.ui.p.measure(s, size, 400) <= w - 1.0 {
                self.ui.text(s, line, size, 400, ink);
            } else {
                self.ui.para(s, line, size, ink);
            }
        };
        draw(title, line, ty::BODY, c.text);
        let line = rect(line.x, line.bottom(), w, sub_h);
        if waits {
            self.ui.waits(line);
            self.ui.bone(rect(line.x, line.cy() - 4.0, w.min(130.0), 9.0));
        } else if sub_h > 0.0 {
            draw(sub, line, ty::SMALL, if warn { c.warn } else { c.faint });
        }
        Some(r)
    }
    /// What to say about an island on the screen the settings are on: nothing, or that it has no room there.
    fn room(&mut self, i: Island) -> &'static str {
        if self.ui.st.unavailable(i) {
            self.warn = true;
            return tr("Windows provides no readings for this meter");
        }
        let ui = &self.ui;
        self.warn = self.lost.get_or_insert_with(|| crate::layout::no_room(ui.st, ui.p.shared(), ui.ctx)).contains(&ui.st.cfg.bar.glass(i)) && ui.st.part_on(i, ui.ctx.monitor);
        if self.warn {
            tr("Not enough room on this screen")
        } else {
            ""
        }
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0, &[]) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let texts = items.iter().map(|i| self.ui.p.measure(&i.0, ty::SMALL, 600) + 26.0);
        let (sum, widest) = texts.fold((0.0, 0.0), |(sum, widest): (f32, f32), w| (sum + w, widest.max(w)));
        // Where equal parts take too much, `segments` shares by need, and the rest is for the words beside it.
        let most = (self.a.w - 2.0 * ROW_PAD) * 0.62;
        let even = widest * items.len() as f32;
        let words = self.ui.p.measure(title, ty::BODY, 400).max(self.ui.p.measure(sub, ty::SMALL, 400));
        let available = self.a.w - 2.0 * ROW_PAD - 16.0 - words;
        let w = if even <= most && even <= available { even } else { sum.min(most) };
        let labels: Vec<_> = items.iter().map(|i| i.0.as_str()).collect();
        let Some(q) = self.control(title, sub, w, &labels) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest.max(self.ui.p.measure(label, ty::BODY, 600)) + 68.0).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.control(title, sub, w, &[label]) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        selector(self.ui, r, title, label, menu);
    }
    /// A slider with the number it stands for.
    fn amount(&mut self, title: &str, label: &str, at: f32, slide: Slide) {
        let Some(q) = self.row(title, "", 250.0) else { return };
        self.ui.slider(rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0), at, None, title, slide).detail = label.into();
        let color = self.ui.c.text;
        self.ui.right(label, rect(q.right() - 58.0, q.y, 58.0, q.h), ty::SMALL, 400, color);
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.button_width(label);
        if let Some(q) = self.control(title, sub, w, &[label]) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let room = self.a.w - 2.0 * ROW_PAD;
        let w = (self.ui.p.measure(hint, ty::BODY, 400).ceil() + 36.0).clamp(room * 0.36, room * 0.55);
        if let Some(q) = self.control(title, sub, w, &[hint]) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn joined(&mut self, parts: &[Island]) {
        let sub = self.room(parts[0]);
        self.button(&names(parts), sub, tr("Split"), split(parts[0]));
    }
    fn note(&mut self, s: &str) {
        if self.find.is_some() {
            return;
        }
        self.end_group();
        let w = self.a.w - 8.0;
        let size = ty::SMALL;
        let h = self.ui.p.shared().measure(s, size, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), size, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn calendar_name(of: Calendar) -> &'static str {
    match of {
        Calendar::Off => tr("Off"),
        Calendar::Gregorian => tr("Gregorian calendar"),
        Calendar::Persian => tr("Persian calendar"),
        Calendar::Islamic => tr("Islamic calendar"),
        Calendar::Hebrew => tr("Hebrew calendar"),
        Calendar::Chinese => tr("Chinese lunar calendar"),
        Calendar::Vietnamese => tr("Vietnamese lunar calendar"),
        Calendar::Korean => tr("Korean lunar calendar"),
    }
}

/// A way to show the date is called what it looks like today.
pub fn date_name(st: &State, d: DateShows) -> String {
    if d == DateShows::Off {
        tr("Off").into()
    } else {
        st.bar_date(d)
    }
}

/// The ways of the pill to rest, with their names.
pub fn at_rest() -> [(AtRest, &'static str); 7] {
    [
        (AtRest::Greeting, tr("Greeting")),
        (AtRest::Date, tr("Date")),
        (AtRest::Weather, tr("Weather")),
        (AtRest::Prayers, tr("Prayer times")),
        (AtRest::Words, tr("Your own words")),
        (AtRest::Dot, tr("Only a dot")),
        (AtRest::Nothing, tr("Nothing")),
    ]
}

/// How much of the limits the bar can show.
pub fn details() -> [(Detail, &'static str); 5] {
    [(Detail::Rings, tr("Only rings")), (Detail::Apart, tr("A ring for each account")), (Detail::Numbers, tr("Numbers")), (Detail::Marks, tr("Symbols too")), (Detail::Names, tr("Names too"))]
}

pub fn names(parts: &[Island]) -> String {
    parts.iter().map(|&i| island_name(i)).collect::<Vec<_>>().join(" + ")
}

pub fn split(i: Island) -> Act {
    Act::Set(Rc::new(move |c| c.bar.split(i)))
}
pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Desktops => tr("Virtual desktops"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Batteries => tr("Batteries"),
        Island::Gpu => tr("Graphics card"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI usage"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Prayers => tr("Prayer times"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Groups => tr("Modes"),
    }
}

/// The keys whose settings are on a page.
fn keys_of(p: Page) -> &'static [&'static str] {
    match p {
        Page::General => &[
            "general.language",
            "general.size",
            "general.clock",
            "general.week",
            "general.calendar",
            "general.second_calendar",
            "general.replace_taskbar",
            "games.step_aside",
            "tools.task_manager",
            "tools.file_manager",
            "tools.settings",
        ],
        Page::Look => &[
            "look.theme",
            "look.glass",
            "look.tint",
            "look.shadows",
            "look.corners",
            "look.border",
            "look.accent",
            "look.font",
            "look.animations",
            "look.style",
            "look.speed",
            "look.marquee",
            "look.saving",
            "look.album_colour",
        ],
        Page::Bar => &[
            "bar.edge",
            "bar.displays",
            "bar.dim",
            "bar.screens",
            "bar.apps_on",
            "bar.floating_panels",
            "bar.restore_panels",
            "bar.hide_pinned",
            "bar.hide",
            "bar.edge_glow",
            "bar.line",
            "bar.on_alert",
            "bar.reserve_space",
            "bar.distance",
            "bar.backing",
            "bar.locked",
            "bar.scrolling",
            "bar.island",
            "bar.island_floating",
            "bar.island_simple",
            "bar.island_click",
            "bar.island_controls",
            "bar.island_date",
            "bar.island_battery",
            "bar.island_prayer",
            "bar.island_stays",
            "bar.island_tuck",
        ],
        Page::Islands => &[
            "bar.temperatures",
            "bar.batteries",
            "bar.hidden_batteries",
            "bar.joined",
            "bar.order",
            "bar.left",
            "bar.right",
            "bar.meters",
            "bar.disk",
            "bar.drive",
            "bar.adapter",
            "bar.bits",
            "bar.gpu",
            "bar.card",
            "bar.desktops",
            "bar.tray_arrow",
            "prayers.method",
            "prayers.hanafi",
            "prayers.remind_minutes",
            "prayers.adjust",
            "prayers.hush",
        ],
        Page::Status => {
            &["status.seconds", "status.date", "status.two_lines", "status.calendar", "status.hidden", "status.battery_percent", "status.devices", "status.keyboard", "status.keyboard_pill"]
        }
        Page::Pill => &["pill.at_rest", "pill.brightness", "pill.changes", "pill.music", "pill.keys", "pill.progress", "pill.player", "pill.lyrics", "home.new_songs"],
        Page::Apps => &[
            "bar.icon_size",
            "bar.magnify",
            "bar.growth",
            "bar.hop",
            "bar.round_icons",
            "bar.recycle_bin",
            "bar.middle_click_closes",
            "bar.several",
            "bar.wheel",
            "bar.marks",
            "bar.recent",
            "bar.titles",
            "bar.labels",
            "bar.jumps",
            "bar.badges",
            "bar.previews",
            "bar.peek",
            "switcher.place",
            "switcher.by_click",
            "switcher.this_screen",
        ],
        Page::Home => &[
            "home.media",
            "home.playlists",
            "home.playlist_order",
            "home.timer",
            "home.stash",
            "home.todo",
            "home.notifications",
            "home.calendar",
            "home.focus_minutes",
            "home.break_minutes",
            "home.timers",
            "home.remind_minutes",
            "home.ring",
        ],
        Page::Quick => &["quick.tiles", "quick.percent", "quick.all_screens", "quick.chime", "quick.drives"],
        Page::Search => &[
            "search.engine",
            "search.files",
            "search.everything",
            "search.windows_start",
            "search.start_at",
            "search.start_size",
            "search.pinned",
            "search.recent",
            "search.places",
            "search.all_apps",
            "search.apps_as",
            "search.folders",
            "bar.start_button",
        ],
        Page::Alerts => &[
            "pc_alerts.drives",
            "pc_alerts.space",
            "pc_alerts.refresh_rate",
            "pc_alerts.memory",
            "pc_alerts.blue_screens",
            "pc_alerts.restart",
            "pc_alerts.batteries",
            "alerts.do_not_disturb",
            "alerts.quiet_shared",
            "alerts.in_pill",
            "alerts.card",
            "alerts.only_ours",
            "alerts.flashing",
            "alerts.screen",
            "alerts.codes",
            "alerts.over_full",
            "alerts.seconds",
            "alerts.agents",
            "alerts.copilot",
            "alerts.opencode",
            "alerts.shots",
            "alerts.downloads",
        ],
        Page::Keys => &["general.win_key", "general.alt_tab", "general.media_keys", "general.clips_key", "general.search_key", "switcher.same_app"],
        Page::Ai => &[
            "ai.t3",
            "ai.claude",
            "ai.codex",
            "ai.ask_claude",
            "ai.ask_codex",
            "ai.antigravity",
            "ai.antigravity_plan",
            "ai.warm",
            "ai.warm_from",
            "ai.warm_to",
            "ai.warm_times",
            "ai.orca",
            "ai.number",
            "ai.both",
            "ai.count",
            "ai.detail",
            "ai.grouped",
            "ai.warn",
        ],
        Page::Feeds => &["weather.show", "weather.units", "weather.air"],
        Page::Privacy => &["feeds.clipboard", "feeds.skip_secrets", "feeds.forget_days", "feeds.remember"],
        Page::About => &["general.updates"],
    }
}
/// What starts over with a page and what that is called. With About it is everything that is on a page.
pub fn reset(p: Page) -> (&'static str, Vec<&'static str>) {
    match p {
        Page::About => (tr("Reset all settings"), Page::ALL.into_iter().flat_map(keys_of).copied().collect()),
        p => (tr("Reset this page"), keys_of(p).into()),
    }
}

fn rows(l: &mut List, p: Page) {
    page_rows(l, p);
    let (what, keys) = reset(p);
    let cfg = &l.ui.st.cfg;
    // While something is looked for this is done for every page, and then only what is found is worth the time.
    if l.find.is_some() || cfg.reset(&keys) != *cfg {
        if l.find.is_none() {
            l.end_group();
        }
        l.button(what, tr("What you pinned, hid or named stays"), tr("Reset"), Act::Open(What::Menu(Menu::Reset(p))));
    }
}
fn page_rows(l: &mut List, p: Page) {
    match p {
        Page::General => general(l),
        Page::Look => look(l),
        Page::Bar => bar(l),
        Page::Islands => islands(l),
        Page::Status => status(l),
        Page::Pill => pill(l),
        Page::Apps => apps(l),
        Page::Home => home(l),
        Page::Quick => quick(l),
        Page::Search => search(l),
        Page::Alerts => alerts(l),
        Page::Keys if l.find.is_none() && l.ui.st.cfg.bar.selection == Screens::Others => {
            l.section(tr("All shortcuts"));
            l.note(tr("The main screen keeps the Windows taskbar and its keys."));
            l.button(tr("Use them here"), tr("With the bar on every screen"), tr("Every screen"), Act::Set(Rc::new(|c| c.bar.selection = Screens::All)));
        }
        Page::Keys => keys(l),
        Page::Ai => ai(l),
        Page::Feeds => feeds(l),
        Page::Privacy => privacy(l),
        Page::About => about(l),
    }
}

fn general(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Basics"));
    let all = smooth_core::i18n::locales();
    let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Automatic"), |l| l.name());
    let widest = all.iter().map(|l| l.name()).chain([tr("Automatic")]).map(|n| l.ui.p.measure(n, ty::BODY, 600)).fold(0.0, f32::max);
    l.select(tr("Language"), "", label, widest, Menu::Language);
    l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
    let size = st.size.unwrap_or(cfg.general.size);
    l.amount(tr("Size"), &format!("{size}%"), (size - General::SIZE_MIN) / (General::SIZE_MAX - General::SIZE_MIN), Slide::Size);
    l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
    let [monday, saturday, sunday] = [0, 5, 6].map(|w| capital(weekday_alone(w)));
    l.pick(tr("First day of the week"), "", picks!(cfg.general.week, general.week; tr("Automatic") => Week::Auto, &monday => Week::Monday, &saturday => Week::Saturday, &sunday => Week::Sunday));
    let widest = Calendar::ALL.iter().map(|of| l.ui.p.measure(calendar_name(*of), ty::BODY, 600)).fold(0.0, f32::max);
    l.select(tr("Calendar"), "", calendar_name(cfg.general.calendar), widest, Menu::Calendar);
    // The one in use already is no second one.
    let second = Some(cfg.general.second_calendar).filter(|of| *of != cfg.general.calendar).unwrap_or(Calendar::Off);
    l.select(tr("Second calendar"), tr("Such as lunar days, below those of the month"), calendar_name(second), widest, Menu::SecondCalendar);
    l.section("Windows");
    l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
    l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
    l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
    stand_ins(l);
}

/// The three programs of Windows another one can take the place of.
fn stand_ins(l: &mut List) {
    l.section(tr("Programs"));
    for (t, title) in [(Tool::TaskManager, tr("Task Manager")), (Tool::Files, tr("File manager")), (Tool::Settings, tr("Windows settings"))] {
        match l.ui.st.cfg.tools.chosen(t) {
            Some(p) => l.button(title, p, tr("Reset"), Act::Set(Rc::new(move |c| c.tools.slot(t).clear()))),
            None => l.button(title, tr("The one that comes with Windows"), tr("Choose"), Act::ChooseTool(t)),
        }
    }
}

fn look(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Glass"));
    // What would change nothing is not there, and the reason is.
    let own = st.contrast.is_none();
    if !own {
        l.note(tr("A contrast theme is switched on in Windows, so its colours are used here too."));
    } else {
        l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
        if st.look.transparency {
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let (Glass::Live, Some(reason)) = (cfg.look.glass, st.saving_reason()) {
                l.note(match reason {
                    SavingReason::BasicGraphics => tr("Without a graphics driver, the glass is made from the wallpaper."),
                    SavingReason::Remote => tr("Over Remote Desktop, the glass is made from the wallpaper."),
                    SavingReason::Power => tr("Power is being saved, so the glass is made from the wallpaper for now."),
                });
            }
        } else {
            l.note(tr("Transparency effects are switched off in Windows, so the glass is solid."));
        }
        if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
            let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
            l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
        }
        l.amount(tr("Shadows"), &percent(cfg.look.shadows), cfg.look.shadows / 100.0, Slide::Shadows);
    }
    l.amount(tr("Round corners"), &percent(cfg.look.corners), cfg.look.corners / 100.0, Slide::Corners);
    if own {
        l.pick(tr("Border"), "", picks!(cfg.look.border, look.border; tr("Off") => Border::Off, tr("Normal") => Border::Normal, tr("Clearer") => Border::Clear));
    }
    l.pick(
        tr("Save power"),
        tr("Calmer, with the wallpaper as glass"),
        picks!(cfg.look.saving, look.saving; tr("Like Windows") => Saving::Windows, tr("Always") => Saving::Always, tr("Never") => Saving::Never),
    );
    if own {
        accent(l);
        l.field(tr("Any other colour"), tr("Type it like #1f63d6 and press Enter"), Field::Accent, "#1f63d6");
        l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
    }
    let font = Some(cfg.look.font.as_str()).filter(|f| !f.is_empty()).unwrap_or(tr("Like Windows"));
    let wide = l.ui.p.measure(font, ty::BODY, 600).max(100.0);
    l.select(tr("Typeface"), "", font, wide, Menu::Fonts);
    l.section(tr("Motion"));
    l.pick(tr("Animations"), "", picks!(cfg.look.animations, look.animations; tr("Like Windows") => Animations::Windows, tr("On") => Animations::On, tr("Off") => Animations::Off));
    if !st.moves() && l.find.is_none() {
        if cfg.look.animations == Animations::Windows {
            l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
        }
        return;
    }
    l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
    l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
    l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
}

/// The choice of the screen that the rest of the page is about, if it is one alone. What is looked for is found among the
/// settings for all of them.
fn only(l: &mut List) -> Option<String> {
    let st = l.ui.st;
    if st.choice().is_empty() {
        return None;
    }
    let widest = st.choice().iter().map(|d| d.name.as_str()).chain([tr("All screens")]).map(|n| l.ui.p.measure(n, ty::BODY, 600)).fold(0.0, f32::max);
    l.select(tr("Settings for"), "", st.only().map_or(tr("All screens"), |d| &d.name), widest, Menu::Screens);
    st.only().filter(|_| l.find.is_none()).map(|d| d.key.clone())
}
/// Whether that screen has a bar. Returns what it is now.
fn has_bar(l: &mut List, key: &str) -> bool {
    let st = l.ui.st;
    let all: Vec<String> = st.displays.iter().map(|d| d.key.clone()).collect();
    let bars = st.cfg.bar.bars(&all.iter().map(|k| k.as_str()).collect::<Vec<_>>());
    if st.cfg.bar.selection == Screens::Others && all.first().is_some_and(|k| k == key) {
        l.note(tr("The main screen keeps the Windows taskbar and its keys."));
        return false;
    }
    let on = bars.iter().any(|n| all[*n] == key);
    let screen = key.to_owned();
    let toggle = Act::Set(Rc::new(move |c| c.bar.toggle_screen(&screen, &all.iter().map(|k| k.as_str()).collect::<Vec<_>>())));
    l.switch(tr("Bar on this screen"), if on && bars.len() == 1 { tr("One screen always keeps its bar") } else { "" }, on, toggle);
    on
}
fn hiding(l: &mut List, now: Hide, set: impl Fn(Hide) -> Change) {
    let items = [(tr("Never"), Hide::Never), (tr("When in the way"), Hide::Covered), (tr("Always"), Hide::Always)];
    l.pick(tr("Hide by itself"), tr("Touch the screen edge to bring it back"), &items.map(|(name, h)| (name, now == h, set(h))));
}
fn hiding_note(l: &mut List, now: Hide) {
    match now {
        Hide::Never => {}
        Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
        Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
    }
}

fn bar(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    if let Some(key) = only(l) {
        if has_bar(l, &key) {
            let (now, all) = (cfg.bar.hide_on(&key), cfg.bar.hide);
            // What is like on the other screens goes on following them.
            hiding(l, now, |h| {
                let key = key.clone();
                Rc::new(move |c: &mut Config| c.bar.on_screen(&key, |s| s.hide = (h != all).then_some(h)))
            });
            hiding_note(l, now);
        }
        return;
    }
    l.section(tr("Position"));
    l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top, tr("Left") => Edge::Left, tr("Right") => Edge::Right));
    l.amount(tr("Distance from the edge"), &format!("{} px", cfg.bar.distance as u32), cfg.bar.distance / Bar::DISTANCE_MAX, Slide::Distance);
    l.pick(tr("Screens"), "", picks!(cfg.bar.selection, bar.selection; tr("Every screen") => Screens::All, tr("Other screens") => Screens::Others, tr("Main screen") => Screens::Main));
    if cfg.bar.selection == Screens::Others {
        l.note(tr("The main screen keeps the Windows taskbar and its keys."));
    }
    if l.find.is_some() || cfg.bar.selection != Screens::Main {
        l.pick(
            tr("Open apps"),
            tr("On the bar of each screen"),
            picks!(cfg.bar.apps_on, bar.apps_on; tr("Every app") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
        );
    }
    l.toggle(tr("Dim over windows"), tr("See-through over your window. Clicks pass, a double click brings it back"), cfg.bar.dim, |c| c.bar.dim ^= true);
    hiding(l, cfg.bar.hide, |h| Rc::new(move |c: &mut Config| c.bar.hide = h));
    if l.find.is_some() || cfg.bar.hide == Hide::Never {
        let ends = if cfg.bar.edge.upright() { tr("Maximised windows end beside it") } else { tr("Maximised windows end above it") };
        l.toggle(tr("Keep space for the bar"), ends, cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true);
    }
    hiding_note(l, cfg.bar.hide);
    if l.find.is_some() || cfg.bar.hide != Hide::Never || st.choice().iter().any(|d| cfg.bar.hide_on(&d.key) != Hide::Never) {
        l.toggle(tr("Glow at the screen edge"), "", cfg.bar.edge_glow, |c| c.bar.edge_glow ^= true);
        l.toggle(tr("Thin line while hidden"), tr("Shows where the bar comes out, and turns amber when a program wants you"), cfg.bar.line, |c| c.bar.line ^= true);
        l.toggle(tr("Come out when a program wants you"), tr("And stay until you have looked at it"), cfg.bar.on_alert, |c| c.bar.on_alert ^= true);
    }
    // The island at the top, with the rest on the bar below.
    if l.find.is_some() || cfg.bar.edge == Edge::Bottom {
        l.section(tr("Island"));
        l.pick(tr("Home"), "", picks!(cfg.bar.island, bar.island; tr("On the bar") => false, tr("Island on top") => true));
        if l.find.is_some() || cfg.bar.floats_home() {
            l.pick(tr("Network, sound and battery"), "", picks!(cfg.bar.island_controls, bar.island_controls; tr("On the bar below") => false, tr("On the island") => true));
            l.pick(tr("Shape"), "", picks!(cfg.bar.island_floating, bar.island_floating; tr("Attached to the edge") => false, tr("Floating") => true));
            let up = cfg.bar.prayer_up();
            let home = |up: bool| -> Change { Rc::new(move |c: &mut Config| c.bar.put_prayer(up)) };
            let due = if cfg.bar.island_simple && up { tr("The simple island tells of it when it is due") } else { "" };
            l.pick(tr("Next prayer"), due, &[(tr("On the bar below"), !up, home(false)), (tr("On the island"), up, home(true))]);
            l.toggle(tr("Simple island"), tr("Only the cover, the time and the sound wave"), cfg.bar.island_simple, |c| c.bar.island_simple ^= true);
            l.pick(tr("Open it"), "", picks!(cfg.bar.island_click, bar.island_click; tr("By pointing") => false, tr("With a click") => true));
            if l.find.is_some() || cfg.bar.hide != Hide::Never {
                l.toggle(tr("Island stays"), tr("While the bar is hidden"), cfg.bar.island_stays, |c| c.bar.island_stays ^= true);
            }
            l.toggle(tr("Make way for maximised windows"), tr("Rest the pointer at the top edge to bring it back"), cfg.bar.island_tuck, |c| c.bar.island_tuck ^= true);
            if l.find.is_some() || !cfg.bar.island_simple {
                l.toggle(tr("Date on the island"), "", cfg.bar.island_date, |c| c.bar.island_date ^= true);
                if l.find.is_some() || cfg.bar.island_controls {
                    l.toggle(tr("Battery on the island"), "", cfg.bar.island_battery, |c| c.bar.island_battery ^= true);
                }
            }
        }
    }
    l.section(tr("Layout"));
    let layout = |to: Layout| -> Change { Rc::new(move |c: &mut Config| c.bar.arrange(to)) };
    let now = cfg.bar.layout();
    l.pick(tr("Islands"), "", &[(tr("Middle"), Layout::Middle), (tr("As in Windows"), Layout::Windows)].map(|(name, to)| (name, now == Some(to), layout(to))));
    l.pick(
        tr("Background behind the bar"),
        tr("One strip of glass from side to side"),
        picks!(cfg.bar.backing, bar.backing; tr("Off") => Backing::Off, tr("When maximised") => Backing::Filled, tr("Always") => Backing::Always),
    );
    l.toggle(tr("Lock the layout"), tr("Islands and apps stay where they are"), cfg.bar.locked, |c| c.bar.locked ^= true);
    l.button(tr("Reset the layout"), tr("The islands you see at the start come back to their places"), tr("Reset"), Act::Set(Rc::new(|c| c.bar.reset_layout())));
    if l.find.is_some() || !cfg.bar.edge.upright() {
        l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
    }
    l.toggle(tr("Bring pinned panels back"), tr("When VF9 Bar starts"), cfg.bar.restore_panels, |c| c.bar.restore_panels ^= true);
    if l.find.is_some() || !cfg.bar.floats() {
        l.toggle(tr("Hide the island of a pinned panel"), "", cfg.bar.hide_pinned, |c| c.bar.hide_pinned ^= true);
    }
    l.pick(tr("Mouse wheel over the bar"), "", picks!(cfg.bar.scrolling, bar.scrolling; tr("Volume") => Scrolling::Volume, tr("Switch desktops") => Scrolling::Desktops));
}

/// Where the temperature of the processor comes from, and the way to have it or to be rid of it.
fn processor_heat(l: &mut List) {
    let (now, there) = (l.ui.st.stats.processor.source, l.ui.st.helper.installed);
    let title = tr("Processor temperature");
    let sub = match now {
        Source::Program => tr("From HWiNFO or Core Temp, which is running"),
        Source::Outdated => tr("The helper needs an update"),
        Source::Trouble(t) => crate::helper::trouble(t),
        Source::NotSetUp => tr("Not set up"),
        Source::Unasked | Source::Waiting if !there => tr("Not set up"),
        Source::Helper | Source::Unasked | Source::Waiting => tr("On, from the VF9 Bar helper"),
    };
    match now {
        Source::Outdated if there => {
            l.button(title, sub, tr("Update"), Act::Open(What::Thermometer));
            l.button(title, "", tr("Remove"), Act::RemoveHelper);
        }
        Source::Outdated => l.button(title, sub, tr("Update"), Act::Open(What::Thermometer)),
        _ if there => l.button(title, sub, tr("Remove"), Act::RemoveHelper),
        Source::Program | Source::Trouble(_) => {
            l.row(title, sub, 0.0);
        }
        _ => l.button(title, sub, tr("Set up"), Act::Open(What::Thermometer)),
    }
    if there {
        l.note(tr("The PawnIO driver stays after that. Uninstall it in Windows under Installed apps."));
    }
    l.note(tr("HWiNFO and Core Temp work too. HWiNFO needs Shared Memory Support, which its free version stops after 12 hours."));
}

fn device_batteries(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg.bar;
    l.section(tr("Batteries"));
    if l.find.is_some() || cfg.zone(Island::Batteries).is_some() {
        l.pick(tr("On the bar"), "", picks!(cfg.batteries, bar.batteries; tr("The lowest") => BatteryShows::Lowest, tr("All") => BatteryShows::All, tr("Only when low") => BatteryShows::Low));
    }
    for d in st.batteries.all.iter().flatten() {
        let id = d.id.clone();
        let on = !cfg.hidden_batteries.contains(&id);
        l.switch(&d.name, "", on, Act::Set(Rc::new(move |c| if on { c.bar.hidden_batteries.push(id.clone()) } else { c.bar.hidden_batteries.retain(|x| *x != id) })));
    }
    l.note(tr("Logitech devices with a receiver, and Bluetooth devices that report their battery."));
}

fn islands(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    if let Some(key) = only(l) {
        if !has_bar(l, &key) {
            return;
        }
        l.section(tr("On the bar of this screen"));
        for i in cfg.bar.islands().filter(|i| *i != Island::Pill && (*i != Island::Tray || cfg.bar.has_tray())) {
            let (on, key) = (cfg.bar.is_on(i, &key), key.clone());
            let act = Act::Set(Rc::new(move |c: &mut Config| {
                c.bar.on_screen(&key, |s| {
                    s.without.retain(|x| *x != i);
                    s.without.extend(on.then_some(i));
                })
            }));
            let here = st.only().is_some_and(|d| d.monitor == l.ui.ctx.monitor);
            let sub = if here || st.unavailable(i) { l.room(i) } else { "" };
            l.switch(island_name(i), sub, on, act);
        }
        return;
    }
    if l.find.is_some() || cfg.bar.islands().filter(|i| i.joinable()).count() >= 2 {
        l.section(tr("Joined islands"));
        for i in cfg.bar.glasses() {
            if let Some(parts) = cfg.bar.group(i) {
                l.joined(parts);
            }
        }
        l.note(tr("Right-click an island to join it with another."));
    }
    l.section(tr("Modes"));
    l.note(tr("A mode opens its programs in one click. Open them, then press its button."));
    let ready = [Mode::Work, Mode::Games, Mode::Study].map(|m| (tr(m.name()).to_string(), false, Act::SaveMode(m)));
    l.choose(tr("Keep what is open now as"), "", &ready);
    for (n, g) in cfg.groups.list.iter().enumerate() {
        let apps = g.apps.iter().map(|a| st.app_name(a)).collect::<Vec<_>>().join(", ");
        l.button(
            &g.name,
            &apps,
            tr("Remove"),
            Act::Set(Rc::new(move |c: &mut Config| {
                if n < c.groups.list.len() {
                    c.groups.list.remove(n);
                }
            })),
        );
        l.switch(
            tr("Quiet in this mode"),
            tr("Holds the bar's notifications"),
            g.quiet,
            Act::Set(Rc::new(move |c: &mut Config| {
                if let Some(g) = c.groups.list.get_mut(n) {
                    g.quiet ^= true;
                }
            })),
        );
        let label = if g.wallpaper.is_empty() { tr("Use the current one") } else { tr("Leave it as it is") };
        l.button(tr("Wallpaper of this mode"), "", label, Act::ModeWallpaper(n));
    }
    l.section(tr("On the bar"));
    if !cfg.bar.locked {
        l.note(tr("Drag islands along the bar to arrange them."));
    }
    let ends = match cfg.bar.edge.upright() {
        true => [tr("Top"), tr("Bottom")],
        // Where one reads from right to left, the first group is on the right.
        false if st.rtl => [tr("Right"), tr("Left")],
        false => [tr("Left"), tr("Right")],
    };
    for i in Island::ALL.iter().copied() {
        let now = cfg.bar.zone(cfg.bar.glass(i));
        let places = [(tr("Off"), None), (ends[0], Some(Zone::Left)), (tr("Middle"), Some(Zone::Middle)), (ends[1], Some(Zone::Right))];
        // The tray is there as soon as something is pinned to it.
        let places = places.iter().filter(|p| p.1.is_some() || !i.fixed() && i != Island::Tray);
        let places: Vec<_> = places
            .map(|(name, z)| {
                (*name, now == *z, {
                    let z = *z;
                    Rc::new(move |c: &mut Config| c.bar.put(i, z)) as Change
                })
            })
            .collect();
        match i {
            Island::Tray if !cfg.bar.has_tray() => {}
            _ => {
                let sub = l.room(i);
                l.pick(island_name(i), sub, &places)
            }
        }
        if i == Island::Disk && (now.is_some() || l.find.is_some()) {
            l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            // Known since the island measures them.
            if st.stats.disks.len() > 1 {
                let all = [tr("All together").to_string()].into_iter().chain(st.stats.disks.iter().map(|d| d.name())).collect::<Vec<_>>();
                let widest = all.iter().map(|n| l.ui.p.measure(n, ty::BODY, 600)).fold(0.0, f32::max);
                let name = match cfg.bar.drives(&st.stats.disks, |d| d.letter) {
                    [d] => d.name(),
                    _ => all[0].clone(),
                };
                l.select(tr("Drive"), "", &name, widest, Menu::Drive);
            }
        }
        if i == Island::Network && (now.is_some() || l.find.is_some()) {
            // Its name is known from the menu, and before that from measuring it.
            let id = &cfg.bar.adapter;
            let name = match st.adapters.iter().find(|a| a.id == *id) {
                _ if id.is_empty() => tr("Automatic"),
                Some(a) => &a.name,
                None if st.stats.adapter.is_empty() => tr("Not connected"),
                None => &st.stats.adapter,
            };
            let w = l.ui.p.measure(name, ty::BODY, 600);
            l.select(tr("Network adapter"), "", name, w, Menu::Adapter);
            let bytes = format!("{}{}", tr("MB"), tr("/s"));
            l.pick(tr("Speeds"), "", picks!(cfg.bar.bits, bar.bits; bytes.as_str() => false, tr("Mbps") => true));
        }
        if i == Island::Gpu && (now.is_some() || l.find.is_some()) {
            let (cards, card) = (st.cards(), cfg.bar.card.as_str());
            if cards.len() > 1 || !card.is_empty() {
                let name = match card {
                    "" => tr("Automatic"),
                    _ if cards.contains(&card) || cards.is_empty() => card,
                    _ => tr("Not connected"),
                };
                let w = l.ui.p.measure(name, ty::BODY, 600);
                l.select(tr("Card to show"), "", name, w, Menu::Card);
            }
            // One that was chosen may only be asleep.
            l.warn = cfg.bar.gpu == GpuShows::Temperature && card.is_empty() && st.stats.gpus.first().is_some_and(|g| g.celsius.is_none());
            let sub = if l.warn { tr("This card does not tell its temperature") } else { "" };
            l.pick(
                tr("On the graphics card island"),
                sub,
                picks!(cfg.bar.gpu, bar.gpu; tr("Load") => GpuShows::Load, tr("Video memory") => GpuShows::Memory, tr("Temperature") => GpuShows::Temperature),
            );
        }
        if i == Island::Desktops && (now.is_some() || l.find.is_some()) {
            l.pick(tr("On the desktops island"), "", picks!(cfg.bar.desktops, bar.desktops; tr("Dots") => Desks::Dots, tr("Numbers") => Desks::Numbers));
        }
    }
    // On an upright bar there is only room for the compact form.
    if l.find.is_some() || Island::ALL.iter().any(|i| i.meter() && cfg.bar.zone(*i).is_some()) && !cfg.bar.edge.upright() {
        l.pick(
            tr("Meters"),
            tr("Memory, processor and the like"),
            picks!(cfg.bar.meters, bar.meters; tr("Full") => Meters::Full, tr("Compact") => Meters::Compact, tr("Only the number") => Meters::Number),
        );
    }
    if l.find.is_some() || [Island::Cpu, Island::Gpu, Island::Disk].iter().any(|i| cfg.bar.zone(*i).is_some()) {
        l.toggle(tr("Show temperatures"), tr("On the bar and in the Disks panel"), cfg.bar.temperatures, |c| c.bar.temperatures ^= true);
    }
    if l.find.is_some() || st.helper.installed || cfg.bar.zone(Island::Cpu).is_some() {
        processor_heat(l);
    }
    l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
    l.toggle(tr("An arrow for the other tray icons"), tr("Opens them next to the bar instead of in quick settings"), cfg.bar.tray_arrow, |c| {
        c.bar.tray_arrow ^= true;
        c.bar.place_tray();
    });
    if l.find.is_some() || cfg.bar.zone(Island::Batteries).is_some() || cfg.status.devices || cfg.pc_alerts.batteries {
        device_batteries(l);
    }
    if l.find.is_some() || cfg.prays() {
        prayer_times(l);
    }
}

fn prayer_times(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg.prayers;
    l.section(tr("Prayer times"));
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    l.button(tr("Town"), town, tr("Choose"), Act::Open(What::Settings(Page::Feeds)));
    let widest = Method::ALL.iter().map(|m| l.ui.p.measure(&prayers::method_name(*m), ty::BODY, 600)).fold(0.0, f32::max);
    let by = if cfg.method == Method::Auto { prayers::method_name(st.method()) } else { String::new() };
    l.select(tr("Calculation method"), &by, &prayers::method_name(cfg.method), widest, Menu::Method);
    l.pick(tr("Asr"), "", picks!(cfg.hanafi, prayers.hanafi; tr("Standard") => false, tr("Hanafi") => true));
    l.pick(tr("Remind before prayers"), tr("Minutes"), picks!(cfg.remind_minutes, prayers.remind_minutes; tr("Off") => -1, "0" => 0, "5" => 5, "10" => 10, "15" => 15, "30" => 30));
    l.toggle(tr("Pause and go quiet at prayer time"), tr("Pauses what plays and holds the bar's notifications for 20 minutes"), cfg.hush, |c| c.prayers.hush ^= true);
    l.note(tr("If the times of your mosque differ, add or take away minutes here."));
    for (n, p) in Prayer::FIVE.into_iter().enumerate() {
        let by = cfg.adjust[n];
        let label = if by == 0 { "0".into() } else { smooth_core::i18n::together(format!("{by:+} {}", tr("min"))) };
        l.amount(tr(p.name()), &label, (by as f32 / Prayers::ADJUST_MAX as f32 + 1.0) / 2.0, Slide::Prayer(n));
    }
}

fn status(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let symbol = |l: &mut List, name: &str, s: Symbol| {
        let on = cfg.status.shows(s);
        l.switch(name, "", on, Act::Set(Rc::new(move |c| c.status.show(s, !on))));
    };
    let clock = cfg.status.shows(Symbol::Clock);
    // The island at the top tells the time its own way: these would change nothing.
    let isle = cfg.bar.floats_home();
    if !isle {
        symbol(l, tr("Clock"), Symbol::Clock);
    }
    if l.find.is_some() || clock || isle {
        l.toggle(tr("Show seconds"), "", cfg.status.seconds, |c| c.status.seconds ^= true);
    }
    if !isle {
        let widest = DateShows::ALL.iter().map(|d| l.ui.p.measure(&date_name(st, *d), ty::BODY, 600)).fold(0.0, f32::max);
        l.select(tr("Date"), "", &date_name(st, cfg.status.date), widest, Menu::Date);
        if l.find.is_some() || clock && cfg.status.date != DateShows::Off {
            l.toggle(tr("Date below the time"), "", cfg.status.two_lines, |c| c.status.two_lines ^= true);
        }
        l.pick(tr("A click on the clock opens"), "", picks!(cfg.status.calendar, status.calendar; tr("Home") => false, tr("Calendar") => true));
    }
    l.section(tr("On the bar"));
    if l.find.is_some() || cfg.weather.at().is_some() {
        symbol(l, tr("Weather"), Symbol::Weather);
    }
    symbol(l, tr("Network"), Symbol::Network);
    symbol(l, tr("Sound"), Symbol::Sound);
    if st.battery.is_some() {
        symbol(l, tr("Battery"), Symbol::Battery);
        if l.find.is_some() || cfg.status.shows(Symbol::Battery) {
            l.pick(
                tr("Battery percentage"),
                &tr("Low is {} or less").replace("{}", &percent(Status::LOW)),
                picks!(cfg.status.battery_percent, status.battery_percent; tr("Always") => Percentage::Always, tr("When low") => Percentage::Low, tr("Never") => Percentage::Never),
            );
        }
    }
    if st.net.bluetooth.is_some() {
        l.toggle(tr("Batteries of devices"), tr("A small ring for each wireless device"), cfg.status.devices, |c| c.status.devices ^= true);
    }
    if !super::bar::opens_quick(st) {
        l.note(tr("Right-click the bar to open the quick settings."));
    }
    symbol(l, tr("Microphone in use"), Symbol::Microphone);
    symbol(l, tr("Camera in use"), Symbol::Camera);
    l.pick(
        tr("Keyboard language"),
        tr("Automatic: when there is more than one"),
        picks!(cfg.status.keyboard, status.keyboard; tr("Automatic") => Shows::Auto, tr("Always") => Shows::Always, tr("Never") => Shows::Never),
    );
    if l.find.is_some() || cfg.status.keyboard != Shows::Never {
        l.toggle(tr("Name it in the pill"), tr("For a moment, when the language changes"), cfg.status.keyboard_pill, |c| c.status.keyboard_pill ^= true);
    }
}

fn pill(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let rests = at_rest();
    let widest = rests.iter().map(|r| l.ui.p.measure(r.1, ty::BODY, 600)).fold(0.0, f32::max);
    let label = rests.iter().find(|r| r.0 == cfg.pill.at_rest).map_or("", |r| r.1);
    let about = if cfg.pill.at_rest == AtRest::Nothing { tr("It comes back for music, timers and notifications") } else { tr("What it shows while nothing is going on") };
    l.select(tr("The pill at rest"), about, label, widest, Menu::AtRest);
    match cfg.pill.at_rest {
        _ if cfg.pill.at_rest == AtRest::Words || l.find.is_some() => l.field(tr("Your own words"), tr("Without any, it greets you"), Field::Words, &super::bar::greeting(st)),
        AtRest::Prayers if cfg.weather.town.is_none() => l.button(tr("Town"), "", tr("Choose"), Act::Open(What::Settings(Page::Feeds))),
        AtRest::Weather if cfg.weather.town.is_some() && cfg.weather.at().is_none() => weather_switch(l),
        AtRest::Weather if cfg.weather.town.is_none() => l.button(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), tr("Choose"), Act::Open(What::Settings(Page::Feeds))),
        _ => {}
    }
    if l.find.is_none() {
        l.end_group();
    }
    l.toggle(tr("Music"), tr("What plays is listed below, so that you can leave it out"), cfg.pill.music, |c| c.pill.music ^= true);
    if l.find.is_some() || cfg.pill.music {
        let mut all: Vec<&String> = cfg.pill.quiet.iter().chain(st.players.iter().map(|p| &p.app)).collect();
        all.sort();
        all.dedup();
        for app in all {
            let (on, app) = (!cfg.pill.quiet.contains(app), app.clone());
            let title = tr("Music from {}").replace("{}", &super::home::player_name(st, &app));
            l.switch(&title, "", on, Act::Set(Rc::new(move |c| if on { c.pill.quiet.push(app.clone()) } else { c.pill.quiet.retain(|q| *q != app) })));
        }
        l.toggle(tr("Show new songs in the pill"), tr("For a moment, also while it shows something else"), cfg.home.new_songs, |c| c.home.new_songs ^= true);
        if !cfg.bar.floats_home() {
            l.toggle(tr("Keys for the music"), tr("Previous, pause and next while you point at the pill"), cfg.pill.keys, |c| c.pill.keys ^= true);
        }
        l.toggle(tr("How far the song is"), tr("A thin line at the bottom of the pill"), cfg.pill.progress, |c| c.pill.progress ^= true);
        l.toggle(tr("The player on its own"), tr("A click on the music opens only the player instead of all of Home"), cfg.pill.player, |c| c.pill.player ^= true);
        l.toggle(tr("Lyrics"), tr("Title and artist of what plays go to lrclib.net"), cfg.pill.lyrics, |c| c.pill.lyrics ^= true);
    }
    if l.find.is_none() {
        l.end_group();
    }
    if st.bright.is_some() {
        l.toggle(tr("Brightness"), tr("The pill shows it instead of the Windows bubble"), cfg.pill.brightness, |c| c.pill.brightness ^= true);
    }
    l.toggle(tr("Small changes"), tr("Caps Lock, Num Lock and another sound output show for a moment"), cfg.pill.changes, |c| c.pill.changes ^= true);
}

fn apps(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("On the bar"));
    l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
    l.pick(tr("Several windows of an app"), "", picks!(cfg.bar.several, bar.several; tr("Next one") => Several::Next, tr("Show all") => Several::Show, tr("An icon each") => Several::Apart));
    if l.find.is_some() || cfg.bar.several == Several::Apart && !cfg.bar.edge.upright() {
        l.toggle(tr("Titles next to the icons"), tr("While there is room for them"), cfg.bar.titles, |c| c.bar.titles ^= true);
    }
    l.pick(tr("Scrolling over an app"), "", picks!(cfg.bar.wheel, bar.wheel; tr("Off") => Wheel::Nothing, tr("Its windows") => Wheel::Windows, tr("Volume") => Wheel::Volume));
    let n = cfg.bar.recent;
    l.amount(tr("Recently used apps"), &n.to_string(), n as f32 / Bar::RECENT_MAX as f32, Slide::Recent);
    l.toggle(tr("Recycle Bin"), tr("Behind the apps, to drop files on"), cfg.bar.recycle_bin, |c| c.bar.recycle_bin ^= true);
    l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
    l.toggle(tr("What apps offer in their menu"), tr("Recent folders and the like, on a right click"), cfg.bar.jumps, |c| c.bar.jumps ^= true);
    l.toggle(tr("Show badges on apps"), tr("Such as unread messages, or how far a copy is"), cfg.bar.badges, |c| c.bar.badges ^= true);
    if l.find.is_some() || cfg.bar.several != Several::Apart {
        let which = picks!(cfg.bar.previews, bar.previews; tr("Always") => Previews::Always, tr("Several windows") => Previews::Several, tr("Off") => Previews::Never);
        l.pick(tr("Window previews"), tr("While pointing at an app"), which);
    }
    l.toggle(tr("Peek at windows"), tr("Shows a window while pointing at its preview, and the desktop at its button"), cfg.bar.peek, |c| c.bar.peek ^= true);
    for id in &cfg.bar.hidden_apps {
        let k = id.clone();
        l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
    }
    l.section(tr("Icons of the apps"));
    let size = cfg.bar.icon_size;
    l.amount(tr("App icon size"), &format!("{} px", size as u32), (size - Bar::ICON_SIZE_MIN) / (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN), Slide::IconSize);
    l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
    if l.find.is_some() || cfg.bar.magnify {
        let v = (cfg.bar.growth - Bar::GROWTH_MIN) / (Bar::GROWTH_MAX - Bar::GROWTH_MIN);
        l.amount(tr("How much they grow"), &smooth_core::i18n::percent((cfg.bar.growth * 100.0).round() as u8), v, Slide::Growth);
    }
    if l.find.is_some() || cfg.look.style == MotionStyle::Springy {
        l.toggle(tr("Let icons hop"), tr("On a click, while an app starts and when it wants attention"), cfg.bar.hop, |c| c.bar.hop ^= true);
    }
    l.toggle(tr("Round off square icons"), "", cfg.bar.round_icons, |c| c.bar.round_icons ^= true);
    l.pick(tr("Marks under open apps"), "", picks!(cfg.bar.marks, bar.marks; tr("Dots") => Marks::Dots, tr("Lines") => Marks::Lines, tr("Off") => Marks::None));
    switcher(l);
    // Those that were chosen stay in the list while they are closed, or they could not be switched off.
    let closed = cfg.bar.always_show.iter().filter(|id| !st.left_out.iter().any(|a| a.0 == **id)).map(|id| (id, None));
    let apps: Vec<_> = st.left_out.iter().map(|(id, why)| (id, Some(*why))).chain(closed).collect();
    if !apps.is_empty() {
        l.section(tr("Always show"));
        l.note(tr("Windows of these apps stay out of the bar and Alt+Tab, as in Windows. Switch on the ones you miss."));
    }
    for (id, why) in apps {
        let (k, on) = (id.clone(), cfg.bar.always_show.contains(id));
        let sub = match why {
            Some(Aside::Asked) => tr("Asks to be left out"),
            Some(Aside::ClickThrough) => tr("Lets clicks through"),
            None => "",
        };
        l.switch(&st.app_name(id), sub, on, Act::Set(Rc::new(move |c| if on { c.bar.always_show.retain(|x| *x != k) } else { c.bar.always_show.push(k.clone()) })));
    }
}

fn switcher(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    if !cfg.general.alt_tab && l.find.is_none() {
        return;
    }
    l.section("Alt+Tab");
    l.pick(tr("Place on the screen"), "", picks!(cfg.switcher.place, switcher.place; tr("Middle") => SwitcherAt::Middle, tr("At the bar") => SwitcherAt::Bar));
    l.toggle(tr("Only windows of this screen"), tr("The one the pointer is on"), cfg.switcher.this_screen, |c| c.switcher.this_screen ^= true);
    l.toggle(tr("Choose only by click"), tr("Pointing at a window does not select it"), cfg.switcher.by_click, |c| c.switcher.by_click ^= true);
}

fn home(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("What the pill opens"));
    l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
    l.toggle(tr("Playlists"), tr("Your playlists in Spotify"), cfg.home.playlists, |c| c.home.playlists ^= true);
    if l.find.is_some() || cfg.home.playlists {
        l.pick(tr("Order"), "", &super::playlists::choices(st));
    }
    l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
    l.toggle(tr("Stash"), if cfg.feeds.clipboard { tr("Remembers what you copied") } else { tr("Needs “Remember what I copy”, under Privacy") }, cfg.home.stash, |c| c.home.stash ^= true);
    l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
    l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
    l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
    l.section(tr("Timer and focus"));
    l.toggle(tr("Ring when the time is up"), "", cfg.home.ring, |c| c.home.ring ^= true);
    l.pick(tr("Quick timers"), tr("Minutes"), picks!(cfg.home.timers, home.timers; "3 · 10" => [3, 10], "5 · 15" => [5, 15], "10 · 30" => [10, 30], "20 · 60" => [20, 60]));
    l.pick(tr("Focus"), tr("Minutes"), picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
    l.pick(tr("Break after focus"), tr("Starts by itself"), picks!(cfg.home.break_minutes, home.break_minutes; tr("Off") => 0, "5" => 5, "10" => 10, "15" => 15));
    l.section(tr("Calendar"));
    l.pick(tr("Remind before events"), tr("Minutes"), picks!(cfg.home.remind_minutes, home.remind_minutes; tr("Off") => 0, "5" => 5, "10" => 10, "15" => 15, "30" => 30, "60" => 60));
}

fn quick(l: &mut List) {
    let st = l.ui.st;
    let there = |t: &Tile, wide| t.wide() == wide && super::quick::useful(st, *t);
    for (wide, title) in [(true, tr("Wide tiles")), (false, tr("Small tiles"))] {
        l.section(title);
        let shown: Vec<Tile> = st.cfg.quick.tiles.iter().copied().filter(|t| there(t, wide)).collect();
        for (i, t) in shown.iter().enumerate() {
            tile(l, *t, Some((i > 0, i + 1 < shown.len())));
        }
        for t in Tile::ALL.iter().filter(|t| there(t, wide) && !shown.contains(t)) {
            tile(l, *t, None);
        }
    }
    l.toggle(tr("Sticks and disks to eject"), tr("A line for each one, only while it is plugged in"), st.cfg.quick.drives, |c| c.quick.drives ^= true);
    l.section(tr("Sliders"));
    l.toggle(tr("Show percentages"), "", st.cfg.quick.percent, |c| c.quick.percent ^= true);
    l.toggle(tr("One brightness slider for all screens"), "", st.cfg.quick.all_screens, |c| c.quick.all_screens ^= true);
    l.toggle(tr("Sound after changing the volume"), "", st.cfg.quick.chime, |c| c.quick.chime ^= true);
}

/// `places`: whether there is another one before and after it, if it is shown.
fn tile(l: &mut List, t: Tile, places: Option<(bool, bool)>) {
    let name = super::quick::tile(t).1;
    let detail = if t == Tile::DarkMode { tr("Of Windows and the apps") } else { "" };
    let Some(r) = l.card(name, detail, 120.0, &[]) else { return };
    l.ui.toggle(r, ROW_PAD, ROW_RADIUS, places.is_some(), name, Act::Set(Rc::new(move |c| c.quick.toggle(t))));
    let Some((before, after)) = places else { return };
    let mut a = rect(r.right() - ROW_PAD - 122.0, r.cy() - 16.0, 68.0, 32.0);
    for (there, back, glyph, label) in [(before, true, g::UP, tr("Move up")), (after, false, g::DOWN, tr("Move down"))] {
        let b = a.cut_left(34.0).center(32.0, 32.0);
        if there {
            l.ui.icon_button(b, glyph, label, Act::Set(Rc::new(move |c| c.quick.step(t, back)))).detail = name.into();
        }
    }
}

fn search(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Search"));
    let name = Engine::KNOWN.iter().find(|k| k.0 == cfg.search.engine).map_or(tr("Another one"), |k| k.1);
    let widest = Engine::KNOWN.iter().map(|k| k.1).chain([tr("Another one")]).map(|n| l.ui.p.measure(n, ty::BODY, 600)).fold(0.0, f32::max);
    l.select(tr("Search the web with"), "", name, widest, Menu::Engine);
    if l.find.is_some() || cfg.search.engine == Engine::Own {
        let fits = cfg.search.own.is_empty() || site(&cfg.search.own).is_some();
        l.field(tr("Address of the search"), if fits { tr("With %s where your words go") } else { tr("This is not an address with %s in it") }, Field::Engine, "https://example.com/?q=%s");
    }
    l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
    if l.find.is_some() || cfg.search.files {
        l.toggle("Everything", tr("While that program is running, it finds the files, on all disks"), cfg.search.everything, |c| c.search.everything ^= true);
    }
    l.section(tr("Start"));
    let look = |to: StartButton| Act::Set(Rc::new(move |c: &mut Config| c.bar.start_button = to));
    let now = cfg.bar.start_button;
    let mut buttons = vec![
        (smooth_core::APP.to_string(), now == StartButton::VF9Bar, look(StartButton::VF9Bar)),
        (tr("Squares").into(), now == StartButton::Squares, look(StartButton::Squares)),
        // Choosing it again is the way to another one.
        (tr("Picture…").into(), now == StartButton::Picture, Act::ChooseIcon(super::bar::START.into())),
    ];
    if cfg.general.win_key {
        buttons.push((tr("No button").into(), now == StartButton::Hidden, look(StartButton::Hidden)));
    }
    l.choose(tr("Start button"), if now == StartButton::Hidden && cfg.general.win_key { tr("The Windows key still opens Start") } else { "" }, &buttons);
    l.toggle(tr("Use the Start menu of Windows"), if cfg.general.search_key { tr("Win+S still opens this one") } else { "" }, cfg.search.windows_start, |c| c.search.windows_start ^= true);
    // Floating panels are at their buttons, and so is Start then.
    let places = [(tr("At the pill"), StartAt::Pill), (tr("In the middle"), StartAt::Middle), (tr("At its button"), StartAt::Button)];
    let places = &places[cfg.bar.floats() as usize..];
    let now = places.iter().map(|p| p.1).find(|p| *p == cfg.search.start_at).unwrap_or(StartAt::Button);
    let put = |to: StartAt| -> Change { Rc::new(move |c: &mut Config| c.search.start_at = to) };
    l.pick(tr("Where Start opens"), "", &places.iter().map(|(name, to)| (*name, now == *to, put(*to))).collect::<Vec<_>>());
    l.pick(tr("Size of Start"), "", picks!(cfg.search.start_size, search.start_size; tr("Small") => StartSize::Small, tr("Normal") => StartSize::Normal, tr("Large") => StartSize::Large));
    l.toggle(tr("Show pinned apps"), "", cfg.search.pinned, |c| c.search.pinned ^= true);
    if l.find.is_some() || cfg.search.pinned {
        l.button(tr("Pins of the Windows menu"), tr("Adds them to those here, once. What is in a folder comes as single apps"), tr("Take over"), Act::TakePins);
    }
    l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
    l.toggle(tr("Folders beside the power button"), tr("Documents, downloads and pictures"), cfg.search.places, |c| c.search.places ^= true);
    l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
    if l.find.is_some() || cfg.search.all_apps {
        l.pick(tr("Arrange all apps"), "", picks!(cfg.search.apps_as, search.apps_as; tr("Grid") => AppsAs::Grid, tr("List") => AppsAs::List));
        if l.find.is_some() || cfg.search.apps_as == AppsAs::List {
            l.toggle(tr("Folders of the Windows menu"), tr("Apps that Windows keeps together stay together"), cfg.search.folders, |c| c.search.folders ^= true);
        }
        for id in &cfg.search.hidden {
            let k = id.clone();
            l.button(&st.app_name(id), tr("Hidden from Start"), tr("Show again"), Act::Set(Rc::new(move |c| c.search.hidden.retain(|x| *x != k))));
        }
    }
    l.section(tr("Good to know"));
    l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
}

fn alerts(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Notifications"));
    l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.toggle_do_not_disturb());
    l.toggle(tr("Quiet while the screen is shared"), tr("Or recorded, or shown the same by a projector"), cfg.alerts.quiet_shared, |c| c.alerts.quiet_shared ^= true);
    let places = [(tr("Off"), None), (tr("Pill"), Some(Corner::Off)), ("↖", Some(Corner::TopLeft)), ("↗", Some(Corner::TopRight)), ("↙", Some(Corner::BottomLeft)), ("↘", Some(Corner::BottomRight))];
    let place = cfg.alerts.in_pill.then_some(cfg.alerts.card);
    let set = |p: Option<Corner>| Rc::new(move |c: &mut Config| (c.alerts.in_pill, c.alerts.card) = (p.is_some(), p.unwrap_or(Corner::Off))) as Change;
    l.pick(tr("Show new ones"), tr("In the pill or in a corner of the screen"), &places.map(|(name, p)| (name, p == place, set(p))));
    if l.find.is_some() || cfg.bar.selection != Screens::Main {
        l.pick(tr("On which screen"), "", picks!(cfg.alerts.screen, alerts.screen; tr("All screens") => TellOn::All, tr("Main screen") => TellOn::Main, tr("The one in use") => TellOn::Used));
    }
    l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
    l.toggle(tr("Over full screen"), tr("New ones and login codes also show over a video or a game"), cfg.alerts.over_full, |c| c.alerts.over_full ^= true);
    l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
    l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
    l.toggle(tr("Downloads"), tr("A file waits in the pill once it is complete, to be opened or dragged away"), cfg.alerts.downloads, |c| c.alerts.downloads ^= true);
    l.section("T3 Code");
    l.pick(
        tr("Agents"),
        if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
        picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
    );
    if l.find.is_some() || st.found.copilot || cfg.alerts.copilot != Agents::Off {
        l.section("GitHub Copilot");
        l.pick(
            tr("Agents"),
            tr("The pill tells, a click opens its window"),
            picks!(cfg.alerts.copilot, alerts.copilot; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
        );
    }
    if l.find.is_some() || st.found.opencode || cfg.alerts.opencode != Agents::Off {
        l.section("OpenCode");
        l.pick(
            tr("Agents"),
            tr("Cannot tell when it asks for permission"),
            picks!(cfg.alerts.opencode, alerts.opencode; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
        );
    }
    l.section(tr("From other programs"));
    for id in &cfg.alerts.muted {
        let k = id.clone();
        l.button(&st.app_name(id), tr("New ones wait quietly in the home panel"), tr("Remove"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
    }
    for id in &cfg.alerts.no_flash {
        let k = id.clone();
        l.button(&st.app_name(id), tr("Ignore when it flashes"), tr("Remove"), Act::Set(Rc::new(move |c| c.alerts.no_flash.retain(|x| *x != k))));
    }
    if st.notes_denied {
        l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
    }
    if l.find.is_some() || cfg.alerts.in_pill {
        l.toggle(tr("Hide the banners of Windows"), tr("Except for calls, alarms and reminders, which have buttons"), cfg.alerts.only_ours, |c| c.alerts.only_ours ^= true);
        l.toggle(tr("When a window or a tray icon flashes"), tr("Some messengers do nothing else when somebody writes"), cfg.alerts.flashing, |c| c.alerts.flashing ^= true);
    }
    l.section(tr("PC alerts"));
    l.toggle(tr("Disk health and heat"), tr("When a disk reports a problem or gets too hot"), cfg.pc_alerts.drives, |c| c.pc_alerts.drives ^= true);
    l.toggle(tr("Little free space"), tr("When the disk with Windows is almost full"), cfg.pc_alerts.space, |c| c.pc_alerts.space ^= true);
    l.toggle(tr("Refresh rate"), tr("When a screen can do more than it does"), cfg.pc_alerts.refresh_rate, |c| c.pc_alerts.refresh_rate ^= true);
    l.toggle(tr("Memory speed"), tr("When the memory can run faster"), cfg.pc_alerts.memory, |c| c.pc_alerts.memory ^= true);
    l.toggle(tr("Blue screens"), tr("When Windows has crashed in the last 30 days"), cfg.pc_alerts.blue_screens, |c| c.pc_alerts.blue_screens ^= true);
    l.toggle(tr("Waiting for a restart"), tr("When Windows has waited for one for over a day"), cfg.pc_alerts.restart, |c| c.pc_alerts.restart ^= true);
    l.toggle(tr("Low battery"), tr("When a wireless device needs charging"), cfg.pc_alerts.batteries, |c| c.pc_alerts.batteries ^= true);
}

fn keys(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Taken over from Windows"));
    l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S, Win+X"), cfg.general.win_key, |c| c.general.win_key ^= true);
    l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del or Ctrl+W closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
    if l.find.is_some() || cfg.general.alt_tab {
        l.toggle(tr("Alt and the key above Tab"), tr("Goes through the windows of the app in front"), cfg.switcher.same_app, |c| c.switcher.same_app ^= true);
    }
    l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
    l.toggle("Win+V", if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") }, cfg.general.clips_key, |c| {
        c.general.clips_key ^= true
    });
    if l.find.is_some() || cfg.general.win_key {
        l.toggle("Win+S", tr("Opens this search. Switched off, that of Windows"), cfg.general.search_key, |c| c.general.search_key ^= true);
    }
    l.section(tr("All shortcuts"));
    for (k, t) in [
        ("Win", tr("Start and search")),
        ("Win + 1…9", tr("Open or switch to an app on the bar")),
        ("Win + Shift + 1…9", tr("New window of that app")),
        ("Win + A", tr("Quick settings")),
        ("Win + X", tr("System tools")),
        ("Win + N", tr("Notifications")),
        ("Win + B", tr("Apps in the background")),
        ("Win + V", tr("What you copied")),
        ("Win + Ctrl + V", tr("Sound")),
        ("Alt + Tab", tr("Switch windows")),
        ("Ctrl + ↵", tr("Open a result as administrator")),
        ("Esc", tr("Close")),
    ] {
        if let Some(q) = l.control(t, "", 190.0, &[k]) {
            let w = l.ui.p.measure(k, ty::SMALL, 600) + 20.0;
            let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
            l.ui.plate(r, 8.0, l.ui.c.track);
            l.ui.center(k, r, ty::SMALL, 600, l.ui.c.dim);
        }
    }
    l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
}

/// How it went when a program was asked for its limits.
fn asked(st: &State, who: Service) -> String {
    match st.ai.readings.get(&who).and_then(|r| r.trouble) {
        Some(Trouble::SignedOut) => tr("Not signed in. Sign in with its own tool"),
        None => tr("Starts it for a moment now and then. That costs nothing from the limit"),
        Some(Trouble::Missing) if who == Service::Claude => tr("Claude Code was not found on this computer"),
        Some(Trouble::Missing) if who == Service::Antigravity => tr("Not on this PC"),
        Some(Trouble::Missing) => tr("Codex was not found on this computer"),
        Some(Trouble::Old) => tr("Your Claude Code is too old for this. Please update it"),
        Some(Trouble::Unreadable) => return tr("{} did not answer. VF9 Bar will try again").replace("{}", if who == Service::Claude { "Claude Code" } else { who.name() }),
        Some(Trouble::Nothing) => tr("It named no limits. Is it up to date and signed in with a plan?"),
        Some(Trouble::Spent) => tr("Stopped until VF9 Bar restarts, as asking was not free"),
    }
    .into()
}
fn ai(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Where the numbers come from"));
    let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
        (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
        (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
        (false, _, true) => (Claude::Off, tr("Nothing is read")),
        // It is asked instead of connected.
        (true, ..) if cfg.ai.ask_claude => (Claude::Code, tr("Reads your limits from Claude Code, never your account")),
        _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
    };
    let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
    ways.retain(|w| w.1 != Claude::App || st.found.claude);
    l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
    l.toggle(Service::Codex.name(), tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| {
        c.ai.codex ^= true;
        c.ai.ask_codex &= c.ai.codex;
    });
    l.toggle("Antigravity", &asked(st, Service::Antigravity), cfg.ai.antigravity, |c| c.ai.antigravity ^= true);
    if l.find.is_some() || cfg.ai.antigravity {
        l.field(tr("Your Antigravity plan"), tr("Its tool does not say which one it is"), Field::AntigravityPlan, "Pro");
    }
    if !st.ai.accounts.is_empty() {
        l.section(tr("Accounts"));
        for (p, seat) in st.ai.accounts.iter().zip(seats(&cfg.ai, &st.ai.accounts)) {
            let left = match &p.shown(&cfg.ai, utc(st))[..] {
                [] => p.balance.as_ref().map_or(String::new(), |b| tr("{} left").replace("{}", &b.text())),
                [w] => limit(&cfg.ai, w.used),
                all => all.iter().map(|w| super::bar::percent(cfg.ai.shown(w.used / 100.0))).collect::<Vec<_>>().join(" · "),
            };
            let sub = [&p.maker, &left].into_iter().filter(|s| !s.is_empty() && **s != p.name).cloned().collect::<Vec<_>>().join(smooth_core::i18n::comma());
            let to = |s: Showing| -> Change {
                let id = p.id.clone();
                Rc::new(move |c: &mut Config| {
                    c.ai.accounts.insert(id.clone(), s);
                })
            };
            l.pick(&p.name, &sub, &[(tr("On the bar"), Showing::Bar), (tr("In the panel"), Showing::Panel), (tr("Hidden"), Showing::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
        }
    }
    l.section(tr("On the bar"));
    let all = details();
    let widest = all.iter().map(|d| l.ui.p.measure(d.1, ty::BODY, 600)).fold(0.0, f32::max);
    let label = all.iter().find(|d| d.0 == cfg.ai.detail).map_or("", |d| d.1);
    l.select(tr("How much to show"), tr("A click always shows everything"), label, widest, Menu::Limits);
    l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
    l.toggle(tr("Session and week together"), tr("Each account has a ring of its own, the session around the week"), cfg.ai.both, |c| c.ai.both ^= true);
    if l.find.is_some() || !cfg.ai.both {
        l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
    }
    l.toggle(tr("Accounts of one service together"), tr("In short lines, for those who have many"), cfg.ai.grouped, |c| c.ai.grouped ^= true);
    warming(l);
    l.section(tr("Notifications"));
    l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
    l.section(tr("More sources"));
    l.toggle(tr("Ask Claude Code for its limits"), &asked(st, Service::Claude), cfg.ai.claude && cfg.ai.ask_claude, |c| {
        c.ai.ask_claude = !(c.ai.claude && c.ai.ask_claude);
        c.ai.claude |= c.ai.ask_claude;
    });
    l.toggle(tr("Ask Codex for its limits"), &asked(st, Service::Codex), cfg.ai.codex && cfg.ai.ask_codex, |c| {
        c.ai.ask_codex = !(c.ai.codex && c.ai.ask_codex);
        c.ai.codex |= c.ai.ask_codex;
    });
    match st.found.t3 {
        Some(n) => {
            let sub = if cfg.ai.t3 { format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits")) } else { tr("Nothing is read").into() };
            l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
        }
        None => {
            l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
        }
    }
    {
        let sub = match st.found.orca {
            Some(n) if cfg.ai.orca => format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits")),
            _ => tr("Nothing is read").into(),
        };
        l.toggle("Orca", &sub, cfg.ai.orca, |c| c.ai.orca ^= true);
    }
    for (i, s) in cfg.ai.sources.iter().enumerate() {
        let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
        let sub = match st.found.own.get(i) {
            Some(0) => tr("No limits in there").to_string(),
            Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
            None => String::new(),
        };
        let gone = s.clone();
        l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
    }
    l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
    l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
}

pub fn warm_words(c: &Ai) -> (String, String) {
    let times: Vec<String> = c.warm_times.iter().map(|t| warmup::written(*t)).collect();
    (format!("{}-{}", warmup::written(c.warm_from), warmup::written(c.warm_to)), times.join(", "))
}

fn warming(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg.ai;
    l.section(tr("Warm-up: start the 5 hours early"));
    let mut found = false;
    for (id, s) in warmup::ACCOUNTS {
        let Some(p) = st.ai.plan(id).filter(|_| cfg.asks(s)) else { continue };
        found = true;
        if warmup::session(p).is_none() {
            l.row(&p.name, tr("This plan has no 5-hour limit"), 0.0);
            continue;
        }
        let to = |w: Warm| -> Change {
            Rc::new(move |c: &mut Config| {
                c.ai.warm.insert(id.into(), w);
            })
        };
        let now = cfg.warm(id);
        // The models of other makers have little to spare.
        let sub = if id == smooth_core::usage::OTHERS { tr("About 1% of its week each time") } else { "" };
        l.pick(&p.name, sub, &[(tr("Off"), Warm::Off), (tr("By hand"), Warm::ByHand), (tr("After reset"), Warm::AfterReset), (tr("Set times"), Warm::AtTimes)].map(|(n, w)| (n, now == w, to(w))));
    }
    if !found {
        let hint = tr("Your accounts show up here once their limits are read.");
        if l.find.is_none() {
            l.note(hint);
        } else {
            // A search for warm-up must find the section even before the first reading.
            l.row(tr("Warm-up: start the 5 hours early"), hint, 0.0);
        }
    }
    let any = |w: Warm| cfg.warm.values().any(|x| *x == w);
    if l.find.is_some() || any(Warm::AfterReset) {
        l.field(tr("Between"), tr("After a reset, only in these hours"), Field::WarmHours, "8:00-24:00");
    }
    if l.find.is_some() || any(Warm::AtTimes) {
        l.field(tr("Set times"), tr("Up to 4. Skipped when the PC is off or asleep"), Field::WarmTimes, "8:00, 13:30");
    }
    l.note(tr("Sends one short message to start the 5 hours. Uses a little of your weekly limit."));
}
fn weather_switch(l: &mut List) {
    let on = l.ui.st.cfg.weather.show != Forecast::Off;
    l.toggle(tr("Weather"), "Open-Meteo", on, |c| c.weather.show = if c.weather.show == Forecast::Off { Forecast::On } else { Forecast::Off });
}
fn feeds(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Weather"));
    match &cfg.weather.town {
        Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
        None => {
            let sub = if cfg.prays() { "" } else { tr("Weather comes from Open-Meteo once you choose one") };
            l.field(tr("Town"), sub, Field::Town, tr("Search for a town"));
            for t in st.towns.iter().take(6) {
                l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
            }
            if st.towns.is_empty() {
                l.button(tr("Where I am"), tr("Asks Windows once, to about a kilometre"), tr("Choose"), Act::Here);
            }
        }
    }
    // Whoever only wants the weather has no other use for a town, and can remove it.
    if l.find.is_some() || cfg.weather.town.is_some() && (cfg.prays() || cfg.weather.at().is_none()) {
        weather_switch(l);
    }
    l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; tr("Automatic") => Units::Auto, "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
    if l.find.is_some() || cfg.weather.at().is_some() {
        l.toggle(tr("Air quality"), tr("With °C by the European index, with °F by the American one"), cfg.weather.air, |c| c.weather.air ^= true);
    }
    l.section(tr("Calendars"));
    for (i, u) in cfg.feeds.calendars.iter().enumerate() {
        l.button(
            &short_url(u),
            tr("Refreshes every half hour"),
            tr("Remove"),
            Act::Set(Rc::new(move |c| {
                if i < c.feeds.calendars.len() {
                    c.feeds.calendars.remove(i);
                }
            })),
        );
    }
    l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://… or C:\\…ics");
    l.note(tr("Holidays come the same way: from the .ics address of a calendar with those of your country."));
    l.section(tr("Accounts"));
    l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
}

fn privacy(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("What stays here"));
    l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
    l.note(tr("Login codes are forgotten when VF9 Bar closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
    l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
    if l.find.is_some() || cfg.feeds.clipboard {
        l.toggle(tr("Leave out keys and tokens"), tr("Text that looks like an access key or a private key is not remembered"), cfg.feeds.skip_secrets, |c| c.feeds.skip_secrets ^= true);
    }
    // Things can also be dragged there while copying is not remembered.
    l.pick(tr("Forget copied things after"), tr("What you keep stays"), picks!(cfg.feeds.forget_days, feeds.forget_days; tr("Never") => 0, tr("1 day") => 1, tr("1 week") => 7, tr("1 month") => 30));
    l.pick(
        tr("How many copied things are remembered"),
        &tr("And up to {} pictures").replace("{}", &Stash::pictures(cfg.feeds.remember).to_string()),
        picks!(cfg.feeds.remember, feeds.remember; "50" => 50, "150" => 150, "500" => 500),
    );
    l.section(tr("What goes online"));
    l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
    l.note(tr("Lyrics come from lrclib.net, also only if you switch them on. It is told the title and the artist of each song, once."));
    l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
    l.button(tr("Settings in a file"), tr("For another PC or to be safe. The addresses of your calendars are in it too"), tr("Save…"), Act::KeepSettings);
    l.button(tr("Settings from a file"), tr("Takes the place of what is set now"), tr("Load…"), Act::LoadSettings);
}

fn about(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(smooth_core::APP);
    let u = &st.update;
    let title = format!("{} {}", tr("Version"), Version::own());
    let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
    match (&u.stage, u.newer()) {
        (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
        (_, Some(r)) => l.button(&title, &tr("VF9 Bar {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
        (Stage::Looking, _) => {
            l.waits = true;
            l.row(&title, "", 0.0);
        }
        (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
        (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
        (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
    }
    l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
    l.note(tr("Free software, GPL 3.0. Based on BirdBar / Smooth by BlackBird, fursonek and contributors. Not affiliated with Microsoft."));
    l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.control(tr("Accent"), tr("Automatic follows the wallpaper"), 350.0, &[tr("As in Windows"), tr("Automatic")]) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#3ea0ff", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf", "#ffffff"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 29.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if *hex == "#ffffff" {
            // It would be lost on light glass.
            l.ui.p.ring(r.cx(), r.cy(), 9.6, 1.0, 1.0, c.faint, c.faint);
        }
        if !letter.is_empty() {
            l.ui.center(letter, r, ty::CAPTION, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

/// Where a calendar comes from, without what is secret in its address.
fn short_url(u: &str) -> String {
    match u.split_once("://") {
        Some((_, rest)) => format!("{}/…", rest.split('/').next().unwrap_or(rest)),
        None => u.rsplit('\\').next().unwrap_or(u).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_finds_choices_and_rows_whose_parent_is_off() {
        use crate::ui::tests::{screen, state, Easel};
        use smooth_core::edit::TextBox;
        let mut st = state();
        st.cfg.home.playlists = false;
        st.cfg.ai.antigravity = false;
        st.cfg.pill.music = false;
        st.cfg.search.all_apps = false;
        st.cfg.general.alt_tab = false;
        let easel = Easel::new();
        let ctx = screen(1080.0);
        for (term, page) in [
            ("Like Spotify", Page::Home),
            ("Your Antigravity plan", Page::Ai),
            ("More sources", Page::Ai),
            ("Warm-up", Page::Ai),
            ("Show temperatures", Page::Islands),
            ("Lyrics", Page::Pill),
            ("Folders of the Windows menu", Page::Search),
            ("Choose only by click", Page::Apps),
            ("Ctrl + ↵", Page::Keys),
            ("Springy", Page::Look),
        ] {
            st.drafts.insert(Field::Find, TextBox::new(term));
            let out = easel.draw(&st, ctx, (W - NAV - 52.0, 1200.0), |ui| body(ui, Page::General));
            assert!(out.spots.iter().any(|s| matches!(s.act, Act::Open(What::Settings(p)) if p == page)), "{term}");
        }
    }

    #[test]
    fn every_setting_is_on_one_page_or_stays_when_all_start_over() {
        // What people have put together themselves, or what is not on a page at all.
        let stays = [
            "general.name",
            "general.welcomed",
            "games.exes",
            "bar.pins",
            "bar.start_pins",
            "bar.hidden_apps",
            "bar.always_show",
            "bar.icons",
            "bar.profiles",
            "bar.tray_pins",
            "bar.tray_order",
            "bar.by_tray",
            "bar.tray_hidden",
            "pill.words",
            "pill.quiet",
            "search.own",
            "search.hidden",
            "alerts.muted",
            "alerts.no_flash",
            "weather.town",
            "feeds.github",
            "feeds.calendars",
            "ai.sources",
            "ai.accounts",
            "look.logo",
            "groups.list",
            "groups.quieted",
        ];
        let on_pages = reset(Page::About).1;
        let mut all: Vec<&str> = on_pages.iter().chain(&stays).copied().collect();
        all.sort();
        assert!(all.windows(2).all(|w| w[0] != w[1]), "twice: {all:?}");
        let first = serde_json::to_value(Config::default()).unwrap();
        for (section, keys) in first.as_object().unwrap() {
            for key in keys.as_object().unwrap().keys() {
                let name = format!("{section}.{key}");
                assert!(all.contains(&name.as_str()), "{name} is on no page, see keys_of");
            }
        }
        // A key that was renamed would not be reset any more.
        for name in on_pages {
            let (section, key) = name.split_once('.').unwrap();
            assert!(!first[section][key].is_null(), "{name}");
        }
    }
}
