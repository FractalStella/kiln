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
mod icons;
mod scene_icons;
pub use icons::action_icon;
mod colours;
pub use colours::*;
mod kinds;
pub use kinds::{Change, Port, TOOL, Thing, Track};
mod plate;
pub use plate::note_plate;
mod note;
pub use note::{Tone, details, failure, git_missing, note, tone_color};
mod states;
pub use states::{
    StateKind, UI_SCALE_MAX, UI_SCALE_MIN, clamp_scale, empty_note, error_state, loading_state, missing_file_state, offline_state,
    state_card,
};
/// How rest, hovered, pressed, selected, greyed, wrong and focused look.
pub mod look;
pub use look::{DropEdge, FOCUS_RING_WIDTH, drop_line, focus_ring};
mod buttons;
pub mod kit;
use buttons::split_arrow;
pub use buttons::{
    btn, btn_any, btn_icon, btn_icon_wide, btn_if, button_width, danger_button, icon_btn, icon_btn_if, icon_ink, icon_text_button,
    icon_toggle, primary_button, primary_button_if, primary_button_steady, primary_button_wide, quiet_button, sbtn, small, symbol_button,
    tool_button, tool_button_drawn,
};
pub use kit::{segmented, segmented_icons, segmented_rows, segmented_str};
mod keys;
pub(crate) use keys::is_function_key;
pub use keys::{OR, is_shortcut, key_names, keycaps, keycaps_width, split_keys};
mod bar_slider;
pub use bar_slider::BarSlider;
pub mod bars;
pub use bars::{
    End, Slots, bar, chrome_scale, edge_bar, fact, fact_ink, folding_bar, footer, hint, inset_foot, inset_row, message, message_fresh,
    module_bar, module_bar_slots, rail, rail_width, status_bar, tool_column, tool_row, tool_strip,
};
mod widgets;
pub use crate::ui::tip::steady as steady_tip;
pub use kit::{
    MENU_SECTION_MAX_W, ROW_MAX_W, ROW_RAIL_MIN, ROW_VALUE_W, SECTION_ROW, disclosure, group_frame, section, section_row, section_title,
    slider_row,
};
#[allow(unused_imports)]
use widgets::*;
pub use widgets::{
    danger, destroys, drag_value, icon_count_button, icon_tip, named, not_reworked_corner, parse_number, place_button, slider, status_item,
    stretch_button, stretch_symbol,
};
/// The gap on full pages (Add a module, Forge station pages): between Back and the title, and under the header.
pub const PAGE_GAP: f32 = 16.0;
/// The width a vertical scroll area's content may use so it stops `gap` short of the scrollbar instead of
/// running under or against it (QA-0003, QA-0048). `width` is the scroll area's whole width.
pub fn beside_scrollbar(ui: &egui::Ui, width: f32, gap: f32) -> f32 {
    (width - scroll_bar_room(&ui.spacing().scroll) - gap).max(0.0)
}
fn scroll_bar_room(bar: &egui::style::ScrollStyle) -> f32 {
    bar.bar_width + bar.bar_inner_margin + bar.bar_outer_margin
}
/// `add` with no more than `width` of the room: a text it cuts ends there.
pub fn at_most<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let cut = |ui: &mut egui::Ui| {
        ui.set_max_width(width);
        add(ui)
    };
    ui.scope(cut).inner
}
/// Call this before a `ScrollArea` that scrolls sideways, also when it scrolls down too: its bars take room of their own
/// then. Without it a bar lies in the margin every list keeps for it at the right, and the one below would cover the
/// content. It counts for the rest of `ui`: give the area a `ui.scope` of its own when other lists follow it.
pub fn bars_beside(ui: &mut egui::Ui) {
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.floating = false;
    scroll.content_margin = egui::Margin::ZERO;
}
mod chrome;
#[allow(unused_imports)]
use chrome::*;
pub use chrome::{
    back_fill, chrome, delete_here, dialog_look, esc, esc_heard, focus_field, hairline, heat_lines, heat_on, keys_taken, list_keys,
    rename_key, scroll_list, scrollbar, see_through, set_heat, set_see_through,
};
mod textcheck;
#[cfg(test)]
pub use textcheck::text_overlaps;
#[allow(unused_imports)]
use textcheck::*;
pub use textcheck::{elide, text_fit};
#[cfg(test)]
pub use textcheck::{long_text, run_headless, small_text, text_cropped, uncovered};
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
/// The whole screen is empty: its first button is the main action.
pub fn empty_state(ui: &mut egui::Ui, rect: Rect, title: &str, body: &str, buttons: &[&str]) -> Option<usize> {
    empty_card(ui, rect, StateKind::Empty, title, body, buttons)
}
/// One part of a screen is empty and the screen's main action is elsewhere, so no button is filled.
pub fn empty_part(ui: &mut egui::Ui, rect: Rect, title: &str, body: &str, buttons: &[&str]) -> Option<usize> {
    empty_card(ui, rect, StateKind::EmptyPart, title, body, buttons)
}
fn empty_card(ui: &mut egui::Ui, rect: Rect, kind: StateKind, title: &str, body: &str, buttons: &[&str]) -> Option<usize> {
    let badge = buttons.first().map(|b| action_icon(b)).filter(|g| !g.is_empty()).unwrap_or("");
    state_card(ui, rect, kind, badge, title, body, buttons, "", "")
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

pub fn enabled_group<R>(ui: &mut egui::Ui, enabled: bool, why: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let shown = ui.add_enabled_ui(enabled, add);
    if !enabled {
        ui.interact(shown.response.rect, shown.response.id.with("why_greyed"), egui::Sense::hover()).on_hover_text(why);
    }
    shown
}

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/glyph_tests.rs"]
mod glyph_tests;

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/stillness.rs"]
mod stillness;

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/look_tests.rs"]
mod look_tests;

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/overlap_tests.rs"]
mod overlap_tests;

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
#[path = "../../tests/unit/ui/theme/spacing_tests.rs"]
mod spacing_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/theme/states_tests.rs"]
mod states_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/theme/tip_tests.rs"]
mod tip_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/theme/type_scale.rs"]
pub(crate) mod type_scale_tests;
