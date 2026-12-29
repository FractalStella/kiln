//! Speech bubbles: the shape round a block's words, its tails and its line.
use super::layout::{Laid, reach};
use super::path::{Path, PathBuilder, StrokeDash, Transform, closed, joined, stroked, wobbled};
use super::{Ink, Pt, chance};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Shape {
    #[default]
    Oval,
    /// A box with round corners.
    Round,
    /// A narrator's box.
    Caption,
    /// A thought.
    Cloud,
    /// A shout: spikes with hollow sides.
    Shout,
    /// Many thin spikes of uneven length.
    Flash,
    /// Trembling.
    Wavy,
    /// A voice from a machine: a box with a jagged edge.
    Electric,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Stroke {
    #[default]
    Solid,
    /// A whisper.
    Dashed,
    Double,
    /// Thick on one side, as a pen draws it.
    Pen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TailKind {
    #[default]
    Point,
    /// Smaller and smaller bubbles, for a thought.
    Dots,
    /// A single line, for a caption or a voice from outside.
    Thread,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tail {
    pub kind: TailKind,
    /// Its tip, from where the block is held.
    pub tip: Pt,
    /// How far it bows, -100 to 100.
    pub bend: f32,
    /// Its width at the bubble, in percent of the bubble's shorter half.
    pub width: f32,
}

impl Default for Tail {
    fn default() -> Tail {
        Tail { kind: TailKind::Point, tip: [0.0; 2], bend: 15.0, width: 30.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bubble {
    pub shape: Shape,
    pub fill: Ink,
    pub ink: Ink,
    pub stroke: Stroke,
    /// The line's width in pixels.
    pub line: f32,
    /// Room round the words, in percent of their size.
    pub pad: f32,
    /// How much larger than the words need it is, across and down.
    pub stretch: Pt,
    /// How many bumps or spikes, and how far they reach, in percent.
    pub spikes: u32,
    pub reach: f32,
    /// How unsteady its line is, 0 to 100.
    pub wobble: f32,
    pub seed: u32,
    pub tails: Vec<Tail>,
}

impl Default for Bubble {
    fn default() -> Bubble {
        Bubble {
            shape: Shape::Oval,
            fill: [255; 4],
            ink: [0, 0, 0, 255],
            stroke: Stroke::Solid,
            line: 3.0,
            pad: 45.0,
            stretch: [1.0; 2],
            spikes: 14,
            reach: 30.0,
            wobble: 0.0,
            seed: 1,
            tails: vec![],
        }
    }
}

/// How boxy an outline is: 2 is an oval, more goes towards a rectangle.
const OVAL: f32 = 2.2;
const BOX: f32 = 7.0;

impl Bubble {
    /// A bubble of `shape` as people know it.
    pub fn of(shape: Shape) -> Bubble {
        let plain = Bubble { shape, ..Bubble::default() };
        match shape {
            Shape::Oval => plain,
            Shape::Round => Bubble { pad: 40.0, reach: 60.0, ..plain },
            Shape::Caption => Bubble { pad: 35.0, ..plain },
            Shape::Cloud => Bubble { spikes: 13, reach: 45.0, ..plain },
            Shape::Shout => Bubble { spikes: 18, reach: 38.0, pad: 30.0, ..plain },
            Shape::Flash => Bubble { spikes: 90, reach: 55.0, line: 1.5, ..plain },
            Shape::Wavy => Bubble { spikes: 16, reach: 14.0, ..plain },
            Shape::Electric => Bubble { spikes: 30, reach: 16.0, ..plain },
        }
    }
    /// The tail that goes with its shape.
    pub fn tail_kind(&self) -> TailKind {
        if self.shape == Shape::Cloud { TailKind::Dots } else { TailKind::Point }
    }
    /// Its shape is made of bumps or spikes, so `spikes` and `reach` count.
    pub fn spiky(&self) -> bool {
        !matches!(self.shape, Shape::Oval | Shape::Round | Shape::Caption)
    }
    fn power(&self) -> f32 {
        match self.shape {
            Shape::Round | Shape::Caption => f32::INFINITY,
            Shape::Electric => BOX,
            _ => OVAL,
        }
    }
    /// Half its width and height round `laid`, without the spikes.
    pub fn half(&self, laid: &Laid, size: f32) -> Pt {
        let pad = self.pad / 100.0 * size;
        let half = [laid.size[0] / 2.0 + pad, laid.size[1] / 2.0 + pad];
        let k = if self.power().is_finite() {
            let pitch = laid.size[usize::from(!laid.column)] / laid.lines.len().max(1) as f32;
            // With the room round them, as the corners of the lines need it too.
            let widths: Vec<f32> = laid.widths.iter().map(|w| w + pad).collect();
            let halves = if laid.column { [half[1], half[0]] } else { half };
            reach(&widths, pitch, halves, self.power())
        } else {
            1.0
        };
        // Never flatter or thinner than a drop, whatever is in it.
        let least = size * 0.5;
        [(half[0] * k).max(least) * self.stretch[0], (half[1] * k).max(least) * self.stretch[1]]
    }
    /// The edge of the round shape in direction `a`.
    fn edge(&self, a: f32, half: Pt) -> Pt {
        let (s, c) = a.sin_cos();
        let e = 2.0 / self.power().min(BOX);
        [c.abs().powf(e).copysign(c) * half[0], s.abs().powf(e).copysign(s) * half[1]]
    }
    /// `n` points round the edge, about as far from each other, and which way is out at each.
    fn round(&self, n: usize, half: Pt) -> Vec<(Pt, Pt)> {
        const FINE: usize = 360;
        let all: Vec<Pt> = (0..=FINE).map(|i| self.edge(i as f32 / FINE as f32 * TAU, half)).collect();
        let mut far = vec![0.0];
        for w in all.windows(2) {
            far.push(far[far.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        let whole = far[FINE];
        let mut at = 0;
        (0..n)
            .map(|i| {
                let want = whole * i as f32 / n as f32;
                while at + 1 < FINE && far[at + 1] < want {
                    at += 1;
                }
                let t = (want - far[at]) / (far[at + 1] - far[at]).max(1e-4);
                let (a, b) = (all[at], all[at + 1]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let long = dx.hypot(dy).max(1e-4);
                ([a[0] + dx * t, a[1] + dy * t], [dy / long, -dx / long])
            })
            .collect()
    }
    /// The bubble's outline round (0, 0), without tails.
    fn body(&self, half: Pt) -> Option<Path> {
        let short = half[0].min(half[1]);
        let deep = self.reach / 100.0;
        let luck = |n: usize| chance(self.seed, n as u32);
        match self.shape {
            Shape::Caption => closed(&[[-half[0], -half[1]], [half[0], -half[1]], [half[0], half[1]], [-half[0], half[1]]]),
            Shape::Round => rounded(half, short * deep.min(1.0)),
            Shape::Oval => closed(&self.round(160, half).iter().map(|p| p.0).collect::<Vec<_>>()),
            Shape::Cloud => {
                let points = self.round(self.spikes.clamp(5, 60) as usize, half);
                let mut b = PathBuilder::new();
                b.move_to(points[0].0[0], points[0].0[1]);
                for (i, (p, _)) in points.iter().enumerate() {
                    let (q, _) = points[(i + 1) % points.len()];
                    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                    // Uneven bumps look drawn, not turned on a lathe.
                    let k = deep * (1.1 + 0.8 * luck(i));
                    let (ox, oy) = (dy * k, -dx * k);
                    b.cubic_to(p[0] + ox - dx * 0.15, p[1] + oy - dy * 0.15, q[0] + ox + dx * 0.15, q[1] + oy + dy * 0.15, q[0], q[1]);
                }
                b.close();
                b.finish()
            }
            Shape::Shout | Shape::Flash => {
                let points = self.round(self.spikes.clamp(5, 300) as usize * 2, half);
                let far = |i: usize| match self.shape {
                    Shape::Flash => short * deep * luck(i) * luck(i + 7000),
                    _ => short * deep * (0.55 + 0.75 * luck(i)),
                };
                let mut b = PathBuilder::new();
                let last = points[points.len() - 1].0;
                b.move_to(last[0], last[1]);
                // Every second point is a tip; the sides are hollow, so the tips are sharp.
                for (i, pair) in points.chunks_exact(2).enumerate() {
                    let ((p, out), (q, _)) = (pair[0], pair[1]);
                    let before = if i == 0 { last } else { points[i * 2 - 1].0 };
                    let tip = [p[0] + out[0] * far(i), p[1] + out[1] * far(i)];
                    b.quad_to((before[0] + p[0]) / 2.0, (before[1] + p[1]) / 2.0, tip[0], tip[1]);
                    b.quad_to((q[0] + p[0]) / 2.0, (q[1] + p[1]) / 2.0, q[0], q[1]);
                }
                b.close();
                b.finish()
            }
            Shape::Wavy => {
                let n = self.spikes.clamp(3, 120) as usize;
                let points = self.round(n * 12, half);
                let at = |i: usize, (p, out): &(Pt, Pt)| {
                    let k = short * deep * 0.5 * (1.0 + (i as f32 / 12.0 * TAU).sin());
                    [p[0] + out[0] * k, p[1] + out[1] * k]
                };
                closed(&points.iter().enumerate().map(|(i, p)| at(i, p)).collect::<Vec<_>>())
            }
            Shape::Electric => {
                let points = self.round(self.spikes.clamp(5, 200) as usize * 2, half);
                let at = |i: usize, (p, out): &(Pt, Pt)| {
                    let k = if i % 2 == 0 { short * deep * (0.6 + 0.8 * luck(i)) } else { 0.0 };
                    [p[0] + out[0] * k, p[1] + out[1] * k]
                };
                closed(&points.iter().enumerate().map(|(i, p)| at(i, p)).collect::<Vec<_>>())
            }
        }
    }
    /// Where a tail to `tip` leaves the bubble (its middle is `mid`): a point on its edge. None when the tip is inside.
    fn root(&self, tip: Pt, mid: Pt, half: Pt) -> Option<Pt> {
        let (dx, dy) = (tip[0] - mid[0], tip[1] - mid[1]);
        let p = self.power().min(BOX * 2.0);
        let r = ((dx / half[0]).abs().powf(p) + (dy / half[1]).abs().powf(p)).powf(1.0 / p);
        (r > 1.0).then(|| [mid[0] + dx / r, mid[1] + dy / r])
    }
    fn tail(&self, t: &Tail, half: Pt) -> Option<Path> {
        let short = half[0].min(half[1]);
        let root = self.root(t.tip, [0.0; 2], half)?;
        let (dx, dy) = (t.tip[0] - root[0], t.tip[1] - root[1]);
        let long = dx.hypot(dy);
        let bow = |k: f32| [root[0] + dx * k - dy * t.bend / 100.0, root[1] + dy * k + dx * t.bend / 100.0];
        match t.kind {
            TailKind::Point => {
                // It starts inside, so the bubble hides where it does.
                let into = [root[0] * 0.72, root[1] * 0.72];
                let far = into[0].hypot(into[1]).max(1e-3);
                let wide = short * t.width / 100.0 / 2.0;
                let side = [-into[1] / far * wide, into[0] / far * wide];
                let c = bow(0.5);
                let mut b = PathBuilder::new();
                b.move_to(into[0] + side[0], into[1] + side[1]);
                b.quad_to(c[0] + side[0] * 0.5, c[1] + side[1] * 0.5, t.tip[0], t.tip[1]);
                b.quad_to(c[0] - side[0] * 0.5, c[1] - side[1] * 0.5, into[0] - side[0], into[1] - side[1]);
                b.close();
                b.finish()
            }
            TailKind::Dots => {
                let big = (short * t.width / 100.0 * 0.8).min(long * 0.45);
                let mut b = PathBuilder::new();
                for (k, r) in [(0.22, 1.0), (0.6, 0.62), (0.94, 0.36)] {
                    let (u, c) = (1.0 - k, bow(0.5));
                    let at = [0, 1].map(|i| u * u * root[i] + 2.0 * u * k * c[i] + k * k * t.tip[i]);
                    b.push_circle(at[0], at[1], big * r);
                }
                b.finish()
            }
            TailKind::Thread => None,
        }
    }
    /// What `draw` fills and lines: everything inside the bubble, and its line outside of that, for a block held at `at`.
    pub fn paths(&self, laid: &Laid, size: f32, at: Pt) -> Parts {
        let half = self.half(laid, size);
        let to = Transform::from_translate(at[0], at[1]);
        let steady = |p: Path| {
            let by = self.wobble / 100.0 * size * 0.12;
            if by > 0.05 { wobbled(&p, by, self.seed) } else { Some(p) }
        };
        let all: Vec<Path> = [self.body(half)].into_iter().chain(self.tails.iter().map(|t| self.tail(t, half))).flatten().collect();
        let all: Vec<Path> = all.into_iter().filter_map(steady).filter_map(|p| p.transform(to)).collect();
        let threads = self.tails.iter().filter(|t| t.kind == TailKind::Thread).filter_map(|t| {
            let root = self.root(t.tip, [0.0; 2], half)?;
            let mut b = PathBuilder::new();
            let (dx, dy) = (t.tip[0] - root[0], t.tip[1] - root[1]);
            let k = t.bend / 100.0;
            b.move_to(root[0], root[1]);
            b.quad_to(root[0] + dx / 2.0 - dy * k, root[1] + dy / 2.0 + dx * k, t.tip[0], t.tip[1]);
            stroked(&b.finish()?.transform(to)?, self.line.max(1.0))
        });
        let mut line: Vec<Path> = threads.collect();
        if self.line > 0.0 {
            line.extend(all.iter().filter_map(|p| self.lined(p)));
        }
        Parts { line: joined(&line), inside: all }
    }
    /// The line round `p`; the half of it that is inside is under the fill.
    fn lined(&self, p: &Path) -> Option<Path> {
        let w = self.line;
        match self.stroke {
            // The inner line of a double one is drawn by `draw`, over the fill.
            Stroke::Solid | Stroke::Double => stroked(p, w * 2.0),
            Stroke::Dashed => {
                let dash = StrokeDash::new(vec![w * 5.0 + 3.0, w * 4.0 + 2.0], 0.0)?;
                stroked(&p.dash(&dash, 1.0)?, w * 2.0)
            }
            Stroke::Pen => {
                let shifted = stroked(&p.clone().transform(Transform::from_translate(w * 0.7, w * 0.9))?, w * 1.2);
                joined([stroked(p, w * 0.9), shifted].iter().flatten())
            }
        }
    }
    /// The second line of `Stroke::Double`, this far inside the edge.
    pub fn inner_line(&self) -> Option<(f32, f32)> {
        (self.stroke == Stroke::Double && self.line > 0.0).then(|| (self.line * 1.6, self.line * 0.8))
    }
    /// How far its line reaches past its shape.
    pub fn reaches(&self) -> f32 {
        self.line * 2.0 + 2.0
    }
}

/// A bubble ready to draw, on the picture.
pub struct Parts {
    pub line: Option<Path>,
    pub inside: Vec<Path>,
}

/// A box round (0, 0) with corners of radius `r`.
fn rounded(half: Pt, r: f32) -> Option<Path> {
    /// How far a cubic's pulls stand off for a quarter circle.
    const QUARTER: f32 = 0.5523;
    let [w, h] = half;
    let r = r.min(w).min(h);
    let k = r * (1.0 - QUARTER);
    let mut b = PathBuilder::new();
    b.move_to(-w + r, -h);
    b.line_to(w - r, -h);
    b.cubic_to(w - k, -h, w, -h + k, w, -h + r);
    b.line_to(w, h - r);
    b.cubic_to(w, h - k, w - k, h, w - r, h);
    b.line_to(-w + r, h);
    b.cubic_to(-w + k, h, -w, h - k, -w, h - r);
    b.line_to(-w, -h + r);
    b.cubic_to(-w, -h + k, -w + k, -h, -w + r, -h);
    b.close();
    b.finish()
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/lettering/bubble/tests.rs"]
mod tests;
