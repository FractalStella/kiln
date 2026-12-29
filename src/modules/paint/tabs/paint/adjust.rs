//! Paint's adjustments and filters (QA-0195, QA-0218): what each one does to a picture, as plain functions over `Img`.
//! adjust_ui.rs opens them from the Image and Filter menus, one window each, with a live preview on the canvas.
use super::ops::{self, Img};
use crate::gfx::colour_map::Map;
pub use crate::gfx::colour_map::luma;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Levels,
    Curves,
    HueSat,
    Balance,
    HueMix,
    SplitTone,
    GradientMap,
    Threshold,
    Blur,
    Lens,
    Motion,
    Radial,
    Smooth,
    Sharpen,
    HighPass,
    Despeckle,
    Pixelate,
    Emboss,
    Edges,
    Glow,
    Rays,
    Stars,
    Vignette,
    Chromatic,
    Bend,
    Noise,
    Quantize,
    Dither,
    Halftone,
    Posterize,
    Offset,
    Seamless,
    /// Has no settings: Invert colours in the Filter menu, and a correction layer.
    Invert,
}

/// The adjustments, in the Image menu.
pub const ADJUSTMENTS: [Kind; 8] =
    [Kind::Levels, Kind::Curves, Kind::HueSat, Kind::HueMix, Kind::Balance, Kind::SplitTone, Kind::GradientMap, Kind::Threshold];
/// What a correction layer can be, in menu order.
pub const CORRECTIONS: [Kind; 10] = [
    Kind::Levels,
    Kind::Curves,
    Kind::HueSat,
    Kind::HueMix,
    Kind::Balance,
    Kind::SplitTone,
    Kind::GradientMap,
    Kind::Threshold,
    Kind::Posterize,
    Kind::Invert,
];
/// The filters with settings, in the Filter menu.
pub const FILTERS: [Kind; 24] = [
    Kind::Blur,
    Kind::Lens,
    Kind::Motion,
    Kind::Radial,
    Kind::Smooth,
    Kind::Sharpen,
    Kind::HighPass,
    Kind::Noise,
    Kind::Despeckle,
    Kind::Pixelate,
    Kind::Emboss,
    Kind::Edges,
    Kind::Glow,
    Kind::Rays,
    Kind::Stars,
    Kind::Vignette,
    Kind::Chromatic,
    Kind::Bend,
    Kind::Halftone,
    Kind::Quantize,
    Kind::Dither,
    Kind::Posterize,
    Kind::Offset,
    Kind::Seamless,
];

/// The Filter menu's submenus: icon and name.
pub const GROUPS: [(&str, &str); 5] =
    [("fog", "Blur"), ("nib", "Sharpen and noise"), ("sparkle", "Stylise"), ("paint", "Colours"), ("patterns", "Tile")];
/// The group the filters without settings are in too: invert, 15-bit colour, snap to palette.
pub const COLOURS: usize = 3;

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Levels => "Levels",
            Kind::Bend => "Lens distortion",
            Kind::Stars => "Star sparkles",
            Kind::Rays => "Light rays",
            Kind::Despeckle => "Despeckle",
            Kind::Smooth => "Oil paint",
            Kind::SplitTone => "Split toning",
            Kind::HueMix => "Colour mixer",
            Kind::Curves => "Curves",
            Kind::HueSat => "Hue, saturation, brightness",
            Kind::Balance => "Colour balance",
            Kind::GradientMap => "Gradient map",
            Kind::Threshold => "Threshold",
            Kind::Blur => "Gaussian blur",
            Kind::Lens => "Lens blur",
            Kind::Motion => "Motion blur",
            Kind::Radial => "Radial blur",
            Kind::Sharpen => "Sharpen",
            Kind::HighPass => "High pass",
            Kind::Pixelate => "Pixelate",
            Kind::Emboss => "Emboss",
            Kind::Edges => "Find edges",
            Kind::Glow => "Glow",
            Kind::Vignette => "Vignette",
            Kind::Chromatic => "Chromatic aberration",
            Kind::Noise => "Add noise",
            Kind::Quantize => "Reduce colours",
            Kind::Dither => "Dither",
            Kind::Halftone => "Halftone and screentone",
            Kind::Posterize => "Posterise",
            Kind::Offset => "Offset",
            Kind::Seamless => "Make seamless",
            Kind::Invert => "Invert colours",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Levels => "chart",
            Kind::Bend => "fit",
            Kind::Stars => "star",
            Kind::Rays => "tilt",
            Kind::Despeckle => "eraser",
            Kind::Smooth => "brush",
            Kind::SplitTone => "swap",
            Kind::HueMix => "swatches",
            Kind::Curves => "curve",
            Kind::HueSat => "sparkle",
            Kind::Balance => "blend",
            Kind::GradientMap => "fxlayer",
            Kind::Threshold => "mask",
            Kind::Blur => "fog",
            Kind::Lens => "scatter",
            Kind::Motion => "move",
            Kind::Radial => "rotate",
            Kind::Sharpen => "nib",
            Kind::HighPass => "curve",
            Kind::Pixelate => "pixels",
            Kind::Emboss => "layers",
            Kind::Edges => "edge",
            Kind::Glow => "sparkle",
            Kind::Vignette => "radial",
            Kind::Chromatic => "separate",
            Kind::Noise => "sparkle",
            Kind::Quantize => "paint",
            Kind::Dither => "pixels",
            Kind::Halftone => "scatter",
            Kind::Posterize => "layers",
            Kind::Offset => "own_pivot",
            Kind::Seamless => "patterns",
            Kind::Invert => "invert",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            Kind::HueMix => "Turn, deepen or lighten the reds, yellows, greens and so on one by one",
            Kind::SplitTone => "One colour into the shadows and another into the lights",
            Kind::Smooth => "Even patches with crisp edges, as if painted",
            Kind::Despeckle => "Take out dust and stray specks, and keep the edges",
            Kind::Rays => "Streaks of light from the bright parts, away from one point",
            Kind::Stars => "A star on every bright spot",
            Kind::Bend => "Bulge the picture out or pull it in, like a wide or a long lens",
            Kind::Levels => "Set the black point, the white point and the middle grey",
            Kind::Curves => "Bend the tones: drag points on the curve, click to add one, right-click to take it away",
            Kind::HueSat => "Turn colours round the wheel, make them more or less vivid, lighter or darker",
            Kind::Balance => "Push the shadows, middle tones and highlights towards a colour",
            Kind::GradientMap => "Colour the picture by its lightness, from one colour to another",
            Kind::Threshold => "Only black and white: lighter than the level turns white",
            Kind::Blur => "Soften the picture evenly (Gaussian)",
            Kind::Lens => "Blur like an out-of-focus camera lens: bright spots bloom into the shape of the iris",
            Kind::Motion => "Streak the picture along a direction, like a moving camera",
            Kind::Radial => "Spin the picture round its centre, or streak it outwards (zoom)",
            Kind::Sharpen => "Make edges crisper (unsharp mask)",
            Kind::HighPass => "Keep only the fine detail, round middle grey; set a layer to Overlay to sharpen with it",
            Kind::Pixelate => "Turn the picture into big square pixels",
            Kind::Emboss => "Grey relief, lit from one side",
            Kind::Edges => "Draw dark lines where the picture changes",
            Kind::Glow => "Let the light parts bloom softly",
            Kind::Vignette => "Darken or lighten towards the corners",
            Kind::Chromatic => "Split red and blue outwards from the centre, like a cheap lens",
            Kind::Noise => "Sprinkle grain over the picture",
            Kind::Quantize => "Reduce the picture to this many colours",
            Kind::Dither => "Ordered dither with this many levels",
            Kind::Halftone => "Turn the tones into dots, lines or an even screentone",
            Kind::Posterize => "Cut each channel to this many levels",
            Kind::Offset => "Slide the picture and wrap it round, to see seams",
            Kind::Seamless => "Blend the edges so the picture tiles",
            Kind::Invert => "Swap every colour for its opposite",
        }
    }
    /// Its submenu in the Filter menu, a place in `GROUPS`.
    pub fn group(self) -> usize {
        match self {
            Kind::Blur | Kind::Lens | Kind::Motion | Kind::Radial | Kind::Smooth => 0,
            Kind::Sharpen | Kind::HighPass | Kind::Noise | Kind::Despeckle => 1,
            Kind::Pixelate | Kind::Emboss | Kind::Edges | Kind::Glow | Kind::Rays | Kind::Stars | Kind::Vignette => 2,
            Kind::Chromatic | Kind::Bend | Kind::Halftone => 2,
            Kind::Quantize | Kind::Dither | Kind::Posterize | Kind::Invert => COLOURS,
            _ => 4,
        }
    }
    /// Slow on a big canvas: the preview waits until a slider is let go.
    pub fn heavy(self) -> bool {
        matches!(
            self,
            Kind::Blur
                | Kind::Lens
                | Kind::Motion
                | Kind::Radial
                | Kind::Sharpen
                | Kind::HighPass
                | Kind::Smooth
                | Kind::Despeckle
                | Kind::Rays
                | Kind::Stars
                | Kind::Bend
                | Kind::Glow
                | Kind::Emboss
                | Kind::Edges
                | Kind::Quantize
                | Kind::Seamless
                | Kind::Halftone
        )
    }
    /// Works on the whole layer, never on the selection alone (it moves pixels across the picture).
    pub fn whole(self) -> bool {
        matches!(self, Kind::Offset | Kind::Seamless | Kind::Radial | Kind::Rays | Kind::Bend | Kind::Vignette | Kind::Chromatic)
    }
    /// Opens doing nothing every time (QA-0269): the last picture's correction is not wanted again on the next one.
    pub fn starts_neutral(self) -> bool {
        matches!(self, Kind::Levels | Kind::Curves | Kind::HueSat | Kind::HueMix | Kind::Balance)
    }
}

/// Every adjustment's and filter's settings. A filter's are kept between uses, so the panel opens with the last values;
/// an adjustment that `starts_neutral` goes back to doing nothing when it closes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Params {
    /// Levels and Curves: which channel is edited, 0 all (RGB), 1 red, 2 green, 3 blue.
    pub channel: usize,
    /// Levels per channel: input black, middle grey (gamma) and white, then output black and white.
    pub levels: [[f32; 5]; 4],
    /// Curves per channel: points from dark to light, both axes 0 to 255.
    pub curves: [Vec<[f32; 2]>; 4],
    pub hsbc: [f32; 4],
    /// Hue/Saturation's Colorize: every pixel takes the one hue (`hsbc[0]`) and saturation, keeping its lightness.
    pub colorize: bool,
    /// Colour balance for shadows, middle tones and highlights: cyan to red, magenta to green, yellow to blue, -100 to 100.
    pub balance: [[f32; 3]; 3],
    /// Colour balance keeps each pixel's lightness, so only its colour moves.
    pub balance_luma: bool,
    pub tone: usize,
    /// Colour mixer: for the reds, yellows, greens, cyans, blues and magentas how far they turn, how vivid and how light
    /// they get, each -100 to 100; and which of them is edited.
    pub hues: [[f32; 3]; 6],
    pub hue: usize,
    /// Split toning: the colours of the shadows and the lights, and how strong each is in percent.
    pub split: [[u8; 3]; 2],
    pub split_amt: [f32; 2],
    /// Gradient map: the colours from dark to light, as stops (opaque).
    pub gmap: Vec<crate::ui::gradient::Stop>,
    pub threshold: f32,
    pub blur_px: f32,
    pub sharp_amt: f32,
    pub noise_amt: f32,
    pub quant_cols: i32,
    pub steps: i32,
    pub off_xy: [i32; 2],
    pub seam_blend: f32,
    pub halftone: ops::Halftone,
    pub lens: super::blurs::Lens,
    /// Motion blur: direction in degrees, then distance in pixels.
    pub motion: [f32; 2],
    pub radial: super::blurs::Radial,
    /// Radial blur: degrees of turn for Spin, percent of distance for Zoom.
    pub radial_amt: f32,
    pub pixel_cell: f32,
    /// Emboss: light direction in degrees, then depth in percent.
    pub emboss: [f32; 2],
    pub edge_amt: f32,
    /// Glow: radius in pixels, amount and threshold in percent.
    pub glow: [f32; 3],
    /// Vignette: amount (-100 to 100) and reach (percent).
    pub vignette: [f32; 2],
    pub fringe: f32,
    pub smooth_px: f32,
    pub speck_px: f32,
    /// Light rays: length, amount and threshold in percent, and the point they come from in percent of the picture.
    pub rays: [f32; 3],
    pub rays_from: [f32; 2],
    /// Star sparkles: size in pixels, points, turn in degrees, then amount and threshold in percent.
    pub stars: [f32; 5],
    /// Lens distortion, -100 (pulled in) to 100 (bulged out).
    pub bend: f32,
}

pub const LEVELS_ID: [f32; 5] = [0.0, 1.0, 255.0, 0.0, 255.0];

impl Default for Params {
    fn default() -> Self {
        let line = || vec![[0.0, 0.0], [255.0, 255.0]];
        Self {
            channel: 0,
            levels: [LEVELS_ID; 4],
            curves: [line(), line(), line(), line()],
            hsbc: [0.0; 4],
            colorize: false,
            balance: [[0.0; 3]; 3],
            balance_luma: true,
            tone: 1,
            hues: [[0.0; 3]; 6],
            hue: 0,
            split: [[40, 70, 140], [250, 180, 90]],
            split_amt: [40.0, 40.0],
            gmap: crate::ui::gradient::two([0, 0, 0], [255, 255, 255]),
            threshold: 128.0,
            blur_px: 2.0,
            sharp_amt: 100.0,
            noise_amt: 8.0,
            quant_cols: 16,
            steps: 4,
            off_xy: [0, 0],
            seam_blend: 0.3,
            halftone: ops::Halftone::default(),
            lens: super::blurs::Lens::default(),
            motion: [0.0, 20.0],
            radial: super::blurs::Radial::Spin,
            radial_amt: 10.0,
            pixel_cell: 8.0,
            emboss: [135.0, 50.0],
            edge_amt: 50.0,
            glow: [12.0, 60.0, 60.0],
            vignette: [50.0, 60.0],
            fringe: 4.0,
            smooth_px: 4.0,
            speck_px: 1.0,
            rays: [40.0, 80.0, 70.0],
            rays_from: [50.0, 0.0],
            stars: [40.0, 4.0, 0.0, 80.0, 85.0],
            bend: 30.0,
        }
    }
}

impl Params {
    /// Which channel, tone or hue the form shows, as `other` has it: that is the panel's, not a node's or a layer's.
    pub fn show_as(&mut self, other: &Params) {
        (self.channel, self.tone, self.hue) = (other.channel, other.tone, other.hue);
    }
    /// Puts the one adjustment back to doing nothing.
    pub fn reset(&mut self, kind: Kind) {
        self.take(kind, &Params::default());
    }
    /// Takes the settings of `kind`, and no others, from `d`.
    pub fn take(&mut self, kind: Kind, d: &Params) {
        match kind {
            Kind::Levels => self.levels = d.levels,
            Kind::Curves => self.curves = d.curves.clone(),
            Kind::HueSat => (self.hsbc, self.colorize) = (d.hsbc, d.colorize),
            Kind::Balance => (self.balance, self.balance_luma) = (d.balance, d.balance_luma),
            Kind::HueMix => self.hues = d.hues,
            Kind::SplitTone => (self.split, self.split_amt) = (d.split, d.split_amt),
            Kind::GradientMap => self.gmap = d.gmap.clone(),
            Kind::Threshold => self.threshold = d.threshold,
            Kind::Blur => self.blur_px = d.blur_px,
            Kind::Lens => self.lens = d.lens,
            Kind::Motion => self.motion = d.motion,
            Kind::Radial => (self.radial, self.radial_amt) = (d.radial, d.radial_amt),
            Kind::Sharpen => (self.blur_px, self.sharp_amt) = (d.blur_px, d.sharp_amt),
            Kind::HighPass => self.blur_px = d.blur_px,
            Kind::Pixelate => self.pixel_cell = d.pixel_cell,
            Kind::Emboss => self.emboss = d.emboss,
            Kind::Edges => self.edge_amt = d.edge_amt,
            Kind::Glow => self.glow = d.glow,
            Kind::Vignette => self.vignette = d.vignette,
            Kind::Chromatic => self.fringe = d.fringe,
            Kind::Smooth => self.smooth_px = d.smooth_px,
            Kind::Despeckle => self.speck_px = d.speck_px,
            Kind::Rays => (self.rays, self.rays_from) = (d.rays, d.rays_from),
            Kind::Stars => self.stars = d.stars,
            Kind::Bend => self.bend = d.bend,
            Kind::Noise => self.noise_amt = d.noise_amt,
            Kind::Quantize => self.quant_cols = d.quant_cols,
            Kind::Dither | Kind::Posterize => self.steps = d.steps,
            Kind::Offset => self.off_xy = d.off_xy,
            Kind::Seamless => self.seam_blend = d.seam_blend,
            Kind::Invert => {}
            Kind::Halftone => self.halftone = ops::Halftone { colour: self.halftone.colour, at: self.halftone.at, ..d.halftone },
        }
    }
}

/// How far past its area a filter reads: a blur needs the pixels round the edge, or the area's edge shows a seam.
pub fn reach(kind: Kind, p: &Params) -> i32 {
    match kind {
        Kind::Pixelate => p.pixel_cell.round() as i32,
        Kind::Emboss | Kind::Edges => 1,
        Kind::Glow => (p.glow[0].clamp(0.1, 100.0) * 3.0).ceil() as i32 + 1,
        Kind::Blur | Kind::Sharpen | Kind::HighPass => (p.blur_px.clamp(0.1, 100.0) * 3.0).ceil() as i32 + 1,
        Kind::Lens => p.lens.radius.ceil() as i32 + 1,
        Kind::Smooth => p.smooth_px.ceil() as i32,
        Kind::Despeckle => p.speck_px.ceil() as i32,
        Kind::Stars => p.stars[0].ceil() as i32 + 1,
        Kind::Motion => (p.motion[1] / 2.0).ceil() as i32 + 1,
        _ => 0,
    }
}

/// The `w` x `h` part of `img` from (x, y); the caller keeps it inside.
pub fn part(img: &Img, x: i32, y: i32, w: i32, h: i32) -> Img {
    let mut out = Img::new(w, h);
    let row = w as usize * 4;
    for r in 0..h {
        let from = ((y + r) * img.w + x) as usize * 4;
        out.d[r as usize * row..(r as usize + 1) * row].copy_from_slice(&img.d[from..from + row]);
    }
    out
}

/// `src` laid over `img` at (x, y); the caller keeps it inside.
pub fn put(img: &mut Img, x: i32, y: i32, src: &Img) {
    let row = src.w as usize * 4;
    for r in 0..src.h {
        let to = ((y + r) * img.w + x) as usize * 4;
        img.d[to..to + row].copy_from_slice(&src.d[r as usize * row..(r as usize + 1) * row]);
    }
}

/// At 100 a tone of Colour balance moves a channel by a quarter of its range.
const BALANCE_REACH: f32 = 64.0;
/// At 100 Split toning moves a tone by this much of what its colour has over grey.
const SPLIT_REACH: f32 = 0.8;

/// The adjustments that change every colour by itself, wherever it is, as a map: what a correction layer can be made of.
/// None for the filters that read the pixels round it or its place.
pub fn colour_map(kind: Kind, p: &Params) -> Option<Map> {
    // The table for all channels first, then the channel's own.
    let chain = |luts: [[u8; 256]; 4]| Map::channels(move |k, v| luts[k + 1][luts[0][v as usize] as usize]);
    Some(match kind {
        Kind::Levels => chain(p.levels.map(levels_lut)),
        Kind::Curves => chain([0, 1, 2, 3].map(|c| curve_lut(&p.curves[c]))),
        Kind::HueSat => {
            let [hue, sat, bri, con] = p.hsbc;
            Map::Hue { hue, sat, bri, con, colorize: p.colorize }
        }
        Kind::Balance => Map::Balance { push: p.balance.map(|tone| tone.map(|v| v / 100.0 * BALANCE_REACH)), keep_light: p.balance_luma },
        Kind::HueMix => Map::by_hue(&p.hues),
        Kind::SplitTone => {
            let push = |n: usize| {
                let [r, g, b] = p.split[n];
                let grey = luma(&[r, g, b]) * 255.0;
                [r, g, b].map(|v| (f32::from(v) - grey) * p.split_amt[n] / 100.0 * SPLIT_REACH)
            };
            Map::Balance { push: [push(0), [0.0; 3], push(1)], keep_light: true }
        }
        Kind::GradientMap => {
            let stops = crate::ui::gradient::tidy(&p.gmap, ([0, 0, 0, 255], [255, 255, 255, 255]));
            Map::light(|l| {
                let [r, g, b, _] = crate::ui::gradient::sample(&stops, l as f32 / 255.0);
                [r, g, b]
            })
        }
        Kind::Threshold => Map::light(|l| [if l as f32 >= p.threshold { 255 } else { 0 }; 3]),
        Kind::Posterize => {
            let step = 255.0 / (p.steps.max(2) - 1) as f32;
            Map::channels(|_, v| ((v as f32 / step).round() * step).round().clamp(0.0, 255.0) as u8)
        }
        Kind::Invert => Map::channels(|_, v| 255 - v),
        _ => return None,
    })
}

/// What one adjustment or filter makes of `img`, which starts at `at` on the canvas so dither, noise and halftone
/// patterns line up with the canvas. `seed` keeps Add noise the same while its panel is open.
pub fn run(kind: Kind, p: &Params, mut img: Img, seed: u32, at: [i32; 2]) -> Img {
    if let Some(map) = colour_map(kind, p) {
        map.run(&mut img.d);
        return img;
    }
    match kind {
        // Done above.
        Kind::Levels
        | Kind::Curves
        | Kind::HueSat
        | Kind::Balance
        | Kind::HueMix
        | Kind::SplitTone
        | Kind::GradientMap
        | Kind::Threshold
        | Kind::Posterize
        | Kind::Invert => {}
        Kind::Blur => ops::blur(&mut img, p.blur_px),
        Kind::Lens => super::blurs::lens_blur(&mut img, &p.lens),
        Kind::Motion => super::blurs::motion_blur(&mut img, p.motion[0], p.motion[1]),
        Kind::Radial => super::blurs::radial_blur(&mut img, p.radial, p.radial_amt, [0.5, 0.5]),
        Kind::Sharpen => ops::sharpen(&mut img, p.blur_px, p.sharp_amt / 100.0),
        Kind::HighPass => super::effects::high_pass(&mut img, p.blur_px),
        Kind::Pixelate => super::effects::pixelate(&mut img, p.pixel_cell.round() as i32, at),
        Kind::Emboss => super::effects::emboss(&mut img, p.emboss[0], p.emboss[1]),
        Kind::Edges => super::effects::find_edges(&mut img, p.edge_amt),
        Kind::Glow => super::effects::glow(&mut img, p.glow[0], p.glow[1], p.glow[2]),
        Kind::Vignette => super::effects::vignette(&mut img, p.vignette[0], p.vignette[1]),
        Kind::Chromatic => super::effects::chromatic(&mut img, p.fringe),
        Kind::Smooth => super::effects::smooth(&mut img, p.smooth_px.round() as usize),
        Kind::Despeckle => super::effects::despeckle(&mut img, p.speck_px.round() as usize),
        Kind::Rays => super::effects::light_rays(&mut img, p.rays, p.rays_from),
        Kind::Stars => super::effects::star_glints(&mut img, p.stars),
        Kind::Bend => super::blurs::lens_bend(&mut img, p.bend),
        Kind::Noise => ops::add_noise(&mut img, p.noise_amt, seed, at),
        Kind::Quantize => ops::quantize_median(&mut img, p.quant_cols.max(2) as usize),
        Kind::Dither => ops::ordered_dither(&mut img, p.steps, at),
        Kind::Halftone => ops::halftone(&mut img, &ops::Halftone { at, ..p.halftone }),
        Kind::Offset => img = ops::offset_wrap(&img, p.off_xy[0], p.off_xy[1]),
        Kind::Seamless => img = ops::make_seamless(&img, p.seam_blend),
    }
    img
}

/// Levels' Auto: the black and white points where the darkest and the lightest `clip` share of the pixels start, so
/// the tones spread over the whole range. None for an empty histogram.
pub fn auto_levels(hist: &[u32; 256], clip: f32) -> Option<(f32, f32)> {
    let total: u64 = hist.iter().map(|n| u64::from(*n)).sum();
    if total == 0 {
        return None;
    }
    let cut = (total as f64 * f64::from(clip)) as u64;
    let edge = |mut order: &mut dyn Iterator<Item = usize>| {
        let mut seen = 0u64;
        // `find` needs a sized iterator: the `&mut dyn` itself is one.
        Iterator::find(&mut order, |v| {
            seen += u64::from(hist[*v]);
            seen > cut
        })
    };
    let lo = edge(&mut (0..256))? as f32;
    let hi = edge(&mut (0..256).rev())? as f32;
    Some(if hi > lo { (lo, hi) } else { (lo.min(254.0), (lo + 1.0).min(255.0)) })
}

/// Curves' presets: name, icon, tip and the points for the edited channel.
pub const CURVE_PRESETS: [(&str, &str, &str, &[[f32; 2]]); 5] = [
    ("Straight", "measure", "Back to the straight line: no change", &[[0.0, 0.0], [255.0, 255.0]]),
    (
        "More contrast",
        "mask",
        "An S curve: darker shadows, lighter highlights",
        &[[0.0, 0.0], [64.0, 48.0], [192.0, 208.0], [255.0, 255.0]],
    ),
    ("Less contrast", "fog", "Flatter: shadows and highlights move toward the middle", &[[0.0, 24.0], [128.0, 128.0], [255.0, 232.0]]),
    ("Lighter", "up", "Lift the middle tones", &[[0.0, 0.0], [128.0, 168.0], [255.0, 255.0]]),
    ("Darker", "down", "Lower the middle tones", &[[0.0, 0.0], [128.0, 88.0], [255.0, 255.0]]),
];

/// Levels as a table: [in black, gamma, in white, out black, out white].
pub fn levels_lut(l: [f32; 5]) -> [u8; 256] {
    let [lo, gamma, hi, out_lo, out_hi] = l;
    let span = (hi - lo).max(1.0);
    let g = gamma.clamp(0.1, 9.99);
    std::array::from_fn(|v| {
        let t = ((v as f32 - lo) / span).clamp(0.0, 1.0).powf(1.0 / g);
        (out_lo + t * (out_hi - out_lo)).round().clamp(0.0, 255.0) as u8
    })
}

/// A smooth curve through the points (monotone cubic, so it never overshoots between them) as a table.
pub fn curve_lut(points: &[[f32; 2]]) -> [u8; 256] {
    let mut pts: Vec<[f32; 2]> = points.to_vec();
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 0.5);
    if pts.len() < 2 {
        let y = pts.first().map_or(0.0, |p| p[1]);
        return std::array::from_fn(|v| if pts.is_empty() { v as u8 } else { y.round().clamp(0.0, 255.0) as u8 });
    }
    let n = pts.len();
    let d: Vec<f32> = (0..n - 1).map(|i| (pts[i + 1][1] - pts[i][1]) / (pts[i + 1][0] - pts[i][0])).collect();
    let mut m = vec![0.0f32; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) * 0.5 };
    }
    for i in 0..n - 1 {
        if d[i] == 0.0 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
            let s = a * a + b * b;
            if s > 9.0 {
                let t = 3.0 / s.sqrt();
                m[i] = t * a * d[i];
                m[i + 1] = t * b * d[i];
            }
        }
    }
    std::array::from_fn(|v| {
        let x = v as f32;
        let y = if x <= pts[0][0] {
            pts[0][1]
        } else if x >= pts[n - 1][0] {
            pts[n - 1][1]
        } else {
            let i = (0..n - 1).find(|&i| x <= pts[i + 1][0]).unwrap_or(n - 2);
            let h = pts[i + 1][0] - pts[i][0];
            let t = (x - pts[i][0]) / h;
            let (t2, t3) = (t * t, t * t * t);
            (2.0 * t3 - 3.0 * t2 + 1.0) * pts[i][1]
                + (t3 - 2.0 * t2 + t) * h * m[i]
                + (-2.0 * t3 + 3.0 * t2) * pts[i + 1][1]
                + (t3 - t2) * h * m[i + 1]
        };
        y.round().clamp(0.0, 255.0) as u8
    })
}

/// The share of pixels at each lightness, for the Levels window (alpha-weighted, so empty pixels do not count).
pub fn histogram(img: &Img, channel: usize) -> [u32; 256] {
    let mut h = [0u32; 256];
    for px in img.d.chunks_exact(4) {
        if px[3] == 0 {
            continue;
        }
        let v = if channel == 0 { (luma(px) * 255.0).round() as usize } else { px[channel - 1] as usize };
        h[v.min(255)] += 1;
    }
    h
}

/// The adjusted picture kept only where the selection covers it, blended at its soft edge; `cover(i)` is pixel i's.
pub fn masked(before: &Img, mut out: Img, cover: impl Fn(usize) -> u8 + Sync) -> Img {
    if out.d.len() != before.d.len() {
        return out;
    }
    out.d.par_chunks_mut(4).zip(before.d.par_chunks(4)).enumerate().for_each(|(i, (o, b))| {
        let c = cover(i);
        if c < 255 {
            let part = crate::ui::gradient::mix([b[0], b[1], b[2], b[3]], [o[0], o[1], o[2], o[3]], c as f32 / 255.0);
            o.copy_from_slice(&part);
        }
    });
    out
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/adjust/tests.rs"]
mod tests;
