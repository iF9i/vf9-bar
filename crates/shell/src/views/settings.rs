//! Settings. Each page is a list of rows; every change applies at once.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{span, tr};
use smooth_core::release::Version;
use smooth_core::usage::{seats, Service, BAR_ACCOUNTS};
use smooth_core::warmup;
use smooth_core::{rect, Rect};
use smooth_platform::sensors::Source;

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
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Feeds => (g::GLOBE, tr("Weather and calendars")),
        Page::Ai => (g::BOLT, tr("AI usage")),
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
    logo(ui.p, c.text, top.cut_left(22.0).center(22.0, 22.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, ty::HEAD, 600, c.text);
    nav.cut_top(4.0);
    ui.field(nav.cut_top(36.0), Field::Settings, tr("Find a setting"), Some(g::SEARCH), ty::BODY);
    nav.cut_top(8.0);
    let finding = !sought(ui.st).is_empty();
    // On a small screen the panel is lower, and the last page has to be reached all the same.
    let row = (nav.h / Page::ALL.len() as f32).min(40.0);
    for x in Page::ALL {
        let r = nav.cut_top(row).inset(0.0, 1.5);
        let on = x == p && !finding;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, round::CONTROL));
        }
        ui.spot(r, name, round::CONTROL, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(if finding { tr("Found settings") } else { page(p).1 }, head, ty::TITLE, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List::new(ui, rect(0.0, 0.0, a.w, 1e5), true);
        l.fill(p);
        l.end_group();
        1e5 - l.a.h
    };
    if h == 0.0 {
        return ui.empty(a, g::SEARCH, tr("Nothing matches"), tr("Try another word"));
    }
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    List::paint(ui, a, |l| l.fill(p));
}

/// Welcome shows the same switches without filtering them by a settings search.
pub(super) fn switches<'a>(ui: &mut Ui, a: Rect, rows: impl IntoIterator<Item = (&'a str, &'a str, bool, Act)>) {
    let rows: Vec<_> = rows.into_iter().collect();
    List::paint(ui, a, |l| {
        l.find.clear();
        for (title, sub, on, act) in &rows {
            l.switch(title, sub, *on, act.clone());
        }
    });
}

/// What the search in the settings is for.
pub fn sought(st: &State) -> &str {
    st.draft(Field::Settings).trim()
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// Only rows that mention this are listed, whatever page they are on.
    find: String,
    page: Page,
    /// The heading over the next row.
    under: String,
    /// The heading of the page is there already.
    headed: bool,
    /// Rows that belong together share one card. The one that is being filled, and those before it.
    group: Option<Rect>,
    groups: Vec<Rect>,
    /// What the next row has to say below its title is still on its way.
    waits: bool,
}

pub type Pick<'x> = (&'x str, bool, Change);

impl<'u, 'a, 'p> List<'u, 'a, 'p> {
    fn new(ui: &'u mut Ui<'a, 'p>, a: Rect, dry: bool) -> Self {
        let find = sought(ui.st).to_string();
        List { ui, a, dry, find, page: Page::General, under: String::new(), headed: false, group: None, groups: vec![], waits: false }
    }
    /// The cards lie below their rows, and how tall they are shows only at the end: so everything is laid out once before.
    fn paint(ui: &'u mut Ui<'a, 'p>, a: Rect, rows: impl Fn(&mut Self)) {
        let mut l = List::new(ui, a, true);
        rows(&mut l);
        l.end_group();
        for g in std::mem::take(&mut l.groups) {
            l.ui.p.fill(g, ROW_RADIUS, l.ui.c.card);
        }
        (l.a, l.dry, l.headed) = (a, false, false);
        l.under.clear();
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
            self.groups.push(g);
            self.a.cut_top(GROUP_GAP);
        }
    }
    /// One page, or of all pages what is looked for.
    fn fill(&mut self, p: Page) {
        if self.find.is_empty() {
            return rows(self, p);
        }
        for p in Page::ALL {
            (self.page, self.headed) = (p, false);
            self.under.clear();
            rows(self, p);
        }
    }
    /// Whether a row is wanted; `more` is what else it says. The first of a page brings a heading that leads there.
    fn wanted(&mut self, title: &str, sub: &str, more: &str) -> bool {
        if self.find.is_empty() {
            return true;
        }
        let (gl, name) = page(self.page);
        // Its English is understood in every language.
        let english: Vec<&str> = [title, sub, self.under.as_str(), name].into_iter().filter_map(smooth_core::i18n::source).collect();
        if !smooth_core::search::mentions(&self.find, &format!("{title} {sub} {more} {} {name} {}", self.under, english.join(" "))) {
            return false;
        }
        if !std::mem::replace(&mut self.headed, true) {
            self.end_group();
            let r = self.a.cut_top(28.0);
            if !self.dry {
                let mut q = r.inset(4.0, 0.0);
                let w = self.ui.p.measure(name, ty::SMALL, 600) + 50.0;
                self.ui.spot(rect(r.x, r.y, w, r.h), name, round::SMALL, Act::Open(What::Settings(self.page)));
                self.ui.p.icon(gl, q.cut_left(16.0), 12.0, self.ui.c.dim);
                q.cut_left(8.0);
                self.ui.text(name, rect(q.x, q.y, w - 48.0, q.h), ty::SMALL, 600, self.ui.c.dim);
                self.ui.p.icon(g::RIGHT, rect(q.x + w - 46.0, q.y, 14.0, q.h), 9.0, self.ui.c.faint);
            }
        }
        true
    }
    fn section(&mut self, s: &str) {
        if !self.find.is_empty() {
            self.under = s.into();
            return;
        }
        self.end_group();
        let r = self.a.cut_top(30.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), ty::SMALL, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, "", ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, more: &str, ctl: f32) -> Option<Rect> {
        let waits = std::mem::take(&mut self.waits);
        if !self.wanted(title, sub, more) {
            return None;
        }
        let r = self.place(if sub.is_empty() && !waits { ROW.0 } else { ROW.1 });
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if waits {
            let line = rect(q.x, q.y + 30.0, w, 18.0);
            self.ui.text(title, rect(q.x, q.y + 10.0, w, 20.0), ty::BODY, 400, c.text);
            self.ui.waits(line);
            self.ui.bone(rect(line.x, line.cy() - 4.0, 130.0, 9.0));
        } else if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), ty::BODY, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 10.0, w, 20.0), ty::BODY, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 30.0, w, 18.0), ty::SMALL, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Change::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, "", 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    /// Simple switches, two next to each other. What there is to add shows while one points at it.
    fn grid(&mut self, items: &[(&str, &str, bool, Act)]) {
        if !self.find.is_empty() {
            return items.iter().for_each(|(title, sub, on, act)| self.switch(title, sub, *on, act.clone()));
        }
        for pair in items.chunks(2) {
            let r = self.place(ROW.0);
            if self.dry {
                continue;
            }
            for ((title, sub, on, act), cell) in pair.iter().zip(r.columns(2, 0.0)) {
                let q = cell.inset(ROW_PAD, 0.0);
                self.ui.text(title, rect(q.x, q.y, q.w - 52.0, q.h), ty::BODY, 400, self.ui.c.text);
                self.ui.toggle(cell, ROW_PAD, ROW_RADIUS, *on, title, act.clone());
                if let Some(s) = self.ui.out.spots.last_mut().filter(|_| !sub.is_empty()) {
                    (s.tip, s.detail) = (Some(sub.to_string()), sub.to_string());
                }
            }
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let words: Vec<f32> = items.iter().map(|i| self.ui.p.measure(i.0, ty::SMALL, 600) + 26.0).collect();
        let (even, most) = (words.iter().copied().fold(0.0, f32::max) * items.len() as f32, (self.a.w - 2.0 * ROW_PAD) * 0.62);
        // Even ones look calmer, but not at the cost of the words next to them.
        let beside = self.ui.p.measure(sub, ty::SMALL, 400).max(self.ui.p.measure(title, ty::BODY, 400)) + 16.0;
        let w = if even <= most * 0.8 && even + beside <= self.a.w - 2.0 * ROW_PAD { even } else { words.iter().sum::<f32>().min(most) };
        let choices: Vec<&str> = items.iter().flat_map(|i| std::iter::once(i.0).chain(smooth_core::i18n::source(i.0))).collect();
        let Some(q) = self.card(title, sub, &choices.join(" "), w) else { return };
        let q = q.inset(ROW_PAD, 0.0);
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        self.buttons(title, sub, [(label, act)]);
    }
    fn buttons<const N: usize>(&mut self, title: &str, sub: &str, items: [(&str, Act); N]) {
        let buttons = items.map(|(label, act)| (label, act, self.ui.p.measure(label, ty::BODY, 600) + 32.0));
        let width = buttons.iter().map(|b| b.2 + 6.0).sum::<f32>() - 6.0;
        let Some(q) = self.row(title, sub, width) else { return };
        let mut x = q.right() - width;
        for (label, act, w) in buttons {
            self.ui.button(rect(x, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
            x += w + 6.0;
        }
    }
    fn slider(&mut self, title: &str, sub: &str, slide: Slide, value: f32, label: &str) {
        if let Some(mut q) = self.row(title, sub, 198.0) {
            self.ui.right(label, q.cut_right(58.0), ty::SMALL, 400, self.ui.c.text);
            q.cut_right(8.0);
            self.ui.slider(q.cut_right(132.0).center(132.0, 28.0), value, None, title, slide);
        }
    }
    /// A figure with a button on each side of it.
    fn step(&mut self, title: &str, sub: &str, value: &str, less: Act, more: Act) {
        let Some(q) = self.row(title, sub, 132.0) else { return };
        let at = |x: f32, w: f32| rect(q.right() - 132.0 + x, q.cy() - 16.0, w, 32.0);
        self.ui.button(at(0.0, 36.0), None, "−", Kind::Normal, less).detail = title.into();
        self.ui.center(value, at(36.0, 60.0), ty::BODY, 600, self.ui.c.text);
        self.ui.button(at(96.0, 36.0), None, "+", Kind::Normal, more).detail = title.into();
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, ty::BODY);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    /// The names of seven islands may take more than one line.
    fn joined(&mut self, parts: &[Island]) {
        let title = names(parts);
        let label = tr("Split");
        if !self.wanted(&title, "", label) {
            return;
        }
        let w = self.ui.button_width(None, label) + 6.0;
        let h = self.ui.p.height(&title, ty::BODY, 400, self.a.w - 2.0 * ROW_PAD - w - 14.0);
        let r = self.place((h + 24.0).max(ROW.0));
        if !self.dry {
            let mut q = r.inset(ROW_PAD, 0.0);
            let button = q.cut_right(w).center(w, 32.0);
            q.cut_right(14.0);
            self.ui.para(&title, q.center(q.w, h), ty::BODY, self.ui.c.text);
            self.ui.button(button, None, label, Kind::Normal, split(parts[0])).detail = title;
        }
    }
    fn note(&mut self, s: &str) {
        if !self.find.is_empty() {
            return;
        }
        self.end_group();
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, ty::SMALL, 400, Some(w)).1;
        let r = self.a.cut_top(h + 8.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y, w, h), ty::SMALL, self.ui.c.dim);
        }
    }
}

/// One switch of a grid that turns something in the settings around.
fn flip<'x>(title: &'x str, sub: &'x str, on: bool, f: fn(&mut Config)) -> (&'x str, &'x str, bool, Act) {
    (title, sub, on, Act::Set(Change::new(f)))
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Change::new(|c: &mut Config| c.$a.$b = $val))),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Gpu => tr("Graphics card"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Groups => tr("Modes"),
        Island::Ai => tr("AI usage"),
        Island::Batteries => tr("Batteries"),
    }
}

pub fn names(parts: &[Island]) -> String {
    parts.iter().map(|&i| island_name(i)).collect::<Vec<_>>().join(" + ")
}

pub fn split(i: Island) -> Act {
    Act::Set(Change::new(move |c| c.bar.split(i)))
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            l.pick(tr("Language"), "", &languages(&cfg.general.language));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Show seconds"), "", cfg.general.seconds, |c| c.general.seconds ^= true);
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), "", cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Full screen hides the bar anyway. This also gives the keys back to Windows and holds alerts"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            l.slider(tr("Tint"), tr("How strongly the glass is coloured"), Slide::Tint, (cfg.look.tint - 0.3) / 0.65, &super::bar::percent(cfg.look.tint));
            l.toggle(tr("Shadows"), "", cfg.look.shadows, |c| c.look.shadows ^= true);
            accent(l);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            l.field(tr("Any other colour"), tr("Type it like #1f63d6 and press Enter"), Field::Accent, "#1f63d6");
            if !cfg.bar.icons.contains_key(super::bar::START) {
                l.pick(tr("Start sign"), "", picks!(cfg.bar.start_squares, bar.start_squares; "VF9" => false, "Smooth" => true));
            }
            match cfg.bar.icons.contains_key(super::bar::START) {
                true => l.button(tr("Start button picture"), tr("Your own picture"), tr("Original icon"), Act::ResetIcon(super::bar::START.into())),
                false => l.button(tr("Start button picture"), "", tr("Change icon…"), Act::ChooseIcon(super::bar::START.into())),
            }
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, tr("Like Windows"));
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            if !st.look.animations {
                l.note(tr("Animations are off in Windows, so they are off here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.pick(tr("In the middle"), tr("Automatic centres the whole bar on a wide screen"), picks!(cfg.bar.centre, bar.centre; tr("Automatic") => Centre::Auto, tr("Home") => Centre::Home, tr("Whole bar") => Centre::Bar));
            if cfg.bar.edge == Edge::Bottom {
                l.pick(tr("Home"), "", picks!(cfg.bar.island, bar.island; tr("On the bar") => false, tr("Island on top") => true));
            }
            // With a single screen there is nothing to choose.
            if st.monitors > 1 {
                let sub = if cfg.bar.screens == Screens::Others { tr("The main screen keeps the Windows taskbar and its keys.") } else { "" };
                l.pick(tr("Screens"), sub, picks!(cfg.bar.screens, bar.screens; tr("Every screen") => Screens::All, tr("Other screens") => Screens::Others, tr("Main screen") => Screens::Main));
            }
            if cfg.bar.screens != Screens::Main && st.monitors > 1 {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.pick(
                tr("Hide by itself"),
                if cfg.bar.hide == Hide::Never { "" } else { tr("Touch the screen edge to bring it back") },
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            if cfg.bar.hide == Hide::Never {
                l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true);
            }
            // A bar that hides is never over a window; only an island that stays can be.
            if cfg.bar.hide == Hide::Never || cfg.bar.floats_home() && cfg.bar.island_stays {
                l.toggle(tr("Dim over windows"), tr("See-through over your window. Clicks pass, a double click brings it back"), cfg.bar.dim, |c| c.bar.dim ^= true);
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            if cfg.bar.floats_home() {
                l.section(tr("Island"));
                l.pick(tr("Shape"), "", picks!(cfg.bar.island_floating, bar.island_floating; tr("Attached to the edge") => false, tr("Floating") => true));
                l.pick(tr("Open it"), "", picks!(cfg.bar.island_click, bar.island_click; tr("By pointing") => false, tr("With a click") => true));
                if cfg.bar.hide != Hide::Never {
                    l.toggle(tr("Island stays"), tr("While the bar is hidden"), cfg.bar.island_stays, |c| c.bar.island_stays ^= true);
                }
                l.toggle(tr("Make way for maximised windows"), tr("Rest the pointer at the top edge to bring it back"), cfg.bar.island_tuck, |c| c.bar.island_tuck ^= true);
                l.toggle(tr("Date on the island"), "", cfg.bar.island_date, |c| c.bar.island_date ^= true);
                l.toggle(tr("Battery on the island"), "", cfg.bar.island_battery, |c| c.bar.island_battery ^= true);
                l.toggle(tr("Next prayer on the island"), "", cfg.bar.island_prayer, |c| c.bar.island_prayer ^= true);
            }
            l.section(tr("Modes"));
            l.note(tr("A mode opens its programs in one click. Open them, then press its button."));
            let ready = [Mode::Work, Mode::Games, Mode::Study].map(|m| (tr(m.name()), Act::SaveMode(m)));
            l.buttons(tr("Keep what is open now as"), "", ready);
            for (n, g) in cfg.groups.list.iter().enumerate() {
                let apps = g.apps.iter().map(|a| st.app_name(a)).collect::<Vec<_>>().join(", ");
                l.button(&g.name, &apps, tr("Remove"), Act::Set(Change::new(move |c| {
                    if n < c.groups.list.len() {
                        c.groups.list.remove(n);
                    }
                })));
                l.switch(tr("Quiet in this mode"), tr("Holds the bar's notifications"), g.quiet, Act::Set(Change::new(move |c| {
                    if let Some(g) = c.groups.list.get_mut(n) {
                        g.quiet ^= true;
                    }
                })));
                let has = !g.wallpaper.is_empty();
                let label = if has { tr("Leave it as it is") } else { tr("Use the current one") };
                l.button(tr("Wallpaper of this mode"), "", label, Act::ModeWallpaper(n));
            }
            l.section(tr("Islands"));
            // Windows keeps them together with the main taskbar.
            if cfg.bar.screens != Screens::Others {
                l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            }
            let islands = Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray).map(|i| {
                let on = cfg.bar.order.contains(&i);
                (island_name(i), "", on, Act::Set(Change::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })))
            });
            let mut islands: Vec<_> = islands.collect();
            if st.keyboards.len() > 1 {
                islands.push(flip(tr("Keyboard language"), "", cfg.bar.language, |c| c.bar.language ^= true));
            }
            l.grid(&islands);
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.note(tr("Drag islands along the bar to arrange them."));
            if cfg.bar.order.iter().filter(|i| i.joinable()).count() >= 2 {
                l.section(tr("Joined islands"));
                for i in cfg.bar.glasses() {
                    if let Some(parts) = cfg.bar.group(i) {
                        l.joined(parts);
                    }
                }
                l.note(tr("Right-click an island to join it with another."));
            }
            if [Island::Cpu, Island::Gpu, Island::Disk].iter().any(|i| cfg.bar.order.contains(i)) {
                l.section(tr("Temperatures"));
                l.toggle(tr("Show temperatures"), tr("On the bar and in the Disks panel"), cfg.bar.temperatures, |c| c.bar.temperatures ^= true);
            }
            if cfg.bar.order.contains(&Island::Cpu) {
                processor_heat(l);
            }
            if cfg.bar.order.contains(&Island::Batteries) {
                device_batteries(l);
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            let size = cfg.bar.icon_size;
            let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
            l.slider(tr("App icon size"), "", Slide::IconSize, (size - Bar::ICON_SIZE_MIN) / range, &format!("{} px", size as u32));
            l.grid(&[flip(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true), flip(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true)]);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Change::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.grid(&[
                flip(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true),
                flip(tr("Playlists"), tr("Your playlists in Spotify"), cfg.home.playlists, |c| c.home.playlists ^= true),
                flip(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true),
                flip(tr("Clipboard"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true),
                flip(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true),
                flip(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true),
                flip(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true),
            ]);
            if cfg.home.playlists {
                l.section(tr("Playlists"));
                l.pick(tr("Order"), "", &super::playlists::choices(st));
            }
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; &span(900) => 15, &span(1500) => 25, &span(2700) => 45, &span(3600) => 60, &span(5400) => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.note(tr("Try 12*7, “timer 10”, or “yt”, “gh”, “wiki” or “maps” and a few words."));
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Off: only pinned apps. Search still finds all"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.toggle_do_not_disturb());
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            if cfg.alerts.in_pill || cfg.alerts.shots {
                l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; &span(4) => 4, &span(6) => 6, &span(10) => 10, &span(20) => 20));
            }
            l.toggle(tr("Screenshots"), tr("Drag them from the pill to where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(tr("PC alerts"));
            l.grid(&[
                flip(tr("Disk health and heat"), tr("When a disk reports a problem or gets too hot"), cfg.pc_alerts.drives, |c| c.pc_alerts.drives ^= true),
                flip(tr("Little free space"), tr("When the disk with Windows is almost full"), cfg.pc_alerts.space, |c| c.pc_alerts.space ^= true),
                flip(tr("Refresh rate"), tr("When a screen can do more than it does"), cfg.pc_alerts.refresh_rate, |c| c.pc_alerts.refresh_rate ^= true),
                flip(tr("Memory speed"), tr("When the memory can run faster"), cfg.pc_alerts.memory, |c| c.pc_alerts.memory ^= true),
                flip(tr("Blue screens"), tr("When Windows has crashed in the last 30 days"), cfg.pc_alerts.blue_screens, |c| c.pc_alerts.blue_screens ^= true),
                flip(tr("Waiting for a restart"), tr("When Windows has waited for one for over a day"), cfg.pc_alerts.restart, |c| c.pc_alerts.restart ^= true),
                flip(tr("Low battery"), tr("When a wireless device needs charging"), cfg.pc_alerts.batteries, |c| c.pc_alerts.batteries ^= true),
            ]);
            l.note(tr("Each alert shows once, then stays in the home panel until solved or dismissed."));
            l.section(tr("From other apps"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Change::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys if cfg.bar.screens == Screens::Others => {
            l.section(tr("All shortcuts"));
            l.note(tr("The main screen keeps the Windows taskbar and its keys."));
            l.button(tr("Use them here"), tr("With the bar on every screen"), tr("Every screen"), Act::Set(Change::new(|c| c.bar.screens = Screens::All)));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win + 1…9, Win + A, Win + N, Win + B, Win + S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt + Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win + V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("Clipboard")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + Enter", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, ty::SMALL, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.keycap(r, k, ty::SMALL);
                }
            }
            l.note(tr("They do not work while an administrator window is in front."));
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Change::new(|c| c.weather.town = None))),
                None => {
                    let (title, sub) = (tr("Town"), tr("Weather comes from Open-Meteo once you choose one"));
                    if l.wanted(title, sub, "") {
                        // The answers belong to the field, whatever their names.
                        let find = std::mem::take(&mut l.find);
                        l.field(title, sub, Field::Town, tr("Search for a town"));
                        match &st.towns {
                            Some(Ok(v)) if v.is_empty() => l.note(tr("No town of that name. Its English name may work.")),
                            Some(Ok(v)) => {
                                for t in v.iter().take(6) {
                                    l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                                }
                            }
                            Some(Err(())) => l.button(tr("Could not reach Open-Meteo"), "", tr("Retry"), Act::RetryTown),
                            None => {}
                        }
                        l.find = find;
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Prayer times"));
            l.toggle(tr("Show the next prayer on the bar"), tr("Umm al-Qura, worked out on this PC for the town above"), cfg.prayer.on, |c| c.prayer.on ^= true);
            if cfg.prayer.on {
                if cfg.weather.town.is_none() {
                    l.note(tr("Choose a town above to see the times."));
                } else if l.ui.st.praying.is_none() {
                    l.note(tr("This method has no times for this town today: it is too far north or south."));
                }
                l.toggle(tr("Remind me ten minutes before"), "", cfg.prayer.remind, |c| c.prayer.remind ^= true);
                l.toggle(tr("Play a short sound"), "", cfg.prayer.sound, |c| c.prayer.sound ^= true);
                l.toggle(tr("Pause and go quiet at prayer time"), tr("Pauses what plays and holds the bar's notifications for 20 minutes"), cfg.prayer.hush, |c| c.prayer.hush ^= true);
                l.note(tr("Adjust the minutes to match the call to prayer you hear."));
                for (i, by) in cfg.prayer.adjust.into_iter().enumerate() {
                    let time = l.ui.st.praying.as_ref().map_or(String::new(), |p| l.ui.st.clock(p.times[i]));
                    let shift = |d: i64| Act::Set(Change::new(move |c| c.prayer.adjust[i] += d));
                    let value = if by > 0 { format!("+{by}") } else { by.to_string() };
                    l.step(prayer_name(i), &time, &value, shift(-1), shift(1));
                }
            }
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.waits = st.calendar_loaded.get(i).is_none();
                l.button(
                    &smooth_core::ics::label(u),
                    match st.calendar_loaded.get(i) {
                        None => "",
                        Some(false) => tr("Could not load calendar"),
                        Some(true) => tr("Refreshes every half hour"),
                    },
                    tr("Remove"),
                    Act::Set(Change::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
        }
        Page::Ai => {
            ai(l);
            if l.find.is_empty() || l.headed {
                l.ui.out.topics |= super::topic::AI | super::topic::CLOCK;
            }
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Kept encrypted. Switching it off deletes what is not pinned"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("Online: a daily version check (GitHub), and only what you switch on: weather, calendars, AI usage and playlist covers. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
            l.note(tr("The clipboard list is encrypted. Copied pictures are not."));
            l.note(tr("AI usage is read by each service's own tool. VF9 Bar never sees your sign-in."));
        }
        Page::About => {
            l.section(smooth_core::APP);
            if smooth_core::release::LOOKS {
                let u = &st.update;
                let title = format!("{} {}", tr("Version"), Version::own());
                let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
                match (&u.stage, u.newer()) {
                    (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                    (_, Some(r)) => l.button(&title, &tr("VF9 Bar {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                    (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                    (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                    (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                    (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
                }
                l.toggle(tr("Look for new versions"), tr("Asks GitHub once a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            } else {
                l.row(&format!("{} {}", tr("Version"), Version::own()), "", 0.0);
            }
            l.note(tr("Made from Smooth 0.6.0 by fursonek and contributors"));
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Where the temperature of the processor comes from, and the way to have it or to be rid of it.
fn processor_heat(l: &mut List) {
    let sub = match l.ui.st.stats.processor.source {
        Source::Program => tr("From HWiNFO or Core Temp, which is running"),
        _ => tr("Not set up"),
    };
    l.row(tr("Processor temperature"), sub, 0.0);
    l.note(tr("HWiNFO and Core Temp work too. HWiNFO needs Shared Memory Support, which its free version stops after 12 hours."));
}

/// What the interface can speak, each in its own words.
pub fn languages(now: &str) -> Vec<Pick<'static>> {
    let one = |code: &'static str, name| -> Pick<'static> { (name, now == code, Change::new(move |c: &mut Config| c.general.language = code.into())) };
    let all = smooth_core::i18n::locales().iter().map(|l| one(l.code, l.name()));
    [one(smooth_core::i18n::AUTO, tr("Automatic"))].into_iter().chain(all).collect()
}

fn accent(l: &mut List) {
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 352.0) else { return };
    swatches(l.ui, q);
}

/// The ready colours, filling `q` from the right.
pub fn swatches(ui: &mut Ui, q: Rect) {
    let st = ui.st;
    let cur = st.cfg.look.accent.clone();
    let c = ui.c;
    let choices = ["", "windows", "#1f63d6", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            ui.center(letter, r, ty::CAPTION, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        ui.spot(r, name, 13.0, Act::Set(Change::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

/// The hours and the times for starting AI accounts, as they are typed.
pub fn warm_words(c: &Ai) -> (String, String) {
    let times: Vec<String> = c.warm_times.iter().map(|t| warmup::written(*t)).collect();
    (format!("{}-{}", warmup::written(c.warm_from), warmup::written(c.warm_to)), times.join(", "))
}

fn device_batteries(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg.bar;
    l.section(tr("Batteries"));
    l.pick(tr("On the bar"), "", picks!(cfg.batteries, bar.batteries; tr("The lowest") => BatteryShows::Lowest, tr("All") => BatteryShows::All, tr("Only when low") => BatteryShows::Low));
    let devices: Vec<_> = st.batteries.all.iter().flatten().collect();
    let devices = devices.iter().map(|d| {
        let (id, on) = (d.id.clone(), !cfg.hidden_batteries.contains(&d.id));
        (d.name.as_str(), "", on, Act::Set(Change::new(move |c| if on { c.bar.hidden_batteries.push(id.clone()) } else { c.bar.hidden_batteries.retain(|x| *x != id) })))
    });
    l.grid(&devices.collect::<Vec<_>>());
    l.note(tr("Logitech devices with a receiver, and Bluetooth devices that report their battery."));
    l.ui.out.topics |= super::topic::BATTERIES;
}

fn ai(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg.ai;
    // How it stands with a service, in a few words.
    let state = |s: Service| match st.ai.readings.get(&s) {
        _ if cfg.off.contains(&s) => String::new(),
        Some(r) => match (r.plans.first(), r.trouble) {
            (_, Some(t)) => super::widgets::why_not(t).into(),
            (Some(p), _) => p.main(cfg.number, smooth_platform::util::now()).map_or(String::new(), |w| super::bar::limit(cfg, w.used)),
            _ => String::new(),
        },
        None => String::new(),
    };
    let on = st.cfg.bar.order.contains(&Island::Ai);
    l.switch(
        tr("Show on the bar"),
        tr("A ring for each account; a click shows everything"),
        on,
        Act::Set(Change::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })),
    );
    l.toggle(tr("Tell me about my limits"), tr("At 90% used, and when a full one starts over"), cfg.warn, |c| c.ai.warn ^= true);
    l.section(tr("Services on this PC"));
    let (absent, here): (Vec<_>, Vec<_>) = Service::ALL.iter().copied().partition(|s| st.ai.readings.get(s).is_some_and(|r| r.trouble == Some(smooth_core::usage::Trouble::Missing)));
    for s in here {
        let on = !cfg.off.contains(&s);
        l.waits = on && st.ai.readings.get(&s).is_some_and(|r| r.busy && r.plans.is_empty() && r.trouble.is_none());
        l.switch(s.name(), &state(s), on, Act::Set(Change::new(move |c| if on { c.ai.off.push(s) } else { c.ai.off.retain(|x| *x != s) })));
    }
    if st.ai.accounts.iter().any(|p| p.maker == Service::Antigravity.name()) {
        l.field(tr("Your Antigravity plan"), tr("Its tool does not say which one it is"), Field::AntigravityPlan, "Pro");
    }
    l.note(tr("Read through each service's own tool."));
    if !absent.is_empty() {
        l.note(&tr("Not on this PC: {}").replace("{}", &absent.iter().map(|s| s.name()).collect::<Vec<_>>().join(", ")));
    }
    l.section(tr("Warm-up: start the 5 hours early"));
    let mut found = false;
    for (id, s) in warmup::ACCOUNTS {
        let Some(p) = st.ai.plan(id).filter(|_| !cfg.off.contains(&s)) else { continue };
        found = true;
        if warmup::session(p).is_none() {
            l.row(&p.name, tr("This plan has no 5-hour limit"), 0.0);
            continue;
        }
        let to = |w: Warm| -> Change {
            Change::new(move |c: &mut Config| {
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
        if l.find.is_empty() {
            l.note(hint);
        } else {
            // A search for warm-up must find the section even before the first reading.
            l.row(tr("Warm-up: start the 5 hours early"), hint, 0.0);
        }
    }
    let any = |w: Warm| cfg.warm.values().any(|x| *x == w);
    if any(Warm::AfterReset) {
        l.field(tr("Between"), tr("After a reset, only in these hours"), Field::WarmHours, "8:00-24:00");
    }
    if any(Warm::AtTimes) {
        l.field(tr("Set times"), tr("Up to 4. Skipped when the PC is off or asleep"), Field::WarmTimes, "8:00, 13:30");
    }
    l.note(tr("Sends one short message to start the 5 hours. Uses a little of your weekly limit."));
    l.section(tr("What it shows"));
    l.pick(tr("Percent"), "", picks!(cfg.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
    l.pick(tr("On the bar"), "", picks!(cfg.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names));
    l.pick(tr("Which limit"), "", picks!(cfg.number, ai.number; tr("The most used") => Number::Fullest, tr("Shortest") => Number::Session, tr("Week") => Number::Week));
    if !st.ai.accounts.is_empty() {
        l.section(tr("Accounts"));
        let seats = seats(cfg, &st.ai.accounts);
        let full = seats.iter().filter(|&&s| s == Seat::Bar).count() == BAR_ACCOUNTS;
        for (p, seat) in st.ai.accounts.iter().zip(seats) {
            let to = |s: Seat| -> Change {
                let id = p.id.clone();
                Change::new(move |c: &mut Config| {
                    c.ai.accounts.insert(id.clone(), s);
                })
            };
            let choices = [(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s)));
            l.pick(&p.name, cfg.plan_name(p), if full && seat != Seat::Bar { &choices[1..] } else { &choices });
        }
        l.note(tr("Up to 3 accounts can appear on the bar."));
    }
}


