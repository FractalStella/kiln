//! Smudge and Blur strokes (QA-0006): round dabs along the stroke that drag colour or soften it, with a soft edge.

use super::buf::{PixBuf, Rect};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Smudge,
    Blur,
}

/// How much colour the smudge picks up at each dab: lower drags colour further.
const PICK_UP: f32 = 0.35;
/// Dabs per brush radius along the stroke.
const DABS_PER_RADIUS: f32 = 3.0;

pub struct Smear {
    kind: Kind,
    radius: i32,
    /// 0 to 1: how strongly each dab acts.
    strength: f32,
    last: (f32, f32),
    /// The colour carried under the brush, one per pixel of the dab's square (smudge only).
    carry: Vec<[f32; 4]>,
}

impl Smear {
    pub fn new(buf: &mut PixBuf, kind: Kind, at: (f32, f32), size: f32, strength: f32, sel: Option<Rect>) -> Self {
        let radius = (size / 2.0).max(1.0).round() as i32;
        let side = (radius * 2 + 1) as usize;
        let mut s = Self { kind, radius, strength: strength.clamp(0.0, 1.0), last: at, carry: Vec::with_capacity(side * side) };
        let (cx, cy) = (at.0.floor() as i32, at.1.floor() as i32);
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                s.carry.push(buf.get((cx + dx).clamp(0, buf.w - 1), (cy + dy).clamp(0, buf.h - 1)).map(|v| v as f32));
            }
        }
        if kind == Kind::Blur {
            s.dab(buf, cx, cy, sel);
        }
        s
    }

    /// Dabs from the last point to `to`.
    pub fn move_to(&mut self, buf: &mut PixBuf, to: (f32, f32), sel: Option<Rect>) {
        let (dx, dy) = (to.0 - self.last.0, to.1 - self.last.1);
        let step = (self.radius as f32 / DABS_PER_RADIUS).max(1.0);
        let n = ((dx.hypot(dy) / step).ceil() as i32).max(1);
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let (x, y) = (self.last.0 + dx * t, self.last.1 + dy * t);
            self.dab(buf, x.floor() as i32, y.floor() as i32, sel);
        }
        self.last = to;
    }

    fn dab(&mut self, buf: &mut PixBuf, cx: i32, cy: i32, sel: Option<Rect>) {
        let r = self.radius;
        let area = Rect::new(cx - r, cy - r, r * 2 + 1, r * 2 + 1).clip(buf.w, buf.h);
        if area.is_empty() {
            return;
        }
        buf.touch(area);
        // Blur reads from a copy of the dab's area (one pixel wider) so each pixel averages what was there before.
        let before = (self.kind == Kind::Blur).then(|| Region::copy(buf, Rect::new(area.x - 1, area.y - 1, area.w + 2, area.h + 2)));
        let side = r * 2 + 1;
        for dy in -r..=r {
            for dx in -r..=r {
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x >= buf.w || y >= buf.h || sel.is_some_and(|s| !s.contains(x, y)) {
                    continue;
                }
                let d = ((dx * dx + dy * dy) as f32).sqrt() / (r as f32 + 0.5);
                if d >= 1.0 {
                    continue;
                }
                // A soft edge: full strength in the middle, none at the rim.
                let f = self.strength * (1.0 - d * d);
                let i = ((y * buf.w + x) * 4) as usize;
                let here: [f32; 4] = [0, 1, 2, 3].map(|c| buf.px[i + c] as f32);
                let want = match (&self.kind, &before) {
                    (Kind::Blur, Some(src)) => src.average(x, y),
                    _ => {
                        let k = ((dy + r) * side + dx + r) as usize;
                        let carried = self.carry[k];
                        self.carry[k] = [0, 1, 2, 3].map(|c| carried[c] + (here[c] - carried[c]) * PICK_UP);
                        carried
                    }
                };
                for c in 0..4 {
                    buf.px[i + c] = (here[c] + (want[c] - here[c]) * f).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// A copy of part of the picture.
struct Region {
    area: Rect,
    px: Vec<u8>,
}
impl Region {
    fn copy(buf: &PixBuf, area: Rect) -> Self {
        let area = area.clip(buf.w, buf.h);
        let mut px = Vec::with_capacity((area.w * area.h * 4) as usize);
        for y in area.y..area.y + area.h {
            let i = ((y * buf.w + area.x) * 4) as usize;
            px.extend_from_slice(&buf.px[i..i + (area.w * 4) as usize]);
        }
        Self { area, px }
    }
    /// The 3 × 3 average around a pixel, colour weighted by alpha so see-through pixels do not darken the edge.
    fn average(&self, x: i32, y: i32) -> [f32; 4] {
        let a0 = self.area;
        let (mut sum, mut alpha, mut n) = ([0.0f32; 3], 0.0f32, 0.0f32);
        for j in -1..=1 {
            for i in -1..=1 {
                let (sx, sy) = ((x + i).clamp(a0.x, a0.x + a0.w - 1) - a0.x, (y + j).clamp(a0.y, a0.y + a0.h - 1) - a0.y);
                let k = ((sy * a0.w + sx) * 4) as usize;
                let a = self.px[k + 3] as f32;
                for c in 0..3 {
                    sum[c] += self.px[k + c] as f32 * a;
                }
                alpha += a;
                n += 1.0;
            }
        }
        if alpha <= 0.0 {
            return [0.0; 4];
        }
        [sum[0] / alpha, sum[1] / alpha, sum[2] / alpha, alpha / n]
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/smudge/tests.rs"]
mod tests;
