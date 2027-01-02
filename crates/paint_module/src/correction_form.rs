//! The settings of a correction that are more than one number: channels, tones, hues, curves and gradients. Sliders and ticks that
//! stand by themselves are not here, as nodes have a line with a dot for each.
use egui::{Color32, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use kiln_base::colour::luma;
use kiln_base::gradient::evenly;
use kiln_controls::choice::{self, Choice};
use kiln_controls::{Button, Slider, by_hand};
use kiln_layers::Pixels;
use kiln_layers::correction::{Correction, Level, curve_table};
use kiln_look::Icon;
use kiln_look::colours::{BACKGROUND, GROUP_1, GROUP_4, GROUP_6, TEXT, TEXT_MUTED};
use kiln_look::sizes::{BORDER, gap};
use kiln_work::curve::CurveView;
use kiln_work::gradient::{Editor, ready_made};

/// How high the picture of the tones is.
const GRAPH: f32 = 64.0;
/// The curve is square, and no larger than this.
const CURVE: f32 = 220.0;
/// Auto leaves out this share of the darkest and of the lightest pixels, so that a few stray ones do not hold the stretch back.
const STRAY: f64 = 0.001;
/// So many pixels across and down are looked at for the tones. A large canvas has far more.
const LOOKED_AT: u32 = 512;
/// Most sliders here go both ways.
const BOTH_WAYS: std::ops::RangeInclusive<f32> = -100.0..=100.0;

const CHANNELS: [(&str, &str); 4] = [("RGB", "All channels"), ("R", "Red"), ("G", "Green"), ("B", "Blue")];
const CHANNEL_INKS: [Color32; 4] = [TEXT, GROUP_1, GROUP_4, GROUP_6];
const TONES: [(&str, &str); 3] =
    [("Dark", "Shadows: the dark tones"), ("Middle", "The middle tones"), ("Light", "Highlights: the light tones")];
const HUES: [(&str, &str); 6] = [("R", "Reds"), ("Y", "Yellows"), ("G", "Greens"), ("C", "Cyans"), ("B", "Blues"), ("M", "Magentas")];

/// Curves to begin with: the icon, the name, what it does, and its points.
const READY: [(Icon, &str, &str, &[[f32; 2]]); 5] = [
    (Icon::Measure, "Straight", "Back to the straight line: no change", &[[0.0, 0.0], [255.0, 255.0]]),
    (
        Icon::Mask,
        "More contrast",
        "An S curve: darker shadows, lighter highlights",
        &[[0.0, 0.0], [64.0, 48.0], [192.0, 208.0], [255.0, 255.0]],
    ),
    (Icon::Fog, "Less contrast", "Flatter: shadows and highlights move toward the middle", &[[0.0, 24.0], [128.0, 128.0], [255.0, 232.0]]),
    (Icon::Up, "Lighter", "Lift the middle tones", &[[0.0, 0.0], [128.0, 168.0], [255.0, 255.0]]),
    (Icon::Down, "Darker", "Lower the middle tones", &[[0.0, 0.0], [128.0, 88.0], [255.0, 255.0]]),
];

/// How often each lightness comes in a picture, and each value of red, of green and of blue.
pub(crate) type Tones = [[u32; 256]; 4];

/// Counts the tones of a picture. What is all clear does not count.
pub(crate) fn tones_of(pixels: &Pixels) -> Tones {
    let mut tones = [[0; 256]; 4];
    let size = pixels.size();
    let looks = size.map(|side| side.min(LOOKED_AT));
    for y in 0..looks[1] {
        for x in 0..looks[0] {
            let at = |n: u32, axis: usize| (u64::from(n) * u64::from(size[axis]) / u64::from(looks[axis])) as i32;
            let [r, g, b, a] = pixels.get([at(x, 0), at(y, 1)]);
            if a > 0 {
                let light = luma([r, g, b].map(f32::from)).round() as usize;
                let values = [light.min(255), r.into(), g.into(), b.into()];
                tones.iter_mut().zip(values).for_each(|(counts, value)| counts[value] += 1);
            }
        }
    }
    tones
}

/// Whether [`show`] draws something for a correction with this key.
pub(crate) fn has_form(key: &str) -> bool {
    matches!(key, "levels" | "curves" | "balance" | "hue_mix" | "gradient_map" | "threshold")
}

/// Draws them in all the width there is. `tones` are those of the picture that is corrected, when there is one, and `inks` the two
/// colours that the user paints with. True when something changed.
pub(crate) fn show(ui: &mut Ui, correction: &mut Correction, tones: Option<&Tones>, inks: [[u8; 3]; 2]) -> bool {
    let before = correction.clone();
    match correction {
        Correction::Levels(levels) => {
            let n = tabs(ui, &CHANNELS, 0);
            show_levels(ui, &mut levels[n], tones.map(|tones| &tones[n]));
        }
        Correction::Curves(curves) => {
            let n = tabs(ui, &CHANNELS, 0);
            show_curve(ui, &mut curves[n], tones.map(|tones| &tones[n]), CHANNEL_INKS[n]);
        }
        Correction::Balance { push, .. } => {
            // The middle tones are most of a picture.
            let n = tabs(ui, &TONES, 1);
            for (value, name) in push[n].iter_mut().zip(["Cyan to red", "Magenta to green", "Yellow to blue"]) {
                Slider::new(value, BOTH_WAYS, name).name_inside().show(ui);
            }
        }
        Correction::HueMix(six) => {
            let n = tabs(ui, &HUES, 0);
            let rows = [("Hue", "Towards the colours beside it"), ("Saturation", ""), ("Lightness", "")];
            for (value, (name, tip)) in six[n].iter_mut().zip(rows) {
                let hit = Slider::new(value, BOTH_WAYS, name).name_inside().show(ui);
                if !tip.is_empty() {
                    hit.on_hover_text(tip);
                }
            }
        }
        Correction::GradientMap(stops) => {
            if let Some(edit) = (Editor { name: "Gradient", stops, colours: None, least: 2, ordered: false }).show(ui) {
                edit.apply(stops);
            }
            if Button::new("Brush colours").tip("Dark from the second colour, light from the brush colour").show(ui).clicked() {
                *stops = evenly(&[inks[1], inks[0]]);
            }
            if let Some(ready) = ready_made(ui) {
                *stops = ready;
            }
            // It gives every lightness a colour, and the picture keeps its own opacity.
            stops.iter_mut().for_each(|stop| stop.colour[3] = 255);
        }
        Correction::Threshold(level) => graph(ui, tones.map(|tones| &tones[0]), &[*level]),
        Correction::Hue { .. } | Correction::SplitTone { .. } | Correction::Posterize(_) | Correction::Invert => {}
    }
    *correction != before
}

/// Tabs that say which part of the settings is shown. Remembered for this place only.
fn tabs(ui: &mut Ui, list: &[(&str, &str)], start: usize) -> usize {
    let id: Id = ui.scope_id().with("part");
    let mut now = ui.data(|data| data.get_temp(id)).unwrap_or(start).min(list.len() - 1);
    let choices: Vec<Choice<usize>> = list.iter().enumerate().map(|(n, (name, tip))| Choice::new(n, name).tip(tip)).collect();
    if choice::even_row(ui, &mut now, &choices) {
        ui.data_mut(|data| data.insert_temp(id, now));
    }
    now
}

fn show_levels(ui: &mut Ui, level: &mut Level, counts: Option<&[u32; 256]>) {
    let ends = counts.and_then(ends_of);
    let auto = Button::new("Auto")
        .with_icon(Icon::Sparkle)
        .tip("Set the black and white points from the picture, so its tones fill the whole range");
    if auto.on_if(ends.is_some()).why_off("Join a picture first").show(ui).clicked()
        && let Some([black, white]) = ends
    {
        *level = Level { black, white, middle: 1.0, ..*level };
    }
    // Where the middle grey is now.
    let middle = level.black + (level.white - level.black) * 0.5_f32.powf(level.middle);
    graph(ui, counts, &[level.black, middle, level.white]);
    Slider::new(&mut level.black, 0.0..=254.0, "In black").name_inside().show(ui);
    Slider::new(&mut level.middle, 0.1..=9.99, "Middle").name_inside().decimals(2).logarithmic().show(ui);
    Slider::new(&mut level.white, 1.0..=255.0, "In white").name_inside().show(ui);
    Slider::new(&mut level.out_black, 0.0..=255.0, "Out black").name_inside().show(ui);
    Slider::new(&mut level.out_white, 0.0..=255.0, "Out white").name_inside().show(ui);
    if level.white <= level.black {
        level.white = level.black + 1.0;
    }
}

/// The darkest and the lightest tone that are not stray. None for an empty picture.
fn ends_of(counts: &[u32; 256]) -> Option<[f32; 2]> {
    let all: u64 = counts.iter().map(|count| u64::from(*count)).sum();
    let stray = (all as f64 * STRAY) as u64;
    let end = |mut order: Box<dyn Iterator<Item = usize>>| {
        let mut seen = 0;
        order.find(|value| {
            seen += u64::from(counts[*value]);
            seen > stray
        })
    };
    let (dark, light) = (end(Box::new(0..256))? as f32, end(Box::new((0..256).rev()))? as f32);
    Some(if light > dark { [dark, light] } else { [dark.min(254.0), (dark + 1.0).min(255.0)] })
}

fn show_curve(ui: &mut Ui, points: &mut Vec<[f32; 2]>, counts: Option<&[u32; 256]>, ink: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap::XS;
        for (icon, name, tip, ready) in READY {
            if Button::icon(icon, name).tip(tip).small().chosen(points == ready).show(ui).clicked() {
                *points = ready.to_vec();
            }
        }
    });
    let line: Vec<[f32; 2]> = curve_table(points).iter().enumerate().map(|(x, y)| [x as f32, f32::from(*y)]).collect();
    let view = CurveView::new("Curve", 0.0..=255.0, 0.0..=255.0, &line, CURVE).square().points(points).keep_ends();
    let (_, edit) = view.histogram(counts.map_or(&[], |counts| counts)).diagonal().colour(ink).show(ui);
    if let Some(edit) = edit {
        edit.apply(points);
    }
}

/// How often each tone comes, from dark to light, with lines at some of them.
fn graph(ui: &mut Ui, counts: Option<&[u32; 256]>, marks: &[f32]) {
    let at = by_hand::area(ui, vec2(ui.available_width(), GRAPH), Sense::hover(), "How often each tone comes").rect;
    let p = ui.painter();
    p.rect_filled(at, 0.0, BACKGROUND);
    let wide = at.width() / 256.0;
    let most = counts.into_iter().flatten().copied().max().unwrap_or(0).max(1) as f32;
    for (n, count) in counts.into_iter().flatten().enumerate().filter(|(_, count)| **count > 0) {
        // The root lifts what is rare, so that one very common tone does not hide the rest.
        let high = (*count as f32 / most).sqrt() * (at.height() - BORDER);
        let left = at.left() + n as f32 * wide;
        let bar = Rect::from_min_max(pos2(left, at.bottom() - high), pos2(left + wide.max(BORDER), at.bottom()));
        p.rect_filled(bar, 0.0, TEXT_MUTED);
    }
    for mark in marks {
        p.vline(at.left() + mark / 255.0 * at.width(), at.y_range(), Stroke::new(BORDER, TEXT));
    }
}
