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
/// The hues of Colour by hue: which, its letter and its name.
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
    let tint = kind_tint(kind);
    let (hist, brush, [w, h]) = (&picture.hist, picture.brush, picture.size);
    let channels = [(0usize, "RGB", "All channels"), (1, "R", "Red"), (2, "G", "Green"), (3, "B", "Blue")];
    match kind {
        Kind::Levels => {
            ui.horizontal(|ui| {
                crate::theme::segmented(ui, &mut p.channel, &channels);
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
            histogram_picture(ui, &hist[p.channel], &[l[0], gamma_point(l), l[2]]);
            let [lo, g, hi, olo, ohi] = l;
            ui.add(BarSlider::new(lo, 0.0..=254.0, "In black").icon("filter", tint).in_row());
            ui.add(BarSlider::new(g, 0.1..=9.99, "Middle").icon("filter", tint).decimals(2).logarithmic().in_row());
            ui.add(BarSlider::new(hi, 1.0..=255.0, "In white").icon("filter", tint).in_row());
            ui.add(BarSlider::new(olo, 0.0..=255.0, "Out black").icon("light", tint).in_row());
            ui.add(BarSlider::new(ohi, 0.0..=255.0, "Out white").icon("light", tint).in_row());
            if *hi <= *lo {
                *hi = *lo + 1.0;
            }
        }
        Kind::Curves => {
            crate::theme::segmented(ui, &mut p.channel, &channels);
            ui.horizontal_wrapped(|ui| {
                for (name, icon, tip, points) in adjust::CURVE_PRESETS {
                    if crate::theme::icon_text_button(ui, icon, "", p.curves[p.channel] == points, &format!("{name}: {tip}")).clicked() {
                        p.curves[p.channel] = points.to_vec();
                    }
                }
            });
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
        }
        Kind::HueSat => {
            let tip = "Colorize: every pixel takes the one hue and saturation, keeping how light it is (a tinted picture)";
            if crate::theme::icon_text_button(ui, "paint", "Colorize", p.colorize, tip).clicked() {
                p.colorize = !p.colorize;
            }
            let hue_tip = if p.colorize { "The one hue every colour takes" } else { "Turn every colour round the wheel" };
            for (i, (l, icon, tip, lo, hi, suffix)) in [
                ("Hue", "sparkle", hue_tip, -180.0, 180.0, "°"),
                ("Saturation", "fog", "How vivid the colours are", -100.0, 100.0, ""),
                ("Brightness", "light", "Lighter or darker", -100.0, 100.0, ""),
                ("Contrast", "mask", "Pull light and dark apart", -100.0, 100.0, ""),
            ]
            .into_iter()
            .enumerate()
            {
                ui.add(BarSlider::new(&mut p.hsbc[i], lo..=hi, l).icon(icon, tint).suffix(suffix).in_row()).on_hover_text(tip);
            }
        }
        Kind::Balance => {
            crate::theme::segmented(
                ui,
                &mut p.tone,
                &[(0usize, "Shadows", "The dark tones"), (1, "Middle", "The middle tones"), (2, "Highlights", "The light tones")],
            );
            let b = &mut p.balance[p.tone];
            ui.add(BarSlider::new(&mut b[0], -100.0..=100.0, "Cyan to red").icon("blend", crate::theme::GROUP_1).in_row());
            ui.add(BarSlider::new(&mut b[1], -100.0..=100.0, "Magenta to green").icon("blend", crate::theme::GROUP_4).in_row());
            ui.add(BarSlider::new(&mut b[2], -100.0..=100.0, "Yellow to blue").icon("blend", crate::theme::GROUP_6).in_row());
            crate::theme::kit::switch(ui, &mut p.balance_luma, "Preserve luminosity", "")
                .on_hover_text("Keep each pixel as light as it was, so only its colour moves");
        }
        Kind::HueMix => {
            crate::theme::segmented(ui, &mut p.hue, &HUES);
            let h = &mut p.hues[p.hue.min(HUES.len() - 1)];
            ui.add(BarSlider::new(&mut h[0], -100.0..=100.0, "Hue").icon("sparkle", tint).in_row())
                .on_hover_text("Towards the colours beside it");
            ui.add(BarSlider::new(&mut h[1], -100.0..=100.0, "Saturation").icon("fog", tint).in_row());
            ui.add(BarSlider::new(&mut h[2], -100.0..=100.0, "Lightness").icon("light", tint).in_row());
        }
        Kind::SplitTone => {
            for (n, name) in ["Shadows", "Lights"].into_iter().enumerate() {
                ui.horizontal(|ui| {
                    crate::ui::colour::button(ui, &mut p.split[n]);
                    ui.add(BarSlider::new(&mut p.split_amt[n], 0.0..=100.0, name).suffix(" %").in_row());
                });
            }
        }
        Kind::GradientMap => {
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
        }
        Kind::Threshold => {
            histogram_picture(ui, &hist[0], &[p.threshold]);
            ui.add(BarSlider::new(&mut p.threshold, 1.0..=255.0, "Level").icon("mask", tint).in_row());
        }
        Kind::Blur => {
            ui.add(BarSlider::new(&mut p.blur_px, 0.5..=50.0, "Radius").icon("fog", tint).suffix(" px").decimals(1).in_row());
        }
        Kind::Lens => {
            let l = &mut p.lens;
            ui.add(BarSlider::new(&mut l.radius, 1.0..=60.0, "Radius").icon("fog", tint).suffix(" px").decimals(1).in_row());
            let mut blades = l.blades.max(2) as f32;
            ui.add(BarSlider::new(&mut blades, 2.0..=10.0, "Blades").icon("scatter", tint).in_row())
                .on_hover_text("Corners of the iris; 2 is a round opening");
            l.blades = blades.round() as i32;
            ui.add(BarSlider::new(&mut l.turn, 0.0..=180.0, "Turn").icon("rotate", tint).suffix("°").in_row());
            ui.add(BarSlider::new(&mut l.boost, 0.0..=100.0, "Highlights").icon("sparkle", tint).suffix(" %").in_row())
                .on_hover_text("Bright spots bloom into the shape of the iris");
        }
        Kind::Motion => {
            ui.add(BarSlider::new(&mut p.motion[0], 0.0..=180.0, "Angle").icon("rotate", tint).suffix("°").in_row());
            ui.add(BarSlider::new(&mut p.motion[1], 1.0..=200.0, "Distance").icon("move", tint).suffix(" px").in_row());
        }
        Kind::Radial => {
            use super::blurs::Radial;
            crate::theme::segmented(
                ui,
                &mut p.radial,
                &[(Radial::Spin, "Spin", "Turn round the centre"), (Radial::Zoom, "Zoom", "Streak away from the centre")],
            );
            let (max, suffix) = if p.radial == Radial::Spin { (90.0, "°") } else { (50.0, " %") };
            p.radial_amt = p.radial_amt.min(max);
            ui.add(BarSlider::new(&mut p.radial_amt, 0.0..=max, "Amount").icon("move", tint).suffix(suffix).in_row());
        }
        Kind::Sharpen => {
            ui.add(BarSlider::new(&mut p.blur_px, 0.5..=50.0, "Radius").icon("fog", tint).suffix(" px").decimals(1).in_row());
            ui.add(BarSlider::new(&mut p.sharp_amt, 0.0..=500.0, "Amount").icon("nib", tint).suffix(" %").in_row());
        }
        Kind::HighPass => {
            ui.add(BarSlider::new(&mut p.blur_px, 0.5..=50.0, "Radius").icon("curve", tint).suffix(" px").decimals(1).in_row());
        }
        Kind::Pixelate => {
            ui.add(BarSlider::new(&mut p.pixel_cell, 2.0..=128.0, "Size").icon("grid", tint).suffix(" px").logarithmic().in_row());
        }
        Kind::Emboss => {
            ui.add(BarSlider::new(&mut p.emboss[0], 0.0..=360.0, "Light").icon("rotate", tint).suffix("°").in_row());
            ui.add(BarSlider::new(&mut p.emboss[1], 0.0..=100.0, "Depth").icon("layers", tint).suffix(" %").in_row());
        }
        Kind::Edges => {
            ui.add(BarSlider::new(&mut p.edge_amt, 0.0..=100.0, "Strength").icon("mask", tint).suffix(" %").in_row());
        }
        Kind::Glow => {
            ui.add(BarSlider::new(&mut p.glow[0], 1.0..=60.0, "Radius").icon("fog", tint).suffix(" px").decimals(1).in_row());
            ui.add(BarSlider::new(&mut p.glow[1], 0.0..=200.0, "Amount").icon("sparkle", tint).suffix(" %").in_row());
            ui.add(BarSlider::new(&mut p.glow[2], 0.0..=99.0, "Threshold").icon("mask", tint).suffix(" %").in_row())
                .on_hover_text("Only parts lighter than this glow");
        }
        Kind::Vignette => {
            ui.add(BarSlider::new(&mut p.vignette[0], -100.0..=100.0, "Amount").icon("fog", tint).suffix(" %").in_row())
                .on_hover_text("Below zero lightens the corners");
            ui.add(BarSlider::new(&mut p.vignette[1], 5.0..=100.0, "Reach").icon("fit", tint).suffix(" %").in_row());
        }
        Kind::Chromatic => {
            ui.add(BarSlider::new(&mut p.fringe, 0.0..=40.0, "Amount").icon("blend", tint).suffix(" px").decimals(1).in_row());
        }
        Kind::Smooth => {
            ui.add(BarSlider::new(&mut p.smooth_px, 1.0..=20.0, "Patch size").icon("brush", tint).suffix(" px").in_row());
        }
        Kind::Despeckle => {
            ui.add(BarSlider::new(&mut p.speck_px, 1.0..=8.0, "Speck size").icon("eraser", tint).suffix(" px").in_row());
        }
        Kind::Rays => {
            ui.add(BarSlider::new(&mut p.rays[0], 1.0..=100.0, "Length").icon("move", tint).suffix(" %").in_row());
            ui.add(BarSlider::new(&mut p.rays[1], 0.0..=300.0, "Amount").icon("light", tint).suffix(" %").in_row());
            ui.add(BarSlider::new(&mut p.rays[2], 0.0..=99.0, "Threshold").icon("mask", tint).suffix(" %").in_row())
                .on_hover_text("Only parts lighter than this shine");
            ui.add(BarSlider::new(&mut p.rays_from[0], -50.0..=150.0, "From left").icon("move", tint).suffix(" %").in_row());
            ui.add(BarSlider::new(&mut p.rays_from[1], -50.0..=150.0, "From top").icon("move", tint).suffix(" %").in_row());
        }
        Kind::Stars => {
            ui.add(BarSlider::new(&mut p.stars[0], 4.0..=300.0, "Size").icon("fit", tint).suffix(" px").logarithmic().in_row());
            crate::theme::segmented(
                ui,
                &mut p.stars[1],
                &[(4.0, "4", "Four points"), (6.0, "6", "Six points"), (8.0, "8", "Eight points")],
            );
            ui.add(BarSlider::new(&mut p.stars[2], 0.0..=90.0, "Turn").icon("rotate", tint).suffix("°").in_row());
            ui.add(BarSlider::new(&mut p.stars[3], 0.0..=300.0, "Amount").icon("sparkle", tint).suffix(" %").in_row());
            ui.add(BarSlider::new(&mut p.stars[4], 0.0..=99.0, "Threshold").icon("mask", tint).suffix(" %").in_row())
                .on_hover_text("Only spots lighter than this shine");
        }
        Kind::Bend => {
            ui.add(BarSlider::new(&mut p.bend, -100.0..=100.0, "Bend").icon("fit", tint).suffix(" %").in_row())
                .on_hover_text("Above zero bulges out, below pulls in");
        }
        Kind::Noise => {
            ui.add(BarSlider::new(&mut p.noise_amt, 0.0..=100.0, "Amount").icon("sparkle", tint).suffix(" %").in_row());
        }
        Kind::Quantize => {
            let mut n = p.quant_cols as f32;
            ui.add(BarSlider::new(&mut n, 2.0..=256.0, "Colours").icon("paint", tint).logarithmic().in_row());
            p.quant_cols = n.round() as i32;
        }
        Kind::Dither | Kind::Posterize => {
            let mut n = p.steps as f32;
            ui.add(BarSlider::new(&mut n, 2.0..=16.0, "Levels").icon(kind.icon(), tint).in_row());
            p.steps = n.round() as i32;
        }
        Kind::Halftone => {
            use super::ops::{Dot, ToneInk};
            let h = &mut p.halftone;
            h.colour = brush[1];
            crate::theme::segmented(
                ui,
                &mut h.ink,
                &[
                    (ToneInk::Tone, "Tone", "Dots in the brush colour on a clear layer"),
                    (ToneInk::Mono, "Black and white", "Black dots on white"),
                    (ToneInk::Rgb, "Colour", "One screen each for red, green and blue"),
                ],
            );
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
            ui.add(BarSlider::new(&mut h.cell, 3.0..=64.0, "Cell size").icon("grid", tint).suffix(" px").decimals(1).in_row())
                .on_hover_text("Distance between dots: smaller makes a finer screen");
            ui.add(BarSlider::new(&mut h.angle, 0.0..=180.0, "Angle").icon("rotate", tint).suffix("°").in_row());
            crate::theme::segmented(
                ui,
                &mut h.flat,
                &[(false, "From picture", "Darker parts get bigger dots"), (true, "Even tone", "Fill with one screentone at this density")],
            );
            if h.flat {
                ui.add(BarSlider::new(&mut h.density, 0.0..=100.0, "Density").icon("scatter", tint).suffix(" %").in_row());
            }
        }
        Kind::Offset => {
            let mut xy = p.off_xy.map(|v| v as f32);
            ui.add(BarSlider::new(&mut xy[0], -w..=w, "X").icon("move", tint).suffix(" px").in_row());
            ui.add(BarSlider::new(&mut xy[1], -h..=h, "Y").icon("move", tint).suffix(" px").in_row());
            p.off_xy = xy.map(|v| v.round() as i32);
            if crate::theme::btn(ui, "Half").on_hover_text("Slide by half the picture, so its edges meet in the middle").clicked() {
                p.off_xy = [w as i32 / 2, h as i32 / 2];
            }
        }
        Kind::Seamless => {
            ui.add(BarSlider::new(&mut p.seam_blend, 0.02..=0.5, "Blend").icon("patterns", tint).decimals(2).in_row());
        }
        Kind::Invert => {
            ui.label(egui::RichText::new("Nothing to set").color(crate::theme::TEXT_MUTED));
        }
    }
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
