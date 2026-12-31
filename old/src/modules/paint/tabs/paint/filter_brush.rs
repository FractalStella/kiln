//! Filters as brushes: the brush engine (gfx::brush) paints a filter where the stamps cover, and this file tells it
//! what each name in `engines::FILTER_NAMES` does, with the same functions as the Filter menu (adjust.rs). One
//! "amount" (0 to 1) stands for each filter's main setting.
use super::adjust::{self, Kind, Params};
use super::effects;
use super::ops::{self, Img};
use crate::gfx::brush::engines::{self, Filters, Whole};

/// The Filter menu entry for each name in `engines::FILTER_NAMES`, in the same order.
const KINDS: [Kind; 15] = [
    Kind::Blur,
    Kind::Lens,
    Kind::Motion,
    Kind::Sharpen,
    Kind::HighPass,
    Kind::Pixelate,
    Kind::Emboss,
    Kind::Edges,
    Kind::Glow,
    Kind::Noise,
    Kind::Chromatic,
    Kind::Halftone,
    Kind::Posterize,
    Kind::Dither,
    Kind::Quantize,
];

/// The filter's settings for a brush at `amount`: the main number runs from a light touch to a heavy one.
fn params(kind: usize, amount: f32) -> (Kind, Params) {
    let a = amount.clamp(0.0, 1.0);
    let kind = KINDS[kind.min(KINDS.len() - 1)];
    let mut p = Params::default();
    match kind {
        Kind::Blur | Kind::HighPass => p.blur_px = 0.5 + a * 20.0,
        Kind::Lens => p.lens.radius = 1.0 + a * 20.0,
        Kind::Motion => p.motion = [0.0, 2.0 + a * 60.0],
        Kind::Sharpen => (p.blur_px, p.sharp_amt) = (1.0 + a * 4.0, 50.0 + a * 250.0),
        Kind::Pixelate => p.pixel_cell = 2.0 + a * 30.0,
        Kind::Emboss => p.emboss = [135.0, a * 100.0],
        Kind::Edges => p.edge_amt = a * 100.0,
        Kind::Glow => p.glow = [2.0 + a * 30.0, a * 100.0, 60.0],
        Kind::Noise => p.noise_amt = a * 60.0,
        Kind::Chromatic => p.fringe = a * 20.0,
        Kind::Halftone => p.halftone.cell = 3.0 + a * 13.0,
        // More amount, fewer steps and colours.
        Kind::Posterize | Kind::Dither => p.steps = (12.0 - a * 10.0).round().clamp(2.0, 12.0) as i32,
        Kind::Quantize => p.quant_cols = (32.0 - a * 28.0).round().clamp(2.0, 32.0) as i32,
        _ => {}
    }
    (kind, p)
}

fn run(kind: usize, amount: f32, px: &[[u8; 4]], w: usize, h: usize, at: [i32; 2], whole: &Whole) -> Vec<[u8; 4]> {
    let (kind, p) = params(kind, amount);
    let mut img = Img { w: w as i32, h: h as i32, d: px.iter().flatten().copied().collect() };
    let done = match kind {
        // These two follow from the whole picture, not from the part the brush asks for.
        Kind::Chromatic => {
            effects::chromatic_part(&mut img, p.fringe, at, whole.size);
            img
        }
        Kind::Quantize => {
            ops::quantize_palette(&mut img, &whole.colours);
            img
        }
        // A fixed seed: the parts of a stroke are made apart, and their noise must fit together.
        _ => adjust::run(kind, &p, img, 1, at),
    };
    done.d.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()
}

fn reach(kind: usize, amount: f32) -> i32 {
    let (kind, p) = params(kind, amount);
    if kind == Kind::Chromatic { p.fringe.ceil() as i32 + 1 } else { adjust::reach(kind, &p) }
}

fn colours(kind: usize, amount: f32, sample: &dyn Fn() -> Vec<[u8; 4]>) -> Vec<[u8; 3]> {
    let (kind, p) = params(kind, amount);
    if kind != Kind::Quantize {
        return vec![];
    }
    let px: Vec<u8> = sample().into_iter().flatten().collect();
    crate::util::color::main_colours(&px, p.quant_cols.max(2) as usize)
}

/// Hands the brush engine the filters; Paint calls it once when it starts.
pub(super) fn register() {
    engines::set_filters(Filters { run, reach, colours });
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/filter_brush/tests.rs"]
mod tests;
