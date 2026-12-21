//! Paint's gradient colours: the presets (colour to colour, colour to invisible, invisible to colour), how two ends
//! mix without a grey fringe, and the preview strip in the gradient drop-down (QA-0036).

use eframe::egui::{self, Color32, Mesh, Stroke, StrokeKind, pos2, vec2};
use serde::{Deserialize, Serialize};

/// What the two ends of a gradient are. The default lays the two colours over the drawing, opaque.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum Fade {
    /// Brush colour to second colour.
    #[default]
    Colours,
    /// Brush colour to invisible: the drawing shows through at the far end.
    ToClear,
    /// Invisible to brush colour: the drawing shows through at the near end.
    FromClear,
}

/// The presets with their icon, button label and one-line tip (`theme::segmented_icons`).
pub const PRESETS: [(Fade, &str, &str, &str); 3] = [
    (Fade::Colours, "blend", "Colours", "Brush colour to second colour"),
    (Fade::ToClear, "right", "To clear", "Brush colour fading to clear"),
    (Fade::FromClear, "left", "From clear", "Clear fading to brush colour"),
];

/// How a gradient spreads from where the drag starts.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum Shape {
    #[default]
    Linear,
    /// Rings round the start; the drag length is the radius.
    Radial,
    /// Linear, mirrored on both sides of the start.
    Reflected,
    /// Square rings round the start, turned to the drag.
    Diamond,
    /// A sweep round the start, beginning along the drag.
    Angle,
}

/// Icon-only choices in the tool bar, named by their tips (`theme::segmented_icons`).
pub const SHAPES: [(Shape, &str, &str, &str); 5] = [
    (Shape::Linear, "measure", "", "Linear: straight from the start to the end of the drag"),
    (Shape::Radial, "radial", "", "Radial: rings round the start"),
    (Shape::Reflected, "mirror", "", "Reflected: mirrored on both sides of the start"),
    (Shape::Diamond, "poly", "", "Diamond: square rings round the start"),
    (Shape::Angle, "rotate", "", "Angle: a sweep round the start"),
];

/// One colour of a multi-stop gradient: where it sits (0 to 1) and its straight RGBA colour.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub struct Stop {
    pub at: f32,
    pub col: [u8; 4],
}

/// Where a pixel `p` (from the start of the drag) sits on the gradient, 0 to 1, for a drag `d`.
pub fn param(shape: Shape, d: (f32, f32), p: (f32, f32)) -> f32 {
    let l2 = (d.0 * d.0 + d.1 * d.1).max(1.0);
    let l = l2.sqrt();
    let along = (p.0 * d.0 + p.1 * d.1) / l2;
    let t = match shape {
        Shape::Linear => along,
        Shape::Radial => (p.0 * p.0 + p.1 * p.1).sqrt() / l,
        Shape::Reflected => along.abs(),
        Shape::Diamond => {
            let (u, v) = ((p.0 * d.0 + p.1 * d.1) / l, (p.0 * d.1 - p.1 * d.0) / l);
            (u.abs() + v.abs()) / l
        }
        Shape::Angle => {
            let turn = p.1.atan2(p.0) - d.1.atan2(d.0);
            turn.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU
        }
    };
    t.clamp(0.0, 1.0)
}

/// The stops sorted by position, positions clamped to 0 to 1. Fewer than two stops give the two-colour pair.
pub fn tidy(stops: &[Stop], fallback: ([u8; 4], [u8; 4])) -> Vec<Stop> {
    let mut v: Vec<Stop> = stops.iter().map(|s| Stop { at: s.at.clamp(0.0, 1.0), col: s.col }).collect();
    if v.len() < 2 {
        return vec![Stop { at: 0.0, col: fallback.0 }, Stop { at: 1.0, col: fallback.1 }];
    }
    v.sort_by(|a, b| a.at.total_cmp(&b.at));
    v
}

/// The two stops either side of `t` (sorted stops) and how far between them `t` is. Before the first or after the
/// last stop the end colour holds.
pub fn segment(stops: &[Stop], t: f32) -> ([u8; 4], [u8; 4], f32) {
    let first = stops[0];
    let last = stops[stops.len() - 1];
    if t <= first.at {
        return (first.col, first.col, 0.0);
    }
    if t >= last.at {
        return (last.col, last.col, 0.0);
    }
    for w in stops.windows(2) {
        if t <= w[1].at {
            let span = (w[1].at - w[0].at).max(1e-6);
            return (w[0].col, w[1].col, ((t - w[0].at) / span).clamp(0.0, 1.0));
        }
    }
    (last.col, last.col, 0.0)
}

/// The colour of sorted stops at `t`.
pub fn sample(stops: &[Stop], t: f32) -> [u8; 4] {
    let (a, b, k) = segment(stops, t);
    mix(a, b, k)
}

/// A plain two-colour ramp of opaque colours, dark end first.
pub fn two(a: [u8; 3], b: [u8; 3]) -> Vec<Stop> {
    vec![Stop { at: 0.0, col: [a[0], a[1], a[2], 255] }, Stop { at: 1.0, col: [b[0], b[1], b[2], 255] }]
}

/// The built-in multi-stop presets, by name.
pub fn presets() -> Vec<(&'static str, Vec<Stop>)> {
    let ramp = |cols: &[[u8; 3]]| -> Vec<Stop> {
        let n = (cols.len() - 1).max(1) as f32;
        cols.iter().enumerate().map(|(i, c)| Stop { at: i as f32 / n, col: [c[0], c[1], c[2], 255] }).collect()
    };
    vec![
        ("Sunset", ramp(&[[38, 20, 84], [190, 50, 110], [255, 140, 50], [255, 225, 130]])),
        ("Rainbow", ramp(&[[230, 40, 40], [250, 200, 40], [60, 200, 80], [50, 130, 240], [150, 60, 220]])),
        ("Fire", ramp(&[[10, 0, 0], [160, 20, 0], [255, 120, 0], [255, 230, 120], [255, 255, 255]])),
        ("Ice", ramp(&[[10, 30, 80], [40, 120, 200], [150, 220, 250], [255, 255, 255]])),
        ("Chrome", ramp(&[[40, 44, 52], [220, 226, 236], [90, 96, 108], [250, 252, 255], [120, 126, 138]])),
        ("Forest", ramp(&[[8, 40, 24], [30, 110, 50], [140, 190, 70], [235, 240, 150]])),
        ("Mono", ramp(&[[0, 0, 0], [255, 255, 255]])),
    ]
}

/// Height of the preview strip, and the size of one checker square in it.
const STRIP_H: f32 = 28.0;
const CHECK: f32 = 7.0;
const STRIP_ROUND: f32 = 4.0;

/// The two end colours (straight RGBA) the mode gives. An invisible end keeps the other end's RGB, so nothing
/// between the two shifts in colour.
pub fn ends(mode: Fade, a: [u8; 4], o: [u8; 4]) -> ([u8; 4], [u8; 4]) {
    match mode {
        Fade::Colours => (a, o),
        Fade::ToClear => (a, [a[0], a[1], a[2], 0]),
        Fade::FromClear => ([a[0], a[1], a[2], 0], a),
    }
}

/// A point `t` of the way from `a` to `b`, mixed in premultiplied alpha so a clear end adds no grey.
pub fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    mix_noisy(a, b, t, 0.0)
}

/// Sorted stops sampled once into a table, so a drag over a big canvas looks a colour up instead of mixing
/// per pixel (the mix was most of the cost of a gradient drag). The values stay unrounded so the dither noise of
/// `mix_noisy` still applies per pixel.
pub struct Ramp {
    lut: Vec<[f32; 4]>,
}

const RAMP_STEPS: usize = 4096;

impl Ramp {
    pub fn new(stops: &[Stop]) -> Self {
        let pre = |c: [u8; 4]| [c[0] as f32 * c[3] as f32, c[1] as f32 * c[3] as f32, c[2] as f32 * c[3] as f32, c[3] as f32];
        let lut = (0..=RAMP_STEPS)
            .map(|i| {
                let (a, b, k) = segment(stops, i as f32 / RAMP_STEPS as f32);
                let (pa, pb) = (pre(a), pre(b));
                let m: [f32; 4] = std::array::from_fn(|j| pa[j] + (pb[j] - pa[j]) * k);
                if m[3] <= 0.0 { [0.0; 4] } else { [m[0] / m[3], m[1] / m[3], m[2] / m[3], m[3]] }
            })
            .collect();
        Self { lut }
    }

    /// The colour at `t` (0 to 1) with `noise` (-0.5 to 0.5), as `mix_noisy` gives it.
    #[inline]
    pub fn at(&self, t: f32, noise: f32) -> [u8; 4] {
        let v = self.lut[(t * RAMP_STEPS as f32 + 0.5) as usize];
        if v[3] <= 0.0 {
            return [0; 4];
        }
        let q = |v: f32| if v.fract() == 0.0 { v } else { (v + noise).round() };
        let alpha = q(v[3]).clamp(0.0, 255.0) as u8;
        if alpha == 0 {
            return [0; 4];
        }
        [q(v[0]).clamp(0.0, 255.0) as u8, q(v[1]).clamp(0.0, 255.0) as u8, q(v[2]).clamp(0.0, 255.0) as u8, alpha]
    }
}

/// `mix` with `noise` (from -0.5 to 0.5) added to each channel before it is rounded: a fine dither that hides the
/// bands of a long, gentle ramp.
pub fn mix_noisy(a: [u8; 4], b: [u8; 4], t: f32, noise: f32) -> [u8; 4] {
    let pre = |c: [u8; 4]| [c[0] as f32 * c[3] as f32, c[1] as f32 * c[3] as f32, c[2] as f32 * c[3] as f32, c[3] as f32];
    let (pa, pb) = (pre(a), pre(b));
    let m: [f32; 4] = std::array::from_fn(|k| pa[k] + (pb[k] - pa[k]) * t);
    if m[3] <= 0.0 {
        return [0; 4];
    }
    // The ends stay exact: noise only goes where the ramp has values between two steps.
    let q = |v: f32| if v.fract() == 0.0 { v } else { (v + noise).round() };
    [
        q(m[0] / m[3]).clamp(0.0, 255.0) as u8,
        q(m[1] / m[3]).clamp(0.0, 255.0) as u8,
        q(m[2] / m[3]).clamp(0.0, 255.0) as u8,
        q(m[3]).clamp(0.0, 255.0) as u8,
    ]
}

/// The preset buttons and, under them, the strip showing the gradient over a checkerboard.
/// `a` and `o` are the two colours as the tools paint them (a transparent one has alpha 0).
pub fn panel(ui: &mut egui::Ui, mode: &mut Fade, a: [u8; 4], o: [u8; 4]) {
    crate::theme::segmented_icons(ui, mode, &PRESETS);
    let (start, end) = ends(*mode, a, o);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), STRIP_H), egui::Sense::hover());
    let p = ui.painter_at(rect);
    crate::ui::canvas2d::checker_with(&p, rect, CHECK, crate::theme::TEXT_MUTED, crate::theme::CONTROL);
    // A mesh blends premultiplied colours, which is what mix does.
    let to_c = |c: [u8; 4]| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
    let mut m = Mesh::default();
    let (l, r) = (to_c(start), to_c(end));
    let uv = egui::epaint::WHITE_UV;
    for (x, y, c) in
        [(rect.left(), rect.top(), l), (rect.right(), rect.top(), r), (rect.right(), rect.bottom(), r), (rect.left(), rect.bottom(), l)]
    {
        m.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv, color: c });
    }
    m.indices.extend([0, 1, 2, 0, 2, 3]);
    p.add(egui::Shape::mesh(m));
    p.rect_stroke(rect, STRIP_ROUND, Stroke::new(1.0, crate::theme::SEPARATOR), StrokeKind::Inside);
}

const HANDLE_W: f32 = 10.0;
const HANDLE_H: f32 = 12.0;

/// The preset swatches: each a small strip of its colours; a click gives the stops.
pub fn preset_row(ui: &mut egui::Ui, stops: &mut Vec<Stop>) {
    ui.horizontal_wrapped(|ui| {
        for (name, set) in presets() {
            let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(34.0, 18.0), egui::Sense::click(), name);
            let p = ui.painter_at(rect);
            strip(&p, rect, &set);
            let edge = if resp.hovered() { crate::theme::TEXT } else { crate::theme::SEPARATOR };
            p.rect_stroke(rect, 3.0, Stroke::new(1.0, edge), StrokeKind::Inside);
            if resp.on_hover_text(name).clicked() {
                *stops = set;
            }
        }
    });
}

/// Paints sorted stops across `rect` over a checkerboard.
pub fn strip(p: &egui::Painter, rect: egui::Rect, stops: &[Stop]) {
    crate::ui::canvas2d::checker_with(p, rect, CHECK, crate::theme::TEXT_MUTED, crate::theme::CONTROL);
    let sorted = tidy(stops, ([0; 4], [0; 4]));
    let n = (rect.width() / 2.0).max(2.0) as usize;
    let uv = egui::epaint::WHITE_UV;
    let mut m = Mesh::default();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let c = sample(&sorted, t);
        let col = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
        let x = rect.left() + rect.width() * t;
        m.vertices.push(egui::epaint::Vertex { pos: pos2(x, rect.top()), uv, color: col });
        m.vertices.push(egui::epaint::Vertex { pos: pos2(x, rect.bottom()), uv, color: col });
        if i > 0 {
            let k = (i * 2) as u32;
            m.indices.extend([k - 2, k - 1, k, k - 1, k, k + 1]);
        }
    }
    p.add(egui::Shape::mesh(m));
}

/// The multi-stop editor: the strip with a handle under each stop. Click the strip to add a stop, drag a handle
/// to move it, pick the colour of the chosen stop, delete it with the bin (two stops stay).
pub fn editor(ui: &mut egui::Ui, stops: &mut Vec<Stop>, id: egui::Id) {
    let sel_id = id.with("stop");
    let mut sel: usize = ui.data(|d| d.get_temp(sel_id)).unwrap_or(0);
    sel = sel.min(stops.len().saturating_sub(1));
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, STRIP_H + HANDLE_H), egui::Sense::click_and_drag());
    let bar = egui::Rect::from_min_size(rect.min + vec2(HANDLE_W / 2.0, 0.0), vec2(w - HANDLE_W, STRIP_H));
    let p = ui.painter_at(rect);
    strip(&p, bar, stops);
    p.rect_stroke(bar, STRIP_ROUND, Stroke::new(1.0, crate::theme::SEPARATOR), StrokeKind::Inside);
    let to_x = |at: f32| bar.left() + bar.width() * at;
    let to_at = |x: f32| ((x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0);
    // Only a drag that starts on a handle moves a stop.
    let grab_id = id.with("grab");
    let mut grabbed: bool = ui.data(|d| d.get_temp(grab_id)).unwrap_or(false);
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.drag_started() || resp.clicked() {
            let near = stops.iter().position(|s| (to_x(s.at) - pos.x).abs() <= HANDLE_W && pos.y > bar.bottom() - 4.0);
            if resp.drag_started() {
                grabbed = near.is_some();
                ui.data_mut(|d| d.insert_temp(grab_id, grabbed));
            }
            match near {
                Some(i) => sel = i,
                None if resp.clicked() && bar.expand(2.0).contains(pos) => {
                    let sorted = tidy(stops, ([0; 4], [0; 4]));
                    let at = to_at(pos.x);
                    stops.push(Stop { at, col: sample(&sorted, at) });
                    sel = stops.len() - 1;
                }
                None => {}
            }
        }
        if resp.dragged() && grabbed && sel < stops.len() {
            stops[sel].at = to_at(pos.x);
        }
    }
    for (i, s) in stops.iter().enumerate() {
        let c = pos2(to_x(s.at), bar.bottom() + HANDLE_H / 2.0);
        let r = egui::Rect::from_center_size(c, vec2(HANDLE_W, HANDLE_H));
        p.rect_filled(r, 2.0, Color32::from_rgb(s.col[0], s.col[1], s.col[2]));
        let edge = if i == sel { crate::theme::TEXT } else { crate::theme::SEPARATOR };
        p.rect_stroke(r, 2.0, Stroke::new(if i == sel { 2.0 } else { 1.0 }, edge), StrokeKind::Inside);
    }
    ui.horizontal(|ui| {
        if let Some(s) = stops.get_mut(sel) {
            crate::theme::kit::color_edit_button_srgba_unmultiplied(ui, &mut s.col);
            let mut pct = s.at * 100.0;
            if ui.add(crate::theme::drag_value(&mut pct).range(0.0..=100.0).suffix(" %")).changed() {
                s.at = (pct / 100.0).clamp(0.0, 1.0);
            }
        }
        let can = stops.len() > 2;
        if crate::theme::icon_btn_tinted(ui, can, "delete", crate::theme::DANGER, "Delete this stop").clicked() && can {
            stops.remove(sel);
            sel = sel.saturating_sub(1);
        }
        if crate::theme::icon_btn_tinted(ui, true, "switch", crate::theme::TEXT, "Flip the gradient").clicked() {
            for s in stops.iter_mut() {
                s.at = 1.0 - s.at;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(sel_id, sel));
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/gradient/tests.rs"]
mod tests;
