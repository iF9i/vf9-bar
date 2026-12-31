//! Where the islands go: side by side, a row in the middle of the screen and one at each end. On an upright bar a row is
//! a column, and what is a width here is a height there.

use crate::config::Edge;
use crate::{rect, Rect};

/// A place as the bar sees it: where along the bar it begins and how long it is, how far from the edge of the screen it
/// begins and how deep it reaches into it. For a bar that lies those are a width and a height, for an upright one the
/// other way round.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seat {
    pub at: f32,
    pub len: f32,
    pub off: f32,
    pub deep: f32,
}
impl Seat {
    pub fn end(self) -> f32 {
        self.at + self.len
    }
    pub fn middle(self) -> f32 {
        self.at + self.len / 2.0
    }
    /// How far from the edge it ends.
    pub fn far(self) -> f32 {
        self.off + self.deep
    }
}

/// Everything about the bar is said along it and across it, and only here it is known which way that is.
impl Edge {
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
    /// Is the edge at the end of the way across, where the numbers are large?
    fn last(self) -> bool {
        matches!(self, Edge::Bottom | Edge::Right)
    }
    /// A point or a size as `(along, across)`, and such a pair as a point or a size again.
    pub fn turn(self, (x, y): (f32, f32)) -> (f32, f32) {
        if self.upright() {
            (y, x)
        } else {
            (x, y)
        }
    }
    /// So far away from the edge, into the screen.
    pub fn inward(self, by: f32) -> (f32, f32) {
        self.turn((0.0, if self.last() { -by } else { by }))
    }
    /// The same place, but it begins there along the bar.
    pub fn slide(self, r: Rect, at: f32) -> Rect {
        let (x, y) = self.turn((at, self.turn((r.x, r.y)).1));
        rect(x, y, r.w, r.h)
    }
    /// The middle of the side towards the edge, as a part of a width and a height.
    pub fn anchor(self) -> (f32, f32) {
        self.turn((0.5, if self.last() { 1.0 } else { 0.0 }))
    }
    pub fn seat(self, screen: (f32, f32), r: Rect) -> Seat {
        let ((at, y), (len, deep)) = (self.turn((r.x, r.y)), self.turn((r.w, r.h)));
        Seat { at, len, off: if self.last() { self.turn(screen).1 - y - deep } else { y }, deep }
    }
    pub fn place(self, screen: (f32, f32), s: Seat) -> Rect {
        let y = if self.last() { self.turn(screen).1 - s.off - s.deep } else { s.off };
        let ((x, y), (w, h)) = (self.turn((s.at, y)), self.turn((s.len, s.deep)));
        rect(x, y, w, h)
    }
}

/// Left, top, right and bottom, in pixels.
pub type Sides = [i32; 4];

/// Where a maximised window belongs once the room for windows is another one. It reaches beyond the room by its own border,
/// `most` at most and the same on every side. `None` for one that does not fill the old room, such as one that has followed
/// already.
pub fn follow_room(window: Sides, old: Sides, new: Sides, most: i32) -> Option<Sides> {
    let beyond = [old[0] - window[0], old[1] - window[1], window[2] - old[2], window[3] - old[3]];
    let (least, largest) = (*beyond.iter().min()?, *beyond.iter().max()?);
    (old != new && least >= 0 && largest <= most && largest - least <= 2).then(|| std::array::from_fn(|i| window[i] + new[i] - old[i]))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// The three rows of a bar, from left to right: one at each end, and one in the middle of the screen, which steps aside
/// only when one of the others needs the room. When nothing helps they are one long row, and never lie on each other.
pub fn rows<K: Copy>(parts: [&[Item<K>]; 3], width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    // Each with the gap behind it.
    let [left, middle, right] = parts.map(|v| v.iter().map(|i| i.w + gap).sum::<f32>());
    let centred = |w: f32| ((width - w + gap) / 2.0).round();
    let (from, to) = (margin + left, (width - margin + gap - right).floor());
    let starts = if from + middle <= to {
        [margin, centred(middle).min(to - middle).max(from), to]
    } else {
        let x = centred(left + middle + right);
        [x, x + left, x + left + middle]
    };
    let mut out = Vec::with_capacity(parts.iter().map(|p| p.len()).sum());
    for (v, mut x) in parts.into_iter().zip(starts) {
        for i in v {
            out.push(Placed { kind: i.kind, x, w: i.w });
            x += i.w + gap;
        }
    }
    out
}

/// Where a dragged island belongs, held with its middle at `x`: of all the places it could have, the one closest to
/// that. `parts` are the rows without it, `now` is where it was, and so is the answer: which row, and which number in it.
/// What the bar looks like in the meantime plays no part, so nothing can jump to and fro.
pub fn drop_at<K: Copy>(parts: [&[Item<K>]; 3], held: Item<K>, x: f32, now: (usize, usize), width: f32, gap: f32, margin: f32) -> (usize, usize) {
    let away = |(z, n): (usize, usize)| {
        let mut all = parts.map(<[_]>::to_vec);
        all[z].insert(n, held);
        let before: usize = all[..z].iter().map(Vec::len).sum();
        let p = rows([&all[0], &all[1], &all[2]], width, gap, margin)[before + n];
        (p.x + p.w / 2.0 - x).abs()
    };
    let places = (0..3).flat_map(|z| (0..=parts[z].len()).map(move |n| (z, n)));
    // On a full bar the end of one row and the beginning of the next are the same place.
    let least = |p: &(usize, usize)| away(*p) - if *p == now { 1.0 } else { 0.0 };
    places.min_by(|a, b| least(a).total_cmp(&least(b))).unwrap_or(now)
}

/// One island of a bar takes a different width, and those it would touch make room. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(p) = row.iter().find(|p| p.kind == who) else { return row.to_vec() };
    let last = (width - margin - w).max(margin);
    make_room(row, Placed { x: (p.x + (p.w - w) * hold).round().clamp(margin, last), w, ..*p }, width, gap, margin)
}

/// One island of a bar is somewhere else now, or larger, and the others give way as far as it touches them.
pub fn make_room<K: Copy + PartialEq>(row: &[Placed<K>], new: Placed<K>, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == new.kind) else { return row.to_vec() };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x = (x - gap - p.w).min(p.x);
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        x = x.max(p.x);
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

/// `now` is a new order for some of `all`: they share the places they had, and those that are new come last.
pub fn reorder(all: &[String], now: &[String]) -> Vec<String> {
    let mut next = now.iter();
    let mut out: Vec<String> = all.iter().filter_map(|k| if now.contains(k) { next.next() } else { Some(k) }).cloned().collect();
    out.extend(next.cloned());
    out
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

/// How high the window that draws is to be, on a screen of `full`. `rest`: what the bar needs, or `None` while something is open
/// that can be anywhere. It grows at once, and shrinks only when nothing moves any more.
pub fn show_height(now: i32, rest: Option<i32>, full: i32, still: bool) -> i32 {
    let want = rest.map_or(full, |r| r.clamp(1, full.max(1)));
    if want > now || still {
        want
    } else {
        now
    }
}

/// How much of a screen's height is left above the keyboard on it, both as `left, top, right, bottom`.
/// A small keyboard that floats somewhere, or one on another screen, takes nothing.
pub fn above_keyboard(screen: (i32, i32, i32, i32), keyboard: (i32, i32, i32, i32)) -> i32 {
    let (left, top, right, bottom) = screen;
    let whole = bottom - top;
    let across = keyboard.2.min(right) - keyboard.0.max(left);
    let docked = keyboard.1 > top && keyboard.1 < bottom && keyboard.3 >= bottom - 8 && across * 2 > right - left;
    if docked {
        // On a very low screen there is no place for both.
        (keyboard.1 - top).max(whole / 3)
    } else {
        whole
    }
}

/// What a window leaves free of something on the bar, both given as their left and right ends: how much of it lies over
/// the window, 0 to 1, and the pieces that do not.
pub fn spared((l, r): (i32, i32), (wl, wr): (i32, i32)) -> (f32, Vec<(i32, i32)>) {
    let (a, b) = (l.max(wl), r.min(wr));
    if a >= b || l >= r {
        return (0.0, vec![(l, r)]);
    }
    ((b - a) as f32 / (r - l) as f32, [(l, a), (b, r)].into_iter().filter(|p| p.0 < p.1).collect())
}

pub const PANEL_MARGIN: f32 = 8.0;
const PANEL_GAP: f32 = 10.0;

/// The centre and edge of a pin still attached to its island stay put when its page changes size.
pub fn stay(edge: Edge, screen: (f32, f32), place: Rect, size: (f32, f32)) -> Rect {
    let (along, depth) = edge.turn(screen);
    let old = edge.seat(screen, place);
    let (len, deep) = edge.turn(size);
    let len = len.min((along - 2.0 * PANEL_MARGIN).max(1.0));
    let at = (old.middle() - len / 2.0).clamp(PANEL_MARGIN, (along - len - PANEL_MARGIN).max(PANEL_MARGIN));
    let off = old.off.clamp(0.0, (depth - PANEL_MARGIN - deep.min(old.deep)).max(0.0));
    edge.place(screen, Seat { at, len, off, deep: deep.min((depth - off - PANEL_MARGIN).max(1.0)) })
}

/// Distances in interface units from the nearer side on each axis.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Anchor {
    pub right: bool,
    pub bottom: bool,
    pub x: f32,
    pub y: f32,
}

/// The size of a screen and the part available for detached panels.
#[derive(Clone, Copy)]
pub struct PanelArea {
    screen: (f32, f32),
    room: Rect,
}

impl PanelArea {
    pub fn new(screen: (f32, f32), edge: Edge, inset: f32) -> Self {
        let (along, across) = edge.turn(screen);
        let off = inset.max(PANEL_MARGIN).min((across - PANEL_MARGIN - 1.0).max(0.0));
        let room = edge.place(screen, Seat { at: PANEL_MARGIN, off, len: (along - 2.0 * PANEL_MARGIN).max(1.0), deep: (across - off - PANEL_MARGIN).max(1.0) });
        Self { screen, room }
    }

    /// A screen without a bar has Windows' work area instead. Anchors still refer
    /// to the screen so moving the taskbar back restores the original position.
    pub fn work(screen: (f32, f32), work: Rect) -> Self {
        let room = work.inset(PANEL_MARGIN, PANEL_MARGIN);
        Self { screen, room: Rect { w: room.w.max(1.0), h: room.h.max(1.0), ..room } }
    }

    pub fn remember(self, r: Rect) -> Anchor {
        let (right, bottom) = (self.screen.0 - r.right(), self.screen.1 - r.bottom());
        Anchor { right: right < r.x, bottom: bottom < r.y, x: right.min(r.x), y: bottom.min(r.y) }
    }

    pub fn restore(self, a: Anchor, (w, h): (f32, f32)) -> Rect {
        let x = if a.right { self.screen.0 - a.x - w } else { a.x };
        let y = if a.bottom { self.screen.1 - a.y - h } else { a.y };
        self.inside(rect(x, y, w, h))
    }

    pub fn inside(self, r: Rect) -> Rect {
        let b = self.room;
        let (w, h) = (r.w.min(b.w), r.h.min(b.h));
        rect(r.x.clamp(b.x, (b.right() - w).max(b.x)), r.y.clamp(b.y, (b.bottom() - h).max(b.y)), w, h)
    }

    /// The pointer and grip are in the local units of their respective screens.
    pub fn drag(self, (x, y): (f32, f32), grip: (f32, f32), (w, h): (f32, f32)) -> Rect {
        self.inside(rect(x - grip.0.min(w), y - grip.1.min(h), w, h))
    }

    /// Only release attracts a panel. Pick the closest guide on each axis.
    pub fn snap(self, r: Rect, others: &[Rect]) -> Rect {
        fn axis(at: f32, len: f32, whole: f32, start: f32, end: f32, others: impl Iterator<Item = (f32, f32)>) -> f32 {
            let guides = [start, (whole - len) / 2.0, end - len];
            let panels = others.flat_map(|(a, b)| [a - len - PANEL_GAP, b + PANEL_GAP, a, b - len, (a + b - len) / 2.0]);
            guides.into_iter().chain(panels).filter(|&p| p >= start && p + len <= end && (p - at).abs() <= 12.0).min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())).unwrap_or(at)
        }
        let b = self.room;
        let x = axis(r.x, r.w, self.screen.0, b.x, b.right(), others.iter().map(|p| (p.x, p.right())));
        let y = axis(r.y, r.h, self.screen.1, b.y, b.bottom(), others.iter().map(|p| (p.y, p.bottom())));
        self.inside(Rect { x, y, ..r })
    }

    /// Prefer the usual row. If it is full, try the rows above and below every obstacle.
    pub fn clear(self, edge: Edge, taken: &[Rect], want: Rect) -> Rect {
        let screen = self.screen;
        let turn = |r| {
            let s = edge.seat(screen, r);
            rect(s.at, s.off, s.len, s.deep)
        };
        let (w, b) = (turn(self.inside(want)), turn(self.room));
        let shift = b.x - PANEL_MARGIN;
        let width = b.w + 2.0 * PANEL_MARGIN;
        let pins: Vec<_> = taken.iter().copied().map(|p| turn(p).offset(-shift, 0.0)).collect();
        let row = |y| {
            let mut r = Rect { y, ..w }.offset(-shift, 0.0);
            r.x = beside(&pins, r, width);
            fits_between(&pins, r).then_some(r.offset(shift, 0.0))
        };
        let extra = || {
            pins.iter()
                .flat_map(|p| [p.y - PANEL_GAP - w.h, p.bottom() + PANEL_GAP])
                .filter(|y| *y >= b.y && *y + w.h <= b.bottom())
                .filter_map(row)
                .min_by(|a, c| (a.x - w.x).hypot(a.y - w.y).total_cmp(&(c.x - w.x).hypot(c.y - w.y)))
        };
        let Some(r) = row(w.y).or_else(extra) else { return self.inside(want) };
        edge.place(screen, Seat { at: r.x, off: r.y, len: r.w, deep: r.h })
    }
}

pub fn fits_between(taken: &[Rect], r: Rect) -> bool {
    let gap = PANEL_GAP - 0.5;
    taken.iter().all(|t| r.x >= t.right() + gap || r.right() + gap <= t.x || r.y >= t.bottom() + gap || r.bottom() + gap <= t.y)
}

/// Where along the screen a panel goes that must not cover those in `taken`: as close as possible to where it wants to be.
/// Without room for it, it lies there all the same.
pub fn beside(taken: &[Rect], want: Rect, width: f32) -> f32 {
    let free = |x: f32| x >= PANEL_MARGIN && x + want.w <= width - PANEL_MARGIN && fits_between(taken, Rect { x, ..want });
    let next_to = taken.iter().flat_map(|t| [t.right() + PANEL_GAP, t.x - PANEL_GAP - want.w]);
    std::iter::once(want.x).chain(next_to).filter(|x| free(*x)).min_by(|a, b| (a - want.x).abs().total_cmp(&(b - want.x).abs())).unwrap_or(want.x)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pin_crosses_screens_and_remembers_the_nearer_edges() {
        let screen = |w: f32, h: f32, scale: f32| PanelArea::new((w / scale, h / scale), Edge::Top, 70.0);
        let left = screen(1920.0, 1080.0, 1.0);
        let right = screen(2560.0, 1440.0, 2.0);
        let size = (400.0, 300.0);
        let grip = (30.0, 20.0);
        let a = left.drag((1500.0, 750.0), grip, size);
        let b = right.drag(((2060.0 - 1920.0) / 2.0, 200.0 / 2.0), grip, size);
        assert_eq!(b, rect(40.0, 80.0, 400.0, 300.0));
        assert_eq!(right.restore(left.remember(a), size), rect(830.0, 370.0, 400.0, 300.0));
        assert_eq!(left.restore(right.remember(b), size), b);
    }

    #[test]
    fn taskbar_on_any_side_keeps_its_space() {
        for work in [rect(48., 0., 752., 600.), rect(0., 48., 800., 552.), rect(0., 0., 752., 600.), rect(0., 0., 800., 552.)] {
            let a = PanelArea::work((800., 600.), work);
            let b = work.inset(PANEL_MARGIN, PANEL_MARGIN);
            for at in [(-50., -30.), (900., 700.)] {
                let r = a.drag(at, (25., 10.), (240., 180.));
                assert_eq!(a.restore(a.remember(r), (240., 180.)), r);
                assert_eq!(a.snap(r.offset(if at.0 < 0. { 5. } else { -5. }, 0.), &[]), r);
                for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
                    let q = a.clear(edge, &[r], r);
                    assert!(fits_between(&[r], q));
                    assert!(q.x >= b.x && q.y >= b.y && q.right() <= b.right() && q.bottom() <= b.bottom());
                }
            }
            assert_eq!(a.inside(rect(0., 0., 900., 900.)), b);
        }
    }

    #[test]
    fn a_detached_panel_fits_even_after_the_bar_changes_sides() {
        let screen = (900.0, 600.0);
        for edge in [Edge::Left, Edge::Top, Edge::Right, Edge::Bottom] {
            let area = PanelArea::new(screen, edge, 76.0);
            for at in [(-500.0, -500.0), (5000.0, 4000.0)] {
                let r = area.drag(at, (0.0, 0.0), (1200.0, 800.0));
                assert!(r.x >= 8.0 && r.y >= 8.0 && r.right() <= 892.0 && r.bottom() <= 592.0);
                assert_eq!(edge.seat(screen, r).off, 76.0);
            }
        }
    }

    #[test]
    fn a_free_drag_only_snaps_on_release() {
        let area = PanelArea::new((1000.0, 800.0), Edge::Bottom, 70.0);
        let r = area.drag((15.0, 305.0), (0.0, 0.0), (200.0, 200.0));
        assert_eq!(r.x, 15.0);
        assert_eq!(area.snap(r, &[]), rect(8.0, 300.0, 200.0, 200.0));
        let other = rect(90.0, 100.0, 230.0, 300.0);
        assert_eq!(area.snap(rect(333.0, 103.0, 300.0, 100.0), &[other]), rect(330.0, 100.0, 300.0, 100.0));
        assert_eq!(area.snap(rect(95.0, 405.0, 300.0, 100.0), &[other]), rect(90.0, 410.0, 300.0, 100.0));
        assert_eq!(area.snap(rect(120.0, 163.0, 100.0, 100.0), &[]), rect(120.0, 163.0, 100.0, 100.0));
    }

    #[test]
    fn floating_panels_clear_joined_and_detached_ones_on_each_edge() {
        let screen = (900.0, 900.0);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            let area = PanelArea::new(screen, edge, 70.0);
            let at = |off| edge.place(screen, Seat { at: 100.0, len: 650.0, off, deep: 200.0 });
            assert_eq!(area.clear(edge, &[at(8.0), at(218.0)], at(70.0)), at(428.0));
            assert_eq!(area.clear(edge, &[at(450.0)], at(70.0)), at(70.0));
        }
    }

    #[test]
    fn a_window_covers_all_a_part_or_nothing() {
        assert_eq!(spared((100, 200), (0, 500)), (1.0, vec![]));
        assert_eq!(spared((100, 200), (150, 500)), (0.5, vec![(100, 150)]));
        assert_eq!(spared((100, 200), (120, 180)), (0.6, vec![(100, 120), (180, 200)]));
        assert_eq!(spared((100, 200), (200, 500)), (0.0, vec![(100, 200)]));
    }

    use super::*;
    #[test]
    fn a_place_is_the_same_seen_from_every_edge() {
        let screen = (1920.0, 1080.0);
        let seat = Seat { at: 100.0, len: 42.0, off: 8.0, deep: 46.0 };
        for (edge, r, anchor, inward) in [
            (Edge::Bottom, rect(100.0, 1026.0, 42.0, 46.0), (0.5, 1.0), (0.0, -3.0)),
            (Edge::Top, rect(100.0, 8.0, 42.0, 46.0), (0.5, 0.0), (0.0, 3.0)),
            (Edge::Left, rect(8.0, 100.0, 46.0, 42.0), (0.0, 0.5), (3.0, 0.0)),
            (Edge::Right, rect(1866.0, 100.0, 46.0, 42.0), (1.0, 0.5), (-3.0, 0.0)),
        ] {
            assert_eq!((edge.place(screen, seat), edge.seat(screen, r)), (r, seat), "{edge:?}");
            assert_eq!((edge.anchor(), edge.inward(3.0)), (anchor, inward), "{edge:?}");
            assert_eq!(edge.turn(edge.turn((3.0, 4.0))), (3.0, 4.0));
            assert_eq!(edge.slide(r, 7.0), edge.place(screen, Seat { at: 7.0, ..seat }));
        }
        assert_eq!((seat.end(), seat.middle(), seat.far()), (142.0, 121.0, 54.0));
    }
    #[test]
    fn a_docked_keyboard_takes_room_and_a_floating_one_does_not() {
        let screen = (0, 0, 2880, 1920);
        assert_eq!(above_keyboard(screen, (0, 1100, 2880, 1920)), 1100);
        assert_eq!(above_keyboard(screen, (1800, 1300, 2700, 1800)), 1920);
        assert_eq!(above_keyboard(screen, (0, 200, 2880, 1920)), 640);
        // Hidden below the edge, and on the screen next to it.
        assert_eq!(above_keyboard(screen, (0, 1920, 2880, 2700)), 1920);
        assert_eq!(above_keyboard(screen, (2880, 1100, 5760, 1920)), 1920);
        assert_eq!(above_keyboard((-1920, -200, 0, 880), (-1920, 500, 0, 880)), 700);
    }
    #[test]
    fn a_maximised_window_follows_the_room() {
        let (all, taskbar, bar) = ([0, 0, 2560, 1440], [0, 0, 2560, 1392], [0, 0, 2560, 1382]);
        assert_eq!(follow_room([-8, -8, 2568, 1400], taskbar, all, 20), Some([-8, -8, 2568, 1448]));
        assert_eq!(follow_room([-8, -8, 2568, 1448], all, bar, 20), Some([-8, -8, 2568, 1390]));
        assert_eq!(follow_room([0, 0, 2560, 1392], taskbar, bar, 20), Some(bar), "without a border");
        // To the other side of the screen, and on a screen to the left of the main one.
        assert_eq!(follow_room([-1928, 352, 8, 1390], [-1920, 360, 0, 1382], [-1920, 418, 0, 1440], 20), Some([-1928, 410, 8, 1448]));
        // It is there already, it is not that large, it was never the size of the room, or nothing has changed.
        assert_eq!(follow_room([-8, -8, 2568, 1400], bar, taskbar, 20), None);
        assert_eq!(follow_room([100, 100, 900, 700], taskbar, all, 20), None);
        assert_eq!(follow_room([-8, -8, 1288, 1400], taskbar, all, 20), None);
        assert_eq!(follow_room([-8, -8, 2568, 1400], taskbar, taskbar, 20), None);
    }
    #[test]
    fn who_is_away_keeps_the_place() {
        let s = |v: &str| v.chars().map(String::from).collect::<Vec<_>>();
        assert_eq!(reorder(&s("axbyc"), &s("cab")), s("cxayb"));
        assert_eq!(reorder(&s("ax"), &s("nam")), s("nxam"));
        assert_eq!(reorder(&[], &s("ab")), s("ab"));
    }
    #[test]
    fn the_drawing_window_is_no_larger_than_the_bar_at_rest() {
        assert_eq!(show_height(1080, Some(94), 1080, true), 94);
        // A panel opens: there is room before it is drawn. It closes: the room stays until it is gone.
        assert_eq!(show_height(94, None, 1080, false), 1080);
        assert_eq!(show_height(1080, Some(94), 1080, false), 1080);
        // A notification makes the pill taller.
        assert_eq!(show_height(94, Some(110), 1080, false), 110);
        assert_eq!(show_height(94, Some(2000), 1080, true), 1080);
    }
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    fn row(items: &[Item<char>], width: f32) -> Vec<Placed<char>> {
        rows([&[], items, &[]], width, 8.0, 8.0)
    }
    fn names(p: &[Placed<char>]) -> String {
        p.iter().map(|p| p.kind).collect()
    }
    #[test]
    fn the_middle_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            // Too narrow a screen loses the same on both sides.
            for w in [1920.0, 400.0] {
                let p = row(&items, w);
                let last = p.last().unwrap();
                assert!(even(&p) && p.len() == items.len(), "{p:?}");
                assert!((p[0].x - (w - last.x - last.w)).abs() <= 1.0, "{p:?}");
            }
        }
    }
    #[test]
    fn the_rows_at_the_ends_stay_there() {
        let (l, m, r) = ([it('d', 100.0)], [it('p', 200.0), it('a', 300.0)], [it('t', 60.0), it('s', 140.0)]);
        let p = rows([&l, &m, &r], 1920.4, 8.0, 8.0);
        assert_eq!((names(&p).as_str(), p[0].x, p[1].x, p[4].x + p[4].w), ("dpats", 8.0, 706.0, 1912.0));
        // Too little room for the middle to be in the middle: it goes as far aside as it has to.
        let p = rows([&l, &m, &r], 900.0, 8.0, 8.0);
        assert_eq!((p[0].x, p[1].x, p[3].x, p[2].x + p[2].w), (8.0, 168.0, 684.0, 676.0));
        for w in (300..2000).step_by(7) {
            for parts in [[&l[..], &m, &r], [&l, &m, &[]], [&[], &m, &r], [&m, &[], &l], [&[], &[], &m]] {
                let p = rows(parts, w as f32, 8.0, 8.0);
                assert!(p.windows(2).all(|w| w[1].x - w[0].x - w[0].w >= 8.0), "{p:?} on {w}");
                let all: f32 = p.iter().map(|p| p.w + 8.0).sum::<f32>() + 8.0;
                assert!(all > w as f32 || p[0].x >= 8.0 && p.iter().all(|p| p.x + p.w <= w as f32 - 8.0), "{p:?} on {w}");
            }
        }
    }
    #[test]
    fn a_dragged_island_takes_the_place_closest_to_the_hand() {
        let (l, m, r) = ([it('d', 100.0)], [it('p', 200.0), it('a', 300.0)], [it('s', 140.0)]);
        let at = |held, parts, x, now| drop_at(parts, held, x, now, 1920.0, 8.0, 8.0);
        let c = |x| at(it('c', 120.0), [&l, &m, &r], x, (1, 2));
        // From one end of the bar to the other.
        let mut way: Vec<_> = (0..1920).map(|x| c(x as f32)).collect();
        way.dedup();
        assert_eq!(way, [(0, 0), (0, 1), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1)]);
        // With nothing at the end yet, it is enough to come closer to that than to the row in the middle.
        assert_eq!(at(it('p', 200.0), [&[], &m[1..], &[]], 350.0, (1, 0)), (0, 0));
        assert_eq!(at(it('p', 200.0), [&[], &m[1..], &[]], 600.0, (1, 0)), (1, 0));
        // What is held at its far end can still be pushed into the corner of a narrow screen.
        let wide = |x, now| drop_at([&[], &[it('s', 230.0), it('p', 230.0)], &[]], it('a', 700.0), x, now, 1366.0, 8.0, 8.0);
        assert_eq!((wide(445.0, (1, 0)), wide(370.0, (1, 0)), wide(1000.0, (1, 0))), ((1, 0), (0, 0), (2, 0)));
        // Where two places are the same nobody moves for nothing.
        let full = |now| drop_at([&[it('d', 400.0)], &[it('p', 392.0)], &[]], it('c', 176.0), 504.0, now, 1000.0, 8.0, 8.0);
        assert_eq!((full((0, 1)), full((1, 0))), ((0, 1), (1, 0)));
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn a_panel_at_one_end_leaves_the_others_alone_until_it_touches_them() {
        let r = rows([&[it('d', 100.0)], &[it('p', 200.0)], &[it('t', 60.0), it('s', 140.0)]], 1920.0, 8.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1920.0, 8.0, 8.0);
        assert_eq!((&p[..2], p[2].x, p[3].x), (&r[..2], 1444.0, 1512.0));
        let p = grow(&r, 'd', 1000.0, 0.0, 1920.0, 8.0, 8.0);
        assert_eq!((p[0].x, p[1].x, &p[2..]), (8.0, 1016.0, &r[2..]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(names(&p), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
}
