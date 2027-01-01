//! One stamp of a tip, with everything that decides what it lays.

/// One stamp.
#[derive(Clone, Copy, Debug)]
pub struct Dab {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    /// What one stamp lays down: the flow.
    pub alpha: f32,
    /// The most the stroke covers here (its opacity).
    pub cap: f32,
    pub angle: f32,
    pub round: f32,
    pub fx: bool,
    pub fy: bool,
    pub col: [f32; 3],
    /// The second colour, which gradient tips, textures and colour sources run towards.
    pub col2: [f32; 3],
    pub g: (f32, f32),
    /// How far the grain turns around `g` for this stamp (radians): the tip's angle when the grain turns with the
    /// tip, else 0.
    pub turn: f32,
    pub depth: f32,
    pub dual: bool,
    /// The edge's hardness for this stamp, 0 to 1 (the Hardness setting through its dynamics).
    pub hard: f32,
    /// Picks this stamp's random rough edge and speckle, so each stamp breaks up differently.
    pub seed: u32,
    /// From this stamp back to the last one, in pixels: where a smearing brush reads the picture it pushes here.
    pub back: (f32, f32),
    /// Sharpness: the coverage (0 to 1) the tip is cut at, 0 for no cut, and how softly (0 to 1).
    pub sharp: f32,
    pub soft: f32,
    /// Which frame of an animated tip this stamp reads (taken modulo the frame count).
    pub frame: u32,
}

/// The colours a stroke paints with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub main: [f32; 3],
    pub second: [f32; 3],
}
