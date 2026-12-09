use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextStyle, epaint::Shadow, pos2, vec2,
};
mod glyphs;
#[cfg(test)]
pub use glyphs::PANEL_OVERFLOW;
#[allow(unused_imports)]
use glyphs::*;
pub use glyphs::{collider_toggle, drive_icon, eye_toggle, fixed_panel, glyph, kind_icon, lock_toggle, radio_eye, switch_icon, tab_bar};
mod widgets;
#[allow(unused_imports)]
use widgets::*;
pub use widgets::{
    ACTION_FILL, CARD, CARD_HOVER, CARD_SEL, DANGER, EXPORT_WIDTH, FRAME, GOLD, PANEL_BG, PLAY_FILL, STOP_FILL, SUCCESS, WARN, WELL,
    a_ember, accent, bar_row, btn, btn_any, btn_wide, chip_toggle, color_rgb, color_rgba, danger, destroys, disclosure, drag_value,
    editor_entry, export_window, glyph_tint, group, icon_btn, icon_btn_if, icon_menu, icon_text_button, infer_glyph, main_button,
    menu_item, more_menu, named, parse_number, primary_button, quiet_button, section, segmented, segmented_rows, segmented_str, set_accent,
    slider, small, stretch_button, stretch_symbol, sub_menu, tinted_icon_button, tool_button, top_bar,
};
mod chrome;
#[allow(unused_imports)]
use chrome::*;
pub use chrome::{
    brick_motif, delete_here, delete_twice, dialog_look, esc, focus_field, heat_lines, heat_on, list_keys, rename_key, scroll_list,
    scrollbar, set_heat, window_heat,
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
pub use spacing::{DENSITIES, density, set_density};
pub use spacing::{
    GAP, LABEL_W, MODAL_W, ROW_H, autofocus, cell_label, enter_ctx, enter_pressed, esc_pressed, focus, grid, hit_rules,
    pressed_outside_windows, row, sbtn, sbtn_on, spacing_rules, submitted,
};

pub const DEEP: Color32 = Color32::from_rgb(11, 8, 8);
pub const INK0: Color32 = Color32::from_rgb(9, 7, 6);
pub const INK1: Color32 = Color32::from_rgb(17, 13, 12);
pub const INK2: Color32 = Color32::from_rgb(27, 21, 19);
pub const INK3: Color32 = Color32::from_rgb(43, 33, 30);
pub const LINE: Color32 = Color32::from_rgb(52, 40, 35);
pub const BONE: Color32 = Color32::from_rgb(246, 236, 224);
pub const BONE2: Color32 = Color32::from_rgb(206, 189, 175);
pub const BONE3: Color32 = Color32::from_rgb(160, 140, 128);
pub const EMBER: Color32 = Color32::from_rgb(255, 122, 46);
pub const EMBER_HI: Color32 = Color32::from_rgb(255, 166, 92);
pub const EMBER_DIM: Color32 = Color32::from_rgb(150, 60, 24);
pub const TEAL: Color32 = Color32::from_rgb(63, 196, 178);
pub const MOSS: Color32 = Color32::from_rgb(150, 214, 110);
pub const RUST: Color32 = Color32::from_rgb(226, 84, 60);

pub fn a(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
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
            ui.painter().circle_filled(hole.center(), 26.0, a(EMBER, 28));
            ui.painter().circle_stroke(hole.center(), 26.0, Stroke::new(1.2, a(EMBER, 120)));
            glyph(ui.painter(), badge, hole.center(), EMBER_HI);
            ui.add_space(8.0);
            ui.label(egui::RichText::new(title).size(text::TITLE).color(BONE));
            if !body.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(body).color(BONE2));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let bw: f32 = buttons.iter().map(|b| b.len() as f32 * 7.5 + 56.0).sum();
                ui.add_space(((ui.available_width() - bw) / 2.0).max(0.0));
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
            });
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
        .fill(INK1)
        .inner_margin(egui::Margin::same(10))
        .outer_margin(egui::Margin::same(4))
        .corner_radius(CornerRadius::same(4))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 34)))
        .shadow(Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(100) })
}
pub fn bar_card() -> egui::Frame {
    card().inner_margin(egui::Margin::symmetric(10, 6))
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
    style.interaction.tooltip_delay = 0.35;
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
    v.panel_fill = INK1;
    v.window_fill = INK2;
    v.extreme_bg_color = INK0;
    v.faint_bg_color = INK2;
    v.code_bg_color = INK0;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.hyperlink_color = TEAL;
    v.warn_fg_color = WARN;
    v.error_fg_color = DANGER;
    v.window_corner_radius = CornerRadius::same(4);
    v.menu_corner_radius = CornerRadius::same(3);
    v.window_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(120) };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) };
    v.selection.bg_fill = Color32::from_rgb(214, 86, 24);
    v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(255, 240, 230));
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.weak_text_color = Some(BONE3);
    v.striped = false;
    v.text_cursor.stroke = Stroke::new(2.0, EMBER_HI);
    let r = CornerRadius::same(3);
    let edge = |al: u8| Stroke::new(1.0, Color32::from_white_alpha(al));
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = INK1;
    w.noninteractive.weak_bg_fill = INK1;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0, BONE2);
    w.noninteractive.corner_radius = r;
    w.inactive.bg_fill = INK3;
    w.inactive.weak_bg_fill = INK3;
    w.inactive.bg_stroke = edge(14);
    w.inactive.fg_stroke = Stroke::new(1.0, BONE);
    w.inactive.corner_radius = r;
    w.hovered.bg_fill = Color32::from_rgb(58, 45, 41);
    w.hovered.weak_bg_fill = Color32::from_rgb(58, 45, 41);
    w.hovered.bg_stroke = Stroke::new(1.0, a(EMBER, 110));
    w.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;
    w.active.bg_fill = Color32::from_rgb(74, 57, 51);
    w.active.weak_bg_fill = Color32::from_rgb(74, 57, 51);
    w.active.bg_stroke = Stroke::new(1.0, a(EMBER_HI, 170));
    w.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;
    w.open.bg_fill = INK2;
    w.open.weak_bg_fill = INK2;
    w.open.bg_stroke = Stroke::new(1.0, LINE);
    w.open.fg_stroke = Stroke::new(1.0, BONE);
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
    p.add(Shape::line(arch, Stroke::new(2.4 * s.max(0.7), BONE2)));
    let h = 1.0 + heat.clamp(0.0, 1.0) * 0.22;
    let q = |x: f32, y: f32| pos2(c.x + x * s, c.y + 13.0 * s - (13.0 - y) * s * h);
    p.add(Shape::convex_polygon(vec![q(0.0, -5.0), q(5.2, 5.0), q(2.6, 13.0), q(-2.6, 13.0), q(-5.2, 5.0)], EMBER, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(0.0, 2.0), q(2.4, 7.5), q(0.0, 13.0), q(-2.4, 7.5)], EMBER_HI, Stroke::NONE));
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
    p.add(Shape::line(arch, Stroke::new(2.4, BONE2)));
    p.add(Shape::convex_polygon(
        vec![
            pos2(c.x, c.y - 3.0),
            pos2(c.x + 3.5, c.y + 4.0),
            pos2(c.x + 1.8, c.y + 9.0),
            pos2(c.x - 1.8, c.y + 9.0),
            pos2(c.x - 3.5, c.y + 4.0),
        ],
        EMBER,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![pos2(c.x, c.y + 2.0), pos2(c.x + 1.6, c.y + 5.5), pos2(c.x, c.y + 9.0), pos2(c.x - 1.6, c.y + 5.5)],
        EMBER_HI,
        Stroke::NONE,
    ));
    p.text(
        pos2(rect.min.x + 38.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "KILN",
        // The wordmark in its own logo font: drawn at the heading size, it is not a text role of its own.
        FontId::new(text::HEADING, FontFamily::Name("logo".into())),
        BONE,
    );
}

pub fn terminal(ui: &mut egui::Ui, id: &str, lines: &[String], height: f32) {
    egui::Frame::new().fill(INK0).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().id_salt(id).max_height(height).stick_to_bottom(true).auto_shrink([false, true]).show(ui, |ui| {
            for line in lines.iter().rev().take(300).rev() {
                let colour = if line.starts_with("fatal") {
                    DANGER
                } else if line.starts_with('$') {
                    EMBER_HI
                } else {
                    BONE2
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
#[path = "../../tests/unit/ui/theme/overlap_tests.rs"]
mod overlap_tests;

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/spacing_tests.rs"]
mod spacing_tests;
#[cfg(test)]
#[path = "../../tests/unit/ui/type_scale.rs"]
mod type_scale_tests;
