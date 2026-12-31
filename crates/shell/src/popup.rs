//! The menu of our icon next to the clock of Windows. It is one of our own, on a layer of its own: that screen may have no bar.
use crate::acts::At;
use crate::app::App;
use crate::overlay::{Overlay, Panel, Shown, Slot};
use crate::state::*;
use crate::surface::Place;
use crate::uia::{self, Ask};
use crate::views::topic;
use crate::win::{self, Button, Ev};
use smooth_core::rect;
use smooth_platform::{util, wins};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub struct Popup {
    pub glass: Overlay,
    shown: Shown,
    /// The line with the focus of the keyboard.
    pub focus: Option<Place>,
    /// It fades out until then.
    gone: Option<Instant>,
}

impl App {
    /// At a point of the desktop.
    pub fn icon_menu(&mut self, x: i32, y: i32) {
        self.popup = None;
        let there = util::monitors().into_iter().find(|m| (m.x..m.x + m.w).contains(&x) && (m.y..m.y + m.h).contains(&y));
        let Some(mut glass) = there.and_then(|m| Overlay::bare(&self.gfx, &self.st, &m).ok()) else { return self.open(What::Settings(Page::General), None, None) };
        self.dress(&mut glass);
        let (px, py) = glass.desktop_point(x, y);
        let shown = Shown { tray_only: true, menu: Some(Panel::new(What::Menu(Menu::Icon), glass.m.id, rect(px, py, 0.0, 0.0))), ..Default::default() };
        if glass.refresh(&self.st, self.motion, &shown, topic::ALL).is_err() {
            return self.open(What::Settings(Page::General), None, None);
        }
        // Whoever clicks elsewhere takes the keyboard away, and that closes it.
        let window = glass.show_input();
        if !self.run.hands_off {
            win::focus(window);
        }
        self.popup = Some(Popup { glass, shown, focus: None, gone: None });
        uia::publish(self);
    }

    /// What the menu does not need goes on to the others.
    pub fn popup_event(&mut self, e: Ev) -> Option<Ev> {
        let Some(p) = &self.popup else { return Some(e) };
        let h = p.glass.input;
        let keys = || wins::foreground() == h;
        match e {
            Ev::Move(w, x, y) if w == h => {
                let at = p.at(&self.st, x, y);
                self.popup_mark(at, false);
            }
            Ev::Leave(w) if w == h => self.popup_mark(None, false),
            Ev::Release(w, Button::Left | Button::Right, x, y) if w == h => {
                let at = p.at(&self.st, x, y);
                self.popup_press(at);
            }
            Ev::Key(k) if keys() => self.popup_key(VIRTUAL_KEY(k)),
            Ev::Active(w, on) if w == h => {
                if !on {
                    self.close_popup();
                }
            }
            Ev::Ask(w, id, what) if w == h => {
                let at = uia::decode(id).map(|d| d.1);
                match what {
                    Ask::Press => self.popup_press(at),
                    _ => self.popup_mark(at, true),
                }
            }
            Ev::Press(w, ..) | Ev::Release(w, ..) | Ev::Wheel(w, ..) if w == h => {}
            Ev::Char(_) | Ev::Ime(_) if keys() => {}
            e => return Some(e),
        }
        None
    }
    fn popup_key(&mut self, k: VIRTUAL_KEY) {
        let Some(p) = &self.popup else { return };
        let all = p.glass.surface(Slot::Menu).map_or(vec![], |s| s.page.order());
        let now = p.focus.and_then(|f| all.iter().position(|o| *o == f));
        let step = |by: usize| Some(all[now.map_or(if by == 1 { 0 } else { all.len() - 1 }, |n| (n + by) % all.len())]);
        match k {
            _ if all.is_empty() => {}
            VK_DOWN => self.popup_mark(step(1), true),
            VK_TAB if !win::held(VK_SHIFT) => self.popup_mark(step(1), true),
            VK_UP | VK_TAB => self.popup_mark(step(all.len() - 1), true),
            VK_HOME => self.popup_mark(all.first().copied(), true),
            VK_END => self.popup_mark(all.last().copied(), true),
            VK_RETURN | VK_SPACE => self.popup_press(p.focus),
            VK_ESCAPE | VK_MENU => self.close_popup(),
            _ => {}
        }
    }
    /// Show where the pointer or the keyboard is.
    fn popup_mark(&mut self, at: Option<Place>, keyboard: bool) {
        let Some(p) = &mut self.popup else { return };
        let what = What::Menu(Menu::Icon);
        let _ = p.glass.with(&self.st, self.motion, Slot::Menu, |cx, s| if keyboard { s.page.focus(cx, &what, at) } else { s.page.hover(cx, at) });
        if keyboard {
            p.focus = at;
            uia::focused(self);
        }
    }
    fn popup_press(&mut self, at: Option<Place>) {
        let Some(p) = self.popup.as_ref().filter(|p| p.gone.is_none()) else { return };
        let Some(act) = at.and_then(|at| p.glass.spot(Slot::Menu, at)).map(|s| s.0.act.clone()) else { return };
        self.close_popup();
        match act {
            Act::Open(what) => self.open(what, None, None),
            Act::LookForUpdate => {
                self.open(What::Update, None, None);
                self.look_for_update();
            }
            act => self.act(act, At { monitor: self.st.monitor, slot: Slot::Menu, from: Default::default(), x: 0.0, y: 0.0 }),
        }
    }
    fn close_popup(&mut self) {
        let time = self.motion.popover();
        let Some(p) = self.popup.as_mut().filter(|p| p.gone.is_none()) else { return };
        p.shown.menu = None;
        let _ = p.glass.refresh(&self.st, self.motion, &p.shown, topic::VIEW);
        p.gone = Some(Instant::now() + time + Duration::from_millis(50));
        uia::publish(self);
    }
    /// Finish what it is doing. Returns when to look again.
    pub fn popup_tick(&mut self, now: Instant) -> Option<Instant> {
        let p = self.popup.as_mut()?;
        if p.gone.is_some_and(|t| now >= t) {
            self.popup = None;
            return None;
        }
        p.glass.tick(now).into_iter().chain(p.gone).min()
    }
}
impl Popup {
    fn at(&self, st: &State, x: i32, y: i32) -> Option<Place> {
        let (x, y) = self.glass.desktop_point(x, y);
        self.glass.hit(st, x, y).and_then(|h| h.1)
    }
}
