//! Filters as brushes: what each choice of the setting "Filter" of a brush runs, and how strong.
use kiln_base::correct::Map;
use kiln_brushes::{Filters, Part, Sample};
use kiln_filters::{Dots, Filter, Halftone, Ink, Picture, Whole};
use kiln_layers::correction::Correction;

/// For [`kiln_brushes::Setup`].
pub(crate) static FILTERS: Filters = Filters { run, reach, colours };

/// Parts of a stroke are filtered apart, and their grain has to fit together.
const SEED: u32 = 1;

/// What a brush does to the picture under it.
enum Does {
    Filter(Filter),
    Colours(Map),
}

/// The filter with this place in the list of the setting. `amount`, 0 to 1, stands for the setting that matters most, from a
/// light touch to a heavy one.
fn does(kind: usize, amount: f32) -> Does {
    let amount = amount.clamp(0.0, 1.0);
    let soft = 0.5 + amount * 20.0;
    // The more, the fewer are left.
    let steps = (12.0 - amount * 10.0).round() as u32;
    Does::Filter(match kind {
        0 => Filter::Blur { radius: soft },
        1 => Filter::LensBlur { radius: 1.0 + amount * 20.0, blades: 0, turn: 0.0, highlights: 40.0 },
        2 => Filter::MotionBlur { angle: 0.0, distance: 2.0 + amount * 60.0 },
        3 => Filter::Sharpen { radius: 1.0 + amount * 4.0, amount: 50.0 + amount * 250.0 },
        4 => Filter::HighPass { radius: soft },
        5 => Filter::Pixelate { cell: (2.0 + amount * 30.0).round() as u32 },
        6 => Filter::Emboss { light: 135.0, depth: amount * 100.0 },
        7 => Filter::FindEdges { strength: amount * 100.0 },
        8 => Filter::Glow { radius: 2.0 + amount * 30.0, amount: amount * 100.0, threshold: 60.0 },
        9 => Filter::Noise { amount: amount * 60.0, seed: SEED },
        10 => Filter::ColourFringe { amount: amount * 20.0 },
        11 => Filter::Halftone(Halftone { cell: 3.0 + amount * 13.0, angle: 45.0, dots: Dots::Round, ink: Ink::Black, even: None }),
        12 => return Does::Colours(Correction::Posterize(steps).map()),
        13 => Filter::Dither { steps },
        _ => Filter::FewColours { most: (32.0 - amount * 28.0).round() as u32 },
    })
}

fn run(kind: usize, amount: f32, part: &Part) -> Vec<[u8; 4]> {
    let filter = match does(kind, amount) {
        Does::Filter(filter) => filter,
        Does::Colours(map) => {
            let corrected = part.pixels.iter().map(|[r, g, b, a]| {
                let [r, g, b] = map.at([*r, *g, *b]);
                [r, g, b, *a]
            });
            return corrected.collect();
        }
    };
    let whole = Whole { size: part.whole.size, colours: part.whole.colours.clone() };
    let mut picture = Picture { size: part.size, pixels: part.pixels.to_vec(), at: part.at, whole: Some(whole) };
    filter.run(&mut picture);
    picture.pixels
}

fn reach(kind: usize, amount: f32) -> i32 {
    match does(kind, amount) {
        Does::Filter(filter) => filter.reach(),
        Does::Colours(_) => 0,
    }
}

fn colours(kind: usize, amount: f32, sample: Sample) -> Vec<[u8; 3]> {
    match does(kind, amount) {
        Does::Filter(filter) => filter.colours(sample),
        Does::Colours(_) => vec![],
    }
}
