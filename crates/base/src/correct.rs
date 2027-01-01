//! What a correction does to one colour: levels, curves, hue and the like, each as a [`Map`] from a colour to a colour. The
//! graphics card does the same sums in `crates/gpu/src/mixer.wgsl`; a change here is made there too, and the tests of `gpu/`
//! compare the two. Both take and give whole bytes, so that they agree.

use crate::colour::luma;

/// A correction that is ready to be used on colours.
#[derive(Clone, PartialEq, Debug)]
pub enum Map {
    /// Each channel by a table of its own: levels, curves, fewer steps, inverted.
    Channels(Box<[[u8; 3]; 256]>),
    /// One colour for each lightness: a gradient over the picture, or black and white only.
    Light(Box<[[u8; 3]; 256]>),
    /// The hue turned by `hue` degrees; `vivid`, `bright` and `contrast` go from -100 to 100. With `one_hue` every colour
    /// takes that hue, as vivid as it says, and keeps its lightness.
    Hue { hue: f32, vivid: f32, bright: f32, contrast: f32, one_hue: bool },
    /// What the shadows, the middle tones and the highlights move by, in steps of 255 for red, green and blue.
    /// `keep_light` puts the lightness back after it.
    Balance { push: [[f32; 3]; 3], keep_light: bool },
    /// For each hue (in steps of a 255th of the circle): how far it turns, how vivid and how light it gets. See [`SAME`].
    ByHue(Box<[[u8; 3]; 256]>),
}

/// The entry of a [`Map::ByHue`] table that changes nothing.
const SAME: f32 = 128.0;
/// How many degrees one step of such an entry turns a hue.
const TURN_STEP: f32 = 0.5;
/// How much of the whole range the lightest setting of a hue makes it lighter.
const LIGHT_MOST: f32 = 0.3;

/// The nearest byte to a value from 0 to 255.
fn byte(v: f32) -> u8 {
    (v + 0.5) as u8
}

/// A colour as values from 0 to 1.
fn unit(colour: [u8; 3]) -> [f32; 3] {
    colour.map(|v| f32::from(v) / 255.0)
}

/// How much a lightness (0 to 1) is shadow, middle tone and highlight. The three add up to one.
pub fn tone_weights(light: f32) -> [f32; 3] {
    let shadow = ((0.5 - light) * 2.0).clamp(0.0, 1.0);
    let highlight = ((light - 0.5) * 2.0).clamp(0.0, 1.0);
    [shadow, 1.0 - shadow - highlight, highlight]
}

/// A colour (0 to 1) as its hue in degrees, how vivid it is and how light it is.
pub fn to_hsl([r, g, b]: [f32; 3]) -> [f32; 3] {
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let (light, range) = ((high + low) / 2.0, high - low);
    if range <= 0.0 {
        return [0.0, 0.0, light];
    }
    let vivid = range / if light > 0.5 { 2.0 - high - low } else { high + low };
    let sixth = match () {
        () if high == r => (g - b) / range + if g < b { 6.0 } else { 0.0 },
        () if high == g => (b - r) / range + 2.0,
        () => (r - g) / range + 4.0,
    };
    [sixth * 60.0, vivid, light]
}

/// The reverse of [`to_hsl`].
pub fn from_hsl([hue, vivid, light]: [f32; 3]) -> [f32; 3] {
    let high = if light < 0.5 { light * (1.0 + vivid) } else { light + vivid - light * vivid };
    let low = 2.0 * light - high;
    [120.0, 0.0, -120.0].map(|turn: f32| match (hue + turn).rem_euclid(360.0) {
        at if at < 60.0 => low + (high - low) * at / 60.0,
        at if at < 180.0 => high,
        at if at < 240.0 => low + (high - low) * (240.0 - at) / 60.0,
        _ => low,
    })
}

impl Map {
    /// Makes the table of each channel with `f(channel, value)`.
    pub fn channels(f: impl Fn(usize, u8) -> u8) -> Map {
        Map::Channels(Box::new(std::array::from_fn(|v| std::array::from_fn(|channel| f(channel, v as u8)))))
    }

    /// Makes the colour of each lightness with `f`.
    pub fn light(f: impl Fn(u8) -> [u8; 3]) -> Map {
        Map::Light(Box::new(std::array::from_fn(|v| f(v as u8))))
    }

    /// From what six hues (red, yellow, green, cyan, blue, magenta) do: how far each turns towards the next one, and how vivid
    /// and how light it gets, -100 to 100. A hue between two of them gets some of both.
    pub fn by_hue(six: &[[f32; 3]; 6]) -> Map {
        // From one of the six hues to the next are 60 degrees.
        let most = [60.0 / TURN_STEP, 127.0, 127.0];
        Map::ByHue(Box::new(std::array::from_fn(|v| {
            let at = v as f32 / 255.0 * 6.0;
            let (hue, part) = (at as usize, at.fract());
            let part = part * part * (3.0 - 2.0 * part);
            std::array::from_fn(|k| {
                let set = six[hue % 6][k] * (1.0 - part) + six[(hue + 1) % 6][k] * part;
                byte(SAME + set / 100.0 * most[k])
            })
        })))
    }

    /// What `colour` becomes.
    pub fn at(&self, colour: [u8; 3]) -> [u8; 3] {
        match self {
            Map::Channels(table) => std::array::from_fn(|channel| table[usize::from(colour[channel])][channel]),
            Map::Light(table) => table[usize::from(byte(luma(colour.map(f32::from))))],
            Map::Hue { hue, vivid, bright, contrast, one_hue } => {
                let (from, turn, more) = if *one_hue {
                    let as_vivid = ((vivid + 100.0) / 200.0).clamp(0.0, 1.0);
                    let one = from_hsl([*hue, as_vivid, to_hsl(unit(colour))[2]]);
                    (one.map(|v| byte(v * 255.0)), 0.0, 0.0)
                } else {
                    (colour, *hue, *vivid)
                };
                let [h, s, l] = to_hsl(unit(from));
                let turned = from_hsl([h + turn, (s * (100.0 + more) / 100.0).clamp(0.0, 1.0), l]);
                let pull = ((100.0 + contrast) / 100.0).powi(2);
                turned.map(|v| byte((v * 255.0 + bright * 2.55 - 128.0) * pull + 128.0))
            }
            Map::Balance { push, keep_light } => {
                let was = luma(colour.map(f32::from)) / 255.0;
                let weights = tone_weights(was);
                let mut out: [f32; 3] = std::array::from_fn(|channel| {
                    let by: f32 = (0..3).map(|tone| weights[tone] * push[tone][channel]).sum();
                    (f32::from(colour[channel]) + by).clamp(0.0, 255.0)
                });
                if *keep_light {
                    let lift = was * 255.0 - luma(out);
                    out = out.map(|v| v + lift);
                }
                out.map(byte)
            }
            Map::ByHue(table) => {
                let [h, s, l] = to_hsl(unit(colour));
                // Some of two entries, or two colours that are almost the same would come out far apart.
                let at = (h / 360.0 * 255.0).clamp(0.0, 255.0);
                let (low, high) = (table[at as usize], table[(at as usize + 1).min(255)]);
                let [turn, vivid, light]: [f32; 3] = std::array::from_fn(|k| {
                    let (a, b) = (f32::from(low[k]), f32::from(high[k]));
                    a + (b - a) * at.fract() - SAME
                });
                // A grey has no hue, so the paler a colour is, the less its lightness changes.
                let light = (l + light / 127.0 * LIGHT_MOST * s).clamp(0.0, 1.0);
                from_hsl([h + turn * TURN_STEP, (s * (1.0 + vivid / 127.0)).clamp(0.0, 1.0), light]).map(|v| byte(v * 255.0))
            }
        }
    }

    /// The table of the map, when it has one.
    pub fn table(&self) -> Option<&[[u8; 3]; 256]> {
        match self {
            Map::Channels(table) | Map::Light(table) | Map::ByHue(table) => Some(table),
            Map::Hue { .. } | Map::Balance { .. } => None,
        }
    }
}
