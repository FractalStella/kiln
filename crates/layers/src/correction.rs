//! Correction layers: they have no paint, and change the colours of what is below them. Their settings can always be changed.

use kiln_base::colour::luma;
use kiln_base::correct::Map;
use kiln_base::gradient::{self, Stop};

/// What a correction does.
#[derive(Clone, Debug, PartialEq)]
pub enum Correction {
    /// For all channels together, then for red, green and blue.
    Levels([Level; 4]),
    /// The same channels: each a curve through points from dark to light, both 0 to 255.
    Curves([Vec<[f32; 2]>; 4]),
    Hue {
        /// How far the colours turn, in degrees.
        hue: f32,
        /// -100 to 100.
        vivid: f32,
        /// -100 to 100.
        bright: f32,
        /// -100 to 100.
        contrast: f32,
        /// Every colour takes this hue, as vivid as it says, and keeps its lightness.
        one_hue: bool,
    },
    Balance {
        /// For the shadows, the middle tones and the highlights: cyan to red, magenta to green and yellow to blue, -100 to
        /// 100.
        push: [[f32; 3]; 3],
        /// Only the colours change, not how light they are.
        keep_light: bool,
    },
    /// For the reds, yellows, greens, cyans, blues and magentas: how far they turn, how vivid and how light they get, -100 to
    /// 100.
    HueMix([[f32; 3]; 6]),
    SplitTone {
        /// Of the shadows and of the highlights.
        colours: [[u8; 3]; 2],
        /// How strong each is, 0 to 100.
        strength: [f32; 2],
    },
    /// The colours from dark to light.
    GradientMap(Vec<Stop>),
    /// Black below this lightness and white from it on, 0 to 255.
    Threshold(f32),
    /// How many steps each channel keeps, 2 or more.
    Posterize(u32),
    Invert,
}

/// How one channel goes from black to white. All but the middle are 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// What becomes the darkest.
    pub black: f32,
    /// More than 1 makes the middle tones lighter, 0.1 to 9.99.
    pub middle: f32,
    /// What becomes the lightest.
    pub white: f32,
    /// The darkest there is after it.
    pub out_black: f32,
    /// The lightest there is after it.
    pub out_white: f32,
}

impl Default for Level {
    /// It changes nothing.
    fn default() -> Level {
        Level { black: 0.0, middle: 1.0, white: 255.0, out_black: 0.0, out_white: 255.0 }
    }
}

/// At 100 a push of the colour balance moves a channel by this much, of 255.
const BALANCE_REACH: f32 = 64.0;
/// At 100 split toning moves a tone by this part of what its colour has over grey.
const SPLIT_REACH: f32 = 0.8;

/// A curve that changes nothing.
fn straight() -> Vec<[f32; 2]> {
    vec![[0.0; 2], [255.0; 2]]
}

impl Correction {
    /// Each kind with its name in files, which never changes, and what the user reads.
    pub const KINDS: [(&str, &str); 10] = [
        ("levels", "Levels"),
        ("curves", "Curves"),
        ("hue", "Hue, saturation, brightness"),
        ("balance", "Colour balance"),
        ("hue_mix", "Colour mixer"),
        ("split_tone", "Split toning"),
        ("gradient_map", "Gradient map"),
        ("threshold", "Threshold"),
        ("posterize", "Posterise"),
        ("invert", "Invert colours"),
    ];

    /// A new one of the kind with this name in files. The ones that are set by looking at the picture change nothing at first.
    pub fn new(key: &str) -> Option<Correction> {
        Some(match key {
            "levels" => Correction::Levels([Level::default(); 4]),
            "curves" => Correction::Curves([(); 4].map(|()| straight())),
            "hue" => Correction::Hue { hue: 0.0, vivid: 0.0, bright: 0.0, contrast: 0.0, one_hue: false },
            "balance" => Correction::Balance { push: [[0.0; 3]; 3], keep_light: true },
            "hue_mix" => Correction::HueMix([[0.0; 3]; 6]),
            "split_tone" => Correction::SplitTone { colours: [[40, 70, 140], [250, 180, 90]], strength: [40.0; 2] },
            "gradient_map" => Correction::GradientMap(gradient::evenly(&[[0; 3], [255; 3]])),
            "threshold" => Correction::Threshold(128.0),
            "posterize" => Correction::Posterize(4),
            "invert" => Correction::Invert,
            _ => return None,
        })
    }

    /// Its name in files.
    pub fn key(&self) -> &'static str {
        self.row().0
    }

    /// What the user reads.
    pub fn label(&self) -> &'static str {
        self.row().1
    }

    fn row(&self) -> (&'static str, &'static str) {
        let place = match self {
            Correction::Levels(_) => 0,
            Correction::Curves(_) => 1,
            Correction::Hue { .. } => 2,
            Correction::Balance { .. } => 3,
            Correction::HueMix(_) => 4,
            Correction::SplitTone { .. } => 5,
            Correction::GradientMap(_) => 6,
            Correction::Threshold(_) => 7,
            Correction::Posterize(_) => 8,
            Correction::Invert => 9,
        };
        Correction::KINDS[place]
    }

    /// What it does to each colour.
    pub fn map(&self) -> Map {
        // The table for all channels first, then the one of the channel.
        let chain = |tables: [[u8; 256]; 4]| Map::channels(move |k, v| tables[k + 1][usize::from(tables[0][usize::from(v)])]);
        match self {
            Correction::Levels(levels) => chain(levels.map(|level| level.table())),
            Correction::Curves(curves) => chain([0, 1, 2, 3].map(|k| curve_table(&curves[k]))),
            Correction::Hue { hue, vivid, bright, contrast, one_hue } => {
                Map::Hue { hue: *hue, vivid: *vivid, bright: *bright, contrast: *contrast, one_hue: *one_hue }
            }
            Correction::Balance { push, keep_light } => {
                Map::Balance { push: push.map(|tone| tone.map(|v| v / 100.0 * BALANCE_REACH)), keep_light: *keep_light }
            }
            Correction::HueMix(six) => Map::by_hue(six),
            Correction::SplitTone { colours, strength } => {
                let push = |k: usize| {
                    let colour = colours[k].map(f32::from);
                    let grey = luma(colour);
                    colour.map(|v| (v - grey) * strength[k] / 100.0 * SPLIT_REACH)
                };
                Map::Balance { push: [push(0), [0.0; 3], push(1)], keep_light: true }
            }
            Correction::GradientMap(stops) => {
                let stops = gradient::tidy(stops, [[0, 0, 0, 255], [255; 4]]);
                Map::light(|light| {
                    let [r, g, b, _] = gradient::colour_at(&stops, f32::from(light) / 255.0);
                    [r, g, b]
                })
            }
            Correction::Threshold(level) => Map::light(|light| [if f32::from(light) >= *level { 255 } else { 0 }; 3]),
            Correction::Posterize(steps) => {
                let step = 255.0 / (*steps).clamp(2, 256).saturating_sub(1) as f32;
                Map::channels(|_, v| ((f32::from(v) / step).round() * step).round() as u8)
            }
            Correction::Invert => Map::channels(|_, v| 255 - v),
        }
    }
}

impl Level {
    /// What each value becomes.
    fn table(self) -> [u8; 256] {
        let span = (self.white - self.black).max(1.0);
        std::array::from_fn(|v| {
            let part = ((v as f32 - self.black) / span).clamp(0.0, 1.0).powf(1.0 / self.middle.clamp(0.1, 9.99));
            (self.out_black + part * (self.out_white - self.out_black)).round() as u8
        })
    }
}

/// What each value becomes on a smooth curve through these points. Between two points it never goes past them: it is the
/// monotone cubic curve of Fritsch and Carlson. Before the first point and after the last one it is flat.
pub fn curve_table(points: &[[f32; 2]]) -> [u8; 256] {
    let mut points = points.to_vec();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    points.dedup_by(|a, b| a[0] - b[0] < 0.5);
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return std::array::from_fn(|v| v as u8) };
    let slopes: Vec<f32> = points.windows(2).map(|pair| (pair[1][1] - pair[0][1]) / (pair[1][0] - pair[0][0])).collect();
    // How steep the curve is at each point.
    let mut steep: Vec<f32> = (0..points.len())
        .map(|k| match (k.checked_sub(1).and_then(|k| slopes.get(k)), slopes.get(k)) {
            (Some(a), Some(b)) if a * b <= 0.0 => 0.0,
            (Some(a), Some(b)) => (a + b) / 2.0,
            (Some(only), None) | (None, Some(only)) => *only,
            (None, None) => 0.0,
        })
        .collect();
    for (k, slope) in slopes.iter().enumerate() {
        if *slope == 0.0 {
            steep[k..k + 2].fill(0.0);
            continue;
        }
        let sides = [steep[k] / slope, steep[k + 1] / slope];
        let long = sides[0].hypot(sides[1]);
        // Any steeper and the curve would go past the points.
        if long > 3.0 {
            steep[k] = sides[0] / long * 3.0 * slope;
            steep[k + 1] = sides[1] / long * 3.0 * slope;
        }
    }
    std::array::from_fn(|v| {
        let x = v as f32;
        let y = match points.windows(2).position(|pair| x < pair[1][0]) {
            _ if x <= first[0] => first[1],
            None => last[1],
            Some(k) => {
                let ([x0, y0], [x1, y1]) = (points[k], points[k + 1]);
                let (wide, t) = (x1 - x0, (x - x0) / (x1 - x0));
                let (t2, t3) = (t * t, t * t * t);
                let from = (2.0 * t3 - 3.0 * t2 + 1.0) * y0 + (t3 - 2.0 * t2 + t) * wide * steep[k];
                from + (3.0 * t2 - 2.0 * t3) * y1 + (t3 - t2) * wide * steep[k + 1]
            }
        };
        y.round() as u8
    })
}
