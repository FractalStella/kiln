//! Filters: what each does to a picture. Nodes, brushes and menus all run these. A filter that gives every colour another one
//! by itself, such as curves, is no filter here but a correction (`kiln_base::correct`).
//!
//! - [`Filter`] says which one it is, with its settings.
//! - [`Picture`] is what it works on: a whole picture, or a part that knows where it is, so that parts fit together.
//!
//! The rest works on whole pictures only, for nodes:
//! - [`repair`] fills holes, [`lines_only`], [`drop_strays`] and [`drop_corners`] put a drawing right.
//! - [`flats`] colours line art from rough strokes.
//! - [`sheet`], [`slice`], [`tiles`] and [`normals`] are for the sprites of games.
//! - [`looks`] shows what is wrong with a picture, and what can be said of it.

mod blurs;
mod detail;
mod drawn;
pub mod flats;
mod ground;
mod halftone;
mod light;
pub mod looks;
mod pack;
mod picture;
mod relief;
mod repair;
mod sheet;
mod tile;
mod tones;

pub use drawn::{drop_corners, drop_strays, lines_only};
pub use ground::{ACROSS, DOWN, masks, tiles};
pub use halftone::{Dots, Halftone, Ink};
pub use picture::{Picture, Pixel, Whole};
pub use relief::normals;
pub use repair::repair;
pub use sheet::{Layout, Pivot, Sheet, Spot, draw_cuts, sheet, slice};

/// A filter with its settings. Lengths are in pixels, angles in degrees, and shares from 0 to 100 unless it says otherwise.
#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    /// Softens evenly (Gaussian). `radius` is the standard deviation, 0.1 to 100.
    Blur {
        radius: f32,
    },
    /// Out of focus, as by the lens of a camera.
    LensBlur {
        radius: f32,
        /// The corners of the opening. Fewer than 3 make it round.
        blades: u32,
        turn: f32,
        /// How much bright spots show the shape of the opening.
        highlights: f32,
    },
    /// Streaks along a line.
    MotionBlur {
        angle: f32,
        distance: f32,
    },
    /// Turned round the middle, by so many degrees.
    SpinBlur {
        turn: f32,
    },
    /// Streaks towards the middle and away from it, by this share of the way there.
    ZoomBlur {
        amount: f32,
    },
    /// Even patches with crisp edges, as if painted. Patches are so many pixels to each side.
    OilPaint {
        patch: u32,
    },
    /// Crisper edges: an unsharp mask. An amount of 100 adds what a blur takes away once.
    Sharpen {
        radius: f32,
        amount: f32,
    },
    /// Only the fine detail, round middle grey.
    HighPass {
        radius: f32,
    },
    /// Grain. The same `seed` gives each pixel the same grain.
    Noise {
        amount: f32,
        seed: u32,
    },
    /// Takes out specks up to so many pixels to each side.
    Despeckle {
        speck: u32,
    },
    /// Big square pixels.
    Pixelate {
        cell: u32,
    },
    /// Grey relief. `light` is where the light comes from.
    Emboss {
        light: f32,
        depth: f32,
    },
    /// Dark lines where the lightness changes.
    FindEdges {
        strength: f32,
    },
    /// What is lighter than `threshold` shines softly. `amount` can be more than 100.
    Glow {
        radius: f32,
        amount: f32,
        threshold: f32,
    },
    /// Streaks of light from what is lighter than `threshold`, away from a point. `from` is a share of the width and the
    /// height, and can be outside of the picture.
    LightRays {
        length: f32,
        amount: f32,
        threshold: f32,
        from: [f32; 2],
    },
    /// A star on each spot that is lighter than `threshold`.
    Stars {
        size: f32,
        points: u32,
        turn: f32,
        amount: f32,
        threshold: f32,
    },
    /// Darker towards the corners, or lighter with an `amount` below 0. `reach` is how far in it goes.
    Vignette {
        amount: f32,
        reach: f32,
    },
    /// Red moves out from the middle and blue in, by so many pixels at the corners, as with a cheap lens.
    ColourFringe {
        amount: f32,
    },
    /// Bulged out, or pulled in with an `amount` below 0. From -100 to 100.
    LensBend {
        amount: f32,
    },
    Halftone(Halftone),
    /// Only so many steps for each channel, 2 or more, with a pattern of dots between them.
    Dither {
        steps: u32,
    },
    /// Only its main colours, so many at most.
    FewColours {
        most: u32,
    },
    /// Moved, and what goes out on one side comes in on the other.
    Offset {
        by: [i32; 2],
    },
    /// Edges that meet when the picture is repeated. `blend` is how much of it goes over softly, 0 to 0.5.
    Seamless {
        blend: f32,
    },
}

impl Filter {
    /// Filters a picture, or a part of one.
    pub fn run(&self, picture: &mut Picture) {
        if picture.pixels.is_empty() {
            return;
        }
        match *self {
            Filter::Blur { radius } => blurs::soft(picture, radius),
            Filter::LensBlur { radius, blades, turn, highlights } => blurs::lens(picture, radius, blades, turn, highlights),
            Filter::MotionBlur { angle, distance } => blurs::motion(picture, angle, distance),
            Filter::SpinBlur { turn } => blurs::radial(picture, blurs::Way::Spin, turn, [0.5; 2]),
            Filter::ZoomBlur { amount } => blurs::radial(picture, blurs::Way::Zoom, amount, [0.5; 2]),
            Filter::OilPaint { patch } => detail::oil_paint(picture, patch as usize),
            Filter::Sharpen { radius, amount } => detail::sharpen(picture, radius, amount / 100.0),
            Filter::HighPass { radius } => detail::high_pass(picture, radius),
            Filter::Noise { amount, seed } => tones::noise(picture, amount, seed),
            Filter::Despeckle { speck } => detail::despeckle(picture, speck as usize),
            Filter::Pixelate { cell } => tile::pixelate(picture, cell),
            Filter::Emboss { light, depth } => detail::emboss(picture, light, depth),
            Filter::FindEdges { strength } => detail::find_edges(picture, strength),
            Filter::Glow { radius, amount, threshold } => light::glow(picture, radius, amount, threshold),
            Filter::LightRays { length, amount, threshold, from } => light::rays(picture, length, amount, threshold, from),
            Filter::Stars { size, points, turn, amount, threshold } => light::stars(picture, size, points, turn, amount, threshold),
            Filter::Vignette { amount, reach } => light::vignette(picture, amount, reach),
            Filter::ColourFringe { amount } => light::fringe(picture, amount),
            Filter::LensBend { amount } => blurs::bend(picture, amount),
            Filter::Halftone(ref halftone) => halftone.run(picture),
            Filter::Dither { steps } => tones::dither(picture, steps),
            Filter::FewColours { most } => tones::few_colours(picture, most),
            Filter::Offset { by } => tile::offset(picture, by),
            Filter::Seamless { blend } => tile::seamless(picture, blend),
        }
    }

    /// How many pixels past its area it reads: a part that is filtered alone needs so many around it. Filters that need the
    /// whole picture, such as the radial ones, say 0.
    pub fn reach(&self) -> i32 {
        /// A blur reads so many times its radius.
        const SOFT: f32 = 3.0;
        let soft = |radius: f32| (blurs::usable(radius) * SOFT).ceil() as i32 + 1;
        match *self {
            Filter::Blur { radius } | Filter::Sharpen { radius, .. } | Filter::HighPass { radius } | Filter::Glow { radius, .. } => {
                soft(radius)
            }
            Filter::LensBlur { radius, .. } => radius.ceil() as i32 + 1,
            Filter::MotionBlur { distance, .. } => (distance / 2.0).ceil() as i32 + 1,
            Filter::OilPaint { patch } => patch as i32,
            Filter::Despeckle { speck } => speck as i32,
            Filter::Pixelate { cell } => cell as i32,
            Filter::Emboss { .. } | Filter::FindEdges { .. } => 1,
            Filter::Stars { size, .. } => size.ceil() as i32 + 1,
            Filter::ColourFringe { amount } => amount.ceil() as i32 + 1,
            _ => 0,
        }
    }

    /// The colours that [`Filter::FewColours`] uses for a picture, from an even share of its pixels. For a part of it: see
    /// [`Whole`]. Empty for all others.
    pub fn colours(&self, sample: impl FnOnce() -> Vec<Pixel>) -> Vec<[u8; 3]> {
        if let Filter::FewColours { most } = *self { tones::main(&sample(), most) } else { vec![] }
    }
}
