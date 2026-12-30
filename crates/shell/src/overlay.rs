//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Thumbs};
use smooth_core::config::{Edge, Island};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
    pub hold: Hold,
}
impl Panel {
    pub fn new(what: What, monitor: isize, from: Rect) -> Panel {
        Panel { what, monitor, from, hold: Hold::Free }
    }
}

/// Where a pinned panel stays: just where it was when it was pinned.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hold {
    /// Wherever there is room, next to what it belongs to.
    #[default]
    Free,
    /// In place of its island, right here.
    Island(Rect),
    At(Rect),
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does. While a pinned one has the place of an island, the others float beside it.
pub fn grows_from(st: &State, p: &Panel) -> Option<Island> {
    let taken = || st.pinned.iter().any(|o| o.monitor == p.monitor && matches!(o.hold, Hold::Island(_)));
    let owner = panel_owner(st, &p.what);
    let island = st.cfg.bar.floats_home();
    // Floating panels keep the icons still. The island has none, and Start stays with its button.
    let floats = st.cfg.bar.floating_panels && !(island && owner == Some(Island::Pill)) || island && p.what == What::Start;
    if floats || taken() {
        None
    } else {
        owner
    }
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(st: &State, w: &What) -> Option<Island> {
    let island = st.cfg.bar.floats_home();
    match w {
        // Hidden tray icons stay by the tray, the rest of the quick settings is a page of the island.
        What::Quick(Quick::Tray) if island => None,
        What::Quick(_) if island => Some(Island::Pill),
        What::Home | What::Lists | What::Start | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
/// The island whose button opens a panel.
pub fn button_of(st: &State, w: &What) -> Island {
    match w {
        What::Quick(Quick::Tray) if st.cfg.bar.floats_home() => Island::Tray,
        What::Quick(_) if st.cfg.bar.floats_home() => Island::Pill,
        What::Widget(i) | What::Joined(i) => st.cfg.bar.glass(*i),
        What::Weather | What::Quick(_) => Island::Status,
        What::Start if st.cfg.bar.floating_panels || st.cfg.bar.floats_home() => Island::Apps,
        What::Windows(_) => Island::Apps,
        _ => Island::Pill,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

fn input_needed(vanished: bool, region_empty: bool) -> bool {
    !vanished && !region_empty
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// How far beside the island still counts as it.
pub const PEEK_REACH: f32 = 40.0;

fn shows(side: Side, tucked: bool, i: Island) -> bool {
    side.shows(i) && !(tucked && i == Island::Pill)
}

/// Is something dimmed there to be seen, and so to be clicked twice? The island can be, while the rest is hidden.
fn watched(side: Side, tucked: bool, ghosts: &[Island]) -> bool {
    ghosts.iter().any(|&i| shows(side, tucked, i))
}

/// Is enough of what stands at `r` over the window, both as `left, top, right, bottom` on the desktop?
fn lies_under(window: (i32, i32, i32, i32), r: (i32, i32, i32, i32)) -> bool {
    // Less than that is not worth stepping back for.
    const SHARE: f32 = 0.34;
    window.1 < r.3 && window.3 > r.1 && smooth_core::layout::spared((r.0, r.2), (window.0, window.2)).0 >= SHARE
}

/// What decides whether the island is there. It has its own say, apart from the rest of the bar.
#[derive(Clone, Copy, Debug, Default)]
pub struct Isle {
    /// It has something to say.
    pub news: bool,
    /// Its panel is open.
    pub open: bool,
    /// The pointer called it back.
    pub peeked: bool,
    pub full: bool,
    /// The bar is not wanted right now, and whether the pointer called that back.
    pub away: bool,
    pub revealed: bool,
    pub stays: bool,
    /// The window in front fills the screen's work area, and whether to make way for that.
    pub maximised: bool,
    pub tuck: bool,
}
pub fn island_on(i: Isle) -> bool {
    i.news || i.open || i.peeked || !(i.full || i.away && !i.revealed && !i.stays || i.maximised && i.tuck)
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
    pub cargo: Option<Cargo>,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Sheet,
    Pop,
    /// A pinned panel, by the number of its kind.
    Pin(u8),
    Bar(Island),
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    /// What lies over the window in use: it is faint and lets clicks through. With it, from where to where the window goes.
    ghosts: Vec<Island>,
    /// One click has gone through them: the next one is theirs.
    catching: bool,
    behind: (i32, i32),
    panels: ContainerVisual,
    /// Without a bar and without pinned panels: only for the menu of our icon.
    bare: bool,
    /// Pinned panels lie below what opens out of the bar.
    below: ContainerVisual,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    thumbs_for: Vec<(isize, Rect)>,
    strip: Option<Strip>,
    strip_at: Option<Instant>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pins: Vec<(u8, Surface)>,
    /// The island whose place a pinned panel has.
    seat: Option<(Island, u8)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The island has stepped aside, whatever the rest of the bar does.
    pub tucked: bool,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    vanished: bool,
    input_visible: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    pub fn bare(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let mut o = Self::new(gfx, st, m)?;
        o.bare = true;
        Ok(o)
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (below, bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&below)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            bars,
            ghosts: vec![],
            catching: false,
            behind: (0, 0),
            panels,
            bare: false,
            below,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st))?,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            thumbs_for: vec![],
            strip: None,
            strip_at: None,
            bar: vec![],
            carriers: vec![],
            pins: vec![],
            seat: None,
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: Side::Here,
            tucked: false,
            alone: false,
            unseen: false,
            kept_off: false,
            vanished: false,
            input_visible: false,
            hide_at: None,
        };
        win::visible(show, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        if !st.cfg.look.shadows {
            0.0
        } else if st.pal.dark {
            1.0
        } else {
            0.55
        }
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let islands = self.bar.iter_mut().map(|b| &mut b.1).chain(self.pins.iter_mut().map(|p| &mut p.1));
        for s in islands.chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        self.target = None;
        Ok(())
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            self.strip_at = None;
            return;
        }
        let height = (layout::STRIP * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.cfg.bar.edge == Edge::Top, height);
        self.strip_at = Some(Instant::now());
    }
    /// Re-apply the reserved strip if Explorer dropped it from this screen's work area.
    pub fn check_strip(&mut self, st: &State) {
        if self.strip.is_none() || self.strip_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let height = (layout::STRIP * self.scale).round() as i32;
        let top = st.cfg.bar.edge == Edge::Top;
        if smooth_platform::taskbar::work_area(self.m.id).is_some_and(|w| smooth_platform::taskbar::strip_uncovered(w, &self.m, top, height)) {
            self.reserve(st, true);
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::STRIP + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.strip_at = None;
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, p)?, views::size(st, &sh, self.ctx, &p.what))));
        // Whatever is full screen covers the pinned ones.
        let here: Vec<&Panel> = st.pinned.iter().filter(|p| p.monitor == self.m.id && !self.kept_off && !self.bare).collect();
        let anchor = |p: &Panel| if let Hold::Island(r) = p.hold { Some(r) } else { None };
        let seated = here.iter().find_map(|p| Some((panel_owner(st, &p.what)?, st.pin_no(&p.what)?, anchor(p)?, *p)));
        let room = grown.or_else(|| seated.map(|(i, _, _, p)| (i, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = if self.bare { vec![] } else { layout::islands(st, &sh, &mut self.ctx, room) };
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= layout::MARGIN && r.right() <= self.ctx.w - layout::MARGIN)
                });
            }
        }
        // The pinned one takes the place of its island.
        let seat = seated.and_then(|(i, no, at, _)| {
            // The island at the top is not part of the row.
            if !(i == Island::Pill && st.cfg.bar.floats_home()) {
                layout::hold(&mut places, i, at.cx(), self.ctx);
            }
            Some((i, no, places.remove(places.iter().position(|p| p.0 == i)?).1))
        });
        if let Some((Island::Pill, _, r)) = seat.filter(|_| matches!(st.pill(), Pill::Toast | Pill::Volume | Pill::Shot)) {
            places.push((Island::Pill, layout::beyond(st, self.ctx, r, crate::views::bar::size(st, &sh, self.ctx, Island::Pill))));
        } else if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        let ctx = self.ctx;
        let edge = |r: Rect| if layout::near_top(st, ctx, r) { (0.5, 0.0) } else { (0.5, 1.0) };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        self.change_seat(seat.map(|s| (s.0, s.1)), &mut old, st)?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, edge(*r))?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        if first {
            self.carry(st, motion, None, |i| self.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // The open panel that is being pinned stays the same piece of glass.
        if let Some(no) = self.pop.as_ref().filter(|_| panel.is_none()).and_then(|s| st.pin_no(&s.what)) {
            if here.iter().any(|p| st.pin_no(&p.what) == Some(no)) && self.pins.iter().all(|p| p.0 != no) {
                let s = self.pop.take().unwrap();
                self.panels.Children()?.Remove(&s.glass.root)?;
                self.below.Children()?.InsertAtTop(&s.glass.root)?;
                self.pins.push((no, s));
            }
        }
        let mut old = std::mem::take(&mut self.pins);
        let fixed = |p: &Panel| match (p.hold, seat) {
            (Hold::Island(_), Some((_, no, r))) if st.pin_no(&p.what) == Some(no) => Some(r),
            (Hold::At(place), _) => Some(layout::stay(st, cx.ctx, place, views::size(st, &sh, cx.ctx, &p.what))),
            _ => None,
        };
        // Those that have a place keep it, whatever else comes.
        let mut taken: Vec<Rect> = here.iter().filter_map(|p| fixed(p)).collect();
        for p in here {
            let Some(no) = st.pin_no(&p.what) else { continue };
            let (from, r) = match fixed(p) {
                Some(r) => (r, r),
                None => {
                    let size_now = views::size(st, &sh, cx.ctx, &p.what);
                    let mut r = layout::popover(st, cx.ctx, p.from, size_now);
                    r.x = layout::beside(&taken, r, cx.ctx.w);
                    taken.push(r);
                    (p.from, r)
                }
            };
            match old.iter().position(|s| s.0 == no) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    s.update(&cx, &p.what, r, dirty, motion.panel())?;
                    self.pins.push((no, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, edge(r))?;
                    self.below.Children()?.InsertAtTop(&s.glass.root)?;
                    s.glass.pop_in((from.cx() * self.scale, if edge(r).1 == 1.0 { r.bottom() } else { r.y } * self.scale), motion.popover())?;
                    self.pins.push((no, s));
                }
            }
        }
        for (_, s) in old {
            s.glass.pop_out(motion.popover().mul_f32(0.8))?;
            self.leaving.push((s, None));
        }

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            let floats = panel_owner(st, &p.what).is_some();
            let mut r = match &p.what {
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
                _ if floats => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            };
            // Next to the pinned ones, if there is room.
            if floats || st.pin_no(&p.what).is_some() {
                r.x = layout::beside(&taken, r, cx.ctx.w);
            }
            r
        };
        // Without one of its own, it grows from the edge it is at.
        let slots = [(&mut self.pop, floating(&panel, false), None), (&mut self.sheet, floating(&panel, true), Some((0.5, 0.5))), (&mut self.menu, menu, Some((0.0, 0.0))), (&mut self.tip, tip, None)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures.
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| quick).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let anchor = anchor.unwrap_or_else(|| edge(r));
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx(), if anchor.1 == 1.0 { r.bottom() } else { r.y }),
                    };
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.6) } else { motion.popover() };
                    s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time)?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// A panel that grew out of an island has been pinned there, or gives the place back: the same glass goes on as the other.
    fn change_seat(&mut self, seat: Option<(Island, u8)>, bar: &mut Vec<(Island, Surface)>, st: &State) -> Result<()> {
        let was = std::mem::replace(&mut self.seat, seat);
        if was == seat {
            return Ok(());
        }
        if let Some((i, no)) = was {
            let pinned = st.pinned.iter().any(|p| p.monitor == self.m.id && st.pin_no(&p.what) == Some(no));
            if let Some(k) = self.pins.iter().position(|p| p.0 == no).filter(|_| !pinned && bar.iter().all(|b| b.0 != i)) {
                let (_, s) = self.pins.remove(k);
                self.below.Children()?.Remove(&s.glass.root)?;
                let c = Carrier::new(&self.gfx, &s.glass)?;
                self.bars.Children()?.InsertAtTop(&c.visual)?;
                if !self.shows(i) {
                    c.stow()?;
                }
                self.carriers.push((i, c));
                bar.push((i, s));
            }
        }
        if let Some((i, no)) = seat {
            let open = |s: &Surface| st.pin_no(&s.what) == Some(no);
            if let Some(k) = bar.iter().position(|b| b.0 == i && open(&b.1)).filter(|_| self.pins.iter().all(|p| p.0 != no)) {
                let (_, s) = bar.remove(k);
                if let Some(c) = self.carriers.iter().position(|c| c.0 == i) {
                    let (_, c) = self.carriers.remove(c);
                    c.release(&s.glass)?;
                    self.bars.Children()?.Remove(&c.visual)?;
                }
                self.below.Children()?.InsertAtTop(&s.glass.root)?;
                self.pins.push((no, s));
            }
        }
        Ok(())
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if layout::near_top(st, self.ctx, r) { rect(r.x, 0.0, r.w, r.bottom()) } else { rect(r.x, r.y, r.w, self.ctx.h - r.y) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Drop the thumbnail composition device after a display or graphics reset and refresh any open preview.
    pub fn recover_thumbs(&mut self) {
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    /// After the screen was off: nothing may be left halfway.
    pub fn settle(&self) {
        let islands = self.bar.iter().map(|b| &b.1).chain(self.pins.iter().map(|p| &p.1));
        for s in islands.chain([&self.pop, &self.sheet, &self.menu, &self.tip, &self.cargo].into_iter().flatten()) {
            let _ = s.glass.settle();
        }
    }
    /// Rebuild thumbnails only when their composition device has been lost.
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand. They
    /// cannot travel with it: they go when it sets out, and come when it is there.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        let now = Instant::now();
        let there = self.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        let delay = if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().max(there) };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                self.thumbs.clear();
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                if !self.thumbs.any(&list) {
                    // The windows of another app, whose panel this was a moment ago.
                    self.thumbs.clear();
                }
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        // And one at the top, where a tucked island was.
        if self.tucked && !self.kept_off {
            if let Some(s) = self.surface(Slot::Bar(Island::Pill)) {
                let r = px(s.rect, k);
                let strip = (2.0 * k).round().max(2.0) as i32;
                v.push((r.x as i32, 0, r.right() as i32, strip, 0));
            }
        }
        // Of what is a ghost only the pieces beside the window take clicks.
        let mut add = |i: Option<Island>, r: Rect, q: i32| {
            let (l, right, top, bottom) = (r.x as i32, r.right() as i32, r.y as i32, r.bottom() as i32);
            if i.is_none_or(|i| self.catching || !self.ghosts.contains(&i)) {
                return v.push((l, top, right, bottom, q));
            }
            let window = (self.behind.0 - self.m.x, self.behind.1 - self.m.x);
            v.extend(smooth_core::layout::spared((l, right), window).1.into_iter().map(|(l, r)| (l, top, r, bottom, 0)));
        };
        for (i, s) in self.bar.iter().filter(|b| self.shows(b.0) && matches!(b.1.what, What::Island(_))) {
            add(Some(*i), px(self.to_the_edge(st, *i, s.rect), k), 0);
        }
        let panels = self.pins.iter().map(|p| &p.1).chain([&self.pop, &self.sheet, &self.menu].into_iter().flatten()).map(|s| (None, s));
        for (i, s) in self.bar.iter().filter(|b| self.shows(b.0)).map(|b| (Some(b.0), &b.1)).chain(panels) {
            add(i, px(s.rect, k), (views::radius(&s.what, s.rect.h) * k) as i32);
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
            self.sync_input();
        }
    }

    fn sync_input(&mut self) {
        let want = input_needed(self.vanished, self.region.is_empty());
        if want != self.input_visible {
            self.input_visible = want;
            win::visible(self.input, want);
        }
    }
    /// The window that takes the keyboard, which only a visible one can.
    pub fn show_input(&mut self) -> isize {
        if !self.input_visible {
            self.input_visible = true;
            win::visible(self.input, true);
        }
        self.input
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The button for the
    /// desktop has all of its corner.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let corner = i == Island::ShowDesktop && r.right() > self.ctx.w - layout::MARGIN - 1.0;
        let r = if corner { rect(r.x, r.y, self.ctx.w - r.x, r.h) } else { r };
        if layout::near_top(st, self.ctx, r) {
            rect(r.x, 0.0, r.w, r.cy())
        } else {
            rect(r.x, r.cy(), r.w, self.ctx.h - r.cy())
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (no, s) in &mut self.pins {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Pin(*no));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Pin(no) => self.pins.iter().find(|p| p.0 == no).map(|p| &p.1),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    pub fn pins(&self) -> impl Iterator<Item = Slot> + use<'_> {
        // From the top one down.
        self.pins.iter().rev().map(|p| Slot::Pin(p.0))
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Pin(no) => self.pins.iter_mut().find(|p| p.0 == no).map(|p| &mut p.1),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Sheet, Slot::Pop];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        // So does the pill when it speaks beyond a pinned one that has its place.
        let speaks = self.seat.is_some_and(|s| s.0 == Island::Pill);
        let (news, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|b| speaks && b.0 == Island::Pill);
        slots.extend(open.into_iter().chain(news).map(|b| Slot::Bar(b.0)).chain(self.pins()).chain(rest.into_iter().map(|b| Slot::Bar(b.0))));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                self.to_the_edge(st, i, f.rect).contains(x, y).then(|| ((x - f.rect.x).min(f.rect.w - 1.0), f.rect.h / 2.0))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    /// Is this point of the desktop the top edge where the tucked island was?
    pub fn at_top(&self, (x, y): (i32, i32)) -> bool {
        let strip = (6.0 * self.scale).max(4.0) as i32;
        self.tucked && (self.m.y..=self.m.y + strip).contains(&y) && self.island(Island::Pill).is_some_and(|r| {
            let (l, right) = self.ends(r.inset(-PEEK_REACH, 0.0));
            (l..right).contains(&x)
        })
    }
    /// Where an island is, or the pinned panel that has its place.
    pub fn island(&self, i: Island) -> Option<Rect> {
        let seat = || self.seat.filter(|s| s.0 == i).and_then(|s| self.surface(Slot::Pin(s.1)));
        seat().or_else(|| self.surface(Slot::Bar(i))).map(|s| s.rect)
    }

    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            let dy = if layout::near_top(st, self.ctx, s.rect) { -76.0 } else { 76.0 } * self.scale;
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: dy, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    pub fn shows(&self, i: Island) -> bool {
        shows(self.side, self.tucked, i)
    }
    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, tucked: bool, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        let was_tucked = std::mem::replace(&mut self.tucked, tucked);
        if (was, was_tucked) == (side, tucked) {
            return;
        }
        let before = move |i| shows(was, was_tucked, i);
        if shows(side, tucked, Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !before(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(shows(side, tucked, i)).filter(|on| *on != before(i)));
        if side == Side::Gone && was != Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off && self.input_visible {
                win::raise(self.input);
            }
        } else if was == Side::Gone && side != Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        if self.input_visible {
            win::raise(self.input);
        }
    }
    pub fn is_kept_off(&self) -> bool {
        self.kept_off
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    /// Says whether that is new.
    pub fn keep_off(&mut self, st: &State, on: bool) -> bool {
        let changed = std::mem::replace(&mut self.kept_off, on) != on;
        if changed {
            self.mask(st);
        }
        changed
    }
    /// Let what lies over the window in use step back, so that this window can be read and clicked. `window`: where that is on
    /// the desktop; `None` when nothing has to. `news`: the pill has something to say. `at`: the pointer.
    pub fn yield_to(&mut self, st: &State, motion: Motion, window: Option<(i32, i32, i32, i32)>, news: bool, at: (i32, i32)) {
        const BACK: f32 = 0.28;
        // Under the pointer hardly anything stays, or one could not see what one clicks.
        const ASIDE: f32 = 0.10;
        let over = |r: Rect| {
            let ((left, right), r) = (self.ends(r), px(r, self.scale));
            window.is_some_and(|w| lies_under(w, (left, self.m.y + r.y as i32, right, self.m.y + r.bottom() as i32)))
        };
        let resting = self.bar.iter().filter(|b| matches!(b.1.what, What::Island(_)) && !(news && b.0 == Island::Pill));
        let ghosts: Vec<Island> = resting.filter(|b| over(b.1.rect)).map(|b| b.0).collect();
        let behind = window.map_or((0, 0), |w| (w.0, w.2));
        if (&ghosts, behind) != (&self.ghosts, self.behind) {
            self.catching &= !ghosts.is_empty();
            (self.ghosts, self.behind) = (ghosts, behind);
            self.mask(st);
        }
        let under = self.ghost_at(at);
        for (i, c) in &self.carriers {
            let (to, time) = match self.ghosts.contains(i) {
                true if under == Some(*i) => (ASIDE, motion.content_in()),
                true => (BACK, motion.content_in() * 2),
                false => (1.0, motion.content_in()),
            };
            let _ = c.veil(to, time);
        }
    }
    /// From where to where something on the bar goes, on the desktop.
    fn ends(&self, r: Rect) -> (i32, i32) {
        let r = px(r, self.scale);
        (self.m.x + r.x as i32, self.m.x + r.right() as i32)
    }
    /// Take the next click on what is see-through, or give it back.
    pub fn catch(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.catching, on) != on {
            self.mask(st);
        }
    }
    pub fn catching(&self) -> bool {
        self.catching
    }
    pub fn yields(&self) -> bool {
        watched(self.side, self.tucked, &self.ghosts)
    }
    /// What the pointer goes through at this point of the desktop.
    pub fn ghost_at(&self, (x, y): (i32, i32)) -> Option<Island> {
        if x < self.behind.0 || x >= self.behind.1 {
            return None;
        }
        let near = |r: Rect| {
            let (l, right) = self.ends(r);
            let r = px(r, self.scale);
            (l..right).contains(&x) && (self.m.y + r.y as i32..self.m.y + r.bottom() as i32).contains(&y)
        };
        self.bar.iter().find(|b| self.ghosts.contains(&b.0) && self.shows(b.0) && near(b.1.rect)).map(|b| b.0)
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        if self.side != Side::Here {
            self.light(motion, x, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 });
        }
    }
    /// The same answer at the top edge, where an island that stepped aside is called back.
    pub fn touched_top(&mut self, motion: Motion, x: f32) {
        self.light(motion, x, 0.0);
    }
    /// A soft light where the pointer touches an edge. `y` is in pixels of the screen.
    fn light(&mut self, motion: Motion, x: f32, y: f32) {
        let time = motion.bloom();
        if time.is_zero() {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, y, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let dy = if layout::near_top(st, self.ctx, s.rect) { 3.0 } else { -3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&mut self, gone: bool) {
        self.vanished = gone;
        self.sync_input();
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        let islands = self.bar.iter_mut().map(|b| &mut b.1).chain(self.pins.iter_mut().map(|p| &mut p.1));
        for s in islands.chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    // In one of the two.
                    None => [&self.panels, &self.below].into_iter().try_for_each(|v| v.Children().and_then(|k| k.Remove(&s.glass.root))),
                };
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    /// Behind the window of a screenshot, or we would be in the way of the pointer there.
    pub fn lower(&self, below: isize) {
        win::lower(self.input, below);
        win::lower(self.show, self.input);
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            if self.input_visible {
                win::raise(self.input);
            }
        } else if !self.kept_off && self.input_visible {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

/// Decide whether live window previews need a new reveal timer. Repeated refreshes while a popover
/// is still opening must keep the first deadline instead of pushing it forward indefinitely.
fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        // Another refresh arrives before the reveal deadline: keep the original deadline.
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        // Once shown on a healthy device, no extra timer is armed.
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        // Switching to another app reschedules for the new target.
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        // If the preview device is lost (`shown == false`), a refresh schedules recovery immediately.
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let grows_from = |st: &State, w: &What| super::grows_from(st, &Panel::new(w.clone(), 1, Rect::default()));
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Start, What::Home, What::Clips, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Widget(Island::Network)), None);
        }
        // Next to one that was pinned in the place of its island.
        st.pinned = vec![Panel { hold: Hold::Island(Rect::default()), ..Panel::new(What::Home, 1, Rect::default()) }];
        assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), None);
        st.pinned[0].monitor = 2;
        assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), Some(Island::Status));
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
    #[test]
    fn the_island_stays_or_steps_aside_as_chosen() {
        let at_rest = Isle::default();
        assert!(island_on(at_rest));
        let hidden = Isle { away: true, ..at_rest };
        assert!(!island_on(hidden), "it leaves with the bar");
        assert!(island_on(Isle { stays: true, ..hidden }));
        assert!(island_on(Isle { revealed: true, ..hidden }), "and comes back with it");
        let covered = Isle { maximised: true, tuck: true, stays: true, ..at_rest };
        assert!(!island_on(covered));
        assert!(island_on(Isle { maximised: true, ..at_rest }), "only if asked to");
        for wanted in [Isle { peeked: true, ..covered }, Isle { open: true, ..covered }, Isle { news: true, ..covered }] {
            assert!(island_on(wanted), "{wanted:?}");
        }
        let video = Isle { full: true, stays: true, ..at_rest };
        assert!(!island_on(video));
        assert!(island_on(Isle { news: true, ..video }), "the volume still shows");
    }
    #[test]
    fn a_dimmed_island_is_watched_for_the_double_click_while_the_bar_is_hidden() {
        let pill = [Island::Pill];
        assert!(watched(Side::Here, false, &pill));
        assert!(watched(Side::Pill, false, &pill), "the island that stays is dimmed too");
        assert!(!watched(Side::Pill, false, &[Island::Apps]), "nobody sees what is hidden");
        assert!(!watched(Side::Pill, true, &pill));
        assert!(!watched(Side::Here, false, &[]));
    }
    #[test]
    fn each_island_steps_back_only_for_a_window_that_lies_under_it() {
        let island = (800, 8, 1120, 48);
        let pill = |window| lies_under(window, island);
        assert!(pill((0, 0, 1920, 1080)), "a maximised window");
        assert!(pill((0, 0, 1920, 540)), "one that stops far above the bar");
        assert!(!pill((0, 200, 1920, 1080)), "one that begins below the island");
        assert!(!pill((0, 0, 900, 1080)), "too little of the island is over it");
    }
    #[test]
    fn input_window_is_shown_only_when_needed() {
        assert!(input_needed(false, false));
        assert!(!input_needed(false, true));
        assert!(!input_needed(true, false));
        assert!(!input_needed(true, true));
    }
}
