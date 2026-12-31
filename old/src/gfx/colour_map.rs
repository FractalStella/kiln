//! What a colour correction does to one colour: Levels, Curves, Hue, saturation, brightness and the like, as plain maps from a
//! colour to a colour. Paint's adjustments run them over pixels (`Map::run`), its correction layers over what is under
//! them, on the CPU (`Map::at`) and in the layer compositor, whose `correct` in gpu/layer.wgsl does the same maths.
use rayon::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Map {
    /// Each channel by its own table (levels, curves, posterise, invert).
    Channels(Box<[[u8; 256]; 3]>),
    /// One colour for each lightness (gradient map, threshold).
    Light(Box<[[u8; 3]; 256]>),
    /// Turned by `hue` degrees; saturation, brightness and contrast from -100 to 100. With `colorize` every colour
    /// takes the one hue and saturation instead, keeping its lightness.
    Hue { hue: f32, sat: f32, bri: f32, con: f32, colorize: bool },
    /// What the shadows, middle tones and highlights move by, in RGB steps of 255. `keep_light` then puts the
    /// lightness back, so only the colour moves.
    Balance { push: [[f32; 3]; 3], keep_light: bool },
    /// For each hue (a 255th of the circle) how far it turns, how vivid and how light it gets; 128 is as it was.
    ByHue(Box<[[u8; 3]; 256]>),
}

/// The lightness of an sRGB colour, 0 to 1.
pub fn luma(px: &[u8]) -> f32 {
    (0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32) / 255.0
}

/// How much a pixel of lightness `l` is shadow, middle tone and highlight; the three add up to one.
pub fn tone_weights(l: f32) -> [f32; 3] {
    let s = ((0.5 - l) * 2.0).clamp(0.0, 1.0);
    let h = ((l - 0.5) * 2.0).clamp(0.0, 1.0);
    [s, 1.0 - s - h, h]
}

/// What the middle of a `ByHue` table stands for, and how many degrees one step of its first number turns a hue.
const AS_IT_WAS: f32 = 128.0;
const TURN_STEP: f32 = 0.5;
/// At 100 Colour mixer makes the colours of a hue lighter or darker by this much of the whole range.
const HUE_LIGHT: f32 = 0.3;

fn to_byte(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// The hue (degrees), saturation and lightness of a colour, all channels 0 to 1.
fn to_hsl([r, g, b]: [f32; 3]) -> [f32; 3] {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let (l, dl) = ((mx + mn) / 2.0, mx - mn);
    if dl <= 0.0 {
        return [0.0, 0.0, l];
    }
    let s = if l > 0.5 { dl / (2.0 - mx - mn) } else { dl / (mx + mn) };
    let h = if mx == r {
        (g - b) / dl + if g < b { 6.0 } else { 0.0 }
    } else if mx == g {
        (b - r) / dl + 2.0
    } else {
        (r - g) / dl + 4.0
    };
    [h * 60.0, s, l]
}

fn from_hsl([h, s, l]: [f32; 3]) -> [f32; 3] {
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    [120.0, 0.0, -120.0].map(|off: f32| {
        let t = (h + off).rem_euclid(360.0);
        if t < 60.0 {
            p + (q - p) * t / 60.0
        } else if t < 180.0 {
            q
        } else if t < 240.0 {
            p + (q - p) * (240.0 - t) / 60.0
        } else {
            p
        }
    })
}

impl Map {
    /// Channels from one table each, made by `f(channel, value)`.
    pub fn channels(f: impl Fn(usize, u8) -> u8) -> Map {
        Map::Channels(Box::new(std::array::from_fn(|k| std::array::from_fn(|v| f(k, v as u8)))))
    }
    /// A colour for each lightness (0 to 255), made by `f`.
    pub fn light(f: impl Fn(u8) -> [u8; 3]) -> Map {
        Map::Light(Box::new(std::array::from_fn(|v| f(v as u8))))
    }
    /// From how far each of six hues (red, yellow, green, cyan, blue, magenta) turns towards the next, and how vivid and
    /// how light it gets, -100 to 100; what is between two of them gets some of both.
    pub fn by_hue(six: &[[f32; 3]; 6]) -> Map {
        Map::ByHue(Box::new(std::array::from_fn(|v| {
            let at = v as f32 / 255.0 * 6.0;
            let (n, t) = (at as usize, at.fract());
            let t = t * t * (3.0 - 2.0 * t);
            // One hue to the next is 60 degrees.
            let full = [60.0 / TURN_STEP, 127.0, 127.0];
            std::array::from_fn(|k| {
                let part = (six[n % 6][k] * (1.0 - t) + six[(n + 1) % 6][k] * t) / 100.0;
                to_byte(AS_IT_WAS + part * full[k])
            })
        })))
    }
    /// What `c` (sRGB) becomes.
    pub fn at(&self, c: [u8; 3]) -> [u8; 3] {
        match self {
            Map::Channels(t) => std::array::from_fn(|k| t[k][c[k] as usize]),
            Map::Light(t) => t[to_byte(luma(&c) * 255.0) as usize],
            Map::Hue { hue, sat, bri, con, colorize } => {
                let unit = |c: [u8; 3]| c.map(|v| v as f32 / 255.0);
                let (from, hue, sat) = if *colorize {
                    let one = [*hue, ((sat + 100.0) / 200.0).clamp(0.0, 1.0), to_hsl(unit(c))[2]];
                    (from_hsl(one).map(|v| to_byte(v * 255.0)), 0.0, 0.0)
                } else {
                    (c, *hue, *sat)
                };
                let [h, s, l] = to_hsl(unit(from));
                let turned = from_hsl([h + hue, (s * (100.0 + sat) / 100.0).clamp(0.0, 1.0), l]);
                let pull = ((100.0 + con) / 100.0).powi(2);
                turned.map(|v| to_byte(((v * 255.0 + bri * 2.55) - 128.0) * pull + 128.0))
            }
            Map::ByHue(t) => {
                let [h, s, l] = to_hsl(c.map(|v| v as f32 / 255.0));
                // Between two entries it takes some of both, or colours almost the same would come out apart.
                let at = (h / 360.0 * 255.0).clamp(0.0, 255.0);
                let (low, high) = (t[at as usize], t[(at as usize + 1).min(255)]);
                let [turn, vivid, light]: [f32; 3] = std::array::from_fn(|k| {
                    let (a, b) = (low[k] as f32, high[k] as f32);
                    a + (b - a) * at.fract() - AS_IT_WAS
                });
                // Greys have no hue, so the paler a colour is the less it gets lighter.
                let l = (l + light / 127.0 * HUE_LIGHT * s).clamp(0.0, 1.0);
                from_hsl([h + turn * TURN_STEP, (s * (1.0 + vivid / 127.0)).clamp(0.0, 1.0), l]).map(|v| to_byte(v * 255.0))
            }
            Map::Balance { push, keep_light } => {
                let was = luma(&c);
                let w = tone_weights(was);
                let mut out: [f32; 3] =
                    std::array::from_fn(|k| (c[k] as f32 + (0..3).map(|t| w[t] * push[t][k]).sum::<f32>()).clamp(0.0, 255.0));
                if *keep_light {
                    let lift = was * 255.0 - (0.299 * out[0] + 0.587 * out[1] + 0.114 * out[2]);
                    out = out.map(|v| v + lift);
                }
                out.map(to_byte)
            }
        }
    }
    /// Every pixel of `px` (RGBA) corrected, alpha kept.
    pub fn run(&self, px: &mut [u8]) {
        px.par_chunks_mut(4).for_each(|p| {
            let c = self.at([p[0], p[1], p[2]]);
            p[..3].copy_from_slice(&c);
        });
    }
    /// The map's table as one row of 256 RGBA pixels for the compositor; black where the maths needs none.
    pub fn table(&self) -> Vec<u8> {
        (0..256)
            .flat_map(|v| {
                let [r, g, b] = match self {
                    Map::Channels(t) => std::array::from_fn(|k| t[k][v]),
                    Map::Light(t) | Map::ByHue(t) => t[v],
                    _ => [0; 3],
                };
                [r, g, b, 255]
            })
            .collect()
    }
    /// The number `correct` in gpu/layer.wgsl knows the map by.
    pub(super) fn index(&self) -> u32 {
        match self {
            Map::Channels(_) => 0,
            Map::Light(_) => 1,
            Map::Hue { .. } => 2,
            Map::Balance { .. } => 3,
            Map::ByHue(_) => 4,
        }
    }
    /// The settings as `correct` in gpu/layer.wgsl reads them.
    pub(super) fn uniform(&self) -> [[f32; 4]; 3] {
        match self {
            Map::Channels(_) | Map::Light(_) | Map::ByHue(_) => [[0.0; 4]; 3],
            Map::Hue { hue, sat, bri, con, colorize } => [[*hue, *sat, *bri, *con], [f32::from(*colorize), 0.0, 0.0, 0.0], [0.0; 4]],
            Map::Balance { push: [s, m, h], keep_light } => {
                [[s[0], s[1], s[2], f32::from(*keep_light)], [m[0], m[1], m[2], 0.0], [h[0], h[1], h[2], 0.0]]
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/colour_map/tests.rs"]
mod tests;
