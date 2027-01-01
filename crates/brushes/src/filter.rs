//! Brushes that run a filter where they pass. The filters themselves are not here: who starts the stroke gives them.

/// Kiln's filters, handed over by who owns them. `kind` is the filter's place in the brush's list of filters and `amount`
/// goes from 0 to 1.
pub struct Filters {
    /// The pixels of `part`, filtered.
    pub run: fn(kind: usize, amount: f32, part: &Part) -> Vec<[u8; 4]>,
    /// How many pixels past an area the filter reads.
    pub reach: fn(kind: usize, amount: f32) -> i32,
    /// The colours `run` needs from the whole picture, of which `sample` gives an even share of the pixels.
    pub colours: fn(kind: usize, amount: f32, sample: Sample) -> Vec<[u8; 3]>,
}

/// Gives the filter a share of the pixels of the whole picture, if it asks for them.
pub type Sample<'a> = &'a dyn Fn() -> Vec<[u8; 4]>;

/// The part of the picture a filter runs on: its pixels (straight alpha), its size, where it starts on the canvas, and
/// what is known of the rest.
pub struct Part<'a> {
    pub pixels: &'a [[u8; 4]],
    pub size: [usize; 2],
    pub at: [i32; 2],
    pub whole: &'a Whole,
}

/// What a filter knows of the whole picture while it runs on a part of it, so parts made apart fit together.
#[derive(Clone, Debug, Default)]
pub struct Whole {
    pub size: [i32; 2],
    pub colours: Vec<[u8; 3]>,
}
