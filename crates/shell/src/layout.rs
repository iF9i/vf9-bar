//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Centre, Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, row_around, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// From this shape on (21:9 and wider) a row with unequal sides looks lopsided.
const WIDE: f32 = 2.2;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// A group left out of the row must not fit again just because we stopped asking for its figures.
pub fn keep_widths(st: &mut State, sh: &Shared, ctx: Ctx, ask: smooth_platform::stats::Ask) {
    let skipped = |i: &Island| match i {
        Island::Cpu => st.cfg.bar.temperatures && !ask.sensors,
        Island::Gpu => !ask.gpu,
        Island::Disk => !ask.disks,
        _ => false,
    };
    for i in st.cfg.bar.glasses() {
        if !st.cfg.bar.parts(&i).iter().any(skipped) {
            st.hidden_widths.remove(&i);
        } else if !st.hidden_widths.contains_key(&i) {
            let width = bar::size(st, sh, ctx, i).0;
            st.hidden_widths.insert(i, width);
        }
    }
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = st.cfg.bar.glasses();
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let home = st.cfg.bar.floats_home();
    let width = |i| st.hidden_widths.get(&i).copied().unwrap_or_else(|| bar::size(st, sh, *ctx, i).0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { width(*i) } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed, or no battery is low.
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Batteries) || i.w > 0.0);
    // As an island, home has a place of its own at the top.
    items.retain(|i| !(home && i.kind == Island::Pill));
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + bar::SLOT, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let corner = items.pop_if(|i| i.kind == Island::ShowDesktop).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    let whole = match st.cfg.bar.centre {
        Centre::Auto => ctx.w / ctx.h >= WIDE,
        Centre::Home => false,
        Centre::Bar => true,
    };
    let lay = |items: &[Item<Island>]| if whole { row(items, ctx.w, GAP) } else { row_around(items, Island::Pill, ctx.w, GAP, MARGIN) };
    let mut placed = lay(&items);
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = lay(&items);
        }
        room
    });
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    let mut out: Vec<_> = placed.into_iter().map(place).collect();
    if home {
        let (w, h) = match grown {
            Some((Island::Pill, s)) => s,
            _ => (bar::size(st, sh, *ctx, Island::Pill).0, bar::pill_height(st)),
        };
        let y = if st.cfg.bar.island_floating { MARGIN } else { 0.0 };
        out.push((Island::Pill, rect(((ctx.w - w) / 2.0).round(), y, w, h)));
    }
    out
}

/// Whether something there belongs to the top edge.
pub fn near_top(st: &State, ctx: Ctx, r: Rect) -> bool {
    if st.cfg.bar.floats_home() {
        r.y <= ctx.h - r.bottom()
    } else {
        st.cfg.bar.edge == Edge::Top
    }
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = MARGIN + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if near_top(st, ctx, from) { inset } else { ctx.h - inset - h };
    rect(x, y, w, h)
}

/// A panel stays where it is, even if it is of another size by now.
pub fn stay(st: &State, ctx: Ctx, place: Rect, s: (f32, f32)) -> Rect {
    let x = (place.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    // From its edge on, which is as much as it had when it opened.
    let bottom = !near_top(st, ctx, place);
    let edge = if bottom { place.bottom().min(ctx.h - MARGIN) } else { place.y.max(MARGIN) };
    let h = s.1.min(if bottom { edge - MARGIN } else { ctx.h - MARGIN - edge }).max(1.0);
    rect(x, if bottom { edge - h } else { edge }, s.0, h)
}

/// Move the row so that one of it stays around `x`, whatever else came or went. Only as far as nobody leaves the screen.
pub fn hold(row: &mut [(Island, Rect)], who: Island, x: f32, ctx: Ctx) {
    let Some(now) = row.iter().find(|p| p.0 == who).map(|p| p.1.cx()) else { return };
    let corner = |p: &(Island, Rect)| p.0 == Island::ShowDesktop && p.1.right() > ctx.w - MARGIN - 1.0;
    let end = row.iter().filter(|p| corner(p)).map(|p| p.1.x - GAP).fold(ctx.w - MARGIN, f32::min);
    let (from, to) = row.iter().filter(|p| !corner(p)).fold((f32::MAX, 0.0f32), |m, p| (m.0.min(p.1.x), m.1.max(p.1.right())));
    let by = (x - now).min(end - to).max(MARGIN - from).round();
    row.iter_mut().filter(|p| !corner(p)).for_each(|p| p.1.x += by);
}

/// The pill has something to say while a pinned panel has its place: it shows on the far side of that panel, or over the end of it.
pub fn beyond(st: &State, ctx: Ctx, panel: Rect, s: (f32, f32)) -> Rect {
    let y = if near_top(st, ctx, panel) { panel.bottom() + GAP } else { panel.y - GAP - s.1 };
    rect((panel.cx() - s.0 / 2.0).round(), y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}

/// Where along the screen a panel goes that must not cover those in `taken`: as close as possible to where it wants to be.
/// Without room for it, it lies there all the same.
pub fn beside(taken: &[Rect], want: Rect, width: f32) -> f32 {
    const GAP: f32 = 10.0;
    let free = |x: f32| x >= MARGIN && x + want.w <= width - MARGIN && taken.iter().all(|t| x >= t.right() + GAP - 0.5 || x + want.w <= t.x - GAP + 0.5);
    let next_to = taken.iter().flat_map(|t| [t.right() + GAP, t.x - GAP - want.w]);
    std::iter::once(want.x).chain(next_to).filter(|x| free(*x)).min_by(|a, b| (a - want.x).abs().total_cmp(&(b - want.x).abs())).unwrap_or(want.x)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if near_top(st, ctx, from) { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap } else { from.y.min(bottom + 3.0) - gap - s.1 };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = !near_top(st, ctx, rect(x, y, 0.0, 0.0));
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn batteries_only_when_low_take_no_space_until_then() {
        use smooth_core::batteries::Device;
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        let memory = bar::size(&st, &sh, ctx, Island::Memory).0;
        st.cfg.bar.order.push(Island::Batteries);
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|p| p.0 == Island::Batteries), "it says what it is before anything was found");
        st.cfg.bar.batteries = smooth_core::config::BatteryShows::Low;
        let mut mouse = |level| st.batteries.all = Some(vec![Device { id: "m".into(), level, ..Default::default() }]);
        mouse(40);
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.cfg.bar.join(Island::Memory, Island::Batteries);
        assert_eq!(bar::size(&st, &sh, ctx, Island::Memory).0, memory, "no empty part, and no line before it");
        st.cfg.bar.split(Island::Memory);
        st.batteries.all.as_mut().unwrap()[0].level = 9;
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|p| p.0 == Island::Batteries && p.1.w > 60.0));
    }

    #[test]
    fn a_hidden_group_does_not_shrink_between_samples() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.temperatures = true;
        st.cfg.bar.join(Island::Cpu, Island::Memory);
        st.stats.processor.sensors.temperature = Some(65.0);
        let width = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().find(|p| p.0 == Island::Cpu).unwrap().1.w;
        let hot = width(&st, &mut ctx);
        keep_widths(&mut st, &sh, ctx, Default::default());
        st.stats = Default::default();
        assert_eq!(width(&st, &mut ctx), hot);
        keep_widths(&mut st, &sh, ctx, smooth_platform::stats::Ask { sensors: true, ..Default::default() });
        assert!(width(&st, &mut ctx) < hot);
    }

    #[test]
    fn the_island_sits_on_top_and_the_rest_stays_below() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.island = true;
        let row = islands(&st, &sh, &mut ctx, None);
        let pill = row.iter().find(|p| p.0 == Island::Pill).unwrap().1;
        assert!(pill.y == 0.0 && (pill.cx() - 960.0).abs() <= 1.0, "{pill:?}");
        assert!(row.iter().filter(|p| p.0 != Island::Pill).all(|p| p.1.cy() > ctx.h / 2.0));
        assert!(popover(&st, ctx, pill, (456.0, 700.0)).y >= pill.bottom() + 10.0, "what opens from the island goes down");
        let apps = row.iter().find(|p| p.0 == Island::Apps).unwrap().1;
        assert!(popover(&st, ctx, apps, (640.0, 600.0)).bottom() <= apps.y, "what opens from the bar goes up");
        let open = islands(&st, &sh, &mut ctx, Some((Island::Pill, (456.0, 700.0))));
        let home = open.iter().find(|p| p.0 == Island::Pill).unwrap().1;
        assert_eq!((home.y, home.w, home.h), (0.0, 456.0, 700.0));
        let below = |v: &[(Island, Rect)]| v.iter().filter(|p| p.0 != Island::Pill).copied().collect::<Vec<_>>();
        assert_eq!(below(&open), below(&row), "the bar does not move when the island opens");
    }

    #[test]
    fn a_floating_island_hangs_below_the_top_edge() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        (st.cfg.bar.island, st.cfg.bar.island_floating) = (true, true);
        let find = |v: Vec<(Island, Rect)>| v.into_iter().find(|p| p.0 == Island::Pill).unwrap().1;
        assert_eq!(find(islands(&st, &sh, &mut ctx, None)).y, MARGIN);
        let open = find(islands(&st, &sh, &mut ctx, Some((Island::Pill, (400.0, 500.0)))));
        assert_eq!((open.y, open.h), (MARGIN, 500.0));
    }

    #[test]
    fn the_island_says_only_what_was_chosen() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.island = true;
        st.battery = Some(smooth_platform::power::Battery { percent: 50, charging: false, plugged: false, saver: false, minutes: None });
        let width = |st: &State| bar::size(st, &sh, ctx, Island::Pill).0;
        let all = width(&st);
        st.cfg.bar.island_battery = false;
        let bare = width(&st);
        assert!(bare < all);
        st.cfg.bar.island_date = true;
        assert!(width(&st) > bare);
    }

    #[test]
    fn start_stays_at_the_bottom_with_an_island() {
        use crate::overlay::{button_of, grows_from, Panel};
        use crate::state::What;
        let (_, mut st) = screen(1920.0, 1080.0);
        let (start, home) = (Panel::new(What::Start, 0, Rect::default()), Panel::new(What::Home, 0, Rect::default()));
        st.cfg.bar.island = true;
        assert_eq!((grows_from(&st, &start), button_of(&st, &What::Start)), (None, Island::Apps));
        assert_eq!(grows_from(&st, &home), Some(Island::Pill));
        st.cfg.bar.floating_panels = true;
        assert_eq!(grows_from(&st, &home), Some(Island::Pill), "the island has no icons to keep still, so it opens up itself");
        st.cfg.bar.floating_panels = false;
        st.cfg.bar.edge = Edge::Top;
        assert_eq!(grows_from(&st, &start), Some(Island::Pill), "with the whole bar on top nothing changes");
    }

    #[test]
    fn joined_parts_share_one_place_on_both_edges() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let separate = [Island::Cpu, Island::Memory].map(|i| bar::size(&st, &sh, ctx, i).0);
        st.cfg.bar.join(Island::Cpu, Island::Memory);
        for edge in [Edge::Top, Edge::Bottom] {
            st.cfg.bar.edge = edge;
            let row = islands(&st, &sh, &mut ctx, None);
            assert!(!row.iter().any(|p| p.0 == Island::Memory));
            let r = row.iter().find(|p| p.0 == Island::Cpu).unwrap().1;
            assert!(r.w > separate[0] && r.w < separate.iter().sum());
            assert_eq!(r.cy() < ctx.h / 2.0, edge == Edge::Top);
        }
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn a_pinned_panel_stays_and_the_pill_speaks_beyond_it() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let place = rect(700.0, 8.0, 456.0, 700.0);
        st.cfg.bar.edge = Edge::Top;
        assert_eq!(stay(&st, ctx, place, (456.0, 700.0)), place);
        assert_eq!(stay(&st, ctx, place, (456.0, 500.0)), rect(700.0, 8.0, 456.0, 500.0));
        assert_eq!(stay(&st, ctx, rect(700.0, 70.0, 456.0, 600.0), (456.0, 1500.0)), rect(700.0, 70.0, 456.0, 1002.0), "never over the bar");
        assert_eq!(beyond(&st, ctx, place, (200.0, 46.0)), rect(828.0, 716.0, 200.0, 46.0));
        assert_eq!(beyond(&st, ctx, rect(700.0, 8.0, 456.0, 1060.0), (200.0, 46.0)).bottom(), ctx.h - MARGIN, "never off the screen");
        st.cfg.bar.edge = Edge::Bottom;
        let place = rect(700.0, 372.0, 456.0, 700.0);
        assert_eq!(stay(&st, ctx, place, (456.0, 500.0)).bottom(), place.bottom());
        assert_eq!(beyond(&st, ctx, place, (200.0, 46.0)).bottom(), place.y - GAP);
    }
    #[test]
    fn the_row_moves_around_the_one_that_stays() {
        let (ctx, _) = screen(1000.0, 800.0);
        let row = [
            (Island::Memory, rect(200.0, 0.0, 100.0, 40.0)),
            (Island::Pill, rect(308.0, 0.0, 400.0, 40.0)),
            (Island::Apps, rect(716.0, 0.0, 200.0, 40.0)),
            (Island::ShowDesktop, rect(952.0, 0.0, 40.0, 40.0)),
        ];
        let at = |x: f32| {
            let mut r = row;
            hold(&mut r, Island::Pill, x, ctx);
            r.map(|p| p.1.x)
        };
        assert_eq!(at(508.0), [200.0, 308.0, 716.0, 952.0]);
        assert_eq!(at(488.0), [180.0, 288.0, 696.0, 952.0]);
        assert_eq!(at(900.0), [228.0, 336.0, 744.0, 952.0], "up to the corner");
        assert_eq!(at(0.0)[0], MARGIN);
    }
    #[test]
    fn pinned_panels_stand_next_to_each_other() {
        let (w, at) = (1920.0, |x: f32, w: f32| rect(x, 200.0, w, 800.0));
        let home = at(900.0, 456.0);
        assert_eq!(beside(&[], home, w), 900.0);
        let quick = beside(&[home], at(700.0, 384.0), w);
        assert_eq!(quick, 900.0 - 10.0 - 384.0, "on the side it is closer to");
        let more = beside(&[home, at(quick, 384.0)], at(800.0, 404.0), w);
        assert_eq!(more, home.right() + 10.0);
        let all = [home, at(quick, 384.0), at(more, 404.0)];
        assert_eq!(beside(&all, at(1000.0, 384.0), w), quick - 10.0 - 384.0);
        assert_eq!(beside(&all, at(1000.0, 700.0), w), 1000.0, "no room anywhere");
    }
    #[test]
    fn a_wide_screen_centres_the_whole_bar_and_others_keep_home_in_the_middle() {
        use smooth_core::config::Centre;
        let sh = shared();
        let off = |w: f32, h: f32, centre: Centre| {
            let (mut ctx, mut st) = screen(w, h);
            st.cfg.bar.centre = centre;
            let v = islands(&st, &sh, &mut ctx, None);
            let pill = v.iter().find(|p| p.0 == Island::Pill).unwrap().1.cx() - w / 2.0;
            let whole = (v[0].1.x + v[v.len() - 1].1.right()) / 2.0 - w / 2.0;
            (pill.abs() <= 1.0, whole.abs() <= 1.0)
        };
        assert_eq!(off(1920.0, 1080.0, Centre::Auto), (true, false));
        assert_eq!(off(3440.0, 1440.0, Centre::Auto), (false, true));
        assert_eq!(off(3440.0, 1440.0, Centre::Home), (true, false));
        assert_eq!(off(1920.0, 1080.0, Centre::Bar), (false, true));
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && last.right() <= w - MARGIN, "{first:?} {last:?} on {w}");
            // The pill is in the middle, unless one side needs the row up against the other edge.
            let pill = v.iter().find(|i| i.0 == Island::Pill).unwrap().1;
            assert!((pill.cx() - w / 2.0).abs() <= 1.0 || first.x - MARGIN <= 1.0 || w - MARGIN - last.right() <= 1.0, "{pill:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
