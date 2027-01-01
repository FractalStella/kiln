//! How one colour is mixed over another: the blend modes of layers and brushes. The graphics card does the same sums in
//! `crates/gpu/src/mixer.wgsl`; a change here is made there too, and the tests of `gpu/` compare the two.

use std::sync::LazyLock;

use crate::colour::{linear_to_srgb, srgb_to_linear};

/// A way to mix a colour (the top) with what is under it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    SoftLight,
    HardLight,
    ColourDodge,
    ColourBurn,
    Add,
    LinearBurn,
    Darken,
    Lighten,
    Difference,
    Exclusion,
    Subtract,
    Divide,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Hue,
    Saturation,
    Colour,
    Luminosity,
    DarkerColour,
    LighterColour,
    Dissolve,
}

impl Blend {
    /// Every mode, with its name in files and its name on screen. The graphics card knows a mode by its place here.
    pub const ALL: [(Blend, &str, &str); 27] = [
        (Blend::Normal, "normal", "Normal"),
        (Blend::Multiply, "multiply", "Multiply"),
        (Blend::Screen, "screen", "Screen"),
        (Blend::Overlay, "overlay", "Overlay"),
        (Blend::SoftLight, "soft_light", "Soft light"),
        (Blend::HardLight, "hard_light", "Hard light"),
        (Blend::ColourDodge, "colour_dodge", "Colour dodge"),
        (Blend::ColourBurn, "colour_burn", "Colour burn"),
        (Blend::Add, "add", "Add"),
        (Blend::LinearBurn, "linear_burn", "Linear burn"),
        (Blend::Darken, "darken", "Darken"),
        (Blend::Lighten, "lighten", "Lighten"),
        (Blend::Difference, "difference", "Difference"),
        (Blend::Exclusion, "exclusion", "Exclusion"),
        (Blend::Subtract, "subtract", "Subtract"),
        (Blend::Divide, "divide", "Divide"),
        (Blend::VividLight, "vivid_light", "Vivid light"),
        (Blend::LinearLight, "linear_light", "Linear light"),
        (Blend::PinLight, "pin_light", "Pin light"),
        (Blend::HardMix, "hard_mix", "Hard mix"),
        (Blend::Hue, "hue", "Hue"),
        (Blend::Saturation, "saturation", "Saturation"),
        (Blend::Colour, "colour", "Colour"),
        (Blend::Luminosity, "luminosity", "Luminosity"),
        (Blend::DarkerColour, "darker_colour", "Darker colour"),
        (Blend::LighterColour, "lighter_colour", "Lighter colour"),
        (Blend::Dissolve, "dissolve", "Dissolve"),
    ];

    /// The place of the mode in [`Blend::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The name of the mode in files.
    pub fn key(self) -> &'static str {
        Self::ALL[self.index()].1
    }

    /// The name of the mode on screen.
    pub fn label(self) -> &'static str {
        Self::ALL[self.index()].2
    }

    /// Finds a mode by its name in files.
    pub fn from_key(key: &str) -> Option<Blend> {
        Self::ALL.iter().find(|(_, name, _)| *name == key).map(|(blend, ..)| *blend)
    }

    /// The colour that `top` makes over `under`, before their opacities count.
    pub fn colour(self, under: [f32; 3], top: [f32; 3]) -> [f32; 3] {
        let whole = |by: f32, of: [f32; 3]| with_light(of, by);
        match self {
            Blend::Hue => whole(light(under), with_range(top, range(under))),
            Blend::Saturation => whole(light(under), with_range(under, range(top))),
            Blend::Colour => whole(light(under), top),
            Blend::Luminosity => whole(light(top), under),
            Blend::DarkerColour if light(top) < light(under) => top,
            Blend::LighterColour if light(top) > light(under) => top,
            Blend::DarkerColour | Blend::LighterColour => under,
            _ => std::array::from_fn(|channel| self.channel(under[channel], top[channel])),
        }
    }

    /// The same for one channel, in the modes that look at each channel by itself.
    fn channel(self, under: f32, top: f32) -> f32 {
        let screen = |a: f32, b: f32| a + b - a * b;
        let hard = |a: f32, b: f32| if b <= 0.5 { a * 2.0 * b } else { screen(a, 2.0 * b - 1.0) };
        let dodge = |a: f32, b: f32| match () {
            () if a <= 0.0 => 0.0,
            () if b >= 1.0 => 1.0,
            () => (a / (1.0 - b)).min(1.0),
        };
        let burn = |a: f32, b: f32| match () {
            () if a >= 1.0 => 1.0,
            () if b <= 0.0 => 0.0,
            () => 1.0 - ((1.0 - a) / b).min(1.0),
        };
        match self {
            Blend::Multiply => under * top,
            Blend::Screen => screen(under, top),
            Blend::Overlay => hard(top, under),
            Blend::HardLight => hard(under, top),
            Blend::SoftLight if top <= 0.5 => under - (1.0 - 2.0 * top) * under * (1.0 - under),
            Blend::SoftLight => {
                let bent = if under <= 0.25 { ((16.0 * under - 12.0) * under + 4.0) * under } else { under.sqrt() };
                under + (2.0 * top - 1.0) * (bent - under)
            }
            Blend::ColourDodge => dodge(under, top),
            Blend::ColourBurn => burn(under, top),
            Blend::Add => (under + top).min(1.0),
            Blend::LinearBurn => (under + top - 1.0).max(0.0),
            Blend::Darken => under.min(top),
            Blend::Lighten => under.max(top),
            Blend::Difference => (under - top).abs(),
            Blend::Exclusion => under + top - 2.0 * under * top,
            Blend::Subtract => (under - top).max(0.0),
            Blend::Divide if top <= 0.0 => 1.0,
            Blend::Divide => (under / top).min(1.0),
            Blend::VividLight if top < 0.5 => burn(under, 2.0 * top),
            Blend::VividLight => dodge(under, 2.0 * (top - 0.5)),
            Blend::LinearLight => (under + 2.0 * top - 1.0).clamp(0.0, 1.0),
            Blend::PinLight if top < 0.5 => under.min(2.0 * top),
            Blend::PinLight => under.max(2.0 * (top - 0.5)),
            Blend::HardMix => f32::from(u8::from(under + top >= 1.0)),
            _ => top,
        }
    }
}

/// How light a colour is for the modes that look at whole colours. These are the numbers of the web standard for mixing
/// colours (W3C Compositing and Blending), which other painting programs use too.
fn light([r, g, b]: [f32; 3]) -> f32 {
    0.3 * r + 0.59 * g + 0.11 * b
}

/// The lowest and the highest channel of a colour.
fn ends([r, g, b]: [f32; 3]) -> (f32, f32) {
    (r.min(g).min(b), r.max(g).max(b))
}

/// How far apart the channels of a colour are, which is how vivid it is.
fn range(colour: [f32; 3]) -> f32 {
    let (low, high) = ends(colour);
    high - low
}

/// The colour made as vivid as `range` says.
fn with_range(colour: [f32; 3], range: f32) -> [f32; 3] {
    let (low, high) = ends(colour);
    if high <= low { [0.0; 3] } else { colour.map(|v| (v - low) * range / (high - low)) }
}

/// The colour made as light as `to` says. What then leaves 0 to 1 is pulled back towards its grey.
fn with_light(colour: [f32; 3], to: f32) -> [f32; 3] {
    let by = to - light(colour);
    let mut colour = colour.map(|v| v + by);
    let (grey, (low, high)) = (light(colour), ends(colour));
    if low < 0.0 && grey > low {
        colour = colour.map(|v| grey + (v - grey) * grey / (grey - low));
    }
    if high > 1.0 && high > grey {
        colour = colour.map(|v| grey + (v - grey) * (1.0 - grey) / (high - grey));
    }
    colour
}

/// The numbers that colours are mixed in. Pictures are stored the same way with both; only the sums differ.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum BlendSpace {
    /// Real light: vivid colours mix without going dark between them.
    #[default]
    Linear,
    /// The stored numbers, as most older programs do.
    Gamma,
}

/// Every stored value as real light.
static TO_LIGHT: LazyLock<[f32; 256]> = LazyLock::new(|| std::array::from_fn(|v| srgb_to_linear(v as f32 / 255.0)));

/// Real light in this many steps, each as its stored value: fine enough that no dark tone is skipped.
const LIGHT_STEPS: usize = 65535;
static FROM_LIGHT: LazyLock<Vec<u8>> =
    LazyLock::new(|| (0..=LIGHT_STEPS).map(|step| to_byte(linear_to_srgb(step as f32 / LIGHT_STEPS as f32))).collect());

/// A value from 0 to 1 as a byte. Adding a half and cutting is much faster here than `round`.
pub fn to_byte(v: f32) -> u8 {
    (v * 255.0 + 0.5) as u8
}

impl BlendSpace {
    /// Its name in files.
    pub fn key(self) -> &'static str {
        match self {
            BlendSpace::Linear => "linear",
            BlendSpace::Gamma => "gamma",
        }
    }

    /// Finds one by its name in files.
    pub fn from_key(key: &str) -> Option<BlendSpace> {
        [BlendSpace::Linear, BlendSpace::Gamma].into_iter().find(|space| space.key() == key)
    }

    /// A stored byte as the number (0 to 1) that is used to mix.
    pub fn decode(self, v: u8) -> f32 {
        match self {
            BlendSpace::Linear => TO_LIGHT[usize::from(v)],
            BlendSpace::Gamma => f32::from(v) / 255.0,
        }
    }

    /// The same for a stored value that is already 0 to 1. It reads between two entries of the table, which is exact enough
    /// and much faster than the real curve: a brush does this for each pixel of each stamp.
    pub fn decode_between(self, v: f32) -> f32 {
        match self {
            BlendSpace::Linear => {
                let at = v.clamp(0.0, 1.0) * 255.0;
                let low = (at as usize).min(254);
                TO_LIGHT[low] + (TO_LIGHT[low + 1] - TO_LIGHT[low]) * (at - low as f32)
            }
            BlendSpace::Gamma => v,
        }
    }

    /// A number that was used to mix, back as the byte to store.
    pub fn encode(self, v: f32) -> u8 {
        match self {
            BlendSpace::Linear => FROM_LIGHT[(v.clamp(0.0, 1.0) * LIGHT_STEPS as f32 + 0.5) as usize],
            BlendSpace::Gamma => to_byte(v),
        }
    }

    /// A stored pixel as the numbers that are used to mix.
    pub fn decode_pixel(self, [r, g, b, a]: [u8; 4]) -> Paint {
        [self.decode(r), self.decode(g), self.decode(b), f32::from(a) / 255.0]
    }

    /// The pixel to store.
    pub fn encode_pixel(self, [r, g, b, a]: Paint) -> [u8; 4] {
        [self.encode(r), self.encode(g), self.encode(b), to_byte(a)]
    }
}

/// A pixel while layers are mixed: its colour in the numbers of a [`BlendSpace`], not multiplied by the opacity that comes
/// last. It is only rounded to bytes when all layers are in, as on the graphics card: rounding after each layer would show
/// in dark colours.
pub type Paint = [f32; 4];

/// Nothing at all.
pub const CLEAR: Paint = [0.0; 4];

/// Mixes `top` over `under`. `at` is where the pixel is: Dissolve decides by it which pixels stay.
pub fn mix(under: Paint, top: Paint, opacity: f32, blend: Blend, at: [i32; 2]) -> Paint {
    let [r, g, b, covers] = top;
    let mut covers = covers * opacity.clamp(0.0, 1.0);
    if blend == Blend::Dissolve {
        covers = f32::from(u8::from(chance_at(at) < covers));
    }
    if covers <= 0.0 {
        return under;
    }
    let ([under_r, under_g, under_b, below], top) = (under, [r, g, b]);
    let under = [under_r, under_g, under_b];
    let all = covers + below * (1.0 - covers);
    let blended = blend.colour(under, top);
    let channel = |k: usize| {
        let here = (1.0 - below) * top[k] + below * blended[k];
        ((here * covers + under[k] * below * (1.0 - covers)) / all).clamp(0.0, 1.0)
    };
    [channel(0), channel(1), channel(2), all]
}

/// The chance of a place, from 0 to 1, always the same for the same place. Across and down are mixed up apart from each
/// other, so no lines or repeats show in a picture of any width.
fn chance_at([x, y]: [i32; 2]) -> f32 {
    let mixed = x.cast_unsigned().wrapping_mul(0x9E37_79B1) ^ y.cast_unsigned().wrapping_mul(0x85EB_CA6B);
    let mixed = (mixed ^ (mixed >> 16)).wrapping_mul(0x7FEB_352D);
    let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x846C_A68B);
    ((mixed ^ (mixed >> 16)) & 0xFFFF) as f32 / 65536.0
}

/// Goes from `under` to `over` by `amount` (0 to 1): a folder that mixes into what is below it, seen in part.
pub fn fade(under: Paint, over: Paint, amount: f32) -> Paint {
    let amount = amount.clamp(0.0, 1.0);
    let all = under[3] + (over[3] - under[3]) * amount;
    if all <= 0.0 {
        return CLEAR;
    }
    let channel = |k: usize| ((under[k] * under[3] * (1.0 - amount) + over[k] * over[3] * amount) / all).clamp(0.0, 1.0);
    [channel(0), channel(1), channel(2), all]
}

/// A stored colour shown in `tint`, as a layer with a colour of its own: dark parts take the tint and light parts fade to
/// white. In whole numbers, rounded down, as drawings were always tinted.
pub fn tinted([r, g, b]: [u8; 3], tint: [u8; 3]) -> [u8; 3] {
    // The weights of `colour::luma`, in thousandths.
    let light = (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000;
    tint.map(u32::from).map(|v| (v + (255 - v) * light / 255) as u8)
}
