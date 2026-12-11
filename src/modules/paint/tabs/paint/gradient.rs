//! Paint's gradient colours: the presets (colour to colour, colour to invisible, invisible to colour), how two ends
//! mix without a grey fringe, and the preview strip in the Tool properties panel (QA-0036).

use eframe::egui::{self, Color32, Mesh, Shape, Stroke, StrokeKind, pos2, vec2};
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

/// The presets with their button label and the one-line tip.
pub const PRESETS: [(Fade, &str, &str); 3] = [
    (Fade::Colours, "Colours", "Colour to colour: brush colour to second colour, covering the drawing"),
    (Fade::ToClear, "To clear", "Colour to invisible: fades to clear, the drawing shows through"),
    (Fade::FromClear, "From clear", "Invisible to colour: starts clear, the drawing shows through at first"),
];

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
    let pre = |c: [u8; 4]| [c[0] as f32 * c[3] as f32, c[1] as f32 * c[3] as f32, c[2] as f32 * c[3] as f32, c[3] as f32];
    let (pa, pb) = (pre(a), pre(b));
    let m: [f32; 4] = std::array::from_fn(|k| pa[k] + (pb[k] - pa[k]) * t);
    if m[3] <= 0.0 {
        return [0; 4];
    }
    [
        (m[0] / m[3]).round().clamp(0.0, 255.0) as u8,
        (m[1] / m[3]).round().clamp(0.0, 255.0) as u8,
        (m[2] / m[3]).round().clamp(0.0, 255.0) as u8,
        m[3].round().clamp(0.0, 255.0) as u8,
    ]
}

/// The preset buttons and, under them, the strip showing the gradient over a checkerboard.
pub fn panel(ui: &mut egui::Ui, mode: &mut Fade, a: [u8; 3], o: [u8; 3]) {
    crate::theme::segmented(ui, mode, &PRESETS);
    let (start, end) = ends(*mode, [a[0], a[1], a[2], 255], [o[0], o[1], o[2], 255]);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), STRIP_H), egui::Sense::hover());
    let p = ui.painter_at(rect);
    crate::ui::canvas2d::checker_with(&p, rect, CHECK, crate::theme::TEXT_MUTED, crate::theme::SURFACE_RAISED);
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
    p.add(Shape::mesh(m));
    p.rect_stroke(rect, STRIP_ROUND, Stroke::new(1.0, crate::theme::BORDER), StrokeKind::Inside);
}
