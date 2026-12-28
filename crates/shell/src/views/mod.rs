//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod batteries;
pub mod clips;
pub mod home;
pub mod menu;
pub mod pc_alerts;
pub mod playlists;
pub mod quick;
pub mod settings;
pub mod start;
pub mod switcher;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::ui::{g, Role};
use smooth_core::i18n::tr;
use crate::state::*;
use crate::ui::{round, ty, Ctx, Ui};
use smooth_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const SECONDS: u32 = 1 << 15;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const PLAYERS: u32 = 1 << 24;
    pub const KEYBOARD: u32 = 1 << 25;
    pub const UPDATE: u32 = 1 << 26;
    pub const AI: u32 = 1 << 28;
    pub const BATTERIES: u32 = 1 << 29;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Lists => tr("Notifications").into(),
        What::Start => tr("Start").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Prayer => tr("Prayer times").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(Menu::UseReset) => tr("Use a saved reset now?").into(),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Island(i) | What::Joined(i) => settings::names(st.cfg.bar.parts(i)),
        What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(st: &State, w: &What) -> u32 {
    // Each of them says whether it is pinned.
    let pin = if st.pin_no(w).is_some() { topic::VIEW } else { 0 };
    // The island at the top also has the clock and says who listens.
    let island = if st.cfg.bar.floats_home() && matches!(w, What::Island(smooth_core::config::Island::Pill)) { topic::SECONDS | topic::PRIVACY } else { 0 };
    pin | island | match w {
        What::Island(i) => st.cfg.bar.parts(i).iter().fold(0, |bits, &part| bits | single_topics(&What::Island(part))),
        What::Joined(i) => st.cfg.bar.parts(i).iter().fold(0, |bits, &part| bits | single_topics(&What::Widget(part))),
        _ => single_topics(w),
    }
}

fn single_topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS,
        What::Island(I::Status) => CLOCK | SECONDS | NET | SOUND | POWER | WEATHER | PRIVACY | KEYBOARD,
        What::Island(I::Tray) => TRAY | ICONS,
        What::Island(I::ShowDesktop) => 0,
        What::Island(I::Groups) => APPS,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory | I::Cpu | I::Gpu | I::Disk | I::Network) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Gpu | I::Disk) => STATS | ICONS,
        What::Widget(I::Network) => STATS | NET | ICONS,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => AI | CLOCK | ICONS,
        What::Island(I::Batteries) | What::Widget(I::Batteries) => BATTERIES,
        What::Widget(_) | What::Joined(_) => VIEW,
        What::Home | What::Lists => MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE,
        What::Start => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER,
        What::Prayer => CLOCK,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Carried(_) => APPS | ICONS,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Home if home::whole_day(st) => ("home with agenda".into(), st.day.days().to_string()),
        What::Home if playlists::open(st) => ("home with playlists".into(), format!("{:?} {}", st.music.place, st.music.newest_first())),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        What::Lists => ("lists".into(), format!("{:?}", st.tab)),
        What::Quick(Quick::Main) => ("quick".into(), if st.mixer { "mixer".into() } else { "tray".into() }),
        What::Clips => ("clips".into(), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), String::new()),
        What::Settings(p) => (
            "settings".into(),
            match settings::sought(st) {
                "" => format!("{p:?}"),
                query => format!("found {query}"),
            },
        ),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    let (width, height) = plain_size(st, sh, ctx, w);
    match deck(st, w) {
        true => (width.max(NOTCH_W), (height + STRIP).min(ctx.h - 24.0)),
        false => (width, height),
    }
}

/// The strip of the island's pages, and the least width of one.
const STRIP: f32 = 44.0;
const NOTCH_W: f32 = 400.0;

/// Whether this is one of the pages of the island.
fn deck(st: &State, w: &What) -> bool {
    st.cfg.bar.floats_home() && matches!(w, What::Home | What::Lists | What::Quick(Quick::Main | Quick::Wifi | Quick::Bluetooth | Quick::Sound | Quick::Power))
}

/// The island itself and its pages are black, like the edge of a screen.
fn notch(st: &State, w: &What) -> bool {
    deck(st, w) || st.cfg.bar.floats_home() && matches!(w, What::Island(smooth_core::config::Island::Pill))
}
fn blacken(ui: &mut Ui) {
    ui.c = smooth_core::color::Palette::new(true, ui.st.accent, 1.0);
}

fn strip(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let h = &st.cfg.home;
    let clips = matches!(w, What::Lists) && st.tab == Tab::Stash;
    let pages = [
        (true, g::HOME, tr("Home"), matches!(w, What::Home), Act::Open(What::Home)),
        (true, g::SPEED, tr("Control"), matches!(w, What::Quick(_)), Act::Open(What::Quick(Quick::Main))),
        (h.stash, g::STASH, tr("Clipboard"), clips, Act::Page(Tab::Stash)),
        (h.todo || h.notifications, g::BELL, tr("Notifications"), matches!(w, What::Lists) && !clips, Act::Page(Tab::Notes)),
        (true, g::SETTINGS, tr("Settings"), false, Act::Open(What::Settings(Page::General))),
    ];
    let shown: Vec<_> = pages.into_iter().filter(|p| p.0).collect();
    let (cell, gap) = (40.0, 8.0);
    let mut a = ui.p.area();
    if matches!(w, What::Home | What::Lists) {
        ui.pin_at(smooth_core::rect(a.right() - 38.0, a.y + 9.0, 28.0, 28.0), w);
    }
    if let Some(r) = st.update.newer() {
        let b = smooth_core::rect(a.x + 10.0, a.y + 9.0, 28.0, 28.0);
        ui.p.fill(b, 14.0, ui.c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, ui.c.accent);
        ui.icon_spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 14.0, Act::Open(What::Update));
    }
    a.cut_top(8.0);
    let mut row = a.cut_top(30.0).center(shown.len() as f32 * (cell + gap) - gap, 30.0);
    for (_, glyph, name, on, act) in shown {
        let r = row.cut_left(cell);
        row.cut_left(gap);
        if on {
            ui.p.fill(r, 15.0, ui.c.raised);
        }
        ui.p.icon(glyph, r, 15.0, if on { ui.c.text } else { ui.c.dim });
        ui.icon_spot(r, name, 15.0, act).role = Role::Radio(on);
    }
}

fn plain_size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Lists => home::lists_size(st, sh, ctx),
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, sh, ctx),
        What::Start => start::size(st, ctx),
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Joined(_) | What::Widget(_) | What::Weather | What::Prayer | What::Windows(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) => (sh.measure(t, ty::SMALL, 400, None).0.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Corner radius of the glass.
pub fn radius(w: &What, h: f32) -> f32 {
    match w {
        // The pill is the only thing on the bar with that shape.
        What::Island(smooth_core::config::Island::Pill) => (h / 2.0).min(24.0),
        What::Island(_) | What::Carried(_) => round::CONTROL,
        What::Tip(_) => round::SMALL,
        What::Menu(_) => round::CARD,
        _ => round::PANEL,
    }
}

/// Whether it is laid out from right to left. The bar keeps the order the user gave it, and windows and pictures have no direction.
fn flips(w: &What) -> bool {
    smooth_core::i18n::rtl() && !matches!(w, What::Island(_) | What::Carried(_) | What::Tip(_) | What::Switcher | What::Shot)
}
/// Views are written from left to right. Where people read the other way, painting and places are turned around here.
fn directed(ui: &mut Ui, w: &What, view: impl FnOnce(&mut Ui)) {
    ui.p.flip = flips(w);
    view(ui);
    if std::mem::take(&mut ui.p.flip) {
        ui.out.mirror(ui.p.size.0);
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    directed(ui, w, |ui| {
        if notch(ui.st, w) {
            blacken(ui);
            ui.p.fill(ui.p.area(), 0.0, smooth_core::color::rgb(0x000000));
        }
        if deck(ui.st, w) {
            strip(ui, w);
            ui.p.top = STRIP;
        }
        view(ui, w);
        ui.p.top = 0.0;
    });
}
fn view(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Lists => home::lists_draw(ui),
        What::Start => start::draw(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Joined(_) | What::Widget(_) | What::Weather | What::Prayer | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), round::TINY, c);
            }
            ui.center(t, a.inset(6.0, 0.0), ty::SMALL, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    directed(ui, w, |ui| {
        if notch(ui.st, w) {
            blacken(ui);
        }
        list(ui, w)
    });
}
fn list(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Lists => home::rows_of(ui, home::listed(ui.st)),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Update => update::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Joined(_) | What::Widget(_) | What::Weather | What::Prayer | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General)), &key(&st, &What::Settings(Page::Look))), Change::Content);
        let settings = What::Settings(Page::General);
        let mut find = |q| {
            st.drafts.insert(Field::Settings, smooth_core::edit::TextBox::new(q));
            key(&st, &settings)
        };
        assert_eq!(change(&find("bar"), &find(" bar ")), Change::InPlace);
        assert_eq!(change(&find("bar"), &find("timer")), Change::Content);
        let clips = key(&st, &What::Clips);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main)), &key(&st, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0)), &key(&st, &What::Welcome(1))), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General))), Change::Page);
    }

    #[test]
    fn the_island_keeps_its_four_pages_apart() {
        use crate::overlay::{grows_from, Panel};
        use smooth_core::config::Island as I;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let quick = Panel::new(What::Quick(Quick::Main), 0, Default::default());
        assert_eq!((grows_from(&st, &quick), st.home_for(Tab::Notes)), (Some(I::Status), What::Home));
        st.cfg.bar.island = true;
        for w in [What::Home, What::Lists, What::Quick(Quick::Main)] {
            assert!(deck(&st, &w), "{w:?}");
            assert_eq!(grows_from(&st, &Panel::new(w, 0, Default::default())), Some(I::Pill));
        }
        for w in [What::Home, What::Lists, What::Quick(Quick::Main)] {
            assert_eq!(size(&st, &sh, ctx, &w).0, NOTCH_W, "{w:?} is as wide as the others");
        }
        assert_eq!(home::tab(&st, ctx), None, "the clipboard and the lists have pages of their own");
        assert_eq!((st.home_for(Tab::Notes), st.home_for(Tab::Stash)), (What::Lists, What::Lists));
        assert!(!deck(&st, &What::Quick(Quick::Tray)), "hidden tray icons stay by the tray");
    }
}
