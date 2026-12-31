use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod keys;
pub use keys::{ALL as KEYS, Key, key};

/// The "tip_kind" value of a round, computed tip (the other is a picture).
pub const ROUND_TIP: usize = 1;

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
pub const SOURCES: [(u32, &str, &str); 17] = [
    (PRESS, "Pressure", "Pen pressure"),
    // Kiln reads tilt itself (platform::tablet, QA-0145); no platform reader passes barrel rotation on yet.
    (TILT, "Tilt", "Pen tilt"),
    (SPEED, "Speed", "How fast the pen moves"),
    (RAND, "Random", "A random amount per stamp (jitter)"),
    (FADE, "Fade", "Fades out over a number of stamps (set Fade steps)"),
    (DIR, "Direction", "Follows the direction of the line"),
    (ROT, "Rotation", "Pen barrel rotation"),
    (PRESS_IN, "Pressure in", "The most pressure so far in the stroke; lightening the pen does not lower it"),
    (DIST, "Distance", "How far the stroke has gone (to the end of 30 brush sizes)"),
    (TIME, "Time", "How long the stroke has lasted (reaches the end after 3 seconds)"),
    (FUZZ_STROKE, "Fuzzy stroke", "A random amount that stays the same for the whole stroke"),
    (TILT_X, "Tilt X", "How far the pen leans to the right (left is the lowest)"),
    (TILT_Y, "Tilt Y", "How far the pen leans towards you (away is the lowest)"),
    (TILT_DIR, "Tilt direction", "Which way the pen leans, round the compass"),
    (ELEV, "Elevation", "How high the pen stands: lying flat is the lowest, upright the highest"),
    (TANG, "Tangential pressure", "The pen's airbrush wheel or slider"),
    (PERSP, "Perspective", "How far the stamp is from the vanishing point (nearer is the lowest)"),
];

#[derive(Clone, Copy, Debug)]
pub enum K {
    N(f32, f32, f32, &'static str),
    B(bool),
    C(&'static [&'static str], u8),
    D(u32, f32),
    Img(u8),
}
pub struct S {
    pub id: Key,
    pub sec: &'static str,
    pub label: &'static str,
    pub k: K,
    pub help: &'static str,
}

pub const BLENDS: &[&str] = &[
    "Normal",
    "Darken",
    "Multiply",
    "Colour burn",
    "Linear burn",
    "Lighten",
    "Screen",
    "Colour dodge",
    "Add",
    "Overlay",
    "Soft light",
    "Hard light",
    "Difference",
    "Hue",
    "Saturation",
    "Colour",
    "Luminosity",
    "Behind",
    "Clear",
];
pub const TEX_BLENDS: &[&str] = &[
    "Multiply",
    "Subtract",
    "Darken",
    "Overlay",
    "Colour dodge",
    "Colour burn",
    "Linear burn",
    "Hard mix",
    "Linear height",
    "Height",
    "Compare",
    // Appended, so the older indices (saved brushes, ABR import) keep their modes.
    "Linear dodge",
    "Hard mix softer",
    "Height (strong)",
    "Linear height (strong)",
    // The last two leave the stroke's shape alone and tint its colour with the texture (Krita's Lightness map and
    // Gradient map, reimplemented from its docs).
    "Lightness map",
    "Gradient map",
];
/// First texture mode that tints the colour instead of cutting the stroke.
pub const TEX_TINT: usize = 15;
/// "Colour source" values.
pub const SRC_GRADIENT: usize = 1;
pub const SRC_PATTERN: usize = 2;

const fn s(id: &'static str, sec: &'static str, label: &'static str, k: K, help: &'static str) -> S {
    S { id: Key(id), sec, label, k, help }
}
/// The farthest a wiggly line moves, in pixels (`picture::layers::Wiggle`).
pub const WIGGLE_MAX: u32 = 40;
/// The shortest and the longest wave of a wiggly line, and the usual one, in pixels.
pub const WIGGLE_SIZES: std::ops::RangeInclusive<u32> = 8..=200;
pub const WIGGLE_SIZE: u32 = 24;

const fn n(lo: f32, hi: f32, d: f32, u: &'static str) -> K {
    K::N(lo, hi, d, u)
}

pub const SECTIONS: &[&str] = &[
    "Brush",
    "Tip shape",
    "Size & opacity",
    "Angle & roundness",
    "Scatter & count",
    "Taper / start & end",
    "Grain & texture",
    "Dual brush",
    "Colour dynamics",
    "Spray",
    "Bristles",
    "Wet paint & mixing",
    "Engine",
    "Edges & effects",
    "Stroke",
    "Stabilization",
];

pub const TABLE: &[S] = &[
    s("size", "Brush", "Size", n(1.0, 2000.0, 24.0, "px"), "Brush size"),
    s("opacity", "Brush", "Opacity", n(0.0, 100.0, 100.0, "%"), "Most a single stroke can cover"),
    s("flow", "Brush", "Flow", n(1.0, 100.0, 100.0, "%"), "How much each stamp lays down"),
    s("spacing", "Brush", "Spacing", n(1.0, 1000.0, 10.0, "%"), "Gap between stamps, in percent of the brush size"),
    s(
        "spacing_iso",
        "Brush",
        "Isotropic spacing",
        K::B(true),
        "On: the gap follows the brush size alone. Off: it follows how wide the flattened tip is along the line, so a thin tip drawn across its width is spaced closer",
    ),
    s(
        "spacing_auto",
        "Brush",
        "Auto spacing",
        K::B(false),
        "The gap in brush sizes grows with the square root of the size, so small brushes are spaced closer than large ones",
    ),
    s(
        "spacing_dyn",
        "Brush",
        "Spacing dynamics",
        K::D(0, 0.25),
        "What changes the gap between stamps; Lowest is the smallest share of the Spacing it gets",
    ),
    s(
        "paint_mode",
        "Brush",
        "Painting mode",
        K::C(&["Wash", "Build-up"], 0),
        "Wash: Opacity is the most one stroke covers. Build-up: Opacity is part of each stamp, so a stroke keeps getting darker where it crosses itself",
    ),
    s(
        "airbrush_rate",
        "Brush",
        "Airbrush rate",
        n(10.0, 1000.0, 100.0, "ms"),
        "With Build-up (airbrush) on: how often a resting pen adds paint",
    ),
    s("hardness", "Brush", "Hardness", n(0.0, 100.0, 100.0, "%"), "Soft or hard edge of a round tip"),
    s("blend", "Brush", "Blend mode", K::C(BLENDS, 0), "How the stroke combines with the colours under it"),
    s(
        "mixing",
        "Brush",
        "Colour mixing",
        K::C(&["Digital", "Pigment"], 0),
        "Digital mixes colours like light on a screen; Pigment mixes them like paint, so yellow over blue gives green",
    ),
    s(
        "paints",
        "Brush",
        "Paints with",
        K::C(&["Colour", "Dither", "Clone", "Heal", "Filter"], 0),
        "Colour lays the brush colour; Dither lays it and the second colour in a pattern; Clone copies another part of the picture and Heal copies its texture in the colour around it (Ctrl+click sets where from); Filter runs a filter where the brush passes",
    ),
    s(
        "dither_pat",
        "Brush",
        "Dither pattern",
        K::C(&["Checker", "Bayer", "Rows", "Columns"], 0),
        "The pattern Dither lays the two colours in",
    ),
    s("dither_density", "Brush", "Dither density", n(0.0, 100.0, 50.0, "%"), "With the Bayer pattern: how much of the brush colour shows"),
    s("build_up", "Brush", "Build-up (airbrush)", K::B(false), "Keeps adding paint while the pen rests"),
    s("tip", "Tip shape", "Tip", K::Img(0), "The stamp: white is paint. Pick a built-in tip or import a picture"),
    s("tip_kind", "Tip shape", "Tip type", K::C(&["Picture", "Round"], 0), "Round: a circle shaped by Hardness"),
    s(
        "tip_anim",
        "Tip shape",
        "Animated tip",
        K::C(&["Off", "Each stamp", "Random", "Pressure", "Direction"], 0),
        "How a tip with several frames (a .gih file) picks its frame: the next one each stamp, by chance, by pressure or by the stroke's direction",
    ),
    s(
        "tip_mode",
        "Tip shape",
        "Tip colours",
        K::C(&["Alpha mask", "Colour image", "Lightness map", "Gradient map"], 0),
        "How the tip colours the stroke: a plain stamp, its own colours, or a light and dark map (import the picture after choosing)",
    ),
    s(
        "tip_lightness",
        "Tip shape",
        "Lightness strength",
        n(0.0, 100.0, 100.0, "%"),
        "How strongly a Lightness map or Gradient map tip changes the colour",
    ),
    s(
        "tip_spikes",
        "Tip shape",
        "Spikes",
        n(0.0, 16.0, 0.0, ""),
        "Round tip: points the edge reaches out to, like a star (0 is a plain circle)",
    ),
    s(
        "tip_density",
        "Tip shape",
        "Round tip density",
        n(1.0, 100.0, 100.0, "%"),
        "Round tip: how many of its pixels are painted; the rest are left empty at random",
    ),
    s(
        "tip_gauss",
        "Tip shape",
        "Round tip Gaussian fade",
        K::B(false),
        "Round tip: the soft edge falls off in a bell curve instead of a straight ramp",
    ),
    s("angle", "Tip shape", "Angle", n(-180.0, 180.0, 0.0, "°"), "Rotation of the tip"),
    s("angle_lock", "Tip shape", "Lock angle", K::B(false), "With a tip that follows the line, keeps the direction the stroke began with"),
    s(
        "angle_fan",
        "Tip shape",
        "Fan corners",
        n(0.0, 98.0, 0.0, "%"),
        "With a tip that follows the line, turns it slowly round a corner, so the tips fan out",
    ),
    s("roundness", "Tip shape", "Roundness", n(1.0, 100.0, 100.0, "%"), "Squashes the tip"),
    s("flip_x", "Tip shape", "Flip X", K::B(false), "Mirror the tip left to right"),
    s("flip_y", "Tip shape", "Flip Y", K::B(false), "Mirror the tip top to bottom"),
    s("edge_rough", "Tip shape", "Rough edge", n(0.0, 100.0, 0.0, "%"), "Breaks up the tip's edge, differently on every stamp"),
    s("speckle", "Tip shape", "Speckle", n(0.0, 100.0, 0.0, "%"), "Leaves random specks of each stamp empty, like dry media"),
    s("size_dyn", "Size & opacity", "Size dynamics", K::D(PRESS, 0.2), "What changes the size; Minimum is the smallest it gets"),
    s("opacity_dyn", "Size & opacity", "Opacity dynamics", K::D(0, 0.0), "What changes the opacity"),
    s("flow_dyn", "Size & opacity", "Flow dynamics", K::D(0, 0.0), "What changes the flow"),
    s("hardness_dyn", "Size & opacity", "Hardness dynamics", K::D(0, 0.0), "What softens the edge of a round tip"),
    s(
        "sharpness",
        "Tip shape",
        "Sharpness",
        n(0.0, 100.0, 0.0, "%"),
        "Cuts the tip at a threshold: a stamp is all or nothing, for ink and pixel brushes. 0 leaves the tip as it is",
    ),
    s("sharp_soften", "Tip shape", "Soften edge", n(0.0, 100.0, 0.0, "%"), "Lets a few partly covered pixels stay at the cut edge"),
    s("sharpness_dyn", "Tip shape", "Sharpness dynamics", K::D(0, 0.0), "What moves the threshold"),
    s(
        "darken",
        "Colour dynamics",
        "Darken",
        n(0.0, 100.0, 0.0, "%"),
        "Darkens the colour towards black; at 100 % the colour ends up black",
    ),
    s("darken_dyn", "Colour dynamics", "Darken dynamics", K::D(0, 0.0), "What darkens the colour (the Darken amount scales it)"),
    s("fade_steps", "Size & opacity", "Fade steps", n(1.0, 1000.0, 25.0, ""), "Stamps until a Fade control reaches its minimum"),
    s("angle_dyn", "Angle & roundness", "Angle dynamics", K::D(0, 0.0), "What turns the tip; Random is angle jitter"),
    s("roundness_dyn", "Angle & roundness", "Roundness dynamics", K::D(0, 0.25), "What squashes the tip"),
    s("scatter", "Scatter & count", "Scatter", n(0.0, 1000.0, 0.0, "%"), "Spreads stamps sideways from the line"),
    s("scatter_dyn", "Scatter & count", "Scatter dynamics", K::D(0, 0.0), "What controls the scatter"),
    s("count", "Scatter & count", "Count", n(1.0, 16.0, 1.0, ""), "Stamps at each spacing step"),
    s("count_jitter", "Scatter & count", "Count jitter", n(0.0, 100.0, 0.0, "%"), "Random change of the count"),
    s("taper_start", "Taper / start & end", "Start", n(0.0, 100.0, 0.0, "%"), "Thin in at the start of the stroke"),
    s("taper_end", "Taper / start & end", "End", n(0.0, 100.0, 0.0, "%"), "Thin out at the end of the stroke"),
    s("taper_size", "Taper / start & end", "Taper size", K::B(true), "Taper changes the size"),
    s("taper_opacity", "Taper / start & end", "Taper opacity", K::B(false), "Taper changes the opacity"),
    s("grain_on", "Grain & texture", "Use grain", K::B(false), "Breaks the stroke up with a paper texture"),
    s("grain", "Grain & texture", "Grain", K::Img(1), "The texture"),
    s("grain_moving", "Grain & texture", "Grain per stamp", K::B(false), "On: texture moves with every stamp. Off: fixed to the canvas"),
    s("grain_turn", "Grain & texture", "Turns with the tip", K::B(false), "The texture turns with each stamp, as the tip does"),
    s("grain_scale", "Grain & texture", "Scale", n(1.0, 1000.0, 100.0, "%"), "Texture size"),
    s("grain_depth", "Grain & texture", "Depth", n(0.0, 100.0, 100.0, "%"), "How strongly the texture shows"),
    s("grain_depth_dyn", "Grain & texture", "Depth dynamics", K::D(0, 0.0), "What changes the texture depth"),
    s("grain_blend", "Grain & texture", "Texture mode", K::C(TEX_BLENDS, 0), "How the texture cuts into the stroke"),
    s("grain_invert", "Grain & texture", "Invert", K::B(false), "Swap light and dark of the texture"),
    s("grain_brightness", "Grain & texture", "Brightness", n(-150.0, 150.0, 0.0, ""), "Texture brightness"),
    s("grain_contrast", "Grain & texture", "Contrast", n(-50.0, 100.0, 0.0, ""), "Texture contrast"),
    s("grain_soft", "Grain & texture", "Soft texturing", K::B(false), "Blurs the texture a little so its steps look smoother"),
    s(
        "grain_neutral",
        "Grain & texture",
        "Neutral point",
        n(0.0, 100.0, 50.0, "%"),
        "Which grey of the texture counts as the middle; moving it lightens or darkens the whole texture",
    ),
    s(
        "grain_cutoff",
        "Grain & texture",
        "Cutoff",
        K::C(&["Off", "Texture", "Brush"], 0),
        "Cuts what is below the low point and above the high point: in the texture itself, or in the stroke after it",
    ),
    s("grain_cut_lo", "Grain & texture", "Cutoff low", n(0.0, 100.0, 0.0, "%"), "Everything at or below this is empty"),
    s("grain_cut_hi", "Grain & texture", "Cutoff high", n(0.0, 100.0, 100.0, "%"), "Everything at or above this is full"),
    s("grain_rotation", "Grain & texture", "Rotation", n(-180.0, 180.0, 0.0, "°"), "Texture angle"),
    s("dual_on", "Dual brush", "Dual brush", K::B(false), "A second tip cuts into the first"),
    s("dual_tip", "Dual brush", "Second tip", K::Img(2), "The tip of the second brush"),
    s(
        "dual_blend",
        "Dual brush",
        "Mode",
        K::C(&["Multiply", "Darken", "Overlay", "Colour dodge", "Colour burn", "Linear burn", "Hard mix", "Linear height"], 0),
        "How the two tips combine",
    ),
    s("dual_size", "Dual brush", "Size", n(1.0, 2000.0, 20.0, "px"), "Second tip size"),
    s("dual_spacing", "Dual brush", "Spacing", n(1.0, 1000.0, 25.0, "%"), "Second tip spacing"),
    s("dual_scatter", "Dual brush", "Scatter", n(0.0, 1000.0, 0.0, "%"), "Second tip scatter"),
    s("dual_both", "Dual brush", "Both axes", K::B(false), "Scatter along the line too"),
    s("dual_count", "Dual brush", "Count", n(1.0, 16.0, 1.0, ""), "Second tip count"),
    s("dual_flip", "Dual brush", "Flip", K::B(false), "Randomly flips the second tip"),
    s("color_per_tip", "Colour dynamics", "Per stamp", K::B(true), "Jitter each stamp; off = once per stroke"),
    s("fgbg_dyn", "Colour dynamics", "Main / sub colour", K::D(0, 0.0), "Mixes towards the second colour"),
    s(
        "color_src",
        "Colour dynamics",
        "Colour source",
        K::C(&["Plain colour", "Gradient", "Pattern"], 0),
        "Gradient runs from the brush colour to the second colour along the stroke; Pattern follows the texture picture",
    ),
    s(
        "color_grad_dyn",
        "Colour dynamics",
        "Gradient follows",
        K::D(DIST, 0.0),
        "What moves the colour along the gradient (the distance along the stroke by default)",
    ),
    s("hue_jit", "Colour dynamics", "Hue jitter", n(0.0, 100.0, 0.0, "%"), "Random hue change"),
    s("sat_jit", "Colour dynamics", "Saturation jitter", n(0.0, 100.0, 0.0, "%"), "Random saturation change"),
    s("bri_jit", "Colour dynamics", "Brightness jitter", n(0.0, 100.0, 0.0, "%"), "Random lightness change"),
    s("bristles_on", "Bristles", "Use bristles", K::B(false), "The tip is a bundle of hairs, each leaving its own line"),
    s("bristle_count", "Bristles", "Hairs", n(2.0, 200.0, 40.0, ""), "How many hairs the tip has"),
    s("bristle_size", "Bristles", "Hair width", n(1.0, 100.0, 8.0, "%"), "Each hair's width, in percent of the brush size"),
    s(
        "bristle_dry",
        "Bristles",
        "Runs dry",
        n(0.0, 100.0, 0.0, "%"),
        "How soon the hairs run out of paint, each at its own pace; at 0 they never run out",
    ),
    s("bristle_jit", "Bristles", "Unevenness", n(0.0, 100.0, 40.0, "%"), "How much the hairs differ in place, length and paint"),
    s(
        "bristle_press_ink",
        "Bristles",
        "Pressure uses paint",
        n(0.0, 100.0, 0.0, "%"),
        "A firm press empties the hairs faster, a light one slower",
    ),
    s("bristle_fades", "Bristles", "Fades as it dries", K::B(true), "A hair running out of paint grows fainter"),
    s("bristle_greys", "Bristles", "Greys as it dries", K::B(false), "A hair running out of paint loses its colour"),
    s(
        "bristle_soak",
        "Bristles",
        "Soak ink",
        K::B(false),
        "Each hair starts the stroke with the colour under it instead of the brush colour",
    ),
    s("bristle_pickup", "Bristles", "Pick up", n(0.0, 100.0, 0.0, "%"), "Each hair takes on the colours it passes and carries them on"),
    s(
        "particle_count",
        "Engine",
        "Particle count",
        n(1.0, 300.0, 50.0, ""),
        "How many particles the swarm has; the brush size is how wide it starts",
    ),
    s("particle_weight", "Engine", "Opacity weight", n(1.0, 100.0, 20.0, "%"), "How strong each trail is"),
    s("particle_dx", "Engine", "Follow sideways", n(0.0, 200.0, 30.0, "%"), "How much the pen's sideways moves sweep the particles along"),
    s(
        "particle_dy",
        "Engine",
        "Follow up and down",
        n(0.0, 200.0, 30.0, "%"),
        "How much the pen's up and down moves sweep the particles along",
    ),
    s("particle_gravity", "Engine", "Gravity", n(-100.0, 100.0, 0.0, "%"), "Pulls the particles down, or up below 0"),
    s(
        "particle_iter",
        "Engine",
        "Iterations",
        n(1.0, 20.0, 10.0, ""),
        "How many times the particles move for each step of the pen: more makes longer, curlier trails",
    ),
    s("particle_width", "Engine", "Trail width", n(0.5, 20.0, 1.0, "px"), "Each trail's width"),
    s("sketch_reach", "Engine", "Reach", n(10.0, 1000.0, 100.0, "%"), "How far the joining lines go, in percent of the brush size"),
    s("sketch_density", "Engine", "Density", n(0.0, 100.0, 50.0, "%"), "How many of the nearby points get a joining line"),
    s("sketch_width", "Engine", "Line width", n(0.5, 20.0, 1.0, "px"), "The lines' width"),
    s("sketch_line", "Engine", "Draw the path", K::B(true), "Also draws the pen's own path"),
    s("sketch_near_more", "Engine", "Nearer joins more often", K::B(true), "Close points are joined more often than far ones"),
    s("sketch_near_dark", "Engine", "Nearer joins darker", K::B(true), "Lines to close points are stronger than to far ones"),
    s("sketch_rand_colour", "Engine", "Random colour", K::B(false), "Each joining line gets a random colour"),
    s("sketch_rand_opacity", "Engine", "Random opacity", K::B(false), "Each joining line gets a random strength"),
    s("spray_on", "Spray", "Spraying effect", K::B(false), "Each stamp becomes a spray of particles"),
    s("spray_size", "Spray", "Particle size", n(1.0, 100.0, 10.0, "%"), "Particle size in percent of the brush"),
    s("spray_size_dyn", "Spray", "Particle size dynamics", K::D(0, 0.0), "What changes the particle size"),
    s("spray_density", "Spray", "Particle density", n(1.0, 100.0, 20.0, ""), "Particles per stamp"),
    s("spray_density_dyn", "Spray", "Particle density dynamics", K::D(0, 0.0), "What changes the particle count"),
    s("spray_dev", "Spray", "Spray deviation", n(0.0, 100.0, 50.0, "%"), "How tightly the particles gather in the middle"),
    s("spray_dir", "Spray", "Particle direction", K::C(&["Fixed", "Random", "Follow line"], 1), "How each particle is turned"),
    s(
        "wet_on",
        "Wet paint & mixing",
        "Wet brush",
        K::B(false),
        "The brush carries paint: it picks up the colour it passes over, drags it along and runs out of paint",
    ),
    s(
        "wet_load",
        "Wet paint & mixing",
        "Load",
        n(0.0, 100.0, 100.0, "%"),
        "Paint on the brush at the start; 0 carries only what it picks up from the picture, like a finger",
    ),
    s(
        "wet_drag",
        "Wet paint & mixing",
        "Drag",
        n(0.0, 100.0, 60.0, "%"),
        "How long the brush keeps the paint it carries; low picks up the colour under it at once, high drags it far",
    ),
    s(
        "wet_load_dyn",
        "Wet paint & mixing",
        "Paint dynamics",
        K::D(0, 0.0),
        "What changes how much fresh paint each stamp takes from the brush; with pressure, a light touch only blends",
    ),
    s(
        "wet_endless",
        "Wet paint & mixing",
        "Endless wet paint",
        K::B(false),
        "Wet paint never runs out during a stroke, like a digital blending brush. Bristles have their own setting, Runs dry",
    ),
    s(
        "wet_dilution",
        "Wet paint & mixing",
        "Dilution",
        n(0.0, 100.0, 0.0, "%"),
        "Water in the paint: it goes thinner and mixes with what is under it more",
    ),
    s(
        "wet_blur",
        "Wet paint & mixing",
        "Soften",
        n(0.0, 100.0, 0.0, "%"),
        "Takes the average of the colours around the tip instead of the one under it (Blur)",
    ),
    s(
        "wet_clean",
        "Wet paint & mixing",
        "Clean brush",
        K::B(true),
        "Start every stroke with fresh paint; off keeps the paint the last stroke carried",
    ),
    s(
        "wet_all",
        "Wet paint & mixing",
        "Sample all layers",
        K::B(false),
        "Pick up colour from every visible layer, not only the one being painted on",
    ),
    s(
        "wet_dry",
        "Wet paint & mixing",
        "Dry brush",
        K::B(false),
        "As the paint runs low the stroke breaks up on the grain and gets thinner",
    ),
    s("impasto", "Wet paint & mixing", "Impasto", n(0.0, 100.0, 0.0, "%"), "Thick paint: strokes stand up and catch the light"),
    s(
        "impasto_light",
        "Wet paint & mixing",
        "Light direction",
        n(0.0, 360.0, 135.0, "°"),
        "Where the light comes from: 0 right, 90 top, 135 top left",
    ),
    s("bleed", "Wet paint & mixing", "Bleed", n(0.0, 100.0, 0.0, "%"), "Watercolour: paint runs into the paper when the pen lifts"),
    s(
        "granulate",
        "Wet paint & mixing",
        "Granulation",
        n(0.0, 100.0, 0.0, "%"),
        "Watercolour: the pigment settles into the paper's grain, lighter on its peaks",
    ),
    s("wet_time", "Wet paint & mixing", "Stays wet", n(0.0, 60.0, 8.0, "s"), "How long the paper stays wet for the next stroke"),
    s("mix_on", "Wet paint & mixing", "Mix with the canvas", K::B(false), "Paint picks up the colours under it"),
    s("smear", "Wet paint & mixing", "Smear", n(0.0, 100.0, 0.0, "%"), "Drags the picture under the brush along the stroke"),
    s("smear_colour", "Wet paint & mixing", "Smear colour", n(0.0, 100.0, 0.0, "%"), "Smears the tip's own colours in too"),
    s(
        "engine",
        "Engine",
        "Brush engine",
        K::C(super::engines::ENGINES, 0),
        "Pixel stamps the tip. Hatching fills it with lines, Grid with dots, Curve joins the stroke's stamps with lines, Tangent normal paints the direction a surface faces (for normal maps)",
    ),
    s(
        "smear_mode",
        "Engine",
        "Smudge mode",
        K::C(&["Smearing", "Dulling"], 0),
        "Smearing drags the picture along the stroke; Dulling pulls what is under the brush towards the average colour round it (needs Smear)",
    ),
    s(
        "smear_radius",
        "Engine",
        "Smudge radius",
        n(0.0, 100.0, 0.0, "%"),
        "How far round the point the smudge reads colour, in percent of the brush; 0 reads one point (or what Soften asks for)",
    ),
    s(
        "smear_light",
        "Engine",
        "Paint thickness",
        K::B(false),
        "The smudge moves only the lightness, so colours stay where they are and thick paint's highlights smear",
    ),
    s("filter_kind", "Engine", "Filter", K::C(super::engines::FILTER_NAMES, 0), "The filter a brush that Paints with Filter runs"),
    s("filter_amount", "Engine", "Filter amount", n(0.0, 100.0, 50.0, "%"), "How strong the filter is: its radius, size or depth"),
    s(
        "deform",
        "Engine",
        "Deform",
        K::C(super::engines::DEFORMS, 0),
        "A brush that pushes the picture about instead of painting: grow, shrink, swirl, move, lens zoom or colour deformation",
    ),
    s("deform_amount", "Engine", "Deform amount", n(0.0, 100.0, 50.0, "%"), "How far each stamp pushes the picture"),
    s("hatch_angle", "Engine", "Hatch angle", n(0.0, 180.0, 45.0, "°"), "Hatching engine: the angle of the lines"),
    s(
        "hatch_gap",
        "Engine",
        "Hatch gap",
        n(2.0, 100.0, 20.0, "%"),
        "Hatching engine: the space between lines, in percent of the tip's width",
    ),
    s("hatch_thick", "Engine", "Hatch thickness", n(1.0, 100.0, 30.0, "%"), "Hatching engine: how thick a line is, in percent of the gap"),
    s("hatch_cross", "Engine", "Cross-hatch", K::B(false), "Hatching engine: a second set of lines across the first"),
    s("grid_cells", "Engine", "Grid dots across", n(1.0, 24.0, 6.0, ""), "Grid engine: how many dots fit across the tip"),
    s("grid_dot", "Engine", "Grid dot size", n(5.0, 100.0, 60.0, "%"), "Grid engine: a dot's size, in percent of its cell"),
    s(
        "grid_jitter",
        "Engine",
        "Grid scatter",
        n(0.0, 100.0, 0.0, "%"),
        "Grid engine: how far each dot wanders from the middle of its cell",
    ),
    s("grid_rand_op", "Engine", "Grid random strength", n(0.0, 100.0, 0.0, "%"), "Grid engine: how much each dot's strength varies"),
    s("curve_width", "Engine", "Curve line width", n(0.5, 40.0, 2.0, "px"), "Curve engine: how thick the lines are"),
    s(
        "curve_reach",
        "Engine",
        "Curve reach",
        n(20.0, 600.0, 200.0, "%"),
        "Curve engine: the longest line, in percent of the brush size; longer lines are fainter",
    ),
    s("curve_history", "Engine", "Curve history", n(2.0, 100.0, 24.0, ""), "Curve engine: how many earlier stamps each stamp joins"),
    s("curve_opacity", "Engine", "Curve strength", n(1.0, 100.0, 40.0, "%"), "Curve engine: how strong a line is"),
    s(
        "normal_src",
        "Engine",
        "Normal from",
        K::C(&["Stroke direction", "Pen tilt"], 0),
        "Tangent normal engine: what sets the direction the surface faces",
    ),
    s(
        "normal_flat",
        "Engine",
        "Normal lean",
        n(0.0, 100.0, 70.0, "%"),
        "Tangent normal engine: how far the surface leans along the stroke; 0 faces straight out",
    ),
    s(
        "paint_amount",
        "Wet paint & mixing",
        "Amount of paint",
        n(0.0, 100.0, 100.0, "%"),
        "Paint on the brush; low runs out along the stroke",
    ),
    s(
        "wet_dyn",
        "Wet paint & mixing",
        "Wetness dynamics",
        K::D(0, 0.0),
        "What changes how much colour the brush picks up from the canvas (QA-0088)",
    ),
    s("wc_on", "Edges & effects", "Watercolour edge", K::B(false), "Darker, pooled edges"),
    s("wc_range", "Edges & effects", "Edge range", n(1.0, 50.0, 6.0, "px"), "Width of the pooled edge"),
    s("wc_opacity", "Edges & effects", "Transparency effect", n(0.0, 100.0, 50.0, "%"), "How much the middle clears"),
    s("wc_dark", "Edges & effects", "Darkness effect", n(0.0, 100.0, 30.0, "%"), "How much darker the edge gets"),
    s("wc_blur", "Edges & effects", "Blur", n(0.0, 50.0, 2.0, "px"), "Softens the edge"),
    s("wc_release", "Edges & effects", "Only when the pen lifts", K::B(false), "The edge appears when the stroke ends, not while you draw"),
    s(
        "wiggle",
        "Stroke",
        "Wiggle",
        n(0.0, WIGGLE_MAX as f32, 0.0, "px"),
        "How far the line keeps shaking after you paint it, as in hand-drawn animation. In Paint it goes on a layer that wiggles; 0 is a still line",
    ),
    s(
        "wiggle_size",
        "Stroke",
        "Wavelength",
        n(*WIGGLE_SIZES.start() as f32, *WIGGLE_SIZES.end() as f32, WIGGLE_SIZE as f32, "px"),
        "How long one wave along the line is: short shivers, long sways",
    ),
    s("stabilize", "Stabilization", "Stabiliser", n(0.0, 100.0, 0.0, ""), "Steadies a shaky line"),
    s(
        "stab_mode",
        "Stabilization",
        "Stabiliser mode",
        K::C(&["Smooth", "Average", "Pulled string", "Dyna"], 0),
        "Smooth: the pen follows part of the way. Average: the mean of the last points. Pulled string: dragged behind on a string. Dyna: a weight on a spring",
    ),
    s(
        "stab_radius",
        "Stabilization",
        "String length",
        n(1.0, 200.0, 30.0, "px"),
        "Pulled string: how far the pen can get ahead before it pulls the brush along",
    ),
    s(
        "stab_mass",
        "Stabilization",
        "Mass",
        n(1.0, 100.0, 30.0, "%"),
        "Dyna: how heavy the brush is; a heavy one is slow to start and to stop",
    ),
    s("stab_drag", "Stabilization", "Drag", n(0.0, 100.0, 50.0, "%"), "Dyna: how quickly the brush slows down on its own"),
];

/// Looked up by id through a map: the stroke engine asks for settings on every stamp, and a scan of the table
/// was too slow for painting live.
pub fn find(id: impl AsRef<str>) -> Option<&'static S> {
    static BY_ID: std::sync::OnceLock<std::collections::HashMap<&'static str, usize>> = std::sync::OnceLock::new();
    BY_ID.get_or_init(|| TABLE.iter().enumerate().map(|(i, s)| (s.id.0, i)).collect()).get(id.as_ref()).map(|&i| &TABLE[i])
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Dyn {
    pub src: u32,
    pub min: f32,
    pub curve: f32,
    pub jitter: f32,
    /// Runs the pen inputs the other way round (QA-0267): a light touch, an upright pen or a slow stroke gives the
    /// most, a hard press the least. Random is not turned round.
    pub reverse: bool,
    /// How the inputs combine when more than one is on (`MIXES`).
    #[serde(skip_serializing_if = "is_zero")]
    pub mix: u8,
    /// A curve of each input's own, by its bit number in `SOURCES`; 0 keeps the shared `curve`.
    #[serde(skip_serializing_if = "is_flat")]
    pub own: [f32; SENSORS],
}
fn is_zero(m: &u8) -> bool {
    *m == 0
}
fn is_flat(o: &[f32; SENSORS]) -> bool {
    o.iter().all(|c| *c == 0.0)
}
/// How many pen inputs a dynamic has a curve for: one per bit of `Dyn::src` in use.
pub const SENSORS: usize = 18;
/// How the inputs of a dynamic combine (Krita's Multiply, Addition, Maximum, Minimum and Difference).
pub const MIXES: [&str; 5] = ["Multiply", "Add", "Highest", "Lowest", "Difference"];
impl Dyn {
    /// The curve of input `bit`: its own, or the shared one.
    pub fn curve_of(&self, bit: u32) -> f32 {
        let own = self.own.get(bit.trailing_zeros() as usize).copied().unwrap_or(0.0);
        if own > 0.0 { own } else { self.curve }
    }
}
impl Default for Dyn {
    fn default() -> Self {
        Dyn { src: 0, min: 0.0, curve: 1.0, jitter: 0.5, reverse: false, mix: 0, own: [0.0; SENSORS] }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Vals {
    pub n: BTreeMap<String, f32>,
    pub d: BTreeMap<String, Dyn>,
}
impl Vals {
    pub fn num(&self, id: Key) -> f32 {
        if let Some(v) = self.n.get(id.0) {
            return *v;
        }
        match find(id).map(|s| s.k) {
            Some(K::N(_, _, d, _)) => d,
            Some(K::B(b)) => b as u8 as f32,
            Some(K::C(_, d)) => d as f32,
            _ => 0.0,
        }
    }
    pub fn on(&self, id: Key) -> bool {
        self.num(id) >= 0.5
    }
    pub fn pick(&self, id: Key) -> usize {
        self.num(id).max(0.0) as usize
    }
    pub fn dynm(&self, id: Key) -> Dyn {
        self.d.get(id.0).copied().unwrap_or_else(|| match find(id).map(|s| s.k) {
            Some(K::D(src, min)) => Dyn { src, min, ..Dyn::default() },
            _ => Dyn::default(),
        })
    }
    pub fn set(&mut self, id: Key, v: f32) {
        self.n.insert(id.0.to_string(), v);
    }
    pub fn changed(&self, s: &S) -> bool {
        match s.k {
            K::D(..) => self.d.get(s.id.0).is_some_and(|d| *d != self.dynm_default(s)),
            K::Img(_) => false,
            _ => self.n.get(s.id.0).is_some_and(|v| (*v - Vals::default().num(s.id)).abs() > 1e-4),
        }
    }
    fn dynm_default(&self, s: &S) -> Dyn {
        match s.k {
            K::D(src, min) => Dyn { src, min, ..Dyn::default() },
            _ => Dyn::default(),
        }
    }
    pub fn reset(&mut self, id: Key) {
        self.n.remove(id.0);
        self.d.remove(id.0);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/settings/tests.rs"]
mod tests;
