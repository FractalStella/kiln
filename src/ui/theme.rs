use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextStyle, epaint::Shadow, pos2, vec2,
};
mod glyphs;
#[cfg(test)]
pub use glyphs::PANEL_OVERFLOW;
#[allow(unused_imports)]
use glyphs::*;
pub use glyphs::{collider_toggle, drive_icon, eye_toggle, fixed_panel, glyph, kind_icon, lock_toggle, radio_eye, switch_icon, tab_bar};
/// The colour wheel picker (Paint's Colour panel), shared by any module that picks colours.
pub mod colour_wheel;
mod colours;
pub use colours::*;
mod plate;
pub use plate::note_plate;
mod rows;
pub use rows::{selected_row_paint, selected_row_rects, selected_row_slot};
mod buttons;
pub use buttons::{btn, btn_any, btn_icon, btn_icon_wide, btn_if, btn_wide, editor_entry, menu_item};
mod keys;
pub use keys::{is_shortcut, key_names, keycaps, keycaps_width, split_keys};
mod bar_slider;
pub use bar_slider::BarSlider;
mod widgets;
#[allow(unused_imports)]
use widgets::*;
pub use widgets::{
    EXPORT_WIDTH, accent, bar_row, chip_toggle, color_rgb, color_rgba, danger, destroys, disclosure, drag_value, export_window, glyph_tint,
    group, icon_btn, icon_btn_if, icon_count_button, icon_menu, icon_text_button, icon_text_button_min, icon_tip, icon_toggle, infer_glyph,
    main_button, more_menu, named, not_reworked_corner, parse_number, percent_slider, primary_button, quiet_button, section, segmented,
    segmented_rows, segmented_str, set_accent, slider, small, steady_tip, stretch_button, stretch_symbol, sub_menu, tinted_icon_button,
    tool_button, top_bar,
};
/// The gap on full pages (Add a module, Forge station pages): between Back and the title, and under the header.
pub const PAGE_GAP: f32 = 16.0;
/// The width a vertical scroll area's content may use so it stops `gap` short of the scrollbar instead of
/// running under or against it (QA-0003, QA-0048). `width` is the scroll area's whole width.
pub fn beside_scrollbar(ui: &egui::Ui, width: f32, gap: f32) -> f32 {
    let bar = ui.spacing().scroll;
    (width - (bar.bar_width + bar.bar_inner_margin + bar.bar_outer_margin) - gap).max(0.0)
}
mod chrome;
#[allow(unused_imports)]
use chrome::*;
pub use chrome::{
    back_fill, brick_motif, chrome, delete_here, delete_twice, dialog_look, esc, focus_field, heat_lines, heat_lines_later, heat_on,
    list_keys, rename_key, scroll_list, scrollbar, see_through, set_heat, set_see_through, window_heat,
};
mod textcheck;
#[cfg(test)]
pub use textcheck::text_overlaps;
#[allow(unused_imports)]
use textcheck::*;
pub use textcheck::{elide, text_fit};
#[cfg(test)]
pub use textcheck::{long_text, run_headless, small_text, text_cropped, uncovered};
/// Text sizes, one per role (docs/design.md). Use these, never a written number.
pub mod text {
    /// Secondary details: shortcut keys, hints, metadata.
    pub const SMALL: f32 = 11.0;
    /// Most text: buttons, labels, lists.
    pub const BODY: f32 = 13.0;
    /// Panel tabs, panel body rows and values (docs/design.md, Redesign system).
    pub const PANEL: f32 = 12.0;
    /// Headings inside panels and cards, and the question on a start screen.
    pub const HEADING: f32 = 16.0;
    /// Screen and section titles.
    pub const TITLE: f32 = 22.0;
    /// Large headings, rare (the home page).
    pub const DISPLAY: f32 = 28.0;
    /// Symbols drawn as text that act as icons (+, −, ▶, ≡).
    pub const ICON: f32 = 16.0;
}
mod spacing;
#[allow(unused_imports)]
use spacing::*;
pub use spacing::{BORDER_WIDTH, DENSITIES, SPACE_L, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS, density, set_density, size};
pub use spacing::{
    GAP, LABEL_W, MODAL_W, ROW_H, autofocus, cell_label, enter_ctx, enter_pressed, esc_pressed, focus, grid, hit_rules,
    pressed_outside_windows, row, sbtn, sbtn_on, spacing_rules, submitted,
};

/// A role with transparency: `a(ACCENT, 70)`.
pub const fn a(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied_const(c.r(), c.g(), c.b(), alpha)
}
static DEV: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn dev() -> bool {
    DEV.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn toggle_dev() -> bool {
    !DEV.fetch_xor(true, std::sync::atomic::Ordering::Relaxed)
}
pub fn empty_state(ui: &mut egui::Ui, rect: Rect, title: &str, body: &str, buttons: &[&str]) -> Option<usize> {
    heat_lines(ui, rect, 1.0);
    let mut out = None;
    let w = 460.0f32.min(rect.width() - 24.0);
    let r = Rect::from_center_size(rect.center(), vec2(w, 210.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
        ui.vertical_centered(|ui| {
            let badge = buttons.first().map(|b| infer_glyph(b)).filter(|g| !g.is_empty()).unwrap_or("star");
            let (hole, _) = ui.allocate_exact_size(vec2(52.0, 52.0), egui::Sense::hover());
            ui.painter().circle_filled(hole.center(), 26.0, a(ACCENT, 28));
            ui.painter().circle_stroke(hole.center(), 26.0, Stroke::new(1.2, a(ACCENT, 120)));
            glyph(ui.painter(), badge, hole.center(), ACCENT);
            ui.add_space(8.0);
            ui.label(egui::RichText::new(title).size(text::TITLE).color(TEXT));
            if !body.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(body).color(TEXT_SECONDARY));
            }
            ui.add_space(12.0);
            // The row is centred on its width as measured last frame (QA-0004: a guess from the label lengths left it
            // off-centre); the first frame, or a width change, measures and redraws before anything is shown.
            // The title is in the id so two empty states in one panel do not share a measured width.
            let row_id = ui.make_persistent_id(("empty_state_row", title));
            let known: Option<f32> = ui.data(|d| d.get_temp(row_id));
            let row = ui.horizontal(|ui| {
                let left = ui.min_rect().left();
                ui.add_space(((ui.available_width() - known.unwrap_or(0.0)) / 2.0).max(0.0));
                let start = ui.cursor().left() - left;
                for (i, b) in buttons.iter().enumerate() {
                    let clicked = if i == 0 {
                        primary_button(ui, "", b, "").clicked()
                    } else {
                        let g = infer_glyph(b);
                        if g.is_empty() {
                            ui.add(egui::Button::new(egui::RichText::new(*b).strong()).min_size(vec2(0.0, 30.0))).clicked()
                        } else {
                            quiet_button(ui, b, "").clicked()
                        }
                    };
                    if clicked {
                        out = Some(i);
                    }
                }
                ui.min_rect().width() - start
            });
            let width = row.inner;
            if known.is_none_or(|k| (k - width).abs() > 0.5) {
                ui.data_mut(|d| d.insert_temp(row_id, width));
                ui.ctx().request_discard("empty state buttons measured: centring them");
            }
        });
    });
    out
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(FIELD)
        .inner_margin(egui::Margin::same(10))
        .outer_margin(egui::Margin::same(4))
        .corner_radius(CornerRadius::same(4))
        .stroke(Stroke::new(1.0, a(TEXT, 34)))
        .shadow(Shadow { offset: [0, 4], blur: 16, spread: 0, color: a(BACKGROUND, 100) })
}
pub fn bar_card() -> egui::Frame {
    card().inner_margin(egui::Margin::symmetric(10, 6))
}
/// A docked panel (docs/design.md, Redesign system): the dock fill, split from its neighbours and the window edges by
/// a dark gap (half of size::SPLIT on each side), never an outline; an inset so its content never sits on the edge.
pub fn dock() -> egui::Frame {
    let inset = size::INSET as i8;
    flush_dock().inner_margin(egui::Margin::same(inset))
}
/// A dock with no inset, for a panel frame (crate::ui::dock) that places its header, rows and footer itself.
pub fn flush_dock() -> egui::Frame {
    egui::Frame::new().fill(chrome(DOCK)).stroke(Stroke::new(size::SPLIT / 2.0, chrome(WINDOW_GAP)))
}
/// A docked bar (top bar, options, status): `dock` with less height.
pub fn dock_bar() -> egui::Frame {
    let (x, y) = (size::INSET as i8, (size::GAP_S + size::SPLIT) as i8);
    dock().inner_margin(egui::Margin::symmetric(x, y))
}

pub fn no_substitutions(font: &[u8]) -> Vec<u8> {
    let mut out = font.to_vec();
    let tables = out.get(4..6).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize);
    for k in 0..tables {
        let at = 12 + k * 16;
        if out.get(at..at + 4) == Some(b"GSUB") {
            out[at + 3] = b'A';
        }
    }
    out
}
static LIGATURES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn set_ligatures(ctx: &egui::Context, on: bool) {
    if LIGATURES.swap(on, std::sync::atomic::Ordering::Relaxed) != on {
        ctx.set_fonts(fonts(on));
    }
}
pub fn fonts(ligatures: bool) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("jbmono".into(), egui::FontData::from_static(include_bytes!("../../assets/fonts/JetBrainsMono.ttf")).into());
    fonts.font_data.insert("inter".into(), egui::FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.ttf")).into());
    fonts.font_data.insert("inter-med".into(), egui::FontData::from_static(include_bytes!("../../assets/fonts/Inter-Medium.ttf")).into());
    fonts.font_data.insert("icons".into(), egui::FontData::from_static(include_bytes!("../../assets/fonts/KilnIcons.ttf")).into());
    if !ligatures {
        for (name, source) in [
            ("inter", include_bytes!("../../assets/fonts/Inter-Regular.ttf").as_slice()),
            ("inter-med", include_bytes!("../../assets/fonts/Inter-Medium.ttf").as_slice()),
            ("jbmono", include_bytes!("../../assets/fonts/JetBrainsMono.ttf").as_slice()),
        ] {
            fonts.font_data.insert(name.into(), egui::FontData::from_owned(no_substitutions(source)).into());
        }
    }
    let egui_fb: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut fb: Vec<String> = vec!["jbmono".into()];
    fb.extend(egui_fb.iter().cloned());
    let with_fb = |first: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = vec!["icons".to_string()];
        v.extend(first.iter().map(|s| s.to_string()));
        for f in &fb {
            if !v.contains(f) {
                v.push(f.clone());
            }
        }
        v
    };
    fonts.families.insert(FontFamily::Proportional, with_fb(&["inter"]));
    fonts.families.insert(FontFamily::Name("medium".into()), with_fb(&["inter-med", "inter"]));
    fonts
        .font_data
        .insert("petch".into(), egui::FontData::from_static(include_bytes!("../../assets/fonts/ChakraPetch-Regular.ttf")).into());
    fonts
        .font_data
        .insert("petch-semi".into(), egui::FontData::from_static(include_bytes!("../../assets/fonts/ChakraPetch-SemiBold.ttf")).into());
    fonts.families.insert(FontFamily::Name("display".into()), with_fb(&["petch", "inter"]));
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "jbmono".into());
    fonts.families.insert(semibold(), with_fb(&["inter-med", "inter"]));
    fonts.families.insert(FontFamily::Name("logo".into()), with_fb(&["petch-semi", "petch"]));
    {
        let mono = fonts.families.entry(FontFamily::Monospace).or_default();
        mono.retain(|x| x != "icons");
        mono.insert(0, "icons".into());
    }
    fonts
}

pub fn apply(ctx: &egui::Context) {
    #[cfg(any(feature = "accesskit", test))]
    crate::a11y::install(ctx);
    LIGATURES.store(true, std::sync::atomic::Ordering::Relaxed);
    ctx.set_fonts(fonts(true));

    let mut style = (*ctx.global_style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(text::BODY, semibold())),
        (TextStyle::Body, FontId::new(text::BODY, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(text::BODY, FontFamily::Name("medium".into()))),
        (TextStyle::Small, FontId::new(text::SMALL, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(text::BODY, FontFamily::Monospace)),
    ]
    .into();
    spacing_rules(&mut style);
    hit_rules(&mut style);
    style.spacing.slider_width = 120.0;
    style.spacing.slider_rail_height = 4.0;
    style.interaction.tooltip_delay = size::TOOLTIP_DELAY;
    style.spacing.indent = 16.0;
    style.spacing.scroll.bar_width = 10.0;
    style.spacing.scroll.floating = false;
    style.spacing.scroll.handle_min_length = 28.0;
    style.spacing.scroll.bar_inner_margin = 3.0;
    style.spacing.scroll.bar_outer_margin = 1.0;
    style.spacing.scroll.foreground_color = false;
    style.spacing.scroll.dormant_background_opacity = 0.5;
    style.spacing.scroll.active_background_opacity = 0.8;
    style.spacing.scroll.interact_background_opacity = 1.0;
    style.spacing.scroll.dormant_handle_opacity = 0.75;
    style.spacing.scroll.active_handle_opacity = 1.0;
    style.spacing.scroll.interact_handle_opacity = 1.0;
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.window_margin = egui::Margin::same(12);
    style.animation_time = 0.15;

    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.override_text_color = None;
    v.panel_fill = DOCK;
    v.window_fill = DOCK;
    v.extreme_bg_color = FIELD;
    v.faint_bg_color = PANEL_HEADER;
    v.code_bg_color = FIELD;
    v.window_stroke = Stroke::new(1.0, SEPARATOR);
    v.hyperlink_color = INFO;
    v.warn_fg_color = WARNING;
    v.error_fg_color = DANGER;
    v.window_corner_radius = CornerRadius::same(4);
    v.menu_corner_radius = CornerRadius::same(3);
    v.window_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: a(BACKGROUND, 120) };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: a(BACKGROUND, 110) };
    v.selection.bg_fill = ACCENT_FILL;
    v.selection.stroke = Stroke::new(1.0, TEXT);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.weak_text_color = Some(TEXT_MUTED);
    v.striped = false;
    v.text_cursor.stroke = Stroke::new(2.0, ACCENT);
    let r = CornerRadius::same(3);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = DOCK;
    w.noninteractive.weak_bg_fill = DOCK;
    w.noninteractive.bg_stroke = Stroke::new(1.0, SEPARATOR);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
    w.noninteractive.corner_radius = r;
    w.inactive.bg_fill = CONTROL;
    w.inactive.weak_bg_fill = CONTROL;
    // Quiet chrome: a control is found by its fill, not an outline (Redesign system; replaces QA-0018's outlines).
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.corner_radius = r;
    w.hovered.bg_fill = HOVER;
    w.hovered.weak_bg_fill = HOVER;
    w.hovered.bg_stroke = Stroke::NONE;
    w.hovered.fg_stroke = Stroke::new(1.5, TEXT);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;
    w.active.bg_fill = SELECTED;
    w.active.weak_bg_fill = SELECTED;
    // Pressed and key focus share egui's active look; the edge keeps focus visible without the ember.
    w.active.bg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
    w.active.fg_stroke = Stroke::new(1.5, TEXT);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;
    w.open.bg_fill = SELECTED;
    w.open.weak_bg_fill = SELECTED;
    w.open.bg_stroke = Stroke::NONE;
    w.open.fg_stroke = Stroke::new(1.0, TEXT);
    w.open.corner_radius = r;
    let style: std::sync::Arc<egui::Style> = style.into();
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(egui::Theme::Dark);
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

pub fn terminal(ui: &mut egui::Ui, id: &str, lines: &[String], height: f32) {
    egui::Frame::new().fill(BACKGROUND).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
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
#[path = "../../tests/unit/ui/theme/row_tests.rs"]
mod row_tests;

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
#[path = "../../tests/unit/ui/theme/spacing_tests.rs"]
mod spacing_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/theme/type_scale.rs"]
mod type_scale_tests;
