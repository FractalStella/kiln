//! Lettering into pixels. A block's letters with their effects are kept as a picture between two drawings, so typing in one
//! block, or dragging it, never draws the others' letters again.
use super::layout::{Glyph, Laid, Place, laid};
use super::path::{Area, Cover, Path, PathBuilder, Transform, joined, mapped, roughened, stroked};
use super::{Block, Fill, Ink, Lettering, Pt, chance, fonts};
use crate::gfx::letters::Face;
use ab_glyph::OutlineCurve;
use rayon::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// Pixels with their alpha multiplied in, row by row.
struct Sheet {
    area: Area,
    px: Vec<[u8; 4]>,
}

fn times(a: u8, b: u8) -> u8 {
    let x = u32::from(a) * u32::from(b) + 128;
    ((x + (x >> 8)) >> 8) as u8
}

/// `ink` with its alpha multiplied in, `cover` of it.
fn part(ink: Ink, cover: u8) -> [u8; 4] {
    let a = times(ink[3], cover);
    [times(ink[0], a), times(ink[1], a), times(ink[2], a), a]
}

fn over(below: &mut [u8; 4], above: [u8; 4]) {
    let rest = 255 - above[3];
    for (b, a) in below.iter_mut().zip(above) {
        *b = a.saturating_add(times(*b, rest));
    }
}

/// `to` in place of what is there, as far as `cover` says: two shapes of one colour that overlap do not add up.
fn swap(there: &mut [u8; 4], to: [u8; 4], cover: u8) {
    for (b, a) in there.iter_mut().zip(to) {
        *b = times(*b, 255 - cover).saturating_add(times(a, cover));
    }
}

impl Sheet {
    fn new(area: Area) -> Sheet {
        Sheet { area, px: vec![[0; 4]; area.len()] }
    }
    /// Paints what `cover` (of the same area) covers, in the ink `ink` gives for a pixel of the picture.
    fn paint(&mut self, cover: &Cover, ink: impl Fn(i32, i32) -> Ink + Sync) {
        let (area, w) = (self.area, self.area.w.max(1) as usize);
        self.px.par_chunks_mut(w).zip(cover.px.par_chunks(w)).enumerate().for_each(|(y, (row, cover))| {
            for (x, (p, c)) in row.iter_mut().zip(cover).enumerate() {
                if *c > 0 {
                    over(p, part(ink(area.x + x as i32, area.y + y as i32), *c));
                }
            }
        });
    }
    /// Lays `other` over this where they meet.
    fn lay(&mut self, other: &Sheet, shift: (i32, i32)) {
        let from = other.area.moved(shift.0, shift.1);
        let both = from.meet(self.area);
        if both.is_empty() {
            return;
        }
        let (area, w) = (self.area, self.area.w as usize);
        let rows = self.px.par_chunks_mut(w).skip((both.y - area.y) as usize).take(both.h as usize);
        rows.enumerate().for_each(|(n, row)| {
            let line = (both.y - from.y) as usize + n;
            let start = line * from.w as usize + (both.x - from.x) as usize;
            let own = &mut row[(both.x - area.x) as usize..][..both.w as usize];
            own.iter_mut().zip(&other.px[start..]).for_each(|(b, a)| {
                if a[3] > 0 {
                    over(b, *a);
                }
            });
        });
    }
    /// As ordinary pixels, their alpha apart.
    fn straight(self) -> Vec<u8> {
        let mut out = vec![0; self.px.len() * 4];
        out.par_chunks_exact_mut(4).zip(self.px.par_iter()).for_each(|(o, p)| {
            let a = u32::from(p[3]);
            if a > 0 {
                for i in 0..3 {
                    o[i] = ((u32::from(p[i]) * 255 + a / 2) / a).min(255) as u8;
                }
                o[3] = p[3];
            }
        });
        out
    }
}

/// The outline of one letter in ems; None for a space.
fn outline(face: &Face, id: ab_glyph::GlyphId) -> Option<Path> {
    let mut b = PathBuilder::new();
    let mut last = None;
    for c in face.outline(id)? {
        let (from, to) = match &c {
            OutlineCurve::Line(a, b) => (*a, *b),
            OutlineCurve::Quad(a, _, b) => (*a, *b),
            OutlineCurve::Cubic(a, _, _, b) => (*a, *b),
        };
        // The curves come in a row; a jump starts the next contour.
        if last != Some(from) {
            if last.is_some() {
                b.close();
            }
            b.move_to(from.x, from.y);
        }
        match c {
            OutlineCurve::Line(_, p) => b.line_to(p.x, p.y),
            OutlineCurve::Quad(_, c, p) => b.quad_to(c.x, c.y, p.x, p.y),
            OutlineCurve::Cubic(_, c, d, p) => b.cubic_to(c.x, c.y, d.x, d.y, p.x, p.y),
        }
        last = Some(to);
    }
    if last.is_some() {
        b.close();
    }
    b.finish()
}

type Outlines = HashMap<(usize, u16), (Arc<Face>, Option<Path>)>;

thread_local! {
    static OUTLINES: RefCell<Outlines> = RefCell::default();
    static ART: RefCell<Vec<(Key, Arc<Sheet>)>> = const { RefCell::new(vec![]) };
}

fn letter(g: &Glyph) -> Option<Path> {
    const MOST: usize = 8192;
    OUTLINES.with_borrow_mut(|kept| {
        if kept.len() > MOST {
            kept.clear();
        }
        // The face is kept with its letters, so its address is not another font's later.
        let key = (Arc::as_ptr(&g.face) as usize, g.id.0);
        kept.entry(key).or_insert_with(|| (g.face.clone(), outline(&g.face, g.id))).1.clone()
    })
}

/// The paths of the block's letters on the picture, joined by colour, each with its extra weight's outline.
fn paths(b: &Block, laid: &Laid) -> Vec<(Ink, Path, Vec<Path>)> {
    let place = Place::of(b, laid);
    let (size, e) = (b.size(), &b.effects);
    let step = (size * 0.03).clamp(1.0, 6.0);
    let origin = place.flat([0.0; 2]);
    let (sin, cos) = b.turn.to_radians().sin_cos();
    let straight = Transform::from_row(cos, sin, -sin, cos, origin[0], origin[1]);
    let put = |p: Path| -> Option<Path> {
        let p = if place.bends() { mapped(&p, step, |p, _| place.out(p))? } else { p.transform(straight)? };
        if e.rough > 0.0 { roughened(&p, e.rough / 100.0 * size * 0.035, e.seed) } else { Some(p) }
    };
    // How each letter is thrown about its own middle.
    let thrown = |n: usize, g: &Glyph| {
        if e.shake <= 0.0 {
            return g.to;
        }
        /// The middle of a letter in ems, and how far a full shake turns it (degrees) and moves it (ems).
        const MIDDLE: Pt = [0.3, -0.35];
        const TURNS: f32 = 22.0;
        const MOVES: f32 = 0.16;
        let luck = |k: u32| (chance(e.seed, n as u32 * 3 + k) - 0.5) * 2.0 * e.shake / 100.0;
        let mut mid = [resvg::tiny_skia::Point::from_xy(MIDDLE[0], MIDDLE[1])];
        g.to.map_points(&mut mid);
        let turn = Transform::from_rotate_at(luck(0) * TURNS, mid[0].x, mid[0].y);
        Transform::from_translate(luck(1) * MOVES * size, luck(2) * MOVES * size).pre_concat(turn).pre_concat(g.to)
    };
    let mut out: Vec<(Ink, PathBuilder, Vec<Path>)> = vec![];
    let mut add = |ink: Ink, p: Path, thick: f32| {
        let n = out.iter().position(|o| o.0 == ink).unwrap_or_else(|| {
            out.push((ink, PathBuilder::new(), vec![]));
            out.len() - 1
        });
        if thick > 0.0 {
            out[n].2.extend(stroked(&p, thick));
        }
        out[n].1.push_path(&p);
    };
    let ink = |span: usize| b.spans.get(span).map_or(b.look().ink, |s| s.look.ink);
    for (n, g) in laid.glyphs.iter().enumerate() {
        if let Some(p) = letter(g).and_then(|p| p.transform(thrown(n, g))).and_then(put) {
            add(ink(g.span), p, g.thick);
        }
    }
    for (p, span) in &laid.marks {
        if let Some(p) = put(p.clone()) {
            add(ink(*span), p, 0.0);
        }
    }
    out.into_iter().filter_map(|(ink, p, heavy)| Some((ink, p.finish()?, heavy))).collect()
}

/// How far past the letters the effects of a block reach, in pixels.
fn spread(b: &Block) -> f32 {
    let (e, em) = (&b.effects, b.size() / 100.0);
    let rings: f32 = e.rings.iter().map(|r| r.width).sum::<f32>();
    let depth = e.depth.map_or(0.0, |d| d.length);
    let shadow = e.shadow.map_or(0.0, |s| s.at[0].abs().max(s.at[1].abs()) + s.blur);
    let glow = e.glow.map_or(0.0, |g| g.size * 1.5);
    let thick = b.spans.iter().map(|s| s.look.thick).fold(0.0, f32::max) + super::layout::BOLDER * 100.0;
    (rings + depth + shadow.max(glow) + thick + e.rough * 0.04) * em + 2.0
}

fn over_box(paths: &[(Ink, Path, Vec<Path>)]) -> Option<(Pt, Pt)> {
    let boxes = paths.iter().map(|p| p.1.bounds());
    let all = boxes.fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), r| {
        ([a[0].min(r.left()), a[1].min(r.top())], [b[0].max(r.right()), b[1].max(r.bottom())])
    });
    (all.0[0] <= all.1[0]).then_some(all)
}

/// How much of a pixel round dots of screentone cover: `full` (0 to 1) of the paper.
fn tone(x: f32, y: f32, cell: f32, full: f32) -> f32 {
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let (u, v) = ((x + y) * half / cell, (x - y) * half / cell);
    let (du, dv) = (u - u.floor() - 0.5, v - v.floor() - 0.5);
    let r = (full / std::f32::consts::PI).sqrt() * 1.25;
    ((r - du.hypot(dv)) * cell + 0.5).clamp(0.0, 1.0)
}

/// The letters of `b` and their effects. `clip` cuts off what is too big to keep whole.
fn art(b: &Block, laid: &Laid, clip: Area) -> Sheet {
    let paths = paths(b, laid);
    let Some((min, max)) = over_box(&paths) else { return Sheet::new(Area::default()) };
    let mut area = Area::around(min, max, spread(b));
    if area.len() > KEEP_WHOLE {
        area = area.meet(clip);
    }
    let mut out = Sheet::new(area);
    if area.is_empty() {
        return out;
    }
    let (e, em) = (&b.effects, b.size() / 100.0);
    let mut inks: Vec<(Ink, Cover)> = vec![];
    for (ink, path, heavy) in &paths {
        let mut c = Cover::of(path, area);
        heavy.iter().for_each(|p| c.add(p));
        inks.push((*ink, c));
    }
    let mut base = inks[0].1.clone();
    inks[1..].iter().for_each(|(_, c)| base.join(c));
    let whole = joined(paths.iter().map(|p| &p.1));
    let heavy = paths.iter().any(|p| !p.2.is_empty());
    let weight = b.spans.iter().map(|s| s.look.thick).fold(0.0, f32::max) * em;
    // Each ring reaches over the ones inside it.
    let mut width = if heavy { weight / 2.0 } else { 0.0 };
    let mut rings: Vec<(Ink, Cover)> = vec![];
    for r in e.rings.iter().filter(|r| r.width > 0.0) {
        width += r.width * em;
        let mut c = base.clone();
        if let Some(p) = whole.as_ref().and_then(|w| stroked(w, width * 2.0)) {
            c.add(&p);
        }
        rings.push((r.ink, c));
    }
    let shape = rings.last().map_or(&base, |r| &r.1);
    let deep = e.depth.filter(|d| d.length > 0.0).map(|d| {
        let (s, c) = d.angle.to_radians().sin_cos();
        (d.ink, shape.swept([c * d.length * em, s * d.length * em]))
    });
    let solid = deep.as_ref().map_or(shape, |d| &d.1);
    if let Some(s) = &e.shadow {
        out.paint(&solid.moved(s.at.map(|v| v * em)).blurred(s.blur * em), |_, _| s.ink);
    }
    if let Some(g) = &e.glow {
        let mut soft = solid.blurred(g.size * em);
        // Twice as strong as a plain blur, which is faint right at the letters.
        soft.px.par_iter_mut().for_each(|v| *v = v.saturating_mul(2));
        out.paint(&soft, |_, _| g.ink);
    }
    if let Some((ink, c)) = &deep {
        out.paint(c, |_, _| *ink);
    }
    let hollow = e.fill == Fill::Hollow;
    for n in (0..rings.len()).rev() {
        let (ink, c) = &rings[n];
        if hollow {
            // Without the letters over it, a ring must not fill them.
            let inner = if n == 0 { &base } else { &rings[n - 1].1 };
            let px = c.px.iter().zip(&inner.px).map(|(a, b)| a.saturating_sub(*b)).collect();
            out.paint(&Cover { area, px }, |_, _| *ink);
        } else {
            out.paint(c, |_, _| *ink);
        }
    }
    match &e.fill {
        Fill::Hollow => {}
        Fill::Ink => inks.iter().for_each(|(ink, c)| out.paint(c, |_, _| *ink)),
        Fill::Gradient { stops, angle } => {
            const STEPS: usize = 512;
            let table: Vec<Ink> = (0..=STEPS).map(|n| crate::ui::gradient::sample(stops, n as f32 / STEPS as f32)).collect();
            let (s, c) = angle.to_radians().sin_cos();
            let (mid, half) = ([(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0], [(max[0] - min[0]) / 2.0, (max[1] - min[1]) / 2.0]);
            let long = (half[0] * c.abs() + half[1] * s.abs()).max(0.5);
            out.paint(&base, |x, y| {
                let t = ((x as f32 + 0.5 - mid[0]) * c + (y as f32 + 0.5 - mid[1]) * s) / long / 2.0 + 0.5;
                table[(t.clamp(0.0, 1.0) * STEPS as f32) as usize]
            });
        }
        Fill::Dots { ink, cell } => {
            inks.iter().for_each(|(ink, c)| out.paint(c, |_, _| *ink));
            let cell = (cell * em).max(2.0);
            let tall = (max[1] - min[1]).max(1.0);
            out.paint(&base, |x, y| {
                let down = ((y as f32 - min[1]) / tall).clamp(0.0, 1.0);
                let cover = tone(x as f32, y as f32, cell, down * 0.9);
                [ink[0], ink[1], ink[2], (f32::from(ink[3]) * cover) as u8]
            });
        }
    }
    if let Some(s) = e.shade.as_ref().filter(|_| !hollow) {
        let hole = base.moved(s.at.map(|v| v * em)).blurred(s.blur * em);
        let px = base.px.iter().zip(&hole.px).map(|(a, b)| times(*a, 255 - b)).collect();
        out.paint(&Cover { area, px }, |_, _| s.ink);
    }
    out
}

/// A block's letters up to this many pixels are kept whole, so it can be dragged about without drawing them again.
const KEEP_WHOLE: usize = 24 << 20;

/// What the picture of a block's letters depends on: the block without its bubble, held within one pixel of (0, 0).
#[derive(PartialEq)]
struct Key {
    turn: u64,
    b: Block,
    held: bool,
    clip: Option<(Area, (i32, i32))>,
}

/// The letters of `b`, drawn or kept, and how far to move them to where they belong.
fn kept_art(b: &Block, clip: Area) -> (Arc<Sheet>, (i32, i32)) {
    /// Pictures kept, and all their pixels.
    const MOST: usize = 48;
    const MOST_PIXELS: usize = 96 << 20;
    let whole = b.at.map(f32::floor);
    let shift = (whole[0] as i32, whole[1] as i32);
    let mut at_home = Block { at: [b.at[0] - whole[0], b.at[1] - whole[1]], bubble: None, ..b.clone() };
    // The bubble changes what the block is held by, nothing else.
    let held = b.bubble.is_some();
    let turn = fonts::turn();
    let hit = ART.with_borrow(|kept| {
        let found = kept
            .iter()
            .rev()
            .find(|(k, _)| k.turn == turn && k.held == held && k.clip.is_none_or(|(c, s)| c == clip && s == shift) && k.b == at_home);
        found.map(|(_, a)| a.clone())
    });
    if let Some(a) = hit {
        return (a, shift);
    }
    at_home.bubble = b.bubble.as_ref().map(|_| super::bubble::Bubble::default());
    let l = laid(b);
    let near = clip.moved(-shift.0, -shift.1);
    let made = Arc::new(art(&at_home, &l, near));
    at_home.bubble = None;
    // One cut off by the canvas's edge is good only where it was drawn.
    let cut = made.area.x == near.x || made.area.y == near.y || made.area.w == near.w || made.area.h == near.h;
    let clip = cut.then_some((clip, shift));
    ART.with_borrow_mut(|kept| {
        kept.push((Key { turn, b: at_home, held, clip }, made.clone()));
        let mut all: usize = kept.iter().map(|k| k.1.px.len()).sum();
        while kept.len() > 1 && (kept.len() > MOST || all > MOST_PIXELS) {
            all -= kept.remove(0).1.px.len();
        }
    });
    (made, shift)
}

fn bubble_parts(b: &Block) -> Option<super::bubble::Parts> {
    let bubble = b.bubble.as_ref()?;
    let parts = bubble.paths(&laid(b), b.size(), b.at);
    // Turned with its words.
    let turn = Transform::from_rotate_at(b.turn, b.at[0], b.at[1]);
    Some(super::bubble::Parts {
        line: parts.line.and_then(|p| p.transform(turn)),
        inside: parts.inside.into_iter().filter_map(|p| p.transform(turn)).collect(),
    })
}

/// The part of the picture `b` draws on.
fn block_area(b: &Block, clip: Area) -> Area {
    let (a, shift) = kept_art(b, clip);
    let mut out = a.area.moved(shift.0, shift.1);
    if let Some(parts) = bubble_parts(b) {
        for p in parts.inside.iter().chain(&parts.line) {
            let r = p.bounds();
            out = out.union(Area::around([r.left(), r.top()], [r.right(), r.bottom()], 2.0));
        }
    }
    out
}

/// The part of a picture as big as `clip` that `t` draws on.
pub fn area(t: &Lettering, clip: Area) -> Area {
    let blocks = t.blocks.iter().fold(Area::default(), |a, b| a.union(block_area(b, clip)));
    if t.sheet.is_some() { clip } else { blocks.meet(clip) }
}

/// The part that looks different when the lettering goes from `old` to `new`.
pub fn changed(old: &Lettering, new: &Lettering, clip: Area) -> Area {
    let mut out = match (&old.sheet, &new.sheet) {
        (Some(a), Some(b)) => b.changed(a, clip),
        (None, None) => Area::default(),
        _ => clip,
    };
    for n in 0..old.blocks.len().max(new.blocks.len()) {
        let (a, b) = (old.blocks.get(n), new.blocks.get(n));
        if a != b {
            out = [a, b].into_iter().flatten().fold(out, |m, b| m.union(block_area(b, clip)));
        }
    }
    out.meet(clip)
}

/// The bubbles of `t` in `out`'s area: those that touch melt into one, whatever their order.
fn bubbles(t: &Lettering, out: &mut Sheet) {
    let area = out.area;
    // The fills and the lines on their own first: a line shows only where no bubble is.
    let mut inside: Option<(Sheet, Cover)> = None;
    let mut lines: Option<Sheet> = None;
    for b in &t.blocks {
        let (Some(bubble), Some(parts)) = (&b.bubble, bubble_parts(b)) else { continue };
        let mut full = Cover::empty(area);
        parts.inside.iter().for_each(|p| full.add(p));
        let mut line = full.clone();
        if let Some(p) = &parts.line {
            line.add(p);
        }
        if line.px.par_iter().all(|v| *v == 0) {
            continue;
        }
        let (fills, all) = inside.get_or_insert_with(|| (Sheet::new(area), Cover::empty(area)));
        let (fill, ink) = (part(bubble.fill, 255), part(bubble.ink, 255));
        fills.px.par_iter_mut().zip(&full.px).filter(|(_, c)| **c > 0).for_each(|(p, c)| swap(p, fill, *c));
        all.px.par_iter_mut().zip(&full.px).for_each(|(a, c)| *a = 255 - times(255 - *a, 255 - c));
        let lined = lines.get_or_insert_with(|| Sheet::new(area));
        lined.px.par_iter_mut().zip(&line.px).filter(|(_, c)| **c > 0).for_each(|(p, c)| swap(p, ink, *c));
    }
    let (Some((fills, all)), Some(lines)) = (inside, lines) else { return };
    out.px.par_iter_mut().enumerate().for_each(|(i, p)| {
        let rest = 255 - all.px[i];
        let mut both = fills.px[i];
        for (a, b) in both.iter_mut().zip(lines.px[i]) {
            *a = a.saturating_add(times(b, rest));
        }
        if both[3] > 0 {
            over(p, both);
        }
    });
    // The inner line of a double one, kept off where another bubble joins.
    for b in &t.blocks {
        let Some((gap, width)) = b.bubble.as_ref().and_then(|b| b.inner_line()) else { continue };
        let (Some(bubble), Some(parts)) = (&b.bubble, bubble_parts(b)) else { continue };
        let Some(edge) = joined(&parts.inside) else { continue };
        let (Some(wide), Some(thin)) = (stroked(&edge, (gap + width) * 2.0), stroked(&edge, gap * 2.0)) else { continue };
        let (mut line, near) = (Cover::of(&wide, area), Cover::of(&thin, area));
        let mut own = Cover::empty(area);
        parts.inside.iter().for_each(|p| own.add(p));
        // Its tail's root lies inside the bubble: only what is near the edge of both together counts.
        let others: Vec<Cover> = parts.inside.iter().map(|p| inner(p, gap + width, area)).collect();
        for (i, v) in line.px.iter_mut().enumerate() {
            let deep = others.iter().map(|o| o.px[i]).max().unwrap_or(0);
            *v = times(times(v.saturating_sub(near.px[i]), own.px[i]), 255 - deep);
        }
        out.paint(&line, |_, _| bubble.ink);
    }
}

/// What of `p` is at least `by` from its edge.
fn inner(p: &Path, by: f32, area: Area) -> Cover {
    let mut c = Cover::of(p, area);
    if let Some(edge) = stroked(p, by * 2.0) {
        let e = Cover::of(&edge, area);
        c.px.par_iter_mut().zip(&e.px).for_each(|(a, b)| *a = a.saturating_sub(*b));
    }
    c
}

/// The pixels of `t` in `area` (as ordinary RGBA), for a picture as big as `clip`.
pub fn picture(t: &Lettering, area: Area, clip: Area) -> Vec<u8> {
    let mut out = Sheet::new(area);
    if area.is_empty() {
        return vec![];
    }
    if let Some(s) = &t.sheet {
        let (paper, line) = s.cover(area);
        out.paint(&paper, |_, _| s.paper);
        out.paint(&line, |_, _| s.ink);
    }
    bubbles(t, &mut out);
    for b in t.blocks.iter().filter(|b| !b.blank()) {
        let (a, shift) = kept_art(b, clip);
        out.lay(&a, shift);
    }
    out.straight()
}

/// The topmost block at a point of the picture: on its bubble, or in the box of its words.
pub fn block_at(t: &Lettering, p: Pt) -> Option<usize> {
    (0..t.blocks.len()).rev().find(|n| covers(&t.blocks[*n], p))
}

pub fn covers(b: &Block, p: Pt) -> bool {
    let l = laid(b);
    let place = Place::of(b, &l);
    if let Some(bubble) = &b.bubble {
        let half = bubble.half(&l, b.size());
        let q = place.unturned(p);
        return (q[0] / half[0]).abs() <= 1.0 && (q[1] / half[1]).abs() <= 1.0;
    }
    if place.bends() {
        // Near one of its letters, as bent text has no box to speak of.
        let near = b.size() * 0.7;
        return l.cells.iter().any(|c| {
            let line = &l.lines[c.line];
            let q = place.out(l.point(c.line, c.along + c.wide / 2.0, (line.down - line.up) / 2.0));
            (q[0] - p[0]).hypot(q[1] - p[1]) < near.max(c.wide / 2.0)
        });
    }
    let q = place.back(p);
    let room = b.size() * 0.15;
    // An empty block is still a letter wide.
    let size = [l.size[0].max(b.size() * 0.5), l.size[1]];
    q[0] >= -room && q[1] >= -room && q[0] <= size[0] + room && q[1] <= size[1] + room
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/lettering/draw/tests.rs"]
mod tests;
