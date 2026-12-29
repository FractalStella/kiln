//! Words on the canvas: a press picks, starts or types in them, their handles size, turn and bend them, and the caret and
//! the frame are drawn over them.
use super::super::cursor::Look as Pointer;
use super::super::transform::handle_box;
use super::*;
use crate::gfx::lettering::bubble::Tail;
use crate::gfx::lettering::layout::{Laid, Place, in_place};
use eframe::egui::{Event, PointerButton, Shape, Stroke, pos2, vec2};

/// How close to a handle, on screen, a press takes it.
const GRAB: f32 = 12.0;
/// How far outside the frame the handles for turning and for a new tail stand, on screen.
const OUT: f32 = 28.0;
/// A bubble narrower or lower than this, on screen, has no handles on those sides.
const SMALL: f32 = 60.0;
/// A press that moves less than this, on screen, is a click.
pub(super) const SLOP: f32 = 4.0;
/// How near the canvas's middle a dragged block is pulled onto it, on screen.
const PULL: f32 = 6.0;
/// The steps a turn takes with Shift, in degrees.
const TURN_STEP: f32 = 15.0;

/// A handle of the picked block.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Handle {
    Corner(f32, f32),
    Side(f32, f32),
    Turn,
    Tail(usize),
    NewTail,
    Curve(usize),
}

/// What a drag changes.
pub(super) enum Grip {
    /// Marks letters.
    Mark,
    /// Moves the block; let go where it was taken, it is a click that puts the caret there.
    Move {
        from: Pt,
        was: Pt,
        moved: bool,
        caret: usize,
    },
    /// Scales it round the far corner `k`, which is at `far`; the press was `reach` from it.
    Scale {
        k: Pt,
        far: Pt,
        reach: f32,
        was: Box<Block>,
    },
    /// Pulls one side.
    Side {
        side: Pt,
        was: Box<Block>,
    },
    Turn {
        middle: Pt,
        from: f32,
        was: f32,
    },
    Tail(usize),
    Curve(usize),
    /// Draws the width of a new block.
    Width {
        from: Pt,
    },
}

fn far(a: Pt, b: Pt) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The middle and half size of the block's frame, from where it is held, before it is turned.
fn frame(b: &Block, l: &Laid) -> (Pt, Pt) {
    let size = b.size();
    if let Some(bubble) = &b.bubble {
        return ([0.0; 2], bubble.half(l, size));
    }
    let hold = crate::gfx::lettering::layout::hold(b);
    let (room, least) = (size * 0.12, size * 0.3);
    let part = |i: usize| (0.5 - hold[i]) * l.size[i];
    ([part(0), part(1)], [0, 1].map(|i| (l.size[i] / 2.0 + room).max(least)))
}

fn corner(b: &Block, l: &Laid, k: Pt) -> Pt {
    let (c, h) = frame(b, l);
    Place::of(b, l).turned([c[0] + k[0] * h[0], c[1] + k[1] * h[1]])
}

/// The byte the caret goes to for a press at `p` of the picture.
fn caret_at(b: &Block, l: &Laid, p: Pt) -> usize {
    let place = Place::of(b, l);
    if !place.bends() {
        return l.hit(place.back(p));
    }
    let spot = |s: &crate::gfx::lettering::layout::Stop| {
        let line = &l.lines[s.line];
        far(place.out(l.point(s.line, s.along, (line.down - line.up) / 2.0)), p)
    };
    l.stops.iter().min_by(|a, b| spot(a).total_cmp(&spot(b))).map_or(0, |s| s.at)
}

impl Paint {
    fn letter_point(&self, p: Pos2) -> Pt {
        self.to_texel_f(p).into()
    }

    /// The handles of the picked block, on the picture.
    fn letter_handles(&self) -> Vec<(Handle, Pt)> {
        let t = &self.text;
        if t.at.is_none() {
            return vec![];
        }
        let (b, l) = (&t.block, laid(&t.block));
        let mut out = vec![];
        let place = Place::of(b, &l);
        if let Some(bubble) = &b.bubble {
            out.extend(bubble.tails.iter().enumerate().map(|(n, t)| (Handle::Tail(n), place.turned(t.tip))));
        }
        if b.warp == Warp::Curve {
            out.extend(b.curve.iter().enumerate().map(|(n, p)| (Handle::Curve(n), place.turned(*p))));
        }
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            out.push((Handle::Corner(x, y), corner(b, &l, [x, y])));
        }
        let sides: &[(f32, f32)] = match (&b.bubble, b.warp, b.column) {
            (Some(_), ..) => &[(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)],
            (None, Warp::None, false) => &[(-1.0, 0.0), (1.0, 0.0)],
            (None, Warp::None, true) => &[(0.0, -1.0), (0.0, 1.0)],
            _ => &[],
        };
        // On a small bubble they would cover the words: its corners do.
        let small = frame(b, &l).1.map(|half| b.bubble.is_some() && half * 2.0 * self.view.zoom < SMALL);
        let sides = sides.iter().filter(|(x, _)| !small[usize::from(*x != 0.0)]);
        out.extend(sides.map(|(x, y)| (Handle::Side(*x, *y), corner(b, &l, [*x, *y]))));
        let (c, h) = frame(b, &l);
        let gap = OUT / self.view.zoom;
        out.push((Handle::Turn, place.turned([c[0], c[1] - h[1] - gap])));
        if b.bubble.is_some() {
            out.push((Handle::NewTail, place.turned([c[0], c[1] + h[1] + gap])));
        }
        out
    }

    fn letter_handle(&self, p: Pos2) -> Option<Handle> {
        let all = self.letter_handles().into_iter().map(|(h, at)| (h, self.letter_screen(at).distance(p)));
        all.filter(|(_, d)| *d <= GRAB).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(h, _)| h)
    }

    /// The Text tool's part of a canvas event; `inside` is whether a press may start on the canvas. True when used.
    pub(in super::super) fn letter_event(&mut self, e: &Event, d: &mut Doc, inside: bool, mods: egui::Modifiers) -> bool {
        if self.tool != Tool::Text || self.pick.xform.is_some() || self.live.is_some() || self.drag.is_some() {
            return false;
        }
        match e {
            Event::PointerButton { pos, button: button @ (PointerButton::Primary | PointerButton::Secondary), pressed: true, .. }
                // Alt picks a colour, unless a handle is there.
                if inside && (!mods.alt || self.letter_handle(*pos).is_some()) =>
            {
                self.letter_press(d, *pos, *button == PointerButton::Secondary, mods.shift);
                true
            }
            Event::PointerMoved(pos) if self.text.grip.is_some() => {
                self.letter_drag(d, *pos, mods);
                true
            }
            Event::PointerButton { button: PointerButton::Primary | PointerButton::Secondary, pressed: false, .. } => self.letter_release(),
            _ => false,
        }
    }

    fn letter_press(&mut self, d: &mut Doc, pos: Pos2, second: bool, shift: bool) {
        let p = self.letter_point(pos);
        if let Some(h) = self.letter_handle(pos) {
            return self.letter_grab(h, p);
        }
        let hit = topmost(d, |t| draw::block_at(t, p));
        let Some((k, n)) = hit else {
            let (_, p) = self.snapped(d, self.to_texel(pos), self.to_texel_f(pos), None);
            self.letter_new(d, p.into(), second, shift);
            self.text.grip = Some(Grip::Width { from: p.into() });
            return;
        };
        let uid = d.stack.list[k].uid;
        if self.text.at != Some((uid, n)) {
            // An empty layer that is left goes, so the one that was hit is looked up again.
            self.letter_leave(d);
            let Some(k) = d.stack.list.iter().position(|l| l.uid == uid) else { return };
            d.stack.switch(&mut d.buf, k);
            let Some(b) = d.stack.list[k].text.as_ref().and_then(|t| t.blocks.get(n)) else { return };
            self.text.block = b.clone();
            self.text.pick(uid, n);
            self.text.looked = Some(uid);
        }
        let t = &mut self.text;
        let l = laid(&t.block);
        let caret = caret_at(&t.block, &l, p);
        let q = Place::of(&t.block, &l).back(p);
        let on_words = Place::of(&t.block, &l).bends() || q[0] >= 0.0 && q[1] >= 0.0 && q[0] <= l.size[0] && q[1] <= l.size[1];
        if t.typing && on_words {
            (t.caret, t.goal, t.focus) = (caret, None, true);
            if !shift {
                t.anchor = caret;
            }
            t.grip = Some(Grip::Mark);
        } else {
            t.fresh = true;
            t.grip = Some(Grip::Move { from: p, was: t.block.at, moved: false, caret });
        }
    }

    fn letter_grab(&mut self, h: Handle, p: Pt) {
        let t = &mut self.text;
        t.fresh = true;
        let l = laid(&t.block);
        let was = || Box::new(t.block.clone());
        let grip = match h {
            Handle::Corner(x, y) => {
                let k = [-x, -y];
                let far_corner = corner(&t.block, &l, k);
                Grip::Scale { k, far: far_corner, reach: far(p, far_corner).max(1.0), was: was() }
            }
            Handle::Side(x, y) => Grip::Side { side: [x, y], was: was() },
            Handle::Turn => {
                let middle = corner(&t.block, &l, [0.0; 2]);
                Grip::Turn { middle, from: (p[1] - middle[1]).atan2(p[0] - middle[0]), was: t.block.turn }
            }
            Handle::Tail(n) => Grip::Tail(n),
            Handle::Curve(n) => Grip::Curve(n),
            Handle::NewTail => {
                let tip = Place::of(&t.block, &l).unturned(p);
                let Some(b) = &mut t.block.bubble else { return };
                // The next tail is like the last one.
                b.tails.push(Tail { tip, ..b.tails.last().cloned().unwrap_or_default() });
                Grip::Tail(b.tails.len() - 1)
            }
        };
        t.grip = Some(grip);
    }

    fn letter_drag(&mut self, d: &Doc, pos: Pos2, mods: egui::Modifiers) {
        let (p, zoom) = (self.letter_point(pos), self.view.zoom);
        let t = &mut self.text;
        let Some(mut grip) = t.grip.take() else { return };
        let l = laid(&t.block);
        match &mut grip {
            Grip::Mark => t.caret = caret_at(&t.block, &l, p),
            Grip::Move { from, was, moved, .. } => {
                *moved |= far(p, *from) * zoom > SLOP;
                if *moved {
                    let mut by = [p[0] - from[0], p[1] - from[1]];
                    if mods.shift {
                        by[usize::from(by[0].abs() > by[1].abs())] = 0.0;
                    }
                    t.block.at = [(was[0] + by[0]).round(), (was[1] + by[1]).round()];
                    let middle = corner(&t.block, &l, [0.0; 2]);
                    for (i, whole) in [d.buf.w, d.buf.h].into_iter().enumerate() {
                        let off = whole as f32 / 2.0 - middle[i];
                        t.centred[i] = !mods.command && off.abs() * zoom < PULL;
                        if t.centred[i] {
                            t.block.at[i] = (t.block.at[i] + off).round();
                        }
                    }
                }
            }
            Grip::Scale { k, far: fixed, reach, was } => {
                let mut b = (**was).clone();
                b.scale((far(p, *fixed) / *reach).max(0.01));
                // The far corner stays where it was.
                let now = corner(&b, &laid(&b), *k);
                b.at = [(b.at[0] + fixed[0] - now[0]).round(), (b.at[1] + fixed[1] - now[1]).round()];
                t.block = b;
            }
            Grip::Side { side, was } => t.block = pulled(was, *side, p),
            Grip::Turn { middle, from, was } => {
                let by = ((p[1] - middle[1]).atan2(p[0] - middle[0]) - *from).to_degrees();
                let turn = *was + by;
                let turn = if mods.shift { (turn / TURN_STEP).round() * TURN_STEP } else { turn.round() };
                in_place(&mut t.block, |b| b.turn = (turn + 180.0).rem_euclid(360.0) - 180.0);
            }
            Grip::Tail(n) => {
                let tip = Place::of(&t.block, &l).unturned(p);
                if let Some(tail) = t.block.bubble.as_mut().and_then(|b| b.tails.get_mut(*n)) {
                    tail.tip = tip;
                }
            }
            Grip::Curve(n) => t.block.curve[*n] = Place::of(&t.block, &l).unturned(p),
            Grip::Width { from } => {
                let wide = if t.block.column { p[1] - from[1] } else { p[0] - from[0] };
                if wide * zoom > SLOP * 2.0 && t.block.bubble.is_none() {
                    t.block.fit = Fit::Width(wide.max(t.block.size()));
                }
            }
        }
        self.text.grip = Some(grip);
    }

    fn letter_release(&mut self) -> bool {
        let t = &mut self.text;
        t.centred = [false; 2];
        match t.grip.take() {
            None => return false,
            Some(Grip::Move { moved: false, caret, .. }) => t.type_at(caret),
            Some(Grip::Tail(n)) => {
                // A tail pushed back into its bubble goes.
                let half = t.block.bubble.as_ref().map(|b| b.half(&laid(&t.block), t.block.size()));
                if let (Some(h), Some(b)) = (half, &mut t.block.bubble)
                    && b.tails.get(n).is_some_and(|t| (t.tip[0] / h[0]).hypot(t.tip[1] / h[1]) < 0.9)
                {
                    b.tails.remove(n);
                }
            }
            Some(_) => {}
        }
        true
    }

    /// The frame, the handles, the caret and the marked letters of the picked block.
    pub(in super::super) fn letter_draw(&self, painter: &egui::Painter, ctx: &egui::Context, d: &Doc) {
        if self.tool != Tool::Text || self.text.at.is_none() || self.pick.xform.is_some() {
            return;
        }
        let t = &self.text;
        let (b, l) = (&t.block, laid(&t.block));
        let place = Place::of(b, &l);
        let line = |p: &[Pt], w: f32, c: egui::Color32| {
            let p: Vec<Pos2> = p.iter().map(|p| self.letter_screen(*p)).collect();
            painter.add(Shape::line(p, Stroke::new(w, c)));
        };
        let both = |p: &[Pt]| {
            line(p, 3.0, crate::theme::BACKGROUND);
            line(p, 1.2, crate::theme::ACCENT);
        };
        if t.typing {
            let marked = t.marked();
            if !marked.is_empty() {
                /// How much of the marked letters shows through the mark.
                const MARK: u8 = 90;
                for q in l.marked(&marked) {
                    let q = q.map(|p| self.letter_screen(place.out(p))).to_vec();
                    painter.add(Shape::convex_polygon(q, crate::theme::a(crate::theme::ACCENT, MARK), Stroke::NONE));
                }
            }
            let caret = l.caret(t.caret).map(|p| place.out(p));
            /// How long the caret shows and hides, in seconds.
            const BLINK: f64 = 0.53;
            let now = ctx.input(|i| i.time);
            if (now / BLINK) as i64 % 2 == 0 || !marked.is_empty() {
                line(&caret, 3.5, crate::theme::BACKGROUND);
                line(&caret, 1.6, crate::theme::TEXT);
            }
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(BLINK - now % BLINK));
        }
        let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0]].map(|k| corner(b, &l, k));
        both(&corners);
        if b.warp == Warp::Curve {
            let c = b.curve.map(|p| place.turned(p));
            both(&c[..2]);
            both(&c[2..]);
        }
        let (w, h) = (d.buf.w as f32, d.buf.h as f32);
        for (on, a, b) in [(t.centred[0], [w / 2.0, 0.0], [w / 2.0, h]), (t.centred[1], [0.0, h / 2.0], [w, h / 2.0])] {
            if on {
                both(&[a, b]);
            }
        }
        // While something is dragged its handles would only be in the way.
        if !matches!(t.grip, None | Some(Grip::Tail(_) | Grip::Curve(_))) {
            return;
        }
        for (h, at) in self.letter_handles() {
            let c = self.letter_screen(at);
            match h {
                Handle::Corner(..) => handle_box(painter, c),
                Handle::Side(..) => dot(painter, c, 4.5),
                Handle::Tail(_) | Handle::Curve(_) => dot(painter, c, 6.0),
                Handle::Turn => {
                    let top = self.letter_screen(corner(b, &l, [0.0, -1.0]));
                    painter.line_segment([top, c], Stroke::new(1.2, crate::theme::ACCENT));
                    dot(painter, c, 6.0);
                }
                Handle::NewTail => {
                    dot(painter, c, 8.0);
                    let (x, y) = (vec2(4.0, 0.0), vec2(0.0, 4.0));
                    let ink = Stroke::new(1.6, crate::theme::BACKGROUND);
                    painter.line_segment([c - x, c + x], ink);
                    painter.line_segment([c - y, c + y], ink);
                }
            }
        }
    }

    /// The pointer over the picked words.
    pub(in super::super) fn letter_cursor(&self, at: Pos2) -> Option<Pointer> {
        let p = self.letter_point(at);
        let (b, l) = (&self.text.block, laid(&self.text.block));
        match self.letter_handle(at) {
            Some(Handle::Corner(x, y) | Handle::Side(x, y)) => {
                let (a, m) = (self.letter_screen(corner(b, &l, [x, y])), self.letter_screen(corner(b, &l, [0.0; 2])));
                return Some(Pointer::Resize((a - m).angle()));
            }
            Some(Handle::Turn) => return Some(Pointer::Rotate),
            Some(_) => return Some(Pointer::Move),
            None => {}
        }
        if self.text.at.is_none() || !draw::covers(b, p) {
            return None;
        }
        let q = Place::of(b, &l).back(p);
        let on_words = q[0] >= 0.0 && q[1] >= 0.0 && q[0] <= l.size[0] && q[1] <= l.size[1];
        (!self.text.typing || !on_words).then_some(Pointer::Move)
    }
}

/// A round handle.
pub(super) fn dot(painter: &egui::Painter, c: Pos2, r: f32) {
    painter.circle(pos2(c.x, c.y), r, crate::theme::TEXT, Stroke::new(2.0, crate::theme::ACCENT));
}

/// `was` with the side `side` of its frame pulled to `p`: a bubble gets larger round its middle, plain words get a width to
/// break at.
fn pulled(was: &Block, side: Pt, p: Pt) -> Block {
    let l = laid(was);
    let axis = usize::from(side[0] == 0.0);
    let (c, h) = frame(was, &l);
    let to = Place::of(was, &l).unturned(p);
    let mut b = was.clone();
    if let Some(bubble) = &mut b.bubble {
        /// How small and large a bubble goes, against what its words need.
        const STRETCH: std::ops::RangeInclusive<f32> = 0.4..=8.0;
        let plain = h[axis] / bubble.stretch[axis];
        bubble.stretch[axis] = (to[axis].abs() / plain).clamp(*STRETCH.start(), *STRETCH.end());
        return b;
    }
    let fixed = [-side[0], -side[1]];
    let room = h[axis] * 2.0 - l.size[axis];
    let wide = (to[axis] - (c[axis] + fixed[axis] * h[axis])) * side[axis] - room;
    b.fit = Fit::Width(wide.max(b.size() * 0.5));
    let (before, after) = (corner(was, &l, fixed), corner(&b, &laid(&b), fixed));
    b.at = [(b.at[0] + before[0] - after[0]).round(), (b.at[1] + before[1] - after[1]).round()];
    b
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/letters/canvas/tests.rs"]
mod tests;
