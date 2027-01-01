//! What a setting can follow: the pen, chance, and how far a stroke has come.

use kiln_nodes::fields::Choice;

/// Each input is one bit of `Follow::inputs`.
pub const PRESS: u32 = 1;
pub const TILT: u32 = 2;
pub const SPEED: u32 = 4;
pub const RAND: u32 = 8;
pub const FADE: u32 = 16;
pub const DIR: u32 = 32;
pub const ROT: u32 = 128;
/// Krita's PressureIn: the most pressure the stroke has had so far (lessening the pressure does not lower it).
pub const PRESS_IN: u32 = 256;
/// How far the stroke has gone, in brush sizes (Krita's Distance sensor).
pub const DIST: u32 = 512;
/// How long the stroke has lasted (Krita's Time sensor).
pub const TIME: u32 = 1024;
/// One random number for the whole stroke (Krita's Fuzzy Stroke); Random is a new one per stamp.
pub const FUZZ_STROKE: u32 = 2048;
/// Krita's Tilt X and Tilt Y: how far the pen leans to the right (0 is fully left, 1 fully right) and towards the
/// user (0 away, 1 towards).
pub const TILT_X: u32 = 4096;
pub const TILT_Y: u32 = 8192;
/// Krita's Tilt direction: the way the pen leans, round the compass.
pub const TILT_DIR: u32 = 16384;
/// Krita's Tilt elevation: how high the pen stands, 0 lying flat and 1 upright.
pub const ELEV: u32 = 32768;
/// Krita's Tangential pressure: the airbrush wheel or slider of a pen.
pub const TANG: u32 = 65536;
/// Krita's Perspective sensor: how far the stamp is from a vanishing point.
pub const PERSP: u32 = 131072;
/// The pen inputs that set the tip's angle outright: it follows one of them, as their angles do not add up to anything.
pub const ANGLE_FROM: u32 = DIR | TILT;
/// Every input, as the interface lists them.
pub const INPUTS: [Input; 17] = [
    Input { bit: PRESS, key: "pressure", name: "Pressure", help: "Pen pressure" },
    Input { bit: TILT, key: "tilt", name: "Tilt", help: "Pen tilt" },
    Input { bit: SPEED, key: "speed", name: "Speed", help: "How fast the pen moves" },
    Input { bit: RAND, key: "random", name: "Random", help: "A random amount per stamp (jitter)" },
    Input { bit: FADE, key: "fade", name: "Fade", help: "Fades out over a number of stamps (set Fade steps)" },
    Input { bit: DIR, key: "direction", name: "Direction", help: "Follows the direction of the line" },
    Input { bit: ROT, key: "rotation", name: "Rotation", help: "Pen barrel rotation" },
    Input {
        bit: PRESS_IN,
        key: "pressure_in",
        name: "Pressure in",
        help: "The most pressure so far in the stroke; lightening the pen does not lower it",
    },
    Input { bit: DIST, key: "distance", name: "Distance", help: "How far the stroke has gone (to the end of 30 brush sizes)" },
    Input { bit: TIME, key: "time", name: "Time", help: "How long the stroke has lasted (reaches the end after 3 seconds)" },
    Input {
        bit: FUZZ_STROKE,
        key: "random_stroke",
        name: "Fuzzy stroke",
        help: "A random amount that stays the same for the whole stroke",
    },
    Input { bit: TILT_X, key: "tilt_x", name: "Tilt X", help: "How far the pen leans to the right (left is the lowest)" },
    Input { bit: TILT_Y, key: "tilt_y", name: "Tilt Y", help: "How far the pen leans towards you (away is the lowest)" },
    Input { bit: TILT_DIR, key: "tilt_direction", name: "Tilt direction", help: "Which way the pen leans, round the compass" },
    Input {
        bit: ELEV,
        key: "elevation",
        name: "Elevation",
        help: "How high the pen stands: lying flat is the lowest, upright the highest",
    },
    Input { bit: TANG, key: "wheel", name: "Tangential pressure", help: "The pen's airbrush wheel or slider" },
    Input {
        bit: PERSP,
        key: "perspective",
        name: "Perspective",
        help: "How far the stamp is from the vanishing point (nearer is the lowest)",
    },
];

/// An input as it is listed and saved.
pub struct Input {
    pub bit: u32,
    /// Its name in files. Never changes.
    pub key: &'static str,
    pub name: &'static str,
    pub help: &'static str,
}

/// How many inputs there can be: one for each bit in use.
pub const SENSORS: usize = 18;

/// How the inputs of a setting combine when it follows several.
pub const MIXES: [Choice; 5] = [
    Choice { key: "multiply", name: "Multiply" },
    Choice { key: "add", name: "Add" },
    Choice { key: "highest", name: "Highest" },
    Choice { key: "lowest", name: "Lowest" },
    Choice { key: "difference", name: "Difference" },
];

/// How a setting follows the pen or chance.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Follow {
    /// The bits of the inputs it follows. None: it stays as it is set.
    pub inputs: u32,
    /// The smallest share of the setting it gets, 0 to 1.
    pub min: f32,
    /// Above 1 it stays low for longer, below 1 it rises at once.
    pub curve: f32,
    /// How much chance changes it, 0 to 1.
    pub jitter: f32,
    /// Runs the inputs the other way round: a light touch, an upright pen or a slow stroke gives the most, a hard press the
    /// least. Random is not turned round.
    pub reverse: bool,
    /// Its place in [`MIXES`].
    pub mix: u8,
    /// A curve of each input's own, by the number of its bit; 0 keeps the shared one.
    pub own: [f32; SENSORS],
}

impl Follow {
    /// The curve of input `bit`: its own, or the shared one.
    pub fn curve_of(&self, bit: u32) -> f32 {
        let own = self.own.get(bit.trailing_zeros() as usize).copied().unwrap_or(0.0);
        if own > 0.0 { own } else { self.curve }
    }
}

impl Default for Follow {
    fn default() -> Self {
        Follow { inputs: 0, min: 0.0, curve: 1.0, jitter: 0.5, reverse: false, mix: 0, own: [0.0; SENSORS] }
    }
}
