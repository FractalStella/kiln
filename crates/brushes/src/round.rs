//! The round tip: how much of each pixel it covers, worked out and not read from a picture.

use crate::chance::dice;
use crate::tips::floor_rest;

/// How far a stamp's rough edge pushes out (above 0) or pulls in at the angle `a` (radians), -0.5..0.5 before
/// `amount`: two rings of smooth random bumps that close up around the tip, different for every `seed`.
pub fn rough_edge(a: f32, seed: u32) -> f32 {
    let ring = |lobes: i32, salt: u32| {
        let t = (a / std::f32::consts::TAU + 0.5) * lobes as f32;
        let (i, f) = super::tips::floor_rest(t);
        let f = f * f * (3.0 - 2.0 * f);
        // The last lobe runs into the first; `a` is never more than one turn, so no remainder is needed.
        let at = |k: i32| dice(if k >= lobes { k - lobes } else { k }, 0, seed ^ salt);
        at(i) + (at(i + 1) - at(i)) * f - 0.5
    };
    ring(7, 0x51) * 0.7 + ring(29, 0xA3) * 0.3
}

/// How much bigger a rough edge can make a stamp, at full Rough edge.
pub const ROUGH_REACH: f32 = 0.3;

/// The highest bump of a rough edge, in pixels, that a stamp leaves out.
pub const UNSEEN_BUMP: f32 = 0.1;

/// How far the round tip's edge reaches at the direction of (lx, ly), as a share of its radius: 1 for a circle, a star
/// with `spikes` points for more than 2 (the points reach the full radius, the notches 40 % of it).
pub fn spike_reach(lx: f32, ly: f32, spikes: f32) -> f32 {
    if spikes < 2.5 {
        return 1.0;
    }
    0.4 + 0.6 * (spikes * ly.atan2(lx) * 0.5).cos().abs().powi(2)
}

/// A round tip's coverage at distance `rr` (0 centre, 1 edge) with `hard` the share that stays solid: the straight
/// ramp Kiln has always used, or a bell curve (Krita's Gaussian fade).
pub fn round_fall(rr: f32, hard: f32, gauss: bool) -> f32 {
    if gauss {
        let u = ((rr - hard) / (1.0 - hard).max(0.001)).clamp(0.0, 1.0);
        let end = (-5.0f32).exp();
        ((-5.0 * u * u).exp() - end) / (1.0 - end)
    } else {
        ((1.0 - rr) / (1.0 - hard).max(0.001)).clamp(0.0, 1.0).powf(1.4)
    }
}

/// Below this short radius, a round tip's edge is worked out from 4 × 4 points per pixel instead of
/// one: a one-point edge on a brush a few pixels wide looks stepped.
pub const SAMPLED_RADIUS: f32 = 2.5;

const SAMPLES: usize = 4;

/// How far past its radius a tip covers pixels at most: its half-pixel edge, or the furthest sample of a small tip.
const TIP_EDGE: f32 = 0.54;

/// How much of the pixel whose centre is (dx, dy) from the stamp's centre the round tip covers, 0 to 1.
/// `radius` is half the tip's length; `roundness` below 1 makes it a flat tip turned by an angle, `turn` its (sin, cos).
pub fn tip_cover(dx: f32, dy: f32, radius: f32, roundness: f32, turn: (f32, f32), hardness: f32) -> f32 {
    let roundness = roundness.clamp(0.05, 1.0);
    let minor = radius * roundness;
    if minor >= SAMPLED_RADIUS {
        return edge(signed_distance(dx, dy, radius, roundness, turn), minor, hardness);
    }
    // Small tips: the share of points inside, each weighed by the softness.
    if let Some(tip) = SmallTip::of(radius, roundness, turn, hardness) {
        return tip.row(0.5 - dx, dy).share(0);
    }
    let mut sum = 0.0;
    for j in 0..SAMPLES {
        for i in 0..SAMPLES {
            let (ox, oy) = ((i as f32 + 0.5) / SAMPLES as f32 - 0.5, (j as f32 + 0.5) / SAMPLES as f32 - 0.5);
            let s = signed_distance(dx + ox, dy + oy, radius, roundness, turn);
            if s < 0.0 {
                sum += softness(-s, minor, hardness);
            }
        }
    }
    sum / (SAMPLES * SAMPLES) as f32
}

/// `tip_cover` of a tip that is not small (`SAMPLED_RADIUS`), for (dx, dy) and a pixel further right for each of `out`.
pub fn tip_cover_row((dx, dy): (f32, f32), radius: f32, roundness: f32, turn: (f32, f32), hardness: f32, out: &mut [f32]) {
    let roundness = roundness.clamp(0.05, 1.0);
    for (i, out) in out.iter_mut().enumerate() {
        *out = edge(signed_distance(dx + i as f32, dy, radius, roundness, turn), radius * roundness, hardness);
    }
}

/// A small tip without a soft band, as `tip_cover` reads it: which of each pixel's `SAMPLES` x `SAMPLES` points lie inside.
/// A bristle brush lays a hundred thousand of these a frame, each on a few pixels, so it works out where each row of
/// points enters and leaves the tip instead of trying every point.
pub struct SmallTip {
    /// The tip's edge: the (x, y) from the middle where a x² + 2 b x y + c y² is `r2`.
    a: f32,
    b: f32,
    c: f32,
    r2: f32,
}

impl SmallTip {
    /// None for a tip that is big or has a soft band.
    pub fn of(radius: f32, roundness: f32, (sin, cos): (f32, f32), hardness: f32) -> Option<SmallTip> {
        let roundness = roundness.clamp(0.05, 1.0);
        let minor = radius * roundness;
        if minor >= SAMPLED_RADIUS || softness(0.0, minor, hardness) < 1.0 {
            return None;
        }
        let flat = if roundness >= 0.999 { 1.0 } else { 1.0 / (roundness * roundness) };
        let (a, c) = (cos * cos + sin * sin * flat, sin * sin + cos * cos * flat);
        Some(SmallTip { a, b: sin * cos * (1.0 - flat), c, r2: radius * radius })
    }
    /// The points inside in the pixel row whose centre is `dy` below the tip's middle, which is `x` right of the edge
    /// the points are counted from.
    pub fn row(&self, x: f32, dy: f32) -> Inside {
        const N: f32 = SAMPLES as f32;
        Inside(std::array::from_fn(|j| {
            let y = dy + (j as f32 + 0.5) / N - 0.5;
            let left = self.b * self.b * y * y - self.a * (self.c * y * y - self.r2);
            if left <= 0.0 {
                return (0, -1);
            }
            let (middle, half) = (x - self.b * y / self.a, left.sqrt() / self.a);
            let ((first, _), (last, rest)) = (floor_rest((middle - half) * N - 0.5), floor_rest((middle + half) * N - 0.5));
            (first + 1, if rest > 0.0 { last } else { last - 1 })
        }))
    }
}

/// The points of a pixel row inside a `SmallTip`: the first and last of each of its rows of points, counted from the
/// left edge of a pixel.
pub struct Inside([(i32, i32); SAMPLES]);

impl Inside {
    /// The pixels with points inside, counted from the same edge, last one not included.
    pub fn pixels(&self) -> std::ops::Range<i32> {
        let some = || self.0.iter().filter(|(first, last)| first <= last);
        let n = SAMPLES as i32;
        some().map(|s| s.0.div_euclid(n)).min().unwrap_or(0)..some().map(|s| s.1.div_euclid(n) + 1).max().unwrap_or(0)
    }
    /// The share of pixel `x`'s points that are inside.
    #[inline]
    pub fn share(&self, x: i32) -> f32 {
        let (left, n) = (x * SAMPLES as i32, SAMPLES as i32);
        let inside: i32 = self.0.iter().map(|(first, last)| ((*last).min(left + n - 1) - (*first).max(left) + 1).max(0)).sum();
        inside as f32 / (SAMPLES * SAMPLES) as f32
    }
}

/// The distance in pixels from the tip's edge, negative inside, for a round or flat (elliptic) tip.
#[inline]
fn signed_distance(dx: f32, dy: f32, radius: f32, roundness: f32, (sin, cos): (f32, f32)) -> f32 {
    if roundness >= 0.999 {
        return (dx * dx + dy * dy).sqrt() - radius;
    }
    let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
    // The distance on the ellipse scaled to a circle, brought back to pixels along the same ray (close enough
    // near the edge, which is all the anti-aliasing needs).
    let scaled = (u * u + (v / roundness) * (v / roundness)).sqrt();
    if scaled < 1e-4 {
        return -radius * roundness;
    }
    (scaled - radius) * (u * u + v * v).sqrt() / scaled
}

/// Coverage from the signed distance: a one-pixel anti-aliased edge, faded by the softness inside it.
#[inline]
fn edge(signed: f32, minor: f32, hardness: f32) -> f32 {
    (0.5 - signed).clamp(0.0, 1.0) * softness((-signed).max(0.0), minor, hardness)
}

/// 1 deep inside, fading to 0 at the edge over the soft band. The band is (1 - hardness)² of the radius, so high
/// hardness stays crisp on big brushes (85 % on a 130 px brush was a 10 px blur before) and low hardness
/// still fades all the way in.
#[inline]
pub fn softness(depth: f32, minor: f32, hardness: f32) -> f32 {
    let h = 1.0 - hardness.clamp(0.0, 1.0);
    let band = minor * h * h;
    if band <= 1.0 {
        return 1.0;
    }
    let t = (depth / band).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a round tip surely covers a pixel fully or not at all, wherever its rough edge runs, so only the pixels
/// between need the edge worked out. A bristle brush lays thousands of small stamps, and their edges were most of its work.
pub struct SureParts {
    roundness: f32,
    /// The squared distances, on the ellipse scaled to a circle, below which it covers fully and past which not at all.
    whole: f32,
    none: f32,
    /// The squared distance past which a pixel is out of reach whatever the tip's shape: tighter for a tiny flat tip.
    reach: f32,
}

impl SureParts {
    pub fn of(radius: f32, roundness: f32, rough: f32, hardness: f32) -> SureParts {
        // As `tip_cover` and `signed_distance` read them.
        let roundness = if roundness >= 0.999 { 1.0 } else { roundness.max(0.05) };
        let crisp = softness(0.0, radius * roundness, hardness) >= 1.0;
        let (edge, bumps) = ((TIP_EDGE + 0.01) / roundness, rough * ROUGH_REACH);
        let whole = if crisp { ((radius - edge) * (1.0 - bumps)).max(0.0).powi(2) } else { 0.0 };
        SureParts {
            roundness,
            whole,
            none: ((radius + edge) * (1.0 + bumps)).powi(2),
            reach: ((radius + TIP_EDGE) * (1.0 + bumps)).powi(2),
        }
    }
    /// How far to each side the tip can reach in the row `dy` from its middle; below 0 when it does not reach it.
    pub fn half_row(&self, dy: f32) -> f32 {
        let left = self.reach - dy * dy;
        if left < 0.0 { -1.0 } else { left.sqrt() }
    }
    /// Whether the pixel (dx, dy) from the middle is covered fully (true) or not at all; None near the edge.
    #[inline]
    pub fn at(&self, dx: f32, dy: f32, (sin, cos): (f32, f32)) -> Option<bool> {
        if dx * dx + dy * dy > self.reach {
            return Some(false);
        }
        let (u, v) = (dx * cos + dy * sin, (dy * cos - dx * sin) / self.roundness);
        let far = u * u + v * v;
        if far < self.whole { Some(true) } else { (far > self.none).then_some(false) }
    }
}
