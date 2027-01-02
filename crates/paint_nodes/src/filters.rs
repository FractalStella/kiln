//! A node for each filter.

use kiln_filters::{Dots, Filter, Halftone, Ink, Picture as Filtered};
use kiln_nodes::board::Node;
use kiln_nodes::fields::Choice;
use kiln_nodes::kind::{Asked, Gives, Kind, Offer, Setting, Takes, amount, choice, colour, whole};

use crate::over::{TAKES_MASK, masked};
use crate::{GIVES_PICTURE, Made, TAKES_PICTURE, kinds, offer, picture_in, picture_made, redrawn};

const TAKES: &[Takes] = &[TAKES_PICTURE, TAKES_MASK];
const GIVES: &[Gives] = &[GIVES_PICTURE];

/// The same each time, so that the grain stays where it is.
const SEED: u32 = 1;
/// As far as a picture can be slid: it wraps round, so any number will do.
const FAR: [i64; 2] = [i32::MIN as i64, i32::MAX as i64];
/// In degrees: a streak or a grid that is turned so far is where it began.
const HALF_TURN: [f64; 2] = [0.0, 180.0];
const PERCENT: [f64; 2] = [0.0, 100.0];
/// Only what is lighter shines. At 100 nothing would.
const THRESHOLD: [f64; 2] = [0.0, 99.0];

const fn kind(key: &'static str, name: &'static str, icon: &'static str, tip: &'static str, settings: &'static [Setting]) -> Kind {
    Kind { key, name, icon, tip, wants: "Join a picture", family: "filter", takes: TAKES, gives: GIVES, gives_by: None, settings, run }
}

const fn one(key: &'static str, name: &'static str) -> Choice {
    Choice { key, name }
}

/// How soft a blur is, in all filters that have one.
const RADIUS: Setting = amount("radius", "Radius", [0.5, 50.0], 2.0, "px");

pub(crate) const KINDS: &[Kind] = &[
    kind("blur", "Gaussian blur", "Fog", "Soften the picture evenly (Gaussian)", &[RADIUS]),
    kind(
        "lens_blur",
        "Lens blur",
        "Scatter",
        "Blur like an out-of-focus camera lens: bright spots bloom into the shape of the iris",
        &[
            amount("radius", "Radius", [1.0, 60.0], 8.0, "px"),
            whole("blades", "Blades", [2, 10], 2, "").tip("Corners of the iris; 2 is a round opening"),
            amount("turn", "Turn", HALF_TURN, 0.0, "°"),
            amount("highlights", "Highlights", PERCENT, 40.0, "%").tip("Bright spots bloom into the shape of the iris"),
        ],
    ),
    kind(
        "motion_blur",
        "Motion blur",
        "Move",
        "Streak the picture along a direction, like a moving camera",
        &[amount("angle", "Angle", HALF_TURN, 0.0, "°"), amount("distance", "Distance", [1.0, 200.0], 20.0, "px")],
    ),
    kind(
        "radial_blur",
        "Radial blur",
        "Rotate",
        "Spin the picture round its centre, or streak it outwards (zoom)",
        &[
            choice("way", "Kind", &[one("spin", "Spin"), one("zoom", "Zoom")], "spin"),
            amount("turn", "Turn", [0.0, 90.0], 10.0, "°").only("way", "spin"),
            amount("zoom", "Amount", [0.0, 50.0], 10.0, "%").only("way", "zoom"),
        ],
    ),
    kind(
        "oil_paint",
        "Oil paint",
        "Brush",
        "Even patches with crisp edges, as if painted",
        &[whole("patch", "Patch size", [1, 20], 4, "px")],
    ),
    kind(
        "sharpen",
        "Sharpen",
        "PenNib",
        "Make edges crisper (unsharp mask)",
        &[RADIUS, amount("amount", "Amount", [0.0, 500.0], 100.0, "%")],
    ),
    kind(
        "high_pass",
        "High pass",
        "Curve",
        "Keep only the fine detail, round middle grey; set a layer to Overlay to sharpen with it",
        &[RADIUS],
    ),
    kind("noise", "Add noise", "Sparkle", "Sprinkle grain over the picture", &[amount("amount", "Amount", PERCENT, 8.0, "%")]),
    kind(
        "despeckle",
        "Despeckle",
        "Eraser",
        "Take out dust and stray specks, and keep the edges",
        &[whole("speck", "Speck size", [1, 8], 1, "px")],
    ),
    kind("pixelate", "Pixelate", "Pixels", "Turn the picture into big square pixels", &[whole("cell", "Size", [2, 128], 8, "px").spread()]),
    kind(
        "emboss",
        "Emboss",
        "Layers",
        "Grey relief, lit from one side",
        &[amount("light", "Light", [0.0, 360.0], 135.0, "°"), amount("depth", "Depth", PERCENT, 50.0, "%")],
    ),
    kind(
        "find_edges",
        "Find edges",
        "Edge",
        "Draw dark lines where the picture changes",
        &[amount("strength", "Strength", PERCENT, 50.0, "%")],
    ),
    kind(
        "glow",
        "Glow",
        "Sparkle",
        "Let the light parts bloom softly",
        &[
            amount("radius", "Radius", [1.0, 60.0], 12.0, "px"),
            amount("amount", "Amount", [0.0, 200.0], 60.0, "%"),
            amount("threshold", "Threshold", THRESHOLD, 60.0, "%").tip("Only parts lighter than this glow"),
        ],
    ),
    kind(
        "light_rays",
        "Light rays",
        "Tilt",
        "Streaks of light from the bright parts, away from one point",
        &[
            amount("length", "Length", [1.0, 100.0], 40.0, "%"),
            amount("amount", "Amount", [0.0, 300.0], 80.0, "%"),
            amount("threshold", "Threshold", THRESHOLD, 70.0, "%").tip("Only parts lighter than this shine"),
            amount("from_left", "From left", [-50.0, 150.0], 50.0, "%"),
            amount("from_top", "From top", [-50.0, 150.0], 0.0, "%"),
        ],
    ),
    kind(
        "stars",
        "Star sparkles",
        "Star",
        "A star on every bright spot",
        &[
            amount("size", "Size", [4.0, 300.0], 40.0, "px").spread(),
            choice("points", "Points", &[one("4", "Four points"), one("6", "Six points"), one("8", "Eight points")], "4"),
            amount("turn", "Turn", [0.0, 90.0], 0.0, "°"),
            amount("amount", "Amount", [0.0, 300.0], 80.0, "%"),
            amount("threshold", "Threshold", THRESHOLD, 85.0, "%").tip("Only spots lighter than this shine"),
        ],
    ),
    kind(
        "vignette",
        "Vignette",
        "Radial",
        "Darken or lighten towards the corners",
        &[
            amount("amount", "Amount", [-100.0, 100.0], 50.0, "%").tip("Below zero lightens the corners"),
            amount("reach", "Reach", [5.0, 100.0], 60.0, "%"),
        ],
    ),
    kind(
        "colour_fringe",
        "Chromatic aberration",
        "Separate",
        "Split red and blue outwards from the centre, like a cheap lens",
        &[amount("amount", "Amount", [0.0, 40.0], 4.0, "px")],
    ),
    kind(
        "lens_bend",
        "Lens distortion",
        "Fit",
        "Bulge the picture out or pull it in, like a wide or a long lens",
        &[amount("bend", "Bend", [-100.0, 100.0], 30.0, "%").tip("Above zero bulges out, below pulls in")],
    ),
    kind(
        HALFTONE,
        "Halftone and screentone",
        "Scatter",
        "Turn the tones into dots, lines or an even screentone",
        &[
            choice("ink", "Ink", &[one(TONE, "Tone on a clear layer"), one("black", "Black and white"), one("colours", "Colour")], "black"),
            colour(COLOUR, "Colour of the tone", [0; 3]).only("ink", TONE),
            choice(
                "dots",
                "Dots",
                &[one("round", "Round"), one("square", "Square"), one("diamond", "Diamond"), one("lines", "Lines")],
                "round",
            ),
            amount("cell", "Cell size", [3.0, 64.0], 8.0, "px").tip("Distance between dots: smaller makes a finer screen"),
            amount("angle", "Angle", HALF_TURN, 45.0, "°"),
            choice("tone", "Tone from", &[one("picture", "From picture"), one("even", "Even tone")], "picture"),
            amount("density", "Density", PERCENT, 30.0, "%").only("tone", "even"),
        ],
    ),
    kind("dither", "Dither", "Pixels", "Ordered dither with this many levels", &[whole("steps", "Levels", [2, 16], 4, "")]),
    kind(
        "offset",
        "Offset",
        "OwnPivot",
        "Slide the picture and wrap it round, to see seams",
        &[
            // Typed or dragged, and not a slider: how far makes sense depends on the picture.
            whole("x", "X", FAR, 0, "px"),
            whole("y", "Y", FAR, 0, "px"),
        ],
    ),
    kind(
        "seamless",
        "Make seamless",
        "Patterns",
        "Blend the edges so the picture tiles",
        &[amount("blend", "Blend", [0.02, 0.5], 0.3, "")],
    ),
];

/// Not among the nodes, where a palette does this: it is only for the pixels of a layer.
const REDUCE: Kind = kind(
    "few_colours",
    "Reduce colours",
    "PaintDots",
    "Keep only the main colours of the picture",
    &[whole("most", "Colours", [2, 256], 16, "")],
);

/// What is done to the pixels of a layer by a menu: the kind of the node that does the same. None for one that no menu has.
pub fn effect(key: &str) -> Option<&'static Kind> {
    if key == REDUCE.key {
        return Some(&REDUCE);
    }
    kinds().get(key).filter(|kind| ["filter", "correction"].contains(&kind.family))
}

pub(crate) const HALFTONE: &str = "halftone";
const TONE: &str = "tone";
const COLOUR: &str = "colour";

pub(crate) const BLURS: &[Offer] = &[
    offer("blur", "Soften evenly", "soft smooth gaussian"),
    offer("motion_blur", "Streaks in one direction", "directional speed movement"),
    offer("radial_blur", "Spin or zoom round the middle", "zoom spin circular"),
    offer("lens_blur", "Out of focus, with bright spots", "bokeh depth of field defocus iris"),
    offer("oil_paint", "Flat patches, as if painted", "kuwahara paint smoothing painterly median"),
    offer("sharpen", "Crisper edges", "unsharp mask"),
    offer("high_pass", "Only the fine detail, on grey", "detail sharpen texture"),
    offer("noise", "Film grain", "grain film"),
];

pub(crate) const EFFECTS: &[Offer] = &[
    offer("glow", "Bright parts shine softly", "bloom glare shine"),
    offer("light_rays", "Beams from the bright parts", "sun beams god rays volumetric glare"),
    offer("stars", "A star on each bright spot", "star glints glare streaks flare twinkle"),
    offer(HALFTONE, "Greys become dots or lines", "manga comic print dots tone"),
    offer("vignette", "Darker corners", "corners lens"),
    offer("lens_bend", "Bulge out or pull in", "lens bend fisheye barrel pincushion warp"),
    offer("colour_fringe", "Red and blue edges, cheap lens", "colour fringes rgb split shift glitch"),
    offer("emboss", "Grey relief, lit from one side", "relief bump bevel"),
    offer("find_edges", "Dark lines where colours change", "sobel edge detect line art"),
];

/// Among what puts line art right.
pub(crate) const DESPECKLE: Offer = offer("despeckle", "Remove dust and specks", "dust scratches denoise noise median clean");

/// Among the palettes in the menu.
pub(crate) const DITHER: Offer = offer("dither", "Dots in place of smooth tones", "bayer ordered retro");

/// Among the nodes for pixel art and sprites.
pub(crate) const PIXELATE: Offer = offer("pixelate", "Big square pixels", "mosaic pixel art");
pub(crate) const SEAMLESS: Offer = offer("seamless", "Edges that meet when repeated", "tile tileable seamless wrap");
pub(crate) const OFFSET: Offer = offer("offset", "Slide round, to see the seams", "wrap scroll seam");

/// The filter of a node, as it is set. None for a node that is no filter. The same `seed` gives the same grain.
pub fn filter_of(kind: &'static Kind, node: &Node, seed: u32) -> Option<Filter> {
    let asked = Asked::new(kind, node.clone(), vec![]);
    let number = |key: &str| asked.number(key) as f32;
    let whole = |key: &str| asked.number(key).round() as u32;
    Some(match kind.key {
        "blur" => Filter::Blur { radius: number("radius") },
        "lens_blur" => {
            Filter::LensBlur { radius: number("radius"), blades: whole("blades"), turn: number("turn"), highlights: number("highlights") }
        }
        "motion_blur" => Filter::MotionBlur { angle: number("angle"), distance: number("distance") },
        "radial_blur" if asked.choice("way") == "zoom" => Filter::ZoomBlur { amount: number("zoom") },
        "radial_blur" => Filter::SpinBlur { turn: number("turn") },
        "oil_paint" => Filter::OilPaint { patch: whole("patch") },
        "sharpen" => Filter::Sharpen { radius: number("radius"), amount: number("amount") },
        "high_pass" => Filter::HighPass { radius: number("radius") },
        "noise" => Filter::Noise { amount: number("amount"), seed },
        "despeckle" => Filter::Despeckle { speck: whole("speck") },
        "pixelate" => Filter::Pixelate { cell: whole("cell") },
        "emboss" => Filter::Emboss { light: number("light"), depth: number("depth") },
        "find_edges" => Filter::FindEdges { strength: number("strength") },
        "glow" => Filter::Glow { radius: number("radius"), amount: number("amount"), threshold: number("threshold") },
        "light_rays" => Filter::LightRays {
            length: number("length"),
            amount: number("amount"),
            threshold: number("threshold"),
            from: [number("from_left"), number("from_top")],
        },
        "stars" => Filter::Stars {
            size: number("size"),
            points: asked.choice("points").parse().ok()?,
            turn: number("turn"),
            amount: number("amount"),
            threshold: number("threshold"),
        },
        "vignette" => Filter::Vignette { amount: number("amount"), reach: number("reach") },
        "colour_fringe" => Filter::ColourFringe { amount: number("amount") },
        "lens_bend" => Filter::LensBend { amount: number("bend") },
        HALFTONE => Filter::Halftone(Halftone {
            cell: number("cell"),
            angle: number("angle"),
            dots: match asked.choice("dots").as_str() {
                "square" => Dots::Square,
                "diamond" => Dots::Diamond,
                "lines" => Dots::Lines,
                _ => Dots::Round,
            },
            ink: match asked.choice("ink").as_str() {
                "black" => Ink::Black,
                "colours" => Ink::Colours,
                _ => Ink::Tone(asked.colour(COLOUR)),
            },
            even: (asked.choice("tone") == "even").then(|| number("density")),
        }),
        "dither" => Filter::Dither { steps: whole("steps") },
        "few_colours" => Filter::FewColours { most: whole("most") },
        "offset" => Filter::Offset { by: ["x", "y"].map(|key| asked.number(key) as i32) },
        "seamless" => Filter::Seamless { blend: number("blend") },
        _ => return None,
    })
}

fn run(asked: &Asked) -> Made {
    let Some(pixels) = picture_in(asked) else { return Ok(vec![None]) };
    let filter = filter_of(asked.kind, &asked.node, SEED).ok_or("This Kiln does not know this filter")?;
    let made = redrawn(pixels, |size, rows| {
        let mut picture = Filtered::new(size, rows).ok_or("The picture has another size than it says")?;
        filter.run(&mut picture);
        Ok(picture.pixels)
    })?;
    picture_made(masked(asked, pixels, made))
}
