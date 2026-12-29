// The controls have moved to crates/controls: buttons, menus, dialogs, fields, rows, tabs, tips, lists, messages.
// The look has moved to crates/look: colours, kinds of things, states, sizes, densities, fonts, icons and key caps. A
// module that moves writes `Icon::Save` for "save": the name is the old one in capitals, but for these:
// rig2d = Rig, world = Sun, studio = Microphone, daw = Tracks, wikilink = NoteLink, linked = LinkedPair, dope =
// KeyRows, onion = OnionSkin, paint3d = PaintModel, nib = PenNib, paint = PaintDots, vcolor = VertexColour,
// fxlayer = EffectLayer, kaleido = Kaleidoscope, mirror_h = MirrorDown, poly = Polygon, obj = WireCube, loopcut =
// LoopCut, subdiv = Subdivide, wire = Wireframe, center = Centre, camview = CameraView, align_center =
// AlignCentre, col_exact = ColliderExact, col_convex = ColliderConvex, col_simple = ColliderSimple, col_several =
// ColliderSeveral, col_box = ColliderBox, col_sphere = ColliderSphere, col_capsule = ColliderCapsule, col_cylinder
// = ColliderCylinder, col_rect = ColliderRect, col_circle = ColliderCircle, col_pill = ColliderPill, col_poly =
// ColliderPolygon, wrap_center = WrapCentre, csg_add = BlockAdd, csg_cut = BlockCut, csg_overlap = BlockOverlap,
// subnodes = Children
// Gaps: GAP_S and SPACE_S are gap::S, GAP, GAP_M and SPACE_M gap::M, GAP_L gap::L, SPACE_L gap::XL, SPACE_XL gap::XXL.
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextStyle, epaint::Shadow, pos2, vec2,
};
mod glyphs;
#[allow(unused_imports)]
use glyphs::*;
#[cfg(test)]
pub use glyphs::{PANEL_OVERFLOW, has_glyph};
pub use glyphs::{
    collider_toggle, corner_badge, eye_toggle, fixed_panel, fold_mark, glyph, glyph_sized, icon_mark, lock_toggle, radio_eye, scaled,
    switch_icon,
};
mod plate;
pub use plate::note_plate;
mod note;
pub use note::git_missing;
mod states;
pub use states::{UI_SCALE_MAX, UI_SCALE_MIN, clamp_scale};
mod keys;
pub(crate) use keys::is_function_key;
pub use keys::{OR, is_shortcut, key_names, keycaps, keycaps_width, split_keys};
pub mod bars;
pub use bars::{
    End, Slots, bar, chrome_scale, edge_bar, fact, fact_ink, folding_bar, footer, hint, inset_foot, inset_row, message, message_fresh,
    module_bar, module_bar_slots, rail, rail_width, status_bar, tool_column, tool_row, tool_strip,
};
mod widgets;
#[allow(unused_imports)]
use widgets::*;
pub use widgets::{
    danger, destroys, drag_value, icon_count_button, icon_tip, named, not_reworked_corner, parse_number, place_button, slider, status_item,
    stretch_button, stretch_symbol,
};
/// The gap on full pages (Add a module, Forge station pages): between Back and the title, and under the header.
pub const PAGE_GAP: f32 = 16.0;
/// `add` with no more than `width` of the room: a text it cuts ends there.
pub fn at_most<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let cut = |ui: &mut egui::Ui| {
        ui.set_max_width(width);
        add(ui)
    };
    ui.scope(cut).inner
}
mod chrome;
#[allow(unused_imports)]
use chrome::*;
pub use chrome::{
    back_fill, chrome, delete_here, dialog_look, esc, esc_heard, focus_field, hairline, heat_lines, heat_on, keys_taken, list_keys,
    rename_key, scroll_list, scrollbar, see_through, set_heat, set_see_through,
};
mod spacing;
#[allow(unused_imports)]
use spacing::*;
pub use spacing::{BORDER_WIDTH, DENSITIES, SPACE_L, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS, density, fit_width, set_density, size};
pub use spacing::{
    GAP, LABEL_W, MODAL_W, ROW_H, autofocus, cell_label, enter_ctx, enter_pressed, esc_pressed, focus, grid, hit_rules,
    pressed_outside_windows, row, spacing_rules, submitted,
};

static DEV: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn dev() -> bool {
    DEV.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn toggle_dev() -> bool {
    !DEV.fetch_xor(true, std::sync::atomic::Ordering::Relaxed)
}
/// A docked panel (docs/design.md, Redesign system): the dock fill, split from its neighbours and the window edges by
/// a dark gap (half of size::SPLIT on each side), never an outline. It has no inset: the panel frame (crate::ui::dock)
/// places its header, rows and footer itself.
pub fn flush_dock() -> egui::Frame {
    egui::Frame::new().fill(chrome(DOCK)).stroke(Stroke::new(size::SPLIT / 2.0, chrome(WINDOW_GAP)))
}
/// `flush_dock` for a panel that floats over other content: always opaque, whatever `chrome` does to docked ones, so
/// that nothing shows through its text.
pub fn float_dock() -> egui::Frame {
    egui::Frame::new().fill(DOCK).stroke(Stroke::new(size::SPLIT / 2.0, WINDOW_GAP)).shadow(card_shadow())
}

pub fn logo_font() -> FontFamily {
    FontFamily::Name("logo".into())
}
pub fn kiln_mark(p: &Painter, c: Pos2, s: f32, heat: f32) {
    let mut arch = vec![pos2(c.x - 14.0 * s, c.y + 15.0 * s), pos2(c.x - 14.0 * s, c.y - 3.0 * s)];
    for i in 0..=14 {
        let t = std::f32::consts::PI * (1.0 - i as f32 / 14.0);
        arch.push(pos2(c.x + 14.0 * s * t.cos(), c.y - 3.0 * s - 14.0 * s * t.sin()));
    }
    arch.push(pos2(c.x + 14.0 * s, c.y + 15.0 * s));
    p.add(Shape::line(arch, Stroke::new(2.4 * s.max(0.7), TEXT_SECONDARY)));
    let h = 1.0 + heat.clamp(0.0, 1.0) * 0.22;
    let q = |x: f32, y: f32| pos2(c.x + x * s, c.y + 13.0 * s - (13.0 - y) * s * h);
    p.add(Shape::convex_polygon(vec![q(0.0, -5.0), q(5.2, 5.0), q(2.6, 13.0), q(-2.6, 13.0), q(-5.2, 5.0)], ACCENT, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(0.0, 2.0), q(2.4, 7.5), q(0.0, 13.0), q(-2.4, 7.5)], ACCENT, Stroke::NONE));
}

pub fn logo(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), egui::Sense::hover());
    let p = ui.painter();
    let c = pos2(rect.min.x + 22.0, rect.center().y + 1.0);
    let s = 0.68;
    let mut arch = vec![pos2(c.x - 14.0 * s, c.y + 15.0 * s), pos2(c.x - 14.0 * s, c.y - 3.0 * s)];
    for i in 0..=12 {
        let t = std::f32::consts::PI * (1.0 - i as f32 / 12.0);
        arch.push(pos2(c.x + 14.0 * s * t.cos(), c.y - 3.0 * s - 14.0 * s * t.sin()));
    }
    arch.push(pos2(c.x + 14.0 * s, c.y + 15.0 * s));
    p.add(Shape::line(arch, Stroke::new(2.4, TEXT_SECONDARY)));
    p.add(Shape::convex_polygon(
        vec![
            pos2(c.x, c.y - 3.0),
            pos2(c.x + 3.5, c.y + 4.0),
            pos2(c.x + 1.8, c.y + 9.0),
            pos2(c.x - 1.8, c.y + 9.0),
            pos2(c.x - 3.5, c.y + 4.0),
        ],
        ACCENT,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![pos2(c.x, c.y + 2.0), pos2(c.x + 1.6, c.y + 5.5), pos2(c.x, c.y + 9.0), pos2(c.x - 1.6, c.y + 5.5)],
        ACCENT,
        Stroke::NONE,
    ));
    p.text(
        pos2(rect.min.x + 38.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "KILN",
        // The wordmark in its own logo font: drawn at the heading size, it is not a text role of its own.
        FontId::new(text::HEADING, FontFamily::Name("logo".into())),
        TEXT,
    );
}

pub fn terminal(ui: &mut egui::Ui, id: &str, lines: &[String], empty: &str, height: f32) {
    egui::Frame::new().fill(BACKGROUND).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(height);
        if lines.is_empty() {
            ui.label(egui::RichText::new(empty).size(text::BODY).color(TEXT_MUTED));
        }
        egui::ScrollArea::vertical().id_salt(id).max_height(height).stick_to_bottom(true).auto_shrink([false, true]).show(ui, |ui| {
            for line in lines.iter().rev().take(300).rev() {
                let colour = if line.starts_with("fatal") {
                    DANGER
                } else if line.starts_with('$') {
                    ACCENT
                } else {
                    TEXT_SECONDARY
                };
                ui.add(egui::Label::new(egui::RichText::new(line).monospace().size(text::BODY).color(colour)).wrap());
            }
        });
    });
}

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/glyph_tests.rs"]
mod glyph_tests;

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/colour_tests.rs"]
mod colour_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/theme/contrast_tests.rs"]
mod contrast_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/theme/keys_tests.rs"]
mod keys_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/theme/kinds_tests.rs"]
mod kinds_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/theme/literal_tests.rs"]
mod literal_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/theme/type_scale.rs"]
pub(crate) mod type_scale_tests;
