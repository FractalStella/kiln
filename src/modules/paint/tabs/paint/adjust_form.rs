//! The settings of one adjustment or filter as rows of controls: for the Filter panel (adjust_panel.rs) and for a
//! correction layer (layer_panel/pages.rs).
use super::adjust::{self, Kind, Params};
use super::adjust_ui::kind_tint;
use super::*;
use crate::theme::BarSlider;
use crate::ui::curve::CurveView;
use crate::ui::gradient;

/// The Levels, Threshold and Curves pictures.
const GRAPH_H: f32 = 96.0;
const CURVE_SIDE: f32 = 220.0;
/// The hues of Colour mixer: which, its letter and its name.
const HUES: [(usize, &str, &str); 6] =
    [(0, "R", "Reds"), (1, "Y", "Yellows"), (2, "G", "Greens"), (3, "C", "Cyans"), (4, "B", "Blues"), (5, "M", "Magentas")];
/// Levels' Auto leaves out this share of the darkest and of the lightest pixels, so a few stray ones do not hold the
/// stretch back.
const AUTO_CLIP: f32 = 0.001;

/// What the settings are for: the picture's histograms (all channels, red, green, blue) and size, and the second and
/// first brush colour.
pub(super) struct Picture {
    pub hist: [[u32; 256]; 4],
    pub size: [f32; 2],
    pub brush: [[u8; 3]; 2],
}

pub(super) fn form(ui: &mut egui::Ui, kind: Kind, p: &mut Params, picture: &Picture) {
    form_by(ui, kind, p, picture, &mut |ui, _, row| row(ui));
}

/// What a row of the form is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Row {
    /// A setting, by a key of its own in this form. Boards and templates are saved with it: the words shown may change,
    /// the key may not.
    Set(&'static str),
    /// Tabs that say which settings the others are (a channel, a tone).
    Tabs,
    /// A picture or button that helps to set the others.
    Help,
}

/// What draws each row of `form_by`, or leaves it out.
pub(super) type Rows<'a> = dyn FnMut(&mut egui::Ui, Row, &mut dyn FnMut(&mut egui::Ui)) + 'a;

/// `form` with each row drawn by `rows`.
pub(super) fn form_by(ui: &mut egui::Ui, kind: Kind, p: &mut Params, picture: &Picture, rows: &mut Rows) {
    let tint = kind_tint(kind);
    let (hist, brush, [w, h]) = (&picture.hist, picture.brush, picture.size);
    let channels = [(0usize, "RGB", "All channels"), (1, "R", "Red"), (2, "G", "Green"), (3, "B", "Blue")];
    match kind {
        Kind::Levels => {
            other(rows, ui, Row::Tabs, |ui| _ = crate::theme::segmented(ui, &mut p.channel, &channels));
            other(rows, ui, Row::Help, |ui| {
                if crate::theme::btn_icon(ui, "sparkle", "Auto")
                    .on_hover_text("Set the black and white points from the picture, so its tones fill the whole range")
                    .clicked()
                    && let Some((lo, hi)) = adjust::auto_levels(&hist[p.channel], AUTO_CLIP)
                {
                    let l = &mut p.levels[p.channel];
                    (l[0], l[1], l[2]) = (lo, 1.0, hi);
                }
            });
            let l = &mut p.levels[p.channel];
            other(rows, ui, Row::Help, |ui| histogram_picture(ui, &hist[p.channel], &[l[0], gamma_point(l), l[2]]));
            let [lo, g, hi, olo, ohi] = l;
            set(rows, ui, ("in_black", "In black"), |ui, name| {
                ui.add(BarSlider::new(lo, 0.0..=254.0, name).icon("filter", tint).in_row());
            });
            set(rows, ui, ("middle", "Middle"), |ui, name| {
                ui.add(BarSlider::new(g, 0.1..=9.99, name).icon("filter", tint).decimals(2).logarithmic().in_row());
            });
            set(rows, ui, ("in_white", "In white"), |ui, name| {
                ui.add(BarSlider::new(hi, 1.0..=255.0, name).icon("filter", tint).in_row());
            });
            set(rows, ui, ("out_black", "Out black"), |ui, name| {
                ui.add(BarSlider::new(olo, 0.0..=255.0, name).icon("light", tint).in_row());
            });
            set(rows, ui, ("out_white", "Out white"), |ui, name| {
                ui.add(BarSlider::new(ohi, 0.0..=255.0, name).icon("light", tint).in_row());
            });
            if *hi <= *lo {
                *hi = *lo + 1.0;
            }
        }
        Kind::Curves => {
            other(rows, ui, Row::Tabs, |ui| _ = crate::theme::segmented(ui, &mut p.channel, &channels));
            other(rows, ui, Row::Help, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (name, icon, tip, points) in adjust::CURVE_PRESETS {
                        if crate::theme::icon_text_button(ui, icon, "", p.curves[p.channel] == points, &format!("{name}: {tip}")).clicked()
                        {
                            p.curves[p.channel] = points.to_vec();
                        }
                    }
                });
            });
            set(rows, ui, ("curve", "Curve"), |ui, _| {
                let pts = &mut p.curves[p.channel];
                let line: Vec<[f32; 2]> = adjust::curve_lut(pts).iter().enumerate().map(|(x, y)| [x as f32, *y as f32]).collect();
                let (_, edit) = CurveView::new(0.0..=255.0, 0.0..=255.0, &line, CURVE_SIDE)
                    .square(CURVE_SIDE)
                    .points(pts)
                    .keep_ends()
                    .histogram(&hist[p.channel])
                    .diagonal()
                    .colour(channel_colour(p.channel))
                    .show(ui);
                if let Some(edit) = edit {
                    crate::ui::curve::apply(pts, edit);
                }
            });
        }
        Kind::HueSat => {
            let tip = "Colorize: every pixel takes the one hue and saturation, keeping how light it is (a tinted picture)";
            set(rows, ui, ("colorize", "Colorize"), |ui, name| {
                if crate::theme::icon_text_button(ui, "paint", name, p.colorize, tip).clicked() {
                    p.colorize = !p.colorize;
                }
            });
            let hue_tip = if p.colorize { "The one hue every colour takes" } else { "Turn every colour round the wheel" };
            for (i, (key, l, icon, tip, lo, hi, suffix)) in [
                ("hue", "Hue", "sparkle", hue_tip, -180.0, 180.0, "°"),
                ("saturation", "Saturation", "fog", "How vivid the colours are", -100.0, 100.0, ""),
                ("brightness", "Brightness", "light", "Lighter or darker", -100.0, 100.0, ""),
                ("contrast", "Contrast", "mask", "Pull light and dark apart", -100.0, 100.0, ""),
            ]
            .into_iter()
            .enumerate()
            {
                set(rows, ui, (key, l), |ui, l| {
                    ui.add(BarSlider::new(&mut p.hsbc[i], lo..=hi, l).icon(icon, tint).suffix(suffix).in_row()).on_hover_text(tip);
                });
            }
        }
        Kind::Balance => {
            other(rows, ui, Row::Tabs, |ui| {
                crate::theme::segmented(
                    ui,
                    &mut p.tone,
                    &[(0usize, "Shadows", "The dark tones"), (1, "Middle", "The middle tones"), (2, "Highlights", "The light tones")],
                );
            });
            let b = &mut p.balance[p.tone];
            set(rows, ui, ("cyan_to_red", "Cyan to red"), |ui, name| {
                ui.add(BarSlider::new(&mut b[0], -100.0..=100.0, name).icon("blend", crate::theme::GROUP_1).in_row());
            });
            set(rows, ui, ("magenta_to_green", "Magenta to green"), |ui, name| {
                ui.add(BarSlider::new(&mut b[1], -100.0..=100.0, name).icon("blend", crate::theme::GROUP_4).in_row());
            });
            set(rows, ui, ("yellow_to_blue", "Yellow to blue"), |ui, name| {
                ui.add(BarSlider::new(&mut b[2], -100.0..=100.0, name).icon("blend", crate::theme::GROUP_6).in_row());
            });
            set(rows, ui, ("preserve_luminosity", "Preserve luminosity"), |ui, name| {
                crate::theme::kit::switch(ui, &mut p.balance_luma, name, "")
                    .on_hover_text("Keep each pixel as light as it was, so only its colour moves");
            });
        }
        Kind::HueMix => {
            other(rows, ui, Row::Tabs, |ui| _ = crate::theme::segmented(ui, &mut p.hue, &HUES));
            let h = &mut p.hues[p.hue.min(HUES.len() - 1)];
            set(rows, ui, ("hue", "Hue"), |ui, name| {
                ui.add(BarSlider::new(&mut h[0], -100.0..=100.0, name).icon("sparkle", tint).in_row())
                    .on_hover_text("Towards the colours beside it");
            });
            set(rows, ui, ("saturation", "Saturation"), |ui, name| {
                ui.add(BarSlider::new(&mut h[1], -100.0..=100.0, name).icon("fog", tint).in_row());
            });
            set(rows, ui, ("lightness", "Lightness"), |ui, name| {
                ui.add(BarSlider::new(&mut h[2], -100.0..=100.0, name).icon("light", tint).in_row());
            });
        }
        Kind::SplitTone => {
            for (n, (key, name)) in [("shadows", "Shadows"), ("lights", "Lights")].into_iter().enumerate() {
                set(rows, ui, (key, name), |ui, name| {
                    ui.horizontal(|ui| {
                        crate::ui::colour::button(ui, &mut p.split[n]);
                        ui.add(BarSlider::new(&mut p.split_amt[n], 0.0..=100.0, name).suffix(" %").in_row());
                    });
                });
            }
        }
        Kind::GradientMap => {
            set(rows, ui, ("gradient", "Gradient"), |ui, _| {
                let view = gradient::Editor { stops: &p.gmap, preview: None, min: 2, ordered: false };
                if let Some(edit) = gradient::editor(ui, egui::Id::unique(("paint_gradient_map", ui.scope_id())), &view) {
                    gradient::apply(&mut p.gmap, edit);
                }
                for s in p.gmap.iter_mut() {
                    s.col[3] = 255;
                }
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, "Brush colours")
                        .on_hover_text("Dark from the second colour, light from the brush colour")
                        .clicked()
                    {
                        p.gmap = gradient::two(brush[0], brush[1]);
                    }
                });
                gradient::preset_row(ui, &mut p.gmap, true);
            });
        }
        Kind::Threshold => {
            other(rows, ui, Row::Help, |ui| histogram_picture(ui, &hist[0], &[p.threshold]));
            set(rows, ui, ("level", "Level"), |ui, name| {
                ui.add(BarSlider::new(&mut p.threshold, 1.0..=255.0, name).icon("mask", tint).in_row());
            });
        }
        Kind::Blur => {
            set(rows, ui, ("radius", "Radius"), |ui, name| {
                ui.add(BarSlider::new(&mut p.blur_px, 0.5..=50.0, name).icon("fog", tint).suffix(" px").decimals(1).in_row());
            });
        }
        Kind::Lens => {
            let l = &mut p.lens;
            set(rows, ui, ("radius", "Radius"), |ui, name| {
                ui.add(BarSlider::new(&mut l.radius, 1.0..=60.0, name).icon("fog", tint).suffix(" px").decimals(1).in_row());
            });
            let mut blades = l.blades.max(2) as f32;
            set(rows, ui, ("blades", "Blades"), |ui, name| {
                ui.add(BarSlider::new(&mut blades, 2.0..=10.0, name).icon("scatter", tint).in_row())
                    .on_hover_text("Corners of the iris; 2 is a round opening");
            });
            l.blades = blades.round() as i32;
            set(rows, ui, ("turn", "Turn"), |ui, name| {
                ui.add(BarSlider::new(&mut l.turn, 0.0..=180.0, name).icon("rotate", tint).suffix("°").in_row());
            });
            set(rows, ui, ("highlights", "Highlights"), |ui, name| {
                ui.add(BarSlider::new(&mut l.boost, 0.0..=100.0, name).icon("sparkle", tint).suffix(" %").in_row())
                    .on_hover_text("Bright spots bloom into the shape of the iris");
            });
        }
        Kind::Motion => {
            set(rows, ui, ("angle", "Angle"), |ui, name| {
                ui.add(BarSlider::new(&mut p.motion[0], 0.0..=180.0, name).icon("rotate", tint).suffix("°").in_row());
            });
            set(rows, ui, ("distance", "Distance"), |ui, name| {
                ui.add(BarSlider::new(&mut p.motion[1], 1.0..=200.0, name).icon("move", tint).suffix(" px").in_row());
            });
        }
        Kind::Radial => {
            use super::blurs::Radial;
            set(rows, ui, ("kind", "Kind"), |ui, _| {
                crate::theme::segmented(
                    ui,
                    &mut p.radial,
                    &[(Radial::Spin, "Spin", "Turn round the centre"), (Radial::Zoom, "Zoom", "Streak away from the centre")],
                );
            });
            let (max, suffix) = if p.radial == Radial::Spin { (90.0, "°") } else { (50.0, " %") };
            p.radial_amt = p.radial_amt.min(max);
            set(rows, ui, ("amount", "Amount"), |ui, name| {
                ui.add(BarSlider::new(&mut p.radial_amt, 0.0..=max, name).icon("move", tint).suffix(suffix).in_row());
            });
        }
        Kind::Sharpen => {
            set(rows, ui, ("radius", "Radius"), |ui, name| {
                ui.add(BarSlider::new(&mut p.blur_px, 0.5..=50.0, name).icon("fog", tint).suffix(" px").decimals(1).in_row());
            });
            set(rows, ui, ("amount", "Amount"), |ui, name| {
                ui.add(BarSlider::new(&mut p.sharp_amt, 0.0..=500.0, name).icon("nib", tint).suffix(" %").in_row());
            });
        }
        Kind::HighPass => {
            set(rows, ui, ("radius", "Radius"), |ui, name| {
                ui.add(BarSlider::new(&mut p.blur_px, 0.5..=50.0, name).icon("curve", tint).suffix(" px").decimals(1).in_row());
            });
        }
        Kind::Pixelate => {
            set(rows, ui, ("size", "Size"), |ui, name| {
                ui.add(BarSlider::new(&mut p.pixel_cell, 2.0..=128.0, name).icon("grid", tint).suffix(" px").logarithmic().in_row());
            });
        }
        Kind::Emboss => {
            set(rows, ui, ("light", "Light"), |ui, name| {
                ui.add(BarSlider::new(&mut p.emboss[0], 0.0..=360.0, name).icon("rotate", tint).suffix("°").in_row());
            });
            set(rows, ui, ("depth", "Depth"), |ui, name| {
                ui.add(BarSlider::new(&mut p.emboss[1], 0.0..=100.0, name).icon("layers", tint).suffix(" %").in_row());
            });
        }
        Kind::Edges => {
            set(rows, ui, ("strength", "Strength"), |ui, name| {
                ui.add(BarSlider::new(&mut p.edge_amt, 0.0..=100.0, name).icon("mask", tint).suffix(" %").in_row());
            });
        }
        Kind::Glow => {
            set(rows, ui, ("radius", "Radius"), |ui, name| {
                ui.add(BarSlider::new(&mut p.glow[0], 1.0..=60.0, name).icon("fog", tint).suffix(" px").decimals(1).in_row());
            });
            set(rows, ui, ("amount", "Amount"), |ui, name| {
                ui.add(BarSlider::new(&mut p.glow[1], 0.0..=200.0, name).icon("sparkle", tint).suffix(" %").in_row());
            });
            set(rows, ui, ("threshold", "Threshold"), |ui, name| {
                ui.add(BarSlider::new(&mut p.glow[2], 0.0..=99.0, name).icon("mask", tint).suffix(" %").in_row())
                    .on_hover_text("Only parts lighter than this glow");
            });
        }
        Kind::Vignette => {
            set(rows, ui, ("amount", "Amount"), |ui, name| {
                ui.add(BarSlider::new(&mut p.vignette[0], -100.0..=100.0, name).icon("fog", tint).suffix(" %").in_row())
                    .on_hover_text("Below zero lightens the corners");
            });
            set(rows, ui, ("reach", "Reach"), |ui, name| {
                ui.add(BarSlider::new(&mut p.vignette[1], 5.0..=100.0, name).icon("fit", tint).suffix(" %").in_row());
            });
        }
        Kind::Chromatic => {
            set(rows, ui, ("amount", "Amount"), |ui, name| {
                ui.add(BarSlider::new(&mut p.fringe, 0.0..=40.0, name).icon("blend", tint).suffix(" px").decimals(1).in_row());
            });
        }
        Kind::Smooth => {
            set(rows, ui, ("patch_size", "Patch size"), |ui, name| {
                ui.add(BarSlider::new(&mut p.smooth_px, 1.0..=20.0, name).icon("brush", tint).suffix(" px").in_row());
            });
        }
        Kind::Despeckle => {
            set(rows, ui, ("speck_size", "Speck size"), |ui, name| {
                ui.add(BarSlider::new(&mut p.speck_px, 1.0..=8.0, name).icon("eraser", tint).suffix(" px").in_row());
            });
        }
        Kind::Rays => {
            set(rows, ui, ("length", "Length"), |ui, name| {
                ui.add(BarSlider::new(&mut p.rays[0], 1.0..=100.0, name).icon("move", tint).suffix(" %").in_row());
            });
            set(rows, ui, ("amount", "Amount"), |ui, name| {
                ui.add(BarSlider::new(&mut p.rays[1], 0.0..=300.0, name).icon("light", tint).suffix(" %").in_row());
            });
            set(rows, ui, ("threshold", "Threshold"), |ui, name| {
                ui.add(BarSlider::new(&mut p.rays[2], 0.0..=99.0, name).icon("mask", tint).suffix(" %").in_row())
                    .on_hover_text("Only parts lighter than this shine");
            });
            set(rows, ui, ("from_left", "From left"), |ui, name| {
                ui.add(BarSlider::new(&mut p.rays_from[0], -50.0..=150.0, name).icon("move", tint).suffix(" %").in_row());
            });
            set(rows, ui, ("from_top", "From top"), |ui, name| {
                ui.add(BarSlider::new(&mut p.rays_from[1], -50.0..=150.0, name).icon("move", tint).suffix(" %").in_row());
            });
        }
        Kind::Stars => {
            set(rows, ui, ("size", "Size"), |ui, name| {
                ui.add(BarSlider::new(&mut p.stars[0], 4.0..=300.0, name).icon("fit", tint).suffix(" px").logarithmic().in_row());
            });
            set(rows, ui, ("points", "Points"), |ui, _| {
                crate::theme::segmented(
                    ui,
                    &mut p.stars[1],
                    &[(4.0, "4", "Four points"), (6.0, "6", "Six points"), (8.0, "8", "Eight points")],
                );
            });
            set(rows, ui, ("turn", "Turn"), |ui, name| {
                ui.add(BarSlider::new(&mut p.stars[2], 0.0..=90.0, name).icon("rotate", tint).suffix("°").in_row());
            });
            set(rows, ui, ("amount", "Amount"), |ui, name| {
                ui.add(BarSlider::new(&mut p.stars[3], 0.0..=300.0, name).icon("sparkle", tint).suffix(" %").in_row());
            });
            set(rows, ui, ("threshold", "Threshold"), |ui, name| {
                ui.add(BarSlider::new(&mut p.stars[4], 0.0..=99.0, name).icon("mask", tint).suffix(" %").in_row())
                    .on_hover_text("Only spots lighter than this shine");
            });
        }
        Kind::Bend => {
            set(rows, ui, ("bend", "Bend"), |ui, name| {
                ui.add(BarSlider::new(&mut p.bend, -100.0..=100.0, name).icon("fit", tint).suffix(" %").in_row())
                    .on_hover_text("Above zero bulges out, below pulls in");
            });
        }
        Kind::Noise => {
            set(rows, ui, ("amount", "Amount"), |ui, name| {
                ui.add(BarSlider::new(&mut p.noise_amt, 0.0..=100.0, name).icon("sparkle", tint).suffix(" %").in_row());
            });
        }
        Kind::Quantize => {
            let mut n = p.quant_cols as f32;
            set(rows, ui, ("colours", "Colours"), |ui, name| {
                ui.add(BarSlider::new(&mut n, 2.0..=256.0, name).icon("paint", tint).logarithmic().in_row());
            });
            p.quant_cols = n.round() as i32;
        }
        Kind::Dither | Kind::Posterize => {
            let mut n = p.steps as f32;
            set(rows, ui, ("levels", "Levels"), |ui, name| {
                ui.add(BarSlider::new(&mut n, 2.0..=16.0, name).icon(kind.icon(), tint).in_row());
            });
            p.steps = n.round() as i32;
        }
        Kind::Halftone => {
            use super::ops::{Dot, ToneInk};
            let h = &mut p.halftone;
            h.colour = brush[1];
            set(rows, ui, ("ink", "Ink"), |ui, _| {
                crate::theme::segmented(
                    ui,
                    &mut h.ink,
                    &[
                        (ToneInk::Tone, "Tone", "Dots in the brush colour on a clear layer"),
                        (ToneInk::Mono, "Black and white", "Black dots on white"),
                        (ToneInk::Rgb, "Colour", "One screen each for red, green and blue"),
                    ],
                );
            });
            set(rows, ui, ("dots", "Dots"), |ui, _| {
                crate::theme::segmented(
                    ui,
                    &mut h.dot,
                    &[
                        (Dot::Round, "Round", "Round dots"),
                        (Dot::Square, "Square", "Square dots"),
                        (Dot::Diamond, "Diamond", "Diamond dots"),
                        (Dot::Line, "Lines", "Parallel lines that thicken with the tone"),
                    ],
                );
            });
            set(rows, ui, ("cell_size", "Cell size"), |ui, name| {
                ui.add(BarSlider::new(&mut h.cell, 3.0..=64.0, name).icon("grid", tint).suffix(" px").decimals(1).in_row())
                    .on_hover_text("Distance between dots: smaller makes a finer screen");
            });
            set(rows, ui, ("angle", "Angle"), |ui, name| {
                ui.add(BarSlider::new(&mut h.angle, 0.0..=180.0, name).icon("rotate", tint).suffix("°").in_row());
            });
            set(rows, ui, ("tone_from", "Tone from"), |ui, _| {
                crate::theme::segmented(
                    ui,
                    &mut h.flat,
                    &[
                        (false, "From picture", "Darker parts get bigger dots"),
                        (true, "Even tone", "Fill with one screentone at this density"),
                    ],
                );
            });
            if h.flat {
                set(rows, ui, ("density", "Density"), |ui, name| {
                    ui.add(BarSlider::new(&mut h.density, 0.0..=100.0, name).icon("scatter", tint).suffix(" %").in_row());
                });
            }
        }
        Kind::Offset => {
            let mut xy = p.off_xy.map(|v| v as f32);
            set(rows, ui, ("x", "X"), |ui, name| {
                ui.add(BarSlider::new(&mut xy[0], -w..=w, name).icon("move", tint).suffix(" px").in_row());
            });
            set(rows, ui, ("y", "Y"), |ui, name| {
                ui.add(BarSlider::new(&mut xy[1], -h..=h, name).icon("move", tint).suffix(" px").in_row());
            });
            p.off_xy = xy.map(|v| v.round() as i32);
            other(rows, ui, Row::Help, |ui| {
                if crate::theme::btn(ui, "Half").on_hover_text("Slide by half the picture, so its edges meet in the middle").clicked() {
                    p.off_xy = [w as i32 / 2, h as i32 / 2];
                }
            });
        }
        Kind::Seamless => {
            set(rows, ui, ("blend", "Blend"), |ui, name| {
                ui.add(BarSlider::new(&mut p.seam_blend, 0.02..=0.5, name).icon("patterns", tint).decimals(2).in_row());
            });
        }
        Kind::Invert => {
            ui.label(egui::RichText::new("Nothing to set").color(crate::theme::TEXT_MUTED));
        }
    }
}

/// A setting, by its key and with its name, which `add` is given.
fn set(rows: &mut Rows, ui: &mut egui::Ui, (key, name): (&'static str, &str), add: impl FnOnce(&mut egui::Ui, &str)) {
    other(rows, ui, Row::Set(key), |ui| add(ui, name));
}

fn other(rows: &mut Rows, ui: &mut egui::Ui, row: Row, add: impl FnOnce(&mut egui::Ui)) {
    let mut add = Some(add);
    rows(ui, row, &mut |ui| {
        if let Some(add) = add.take() {
            add(ui);
        }
    });
}

fn channel_colour(c: usize) -> Color32 {
    [crate::theme::TEXT, crate::theme::GROUP_1, crate::theme::GROUP_4, crate::theme::GROUP_6][c.min(3)]
}

/// Where Levels' middle grey sits between black and white, on the 0 to 255 scale.
fn gamma_point(l: &[f32; 5]) -> f32 {
    l[0] + (l[2] - l[0]) * 0.5f32.powf(l[1].clamp(0.1, 9.99))
}

fn histogram_picture(ui: &mut egui::Ui, hist: &[u32; 256], marks: &[f32]) {
    let rect = ui.allocate_exact_size(vec2(ui.available_width(), GRAPH_H), Sense::hover()).0;
    crate::wallpaper::solid(ui, rect, crate::wallpaper::Solid::Preview);
    let p = ui.painter();
    p.rect_filled(rect, 0.0, crate::theme::BACKGROUND);
    let top = hist.iter().copied().max().unwrap_or(0).max(1) as f32;
    let bar = rect.width() / 256.0;
    for (i, &n) in hist.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let h = (n as f32 / top).sqrt() * (rect.height() - 2.0);
        let x = rect.left() + i as f32 * bar;
        p.rect_filled(
            ERect::from_min_max(pos2(x, rect.bottom() - h), pos2(x + bar.max(1.0), rect.bottom())),
            0.0,
            crate::theme::TEXT_MUTED,
        );
    }
    for &m in marks {
        let x = rect.left() + m / 255.0 * rect.width();
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], EStroke::new(1.0, crate::theme::TEXT));
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/adjust_form/tests.rs"]
mod tests;
