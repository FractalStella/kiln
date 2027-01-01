//! Paper that is still wet.

/// Paper still wet from watercolour strokes that bled, so the next stroke over it runs further (wet on
/// wet). Each bled stroke leaves a spot that dries evenly over its "Stays wet" time. Times are
/// seconds from any fixed start; positions are canvas pixels.
#[derive(Default)]
pub struct Damp {
    spots: Vec<Spot>,
}
/// Where one stroke wetted the paper.
struct Spot {
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    /// How wet, 0 to 1, per `DAMP_CELL` × `DAMP_CELL` block.
    wet: Vec<f32>,
    at: f64,
    lasts: f32,
}
/// Wetness is kept per block of this many pixels a side: the edge of a run is soft anyway.
const DAMP_CELL: i32 = 4;
/// The oldest spots are dropped past this many.
const DAMP_MOST: usize = 32;

impl Damp {
    /// A stroke that covers the area at canvas pixel `at`, `size` large, by `a` (0 to 1 for each pixel) wets the paper at
    /// time `now` for `lasts` seconds.
    pub fn add(&mut self, at: (i32, i32), size: (usize, usize), a: &[f32], now: f64, lasts: f32) {
        let ((x, y), (w, h)) = (at, size);
        self.spots.retain(|s| now - s.at < s.lasts as f64);
        if lasts <= 0.0 || w == 0 || h == 0 || a.len() < w * h {
            return;
        }
        let cell = DAMP_CELL as usize;
        let (cw, ch) = (w.div_ceil(cell), h.div_ceil(cell));
        let mut wet = vec![0.0f32; cw * ch];
        for py in 0..h {
            for px in 0..w {
                let i = (py / cell) * cw + px / cell;
                wet[i] = wet[i].max(a[py * w + px].clamp(0.0, 1.0));
            }
        }
        self.spots.push(Spot { x, y, w: cw, h: ch, wet, at: now, lasts });
        if self.spots.len() > DAMP_MOST {
            self.spots.remove(0);
        }
    }
    /// How wet the paper is at canvas pixel (x, y) at time `now`, 0 (dry) to 1.
    pub fn wet(&self, x: i32, y: i32, now: f64) -> f32 {
        self.spots.iter().fold(0.0f32, |most, s| {
            let age = (now - s.at) as f32;
            if age < 0.0 || age >= s.lasts {
                return most;
            }
            let (cx, cy) = ((x - s.x).div_euclid(DAMP_CELL), (y - s.y).div_euclid(DAMP_CELL));
            if cx < 0 || cy < 0 || cx as usize >= s.w || cy as usize >= s.h {
                return most;
            }
            most.max(s.wet[cy as usize * s.w + cx as usize] * (1.0 - age / s.lasts))
        })
    }
    /// Dries the paper at once (another canvas).
    pub fn clear(&mut self) {
        self.spots.clear();
    }
}
