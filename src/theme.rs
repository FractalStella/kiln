//! Neutral graphite surfaces with one ember accent. Surfaces are flat and separated by a tone step or a hairline; ember marks the active tool, the
//! selection and the primary action, nothing else. One typeface (Inter) in two weights; no glows, gradients or display faces.
//! `apply` styles every egui widget in every tab; `rail_button` / `logo` / `ember_line` draw the shell's custom pieces.
use eframe::egui::{self, epaint::Shadow, pos2, vec2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextStyle};

pub const INK0: Color32 = Color32::from_rgb(23, 18, 17);
pub const INK1: Color32 = Color32::from_rgb(31, 24, 23);
pub const INK2: Color32 = Color32::from_rgb(40, 31, 29);
pub const INK3: Color32 = Color32::from_rgb(53, 41, 38);
pub const LINE: Color32 = Color32::from_rgb(72, 56, 50);
pub const BONE: Color32 = Color32::from_rgb(246, 236, 224);
pub const BONE2: Color32 = Color32::from_rgb(206, 189, 175);
pub const BONE3: Color32 = Color32::from_rgb(150, 130, 119);
pub const EMBER: Color32 = Color32::from_rgb(255, 122, 46);
pub const EMBER_HI: Color32 = Color32::from_rgb(255, 166, 92);
pub const EMBER_DIM: Color32 = Color32::from_rgb(150, 60, 24);
pub const TEAL: Color32 = Color32::from_rgb(63, 196, 178);
pub const MOSS: Color32 = Color32::from_rgb(150, 214, 110);
pub const RUST: Color32 = Color32::from_rgb(226, 84, 60);

fn a(c: Color32, alpha: u8) -> Color32 { Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha) }
static DEV: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Developer overlay (Ctrl+Shift+D): timings and internal counters are shown only while it is on.
pub fn dev() -> bool { DEV.load(std::sync::atomic::Ordering::Relaxed) }
pub fn toggle_dev() -> bool { !DEV.fetch_xor(true, std::sync::atomic::Ordering::Relaxed) }
/// Empty state: a headline, one line of explanation and up to three buttons (returns the index of the clicked one).
pub fn empty_state(ui: &mut egui::Ui, rect: Rect, title: &str, body: &str, buttons: &[&str]) -> Option<usize> {
    heat_lines(ui, rect, 1.0);
    let mut out = None; let w = 460.0f32.min(rect.width() - 24.0); let r = Rect::from_center_size(rect.center(), vec2(w, 150.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| { ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(title).size(20.0).color(BONE)); ui.add_space(4.0); ui.label(egui::RichText::new(body).color(BONE2)); ui.add_space(12.0);
        ui.horizontal(|ui| { let bw: f32 = buttons.iter().map(|b| b.len() as f32 * 7.5 + 30.0).sum(); ui.add_space(((ui.available_width() - bw) / 2.0).max(0.0));
            for (i, b) in buttons.iter().enumerate() { let btn = egui::Button::new(egui::RichText::new(*b).strong()).min_size(vec2(0.0, 30.0)); if ui.add(if i == 0 { btn.fill(ACTION_FILL) } else { btn }).clicked() { out = Some(i); } } });
    }); });
    out
}
pub fn semibold() -> FontFamily { FontFamily::Name("semibold".into()) }
/// Inter Medium: buttons, emphasis, headings and big numbers (`display` is kept as a name for callers).
pub fn medium() -> FontFamily { FontFamily::Name("medium".into()) }
pub fn display() -> FontFamily { FontFamily::Name("display".into()) }
/// A workspace panel: a card floating on the stage (rounded, hairline lit edge, soft shadow), so the forge's heat shows between panels.
pub fn card() -> egui::Frame {
    egui::Frame::new().fill(INK1).inner_margin(egui::Margin::same(10)).outer_margin(egui::Margin::same(4)).corner_radius(CornerRadius::same(12))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 16))).shadow(Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(70) })
}
/// A slimmer card for bars (toolbar, status).
pub fn bar_card() -> egui::Frame { card().inner_margin(egui::Margin::symmetric(10, 6)) }

pub fn apply(ctx: &egui::Context) {
    // ---- fonts
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("jbmono".into(), egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono.ttf")).into());
    // Forge 2: Inter (highly legible at 12-13 px) for body text, labels and fields; Chakra Petch stays the display face (headings, `semibold()`)
    fonts.font_data.insert("inter".into(), egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf")).into());
    fonts.font_data.insert("inter-med".into(), egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Medium.ttf")).into());
    // Every icon and symbol (arrows, shapes, dingbats, emoji, maths) comes from one font, Kiln Icons (Noto Emoji + Noto Sans Symbols
    // 1/2 + Noto Sans Math merged, see tools/build_icon_font.py), placed FIRST in every family so icons never mix designs; it has no
    // letters, digits or punctuation, so text still comes from Inter / Chakra Petch. JetBrains Mono and egui's fonts stay as the last fallback.
    fonts.font_data.insert("icons".into(), egui::FontData::from_static(include_bytes!("../assets/fonts/KilnIcons.ttf")).into());
    let egui_fb: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut fb: Vec<String> = vec!["jbmono".into()]; fb.extend(egui_fb.iter().cloned());
    let with_fb = |first: &[&str]| -> Vec<String> { let mut v: Vec<String> = vec!["icons".to_string()]; v.extend(first.iter().map(|s| s.to_string())); for f in &fb { if !v.contains(f) { v.push(f.clone()); } } v };
    fonts.families.insert(FontFamily::Proportional, with_fb(&["inter"]));
    fonts.families.insert(FontFamily::Name("medium".into()), with_fb(&["inter-med", "inter"]));
    fonts.font_data.insert("petch".into(), egui::FontData::from_static(include_bytes!("../assets/fonts/ChakraPetch-Regular.ttf")).into());
    fonts.font_data.insert("petch-semi".into(), egui::FontData::from_static(include_bytes!("../assets/fonts/ChakraPetch-SemiBold.ttf")).into());
    fonts.families.insert(FontFamily::Name("display".into()), with_fb(&["petch", "inter"]));
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "jbmono".into());
    fonts.families.insert(semibold(), with_fb(&["inter-med", "inter"]));
    fonts.families.insert(FontFamily::Name("logo".into()), with_fb(&["petch-semi", "petch"]));
    { let mono = fonts.families.entry(FontFamily::Monospace).or_default(); mono.retain(|x| x != "icons"); mono.insert(0, "icons".into()); }
    ctx.set_fonts(fonts);

    // ---- text
    let mut style = (*ctx.global_style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(14.0, semibold())), (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)), (TextStyle::Button, FontId::new(13.0, FontFamily::Name("medium".into()))),
        (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)), (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
    ].into();
    // roomier than egui's defaults: 24 px controls, clear gaps between rows, so nothing reads as a wall of tiny buttons
    style.spacing.item_spacing = vec2(8.0, 6.0); style.spacing.button_padding = vec2(10.0, 4.0); style.spacing.interact_size = vec2(32.0, 26.0);
    style.spacing.slider_width = 120.0; style.spacing.slider_rail_height = 4.0; style.interaction.tooltip_delay = 0.35; style.spacing.indent = 16.0; style.spacing.scroll.bar_width = 10.0; style.spacing.scroll.floating = false; style.spacing.scroll.handle_min_length = 28.0;
    style.spacing.scroll.bar_inner_margin = 3.0; style.spacing.scroll.bar_outer_margin = 1.0; style.spacing.scroll.foreground_color = false;
    style.spacing.scroll.dormant_background_opacity = 0.5; style.spacing.scroll.active_background_opacity = 0.8; style.spacing.scroll.interact_background_opacity = 1.0;
    style.spacing.scroll.dormant_handle_opacity = 0.75; style.spacing.scroll.active_handle_opacity = 1.0; style.spacing.scroll.interact_handle_opacity = 1.0;
    style.spacing.menu_margin = egui::Margin::same(6); style.spacing.window_margin = egui::Margin::same(12);
    style.animation_time = 0.09;

    // ---- colour
    let v = &mut style.visuals; *v = egui::Visuals::dark();
    v.override_text_color = None; v.panel_fill = INK1; v.window_fill = INK2; v.extreme_bg_color = INK0; v.faint_bg_color = INK2; v.code_bg_color = INK0;
    v.window_stroke = Stroke::new(1.0, LINE); v.hyperlink_color = TEAL; v.warn_fg_color = WARN; v.error_fg_color = DANGER;
    v.window_corner_radius = CornerRadius::same(14); v.menu_corner_radius = CornerRadius::same(10);
    v.window_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(120) }; v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) };
    // selected = ember, dark enough for white text; the same pale stroke is the keyboard focus ring
    v.selection.bg_fill = Color32::from_rgb(214, 86, 24); v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(255, 240, 230));
    v.slider_trailing_fill = true; v.handle_shape = egui::style::HandleShape::Circle;
    v.weak_text_color = Some(BONE3); v.striped = false; v.text_cursor.stroke = Stroke::new(2.0, EMBER_HI);
    let r = CornerRadius::same(8); let edge = |al: u8| Stroke::new(1.0, Color32::from_white_alpha(al));
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = INK1; w.noninteractive.weak_bg_fill = INK1; w.noninteractive.bg_stroke = Stroke::new(1.0, LINE); w.noninteractive.fg_stroke = Stroke::new(1.0, BONE2); w.noninteractive.corner_radius = r;
    // controls are one clear step above the panel with a hairline edge, so a button looks like a button before it is hovered
    w.inactive.bg_fill = INK3; w.inactive.weak_bg_fill = INK3; w.inactive.bg_stroke = edge(14); w.inactive.fg_stroke = Stroke::new(1.0, BONE); w.inactive.corner_radius = r;
    w.hovered.bg_fill = Color32::from_rgb(73, 58, 54); w.hovered.weak_bg_fill = Color32::from_rgb(73, 58, 54); w.hovered.bg_stroke = edge(44); w.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE); w.hovered.corner_radius = r; w.hovered.expansion = 0.0;
    w.active.bg_fill = Color32::from_rgb(91, 72, 67); w.active.weak_bg_fill = Color32::from_rgb(91, 72, 67); w.active.bg_stroke = edge(70); w.active.fg_stroke = Stroke::new(1.5, Color32::WHITE); w.active.corner_radius = r; w.active.expansion = 0.0;
    w.open.bg_fill = INK2; w.open.weak_bg_fill = INK2; w.open.bg_stroke = Stroke::new(1.0, LINE); w.open.fg_stroke = Stroke::new(1.0, BONE); w.open.corner_radius = r;
    // Kiln is dark-only: pin the theme and use the same style for both slots, else an OS in light mode swaps in egui's light style (pale panels under cream text)
    let style: std::sync::Arc<egui::Style> = style.into(); ctx.set_style_of(egui::Theme::Dark, style.clone()); ctx.set_style_of(egui::Theme::Light, style); ctx.set_theme(egui::Theme::Dark);
}

/// A hairline rule (under titles, above status bars).
pub fn ember_line(ui: &egui::Ui, rect: Rect) { ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(rect.width(), rect.height().min(2.0))), 0.0, EMBER_DIM); }
/// The display face (Chakra Petch SemiBold): the wordmark, module names, section titles.
pub fn logo_font() -> FontFamily { FontFamily::Name("logo".into()) }
/// The kiln arch with its flame, centred on `c`; `s` 1.0 is about 30 px tall, `heat` 0..1 makes the flame a little taller.
pub fn kiln_mark(p: &Painter, c: Pos2, s: f32, heat: f32) {
    let mut arch = vec![pos2(c.x - 14.0 * s, c.y + 15.0 * s), pos2(c.x - 14.0 * s, c.y - 3.0 * s)];
    for i in 0..=14 { let t = std::f32::consts::PI * (1.0 - i as f32 / 14.0); arch.push(pos2(c.x + 14.0 * s * t.cos(), c.y - 3.0 * s - 14.0 * s * t.sin())); }
    arch.push(pos2(c.x + 14.0 * s, c.y + 15.0 * s));
    p.add(Shape::line(arch, Stroke::new(2.4 * s.max(0.7), BONE2)));
    let h = 1.0 + heat * 0.22; let q = |x: f32, y: f32| pos2(c.x + x * s, c.y + 13.0 * s - (13.0 - y) * s * h);
    p.add(Shape::convex_polygon(vec![q(0.0, -5.0), q(5.2, 5.0), q(2.6, 13.0), q(-2.6, 13.0), q(-5.2, 5.0)], EMBER, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![q(0.0, 2.0), q(2.4, 7.5), q(0.0, 13.0), q(-2.4, 7.5)], EMBER_HI, Stroke::NONE));
}

/// Kiln arch with a flame, plus the wordmark.
pub fn logo(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), egui::Sense::hover()); let p = ui.painter();
    let c = pos2(rect.min.x + 22.0, rect.center().y + 1.0); let s = 0.68;
    let mut arch = vec![pos2(c.x - 14.0 * s, c.y + 15.0 * s), pos2(c.x - 14.0 * s, c.y - 3.0 * s)];
    for i in 0..=12 { let t = std::f32::consts::PI * (1.0 - i as f32 / 12.0); arch.push(pos2(c.x + 14.0 * s * t.cos(), c.y - 3.0 * s - 14.0 * s * t.sin())); }
    arch.push(pos2(c.x + 14.0 * s, c.y + 15.0 * s));
    p.add(Shape::line(arch, Stroke::new(2.4, BONE2)));
        p.add(Shape::convex_polygon(vec![pos2(c.x, c.y - 3.0), pos2(c.x + 3.5, c.y + 4.0), pos2(c.x + 1.8, c.y + 9.0), pos2(c.x - 1.8, c.y + 9.0), pos2(c.x - 3.5, c.y + 4.0)], EMBER, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![pos2(c.x, c.y + 2.0), pos2(c.x + 1.6, c.y + 5.5), pos2(c.x, c.y + 9.0), pos2(c.x - 1.6, c.y + 5.5)], EMBER_HI, Stroke::NONE));
    p.text(pos2(rect.min.x + 38.0, rect.center().y), egui::Align2::LEFT_CENTER, "KILN", FontId::new(16.5, FontFamily::Name("logo".into())), BONE);
}

fn icon(p: &Painter, id: &str, c: Pos2, col: Color32) {
    let st = Stroke::new(1.6, col); let l = |a: (f32, f32), b: (f32, f32)| p.line_segment([pos2(c.x + a.0, c.y + a.1), pos2(c.x + b.0, c.y + b.1)], st);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    match id {
        "rig2d" => { p.circle_stroke(pt(-6.0, 6.0), 3.0, st); p.circle_stroke(pt(6.0, -6.0), 2.4, st); l((-4.0, 4.0), (4.0, -4.0)); l((1.0, 8.0), (7.0, 4.0)); }
        "build" => { p.add(Shape::closed_line(vec![pt(0.0, -9.0), pt(8.0, -4.5), pt(8.0, 4.5), pt(0.0, 9.0), pt(-8.0, 4.5), pt(-8.0, -4.5)], st)); l((0.0, 0.0), (0.0, 9.0)); l((0.0, 0.0), (8.0, -4.5)); l((0.0, 0.0), (-8.0, -4.5)); }
        "world" => { p.circle_stroke(pt(0.0, 1.0), 4.2, st); for k in 0..8 { let t = k as f32 * std::f32::consts::FRAC_PI_4; l((t.cos() * 6.5, 1.0 + t.sin() * 6.5), (t.cos() * 9.0, 1.0 + t.sin() * 9.0)); } }
        "animate" => { l((-9.0, 5.0), (9.0, 5.0)); for x in [-6.0f32, 0.0, 6.0] { p.add(Shape::convex_polygon(vec![pt(x, -4.0), pt(x + 3.0, -1.0), pt(x, 2.0), pt(x - 3.0, -1.0)], if x == 0.0 { col } else { a(col, 120) }, st)); } }
        "paint" => { for (i, j, f) in [(0, 0, true), (1, 0, false), (2, 0, false), (0, 1, false), (1, 1, true), (2, 1, false), (0, 2, false), (1, 2, false), (2, 2, true)] { let r = Rect::from_min_size(pt(-8.0 + i as f32 * 6.0, -8.0 + j as f32 * 6.0), vec2(5.0, 5.0)); if f { p.rect_filled(r, 0.0, col); } else { p.rect_stroke(r, 0.0, Stroke::new(1.0, a(col, 150)), StrokeKind::Inside); } } }
        "generate" => { let pts: Vec<Pos2> = (0..=16).map(|i| { let x = -9.0 + i as f32 * 1.125; pt(x, (i as f32 * 0.9).sin() * 4.0 * (1.0 - (i as f32 - 8.0).abs() / 12.0)) }).collect(); p.add(Shape::line(pts, st)); for (x, y) in [(-6.0, 7.0), (0.0, -8.0), (6.0, 7.0)] { p.circle_filled(pt(x, y), 1.4, col); } }
        "patterns" => { for (i, j) in [(0, 0), (1, 1)] { p.rect_filled(Rect::from_min_size(pt(-8.0 + i as f32 * 8.5, -8.0 + j as f32 * 8.5), vec2(7.5, 7.5)), 0.0, col); } for (i, j) in [(1, 0), (0, 1)] { p.rect_stroke(Rect::from_min_size(pt(-8.0 + i as f32 * 8.5, -8.0 + j as f32 * 8.5), vec2(7.5, 7.5)), 0.0, st, StrokeKind::Inside); } }
        "shaders" => { p.circle_stroke(pt(0.0, 0.0), 8.0, st); p.add(Shape::line((0..=6).map(|i| { let t = 3.6 + i as f32 * 0.35; pt(t.cos() * 5.0, t.sin() * 5.0) }).collect(), Stroke::new(1.4, col))); p.circle_filled(pt(-2.5, -2.5), 1.4, col); }
        "nodes" => { p.rect_stroke(Rect::from_min_size(pt(-9.0, -8.0), vec2(7.0, 5.0)), 1.0, st, StrokeKind::Inside); p.rect_stroke(Rect::from_min_size(pt(2.0, 3.0), vec2(7.0, 5.0)), 1.0, st, StrokeKind::Inside); p.add(Shape::line(vec![pt(-2.0, -5.5), pt(1.0, -5.5), pt(0.0, 5.5), pt(2.0, 5.5)], Stroke::new(1.2, col))); }
        "dialogue" => { p.add(Shape::closed_line(vec![pt(-9.0, -7.0), pt(9.0, -7.0), pt(9.0, 3.0), pt(0.0, 3.0), pt(-5.0, 8.0), pt(-4.0, 3.0), pt(-9.0, 3.0)], st)); for x in [-4.0, 0.0, 4.0] { p.circle_filled(pt(x, -2.0), 1.1, col); } }
        "music" => { p.add(Shape::ellipse_filled(pt(-3.0, 6.0), vec2(4.0, 3.0), col)); l((0.5, 6.0), (0.5, -8.0)); l((0.5, -8.0), (7.0, -4.0)); }
        "studio" => { p.rect_stroke(Rect::from_min_size(pt(-3.5, -9.0), vec2(7.0, 11.0)), 3.5, st, StrokeKind::Inside); l((-6.5, -1.0), (-6.5, 1.0)); l((6.5, -1.0), (6.5, 1.0)); p.add(Shape::line(vec![pt(-6.5, 1.0), pt(-4.5, 4.5), pt(0.0, 5.5), pt(4.5, 4.5), pt(6.5, 1.0)], st)); l((0.0, 5.5), (0.0, 9.0)); l((-4.0, 9.0), (4.0, 9.0)); }
        "daw" => { for (i, (x, w)) in [(-9.0f32, 7.0f32), (-1.0, 10.0), (-6.0, 6.0)].iter().enumerate() { p.rect_filled(Rect::from_min_size(pt(*x, -8.0 + i as f32 * 6.0), vec2(*w, 4.0)), 1.0, col); } l((3.0, -9.0), (3.0, 9.0)); }
        "font" => { l((-8.0, 7.0), (-2.5, -8.0)); l((-2.5, -8.0), (3.0, 7.0)); l((-6.0, 2.0), (1.0, 2.0)); p.circle_stroke(pt(6.5, 4.0), 2.6, st); l((9.2, 1.0), (9.2, 7.0)); }
        "library" => { for (i, (h, w)) in [(15.0, 4.5), (11.0, 4.5), (17.0, 4.5)].iter().enumerate() { let x = -8.0 + i as f32 * 6.0; p.rect_stroke(Rect::from_min_size(pt(x, 8.0 - h), vec2(*w, *h)), 0.0, st, StrokeKind::Inside); } }
        _ => { p.circle_stroke(c, 7.0, st); }
    }
}

/// Rail tab: vector icon + label. The current workspace is a raised pill with an ember marker on its left edge.
pub fn rail_button(ui: &mut egui::Ui, id: &str, label: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id, selected, 0.12); let hot = resp.hovered(); let pill = rect.shrink2(vec2(6.0, 1.0)); let p = ui.painter();
    if selected { p.rect_filled(pill, 6.0, INK3); } else if hot { p.rect_filled(pill, 6.0, INK2); }
    if t > 0.0 { let h = 14.0 * t; p.rect_filled(Rect::from_center_size(pos2(pill.min.x + 1.5, pill.center().y), vec2(3.0, h)), 1.5, EMBER); }
    if resp.has_focus() { p.rect_stroke(pill, 6.0, Stroke::new(1.0, BONE), StrokeKind::Inside); }
    let cx = if label.is_empty() { rect.center().x } else { rect.min.x + 23.0 };
    icon(p, id, pos2(cx, rect.center().y), if selected { EMBER_HI } else if hot { BONE } else { BONE2 });
    p.text(pos2(rect.min.x + 42.0, rect.center().y), egui::Align2::LEFT_CENTER, label, FontId::new(13.0, if selected { semibold() } else { FontFamily::Proportional }), if selected || hot { BONE } else { BONE2 });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 16px icon for an object kind (mesh / light / spawn / empty / bone / camera) drawn inline in lists.
pub fn kind_icon(ui: &mut egui::Ui, kind: &str, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover()); let p = ui.painter(); let c = rect.center(); let st = Stroke::new(1.3, col);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    match kind {
        "mesh" => { p.add(Shape::closed_line(vec![pt(0.0, -6.5), pt(5.6, -3.2), pt(5.6, 3.2), pt(0.0, 6.5), pt(-5.6, 3.2), pt(-5.6, -3.2)], st)); p.line_segment([pt(0.0, 0.0), pt(0.0, 6.5)], st); p.line_segment([pt(0.0, 0.0), pt(5.6, -3.2)], st); p.line_segment([pt(0.0, 0.0), pt(-5.6, -3.2)], st); }
        "light" => { p.circle_filled(c, 2.6, col); for k in 0..8 { let t = k as f32 * std::f32::consts::FRAC_PI_4; p.line_segment([pt(t.cos() * 4.4, t.sin() * 4.4), pt(t.cos() * 6.8, t.sin() * 6.8)], st); } }
        "spawn" => { p.add(Shape::convex_polygon(vec![pt(0.0, -6.5), pt(5.0, 6.0), pt(0.0, 3.0), pt(-5.0, 6.0)], a(col, 90), st)); }
        "bone" => { p.circle_stroke(pt(-4.5, 4.5), 2.4, st); p.circle_stroke(pt(4.5, -4.5), 1.8, st); p.line_segment([pt(-3.0, 3.0), pt(3.2, -3.2)], st); }
        "camera" => { p.rect_stroke(Rect::from_center_size(pt(-1.0, 0.0), vec2(9.0, 7.0)), 1.0, st, StrokeKind::Inside); p.add(Shape::closed_line(vec![pt(3.5, -1.5), pt(7.0, -3.5), pt(7.0, 3.5), pt(3.5, 1.5)], st)); }
        _ => { p.add(Shape::closed_line(vec![pt(0.0, -6.0), pt(6.0, 0.0), pt(0.0, 6.0), pt(-6.0, 0.0)], st)); }
    }
}
fn icon_button(ui: &mut egui::Ui, tip: &str, draw: impl FnOnce(&Painter, Pos2, bool)) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 18.0), egui::Sense::click()); let hot = resp.hovered();
    if hot { ui.painter().rect_filled(rect, 4.0, INK3); }
    draw(ui.painter(), rect.center(), hot); resp.on_hover_text(tip)
}
/// Eye toggle for visibility (open eye = visible).
pub fn eye_toggle(ui: &mut egui::Ui, on: bool) -> egui::Response {
    icon_button(ui, "Show / hide", |p, c, hot| { let col = if on { if hot { Color32::WHITE } else { BONE2 } } else { BONE3 }; let st = Stroke::new(1.3, col);
        if on { let pts: Vec<Pos2> = (0..=12).map(|i| { let t = i as f32 / 12.0; pos2(c.x - 7.0 + 14.0 * t, c.y - (t * std::f32::consts::PI).sin() * 4.2) }).chain((0..=12).rev().map(|i| { let t = i as f32 / 12.0; pos2(c.x - 7.0 + 14.0 * t, c.y + (t * std::f32::consts::PI).sin() * 4.2) })).collect(); p.add(Shape::closed_line(pts, st)); p.circle_filled(c, 2.2, col); }
        else { p.line_segment([pos2(c.x - 7.0, c.y), pos2(c.x + 7.0, c.y)], st); p.line_segment([pos2(c.x - 5.0, c.y + 3.0), pos2(c.x + 5.0, c.y + 3.0)], Stroke::new(1.0, a(col, 120))); } })
}
/// Collider state of a mesh row: 0 none (dim outline), 1 mesh + collider (solid green block), 2 collider only (hollow green wire box).
pub fn collider_toggle(ui: &mut egui::Ui, role: u8, tip: &str) -> egui::Response {
    icon_button(ui, tip, |p, c, hot| { let green = Color32::from_rgb(90, 225, 130); let col = match role { 0 => if hot { BONE2 } else { Color32::from_rgb(102, 81, 76) }, _ => green }; let st = Stroke::new(1.3, col);
        let r = Rect::from_center_size(c, vec2(10.0, 10.0)); p.rect_stroke(r, 1.0, st, StrokeKind::Inside);
        if role == 1 { p.rect_filled(r.shrink(2.5), 0.5, col); }
        if role == 2 { p.line_segment([r.left_top(), r.right_bottom()], Stroke::new(1.0, col)); p.line_segment([r.right_top(), r.left_bottom()], Stroke::new(1.0, col)); } })
}
/// The contents of a side panel. egui remembers a panel's size from what its contents used, so one row that is too wide would widen the panel for good:
/// here the contents get a child that cannot grow its parent. The panel only changes size when dragged. Whatever is too wide is clipped, and tests report it.
pub fn fixed_panel<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let rect = ui.max_rect(); let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(*ui.layout())); child.set_clip_rect(rect.intersect(ui.clip_rect()));
    // leaves room for a slider's value and label beside it, however narrow the panel is
    let sw = (rect.width() - 150.0).clamp(50.0, child.spacing().slider_width); child.spacing_mut().slider_width = sw;
    let r = add(&mut child);
    #[cfg(test)] { let over = child.min_rect().width() - rect.width(); if over > 1.0 { if let Ok(mut l) = PANEL_OVERFLOW.lock() { l.push((rect.left(), over)); } } }
    ui.advance_cursor_after_rect(rect); r
}
#[cfg(test)] pub static PANEL_OVERFLOW: std::sync::Mutex<Vec<(f32, f32)>> = std::sync::Mutex::new(Vec::new());
/// Tabs along the top of a panel: plain words with a line under the current one.
pub fn tab_bar(ui: &mut egui::Ui, items: &[&str], cur: usize) -> Option<usize> {
    let mut out = None; let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::hover()); let w = rect.width() / items.len().max(1) as f32; let line = ui.painter(); line.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, LINE));
    for (i, l) in items.iter().enumerate() { let r = Rect::from_min_size(rect.min + vec2(w * i as f32, 0.0), vec2(w, 30.0)); let resp = ui.interact(r, ui.scope_id().with(("tab_bar", i)), egui::Sense::click()); let on = i == cur; ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *l, FontId::new(13.0, if on { semibold() } else { FontFamily::Proportional }), if on { BONE } else if resp.hovered() { BONE } else { BONE2 }); if on { ui.painter().rect_filled(Rect::from_min_max(pos2(r.min.x + 6.0, r.max.y - 2.0), pos2(r.max.x - 6.0, r.max.y)), 1.0, EMBER); } else if resp.hovered() { ui.painter().rect_filled(r.shrink2(vec2(2.0, 3.0)), 6.0, a(BONE, 10)); } if resp.has_focus() { ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, BONE), StrokeKind::Inside); } if resp.clicked() { out = Some(i); } }
    out
}
/// Padlock toggle.
pub fn lock_toggle(ui: &mut egui::Ui, on: bool) -> egui::Response {
    icon_button(ui, "Lock / unlock: locked items cannot be picked or moved on the canvas", |p, c, hot| { let col = if on { EMBER_HI } else if hot { BONE2 } else { Color32::from_rgb(102, 81, 76) }; let st = Stroke::new(1.3, col);
        p.rect_stroke(Rect::from_min_size(pos2(c.x - 4.5, c.y - 1.0), vec2(9.0, 6.5)), 1.0, st, StrokeKind::Inside); if on { p.rect_filled(Rect::from_min_size(pos2(c.x - 4.5, c.y - 1.0), vec2(9.0, 6.5)), 1.0, a(col, 90)); }
        let top = if on { c.y - 5.5 } else { c.y - 6.5 }; p.line_segment([pos2(c.x - 2.8, c.y - 1.0), pos2(c.x - 2.8, top + 1.5)], st); p.line_segment([pos2(c.x + 2.8, c.y - 1.0), pos2(c.x + 2.8, if on { top + 1.5 } else { c.y - 3.5 })], st); p.line_segment([pos2(c.x - 2.8, top + 1.5), pos2(c.x + 2.8, top + 1.5)], st); })
}

/// Radio-style eye for the options of a switch folder: a ring, filled when this option is the one shown.
pub fn radio_eye(ui: &mut egui::Ui, on: bool) -> egui::Response {
    icon_button(ui, "show this option", |p, c, hot| { let col = if on { EMBER_HI } else if hot { BONE2 } else { BONE3 }; p.circle_stroke(c, 5.5, Stroke::new(1.3, col)); if on { p.circle_filled(c, 3.0, col); } })
}
/// Switch-folder icon for the layer tree: a folder tab with a three-way selector (one of the options lit).
pub fn switch_icon(ui: &mut egui::Ui, col: Color32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 16.0), egui::Sense::hover()); let p = ui.painter(); let c = rect.center(); let st = Stroke::new(1.3, col);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    p.add(Shape::closed_line(vec![pt(-8.0, 6.0), pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0)], st));
    for (i, x) in [-4.5f32, 0.0, 4.5].iter().enumerate() { if i == 1 { p.circle_filled(pt(*x, 1.5), 1.9, col); } else { p.circle_stroke(pt(*x, 1.5), 1.6, Stroke::new(1.0, a(col, 150))); } }
    resp.on_hover_text("Swap set: exactly one option is shown");
}
/// Drive-control icon: a slider track with a knob.
pub fn drive_icon(ui: &mut egui::Ui, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover()); let p = ui.painter(); let c = rect.center(); let st = Stroke::new(1.3, col);
    p.line_segment([pos2(c.x - 6.5, c.y), pos2(c.x + 6.5, c.y)], st); p.rect_filled(Rect::from_center_size(pos2(c.x + 2.0, c.y), vec2(4.0, 9.0)), 0.0, col);
}
// ---------------------------------------------------------------------------------------------------------------------------------------
// Toolbar glyphs (Rig 2D and friends): 16px vector icons drawn with the painter, same stroke language as the rail icons.
// ---------------------------------------------------------------------------------------------------------------------------------------
/// Draw the glyph `id` centred on `c` (about 16x16). Unknown ids draw a small ring.
pub fn glyph(p: &Painter, id: &str, c: Pos2, col: Color32) {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let st = Stroke::new(1.5, col); let thin = Stroke::new(1.1, col); let soft = a(col, 70);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    let l = |p0: (f32, f32), p1: (f32, f32), s: Stroke| p.line_segment([pt(p0.0, p0.1), pt(p1.0, p1.1)], s);
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| -> Vec<Pos2> { (0..=16).map(|i| { let t = a0 + (a1 - a0) * i as f32 / 16.0; pt(cx + r * t.cos(), cy + r * t.sin()) }).collect() };
    match id {
        "select" => { p.add(Shape::convex_polygon(vec![pt(-4.5, -7.5), pt(-4.5, 5.5), pt(-1.2, 2.4), pt(1.2, 7.8), pt(3.4, 6.8), pt(1.0, 1.8), pt(5.6, 1.8)], soft, st)); }
        // BUILD tools / edit modes
        "light" | "lamp" => { p.circle_stroke(pt(0.0, -1.5), 4.2, st); l((-2.0, 3.6), (2.0, 3.6), thin); l((-1.5, 5.6), (1.5, 5.6), thin); for k in 0..5 { let t = -PI + 0.35 + k as f32 * 0.6; p.line_segment([pt(t.cos() * 6.0, -1.5 + t.sin() * 6.0), pt(t.cos() * 7.8, -1.5 + t.sin() * 7.8)], thin); } }
        "cube" | "obj" => { let (f, t, r) = ([pt(-6.0, -2.0), pt(1.0, -2.0), pt(1.0, 6.0), pt(-6.0, 6.0)], [pt(-6.0, -2.0), pt(-2.0, -6.5), pt(5.0, -6.5), pt(1.0, -2.0)], [pt(1.0, -2.0), pt(5.0, -6.5), pt(5.0, 1.5), pt(1.0, 6.0)]);
            if id == "cube" { p.add(Shape::convex_polygon(f.to_vec(), soft, st)); p.add(Shape::convex_polygon(t.to_vec(), a(col, 40), st)); p.add(Shape::convex_polygon(r.to_vec(), a(col, 25), st)); } else { for q in [f, t, r] { p.add(Shape::closed_line(q.to_vec(), thin)); } } }
        "extrude" => { l((-6.0, 6.0), (6.0, 6.0), st); l((-6.0, 6.0), (-6.0, 2.0), thin); l((6.0, 6.0), (6.0, 2.0), thin); l((-6.0, 2.0), (6.0, 2.0), thin); l((0.0, 2.0), (0.0, -7.0), st); l((0.0, -7.0), (-3.0, -4.0), st); l((0.0, -7.0), (3.0, -4.0), st); }
        "inset" => { for (a, b, s) in [(6.5, 6.5, st), (3.0, 3.0, thin)] { l((-a, -b), (a, -b), s); l((a, -b), (a, b), s); l((a, b), (-a, b), s); l((-a, b), (-a, -b), s); } }
        "bevel" => { l((-7.0, 6.0), (-1.0, 6.0), st); l((-1.0, 6.0), (6.0, -1.0), st); l((6.0, -1.0), (6.0, -7.0), st); l((-1.0, 6.0), (6.0, 6.0), thin); l((6.0, 6.0), (6.0, -1.0), thin); }
        "loopcut" => { l((-6.5, -6.0), (6.5, -6.0), thin); l((-6.5, 6.0), (6.5, 6.0), thin); l((-6.5, -6.0), (-6.5, 6.0), thin); l((6.5, -6.0), (6.5, 6.0), thin); l((0.0, -8.0), (0.0, 8.0), st); }
        "hole" => { l((-6.5, -6.5), (6.5, -6.5), thin); l((6.5, -6.5), (6.5, 6.5), thin); l((6.5, 6.5), (-6.5, 6.5), thin); l((-6.5, 6.5), (-6.5, -6.5), thin); p.circle_stroke(pt(0.0, 0.0), 3.6, st); }
        "subdiv" => { l((-6.5, -6.5), (6.5, -6.5), st); l((6.5, -6.5), (6.5, 6.5), st); l((6.5, 6.5), (-6.5, 6.5), st); l((-6.5, 6.5), (-6.5, -6.5), st); l((0.0, -6.5), (0.0, 6.5), thin); l((-6.5, 0.0), (6.5, 0.0), thin); }
        "collider" => { for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { l((a * 7.0, b * 7.0), (a * 3.0, b * 7.0), st); l((a * 7.0, b * 7.0), (a * 7.0, b * 3.0), st); } p.circle_stroke(pt(0.0, 0.0), 2.2, thin); }
        "fog" => { l((-7.0, -4.0), (3.0, -4.0), st); l((-4.0, 0.0), (7.0, 0.0), st); l((-7.0, 4.0), (4.0, 4.0), st); }
        "merge" => { l((-6.5, -6.5), (0.0, 1.0), st); l((6.5, -6.5), (0.0, 1.0), st); l((0.0, 1.0), (0.0, 7.0), st); p.circle_stroke(pt(0.0, 1.0), 2.0, thin); }
        "separate" => { for (x, y) in [(-3.5, -3.5), (3.5, 3.5)] { l((x - 3.0, y - 3.0), (x + 3.0, y - 3.0), st); l((x + 3.0, y - 3.0), (x + 3.0, y + 3.0), st); l((x + 3.0, y + 3.0), (x - 3.0, y + 3.0), st); l((x - 3.0, y + 3.0), (x - 3.0, y - 3.0), st); } }
        "mirror" => { l((0.0, -8.0), (0.0, 8.0), thin); l((-2.5, -5.0), (-2.5, 5.0), st); l((-2.5, 5.0), (-7.0, 5.0), st); l((-7.0, 5.0), (-2.5, -5.0), st); l((2.5, -5.0), (2.5, 5.0), thin); l((2.5, 5.0), (7.0, 5.0), thin); l((7.0, 5.0), (2.5, -5.0), thin); }
        "linked" => { p.circle_stroke(pt(-3.5, 0.0), 3.5, st); p.circle_stroke(pt(3.5, 0.0), 3.5, st); }
        "grow" => { l((-2.5, -2.5), (2.5, -2.5), st); l((2.5, -2.5), (2.5, 2.5), st); l((2.5, 2.5), (-2.5, 2.5), st); l((-2.5, 2.5), (-2.5, -2.5), st); for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { l((a * 4.0, b * 4.0), (a * 7.0, b * 7.0), thin); } }
        "invert" => { p.circle_stroke(pt(0.0, 0.0), 6.5, st); p.circle_filled(pt(-2.0, 0.0), 3.5, col); l((0.0, -6.5), (0.0, 6.5), thin); }
        "uv" => { l((-6.5, -6.5), (6.5, -6.5), thin); l((6.5, -6.5), (6.5, 6.5), thin); l((6.5, 6.5), (-6.5, 6.5), thin); l((-6.5, 6.5), (-6.5, -6.5), thin); l((-3.5, 3.5), (3.5, 2.0), st); l((3.5, 2.0), (1.5, -3.5), st); l((1.5, -3.5), (-3.5, 3.5), st); }
        "knife" => { l((-7.0, 7.0), (-2.0, 2.0), Stroke::new(2.4, col)); l((-2.0, 2.0), (7.0, -7.0), st); l((-2.0, 2.0), (2.0, 3.5), thin); l((2.0, 3.5), (7.0, -7.0), thin); }
        "room" => { p.add(Shape::line(vec![pt(-7.0, -5.0), pt(-7.0, 6.0), pt(7.0, 6.0), pt(7.0, -5.0)], st)); p.add(Shape::line(vec![pt(-7.0, 6.0), pt(-3.0, 2.0), pt(3.0, 2.0), pt(7.0, 6.0)], thin)); l((-3.0, 2.0), (-3.0, -6.0), thin); l((3.0, 2.0), (3.0, -6.0), thin); }
        "move" => { for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] { l((0.0, 0.0), (dx * 7.0, dy * 7.0), st); let (ex, ey) = (dx * 7.0, dy * 7.0); p.add(Shape::convex_polygon(vec![pt(ex, ey), pt(ex - dx * 3.0 - dy * 2.5, ey - dy * 3.0 - dx * 2.5), pt(ex - dx * 3.0 + dy * 2.5, ey - dy * 3.0 + dx * 2.5)], col, Stroke::NONE)); } }
        "rotate" => { p.add(Shape::line(arc(0.0, 0.0, 6.0, -0.4, PI * 1.55), st)); let e = pt(6.0 * (-0.4f32).cos(), 6.0 * (-0.4f32).sin()); p.add(Shape::convex_polygon(vec![e + vec2(-3.4, -1.0), e + vec2(2.6, -2.6), e + vec2(0.6, 3.2)], col, Stroke::NONE)); }
        "scale" => { p.rect_stroke(Rect::from_min_max(pt(-7.0, -1.0), pt(1.0, 7.0)), 0.0, thin, StrokeKind::Inside); l((-2.0, 2.0), (6.5, -6.5), st); p.add(Shape::convex_polygon(vec![pt(7.0, -7.0), pt(1.5, -6.5), pt(6.5, -1.5)], col, Stroke::NONE)); }
        "pose" => { p.circle_stroke(pt(0.0, -5.5), 2.2, st); l((0.0, -3.2), (0.0, 2.5), st); l((0.0, -1.5), (-5.0, -4.0), st); l((0.0, -1.5), (5.0, 0.5), st); l((0.0, 2.5), (-3.5, 7.5), st); l((0.0, 2.5), (4.0, 7.0), st); }
        "brush" | "paint3d" => { l((5.5, -7.0), (-1.0, 0.5), Stroke::new(2.2, col)); p.add(Shape::convex_polygon(vec![pt(-1.5, 0.0), pt(1.0, 2.2), pt(-2.5, 7.0), pt(-6.5, 6.5)], soft, st)); if id == "paint3d" { p.circle_stroke(pt(3.5, 4.0), 3.2, thin); } }
        "vcolor" => { p.add(Shape::closed_line(vec![pt(0.0, -6.5), pt(6.5, 5.5), pt(-6.5, 5.5)], thin)); p.circle_filled(pt(0.0, -6.5), 2.3, Color32::from_rgb(240, 96, 74)); p.circle_filled(pt(6.5, 5.5), 2.3, Color32::from_rgb(110, 200, 120)); p.circle_filled(pt(-6.5, 5.5), 2.3, Color32::from_rgb(90, 140, 240)); }
        "face" => { p.add(Shape::convex_polygon(vec![pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)], a(col, 120), thin)); }
        "edge" => { p.add(Shape::closed_line(vec![pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)], Stroke::new(1.0, a(col, 90)))); l((5.0, -6.0), (6.0, 5.0), Stroke::new(2.4, col)); }
        "vertex" => { p.add(Shape::closed_line(vec![pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)], Stroke::new(1.0, a(col, 90)))); for q in [pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)] { p.circle_filled(q, 2.0, col); } }
        "bone" | "bones" => { p.add(Shape::convex_polygon(vec![pt(-6.0, 6.0), pt(-2.2, 0.8), pt(6.0, -6.0), pt(0.8, 2.2)], soft, thin)); p.circle_filled(pt(-6.0, 6.0), 2.4, col); p.circle_stroke(pt(6.0, -6.0), 1.6, thin); }
        "mesh" => { p.add(Shape::closed_line(vec![pt(0.0, -7.5), pt(7.5, 6.0), pt(-7.5, 6.0)], st)); l((-3.7, -0.8), (3.7, -0.8), thin); l((-3.7, -0.8), (0.0, 6.0), thin); l((3.7, -0.8), (0.0, 6.0), thin); for (x, y) in [(0.0, -7.5), (7.5, 6.0), (-7.5, 6.0)] { p.circle_filled(pt(x, y), 1.5, col); } }
        "weights" => { p.circle_stroke(pt(0.0, 0.0), 7.0, thin); p.circle_filled(pt(0.0, 0.0), 4.6, a(col, 55)); p.circle_filled(pt(0.0, 0.0), 2.4, col); }
        "pivot" => { p.circle_stroke(pt(0.0, 0.0), 4.0, st); l((0.0, -8.0), (0.0, -5.0), st); l((0.0, 5.0), (0.0, 8.0), st); l((-8.0, 0.0), (-5.0, 0.0), st); l((5.0, 0.0), (8.0, 0.0), st); p.circle_filled(pt(0.0, 0.0), 1.2, col); }
        "liquid" => { let mut v = vec![pt(0.0, -8.0)]; v.extend(arc(0.0, 2.2, 5.2, -0.45, PI + 0.45).into_iter().rev()); p.add(Shape::convex_polygon(v, soft, st)); p.circle_filled(pt(-1.8, 3.2), 1.1, a(col, 160)); }
        "text" => { l((-6.0, -6.0), (6.0, -6.0), st); l((0.0, -6.0), (0.0, 6.0), st); l((-2.5, 6.0), (2.5, 6.0), thin); }
        "mask" => { p.rect_stroke(Rect::from_center_size(c, vec2(15.0, 12.0)), 1.0, st, StrokeKind::Inside); p.circle_filled(c, 4.2, soft); p.circle_stroke(c, 4.2, thin); }
        "assets" => { p.rect_stroke(Rect::from_center_size(c, vec2(15.0, 12.0)), 1.0, st, StrokeKind::Inside); p.add(Shape::line(vec![pt(-6.5, 4.0), pt(-2.5, -1.0), pt(0.5, 2.5), pt(3.0, 0.0), pt(6.5, 4.0)], thin)); p.circle_filled(pt(3.5, -2.8), 1.3, col); }
        "onion" => { p.circle_stroke(pt(-3.0, 0.0), 5.2, Stroke::new(1.2, a(col, 120))); p.circle_stroke(pt(3.0, 0.0), 5.2, st); }
        "play" => { p.add(Shape::convex_polygon(vec![pt(-4.5, -6.5), pt(6.0, 0.0), pt(-4.5, 6.5)], col, Stroke::NONE)); }
        "stop" => { p.rect_filled(Rect::from_center_size(c, vec2(11.0, 11.0)), 0.0, col); }
        "key" => { p.add(Shape::convex_polygon(vec![pt(0.0, -6.5), pt(5.5, 0.0), pt(0.0, 6.5), pt(-5.5, 0.0)], soft, st)); }
        "loop" => { p.add(Shape::line(arc(0.0, 0.0, 5.6, -0.6, TAU - 1.0), st)); let e = pt(5.6 * (-0.6f32).cos(), 5.6 * (-0.6f32).sin()); p.add(Shape::convex_polygon(vec![e + vec2(-3.0, -2.6), e + vec2(3.2, -1.2), e + vec2(-0.6, 3.4)], col, Stroke::NONE)); }
        "curve" => { p.add(Shape::line((0..=16).map(|i| { let t = i as f32 / 16.0; pt(-7.0 + 14.0 * t, 6.0 - 12.0 * (t * t * (3.0 - 2.0 * t))) }).collect(), st)); p.circle_filled(pt(-7.0, 6.0), 1.6, col); p.circle_filled(pt(7.0, -6.0), 1.6, col); }
        "dope" => { for (i, y) in [-5.5f32, 0.0, 5.5].iter().enumerate() { l((-8.0, *y), (8.0, *y), Stroke::new(1.0, a(col, 90))); let x = [-3.5f32, 2.5, -0.5][i]; p.add(Shape::convex_polygon(vec![pt(x, y - 2.8), pt(x + 2.8, *y), pt(x, y + 2.8), pt(x - 2.8, *y)], col, Stroke::NONE)); } }
        "lock" => { p.rect_filled(Rect::from_min_size(pt(-5.0, -0.5), vec2(10.0, 7.5)), 1.0, soft); p.rect_stroke(Rect::from_min_size(pt(-5.0, -0.5), vec2(10.0, 7.5)), 1.0, st, StrokeKind::Inside); p.add(Shape::line(arc(0.0, -1.0, 3.2, PI, TAU), st)); }
        "eye" => { let top: Vec<Pos2> = (0..=12).map(|i| { let t = i as f32 / 12.0; pt(-8.0 + 16.0 * t, -(t * PI).sin() * 5.0) }).collect(); let bot: Vec<Pos2> = (0..=12).rev().map(|i| { let t = i as f32 / 12.0; pt(-8.0 + 16.0 * t, (t * PI).sin() * 5.0) }).collect(); p.add(Shape::closed_line(top.into_iter().chain(bot).collect(), thin)); p.circle_filled(c, 2.4, col); }
        "group" => { p.add(Shape::convex_polygon(vec![pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0), pt(-8.0, 6.0)], soft, st)); }
        "effect" => { p.add(Shape::convex_polygon(vec![pt(0.0, -8.0), pt(1.9, -1.9), pt(8.0, 0.0), pt(1.9, 1.9), pt(0.0, 8.0), pt(-1.9, 1.9), pt(-8.0, 0.0), pt(-1.9, -1.9)], soft, thin)); p.circle_filled(pt(5.5, -5.5), 1.2, col); }
        "open" => { p.add(Shape::closed_line(vec![pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(6.0, -3.0), pt(6.0, 6.0), pt(-8.0, 6.0)], st)); p.add(Shape::line(vec![pt(-8.0, 6.0), pt(-5.0, 0.0), pt(8.5, 0.0), pt(6.0, 6.0)], thin)); }
        "fit" => { for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { p.add(Shape::line(vec![pt(sx * 7.0, sy * 3.0), pt(sx * 7.0, sy * 7.0), pt(sx * 3.0, sy * 7.0)], st)); } p.rect_filled(Rect::from_center_size(c, vec2(5.0, 5.0)), 0.0, soft); }
        "export" => { l((0.0, 3.5), (0.0, -7.0), st); p.add(Shape::line(vec![pt(-3.5, -3.5), pt(0.0, -7.2), pt(3.5, -3.5)], st)); p.add(Shape::line(vec![pt(-7.0, 1.0), pt(-7.0, 7.0), pt(7.0, 7.0), pt(7.0, 1.0)], st)); }
        "import" => { l((0.0, -7.0), (0.0, 3.5), st); p.add(Shape::line(vec![pt(-3.5, 0.2), pt(0.0, 3.8), pt(3.5, 0.2)], st)); p.add(Shape::line(vec![pt(-7.0, 1.0), pt(-7.0, 7.0), pt(7.0, 7.0), pt(7.0, 1.0)], st)); }
        "setup" => { p.circle_stroke(pt(0.0, -5.5), 2.4, st); l((0.0, -3.0), (0.0, 3.0), st); l((-5.0, -0.5), (5.0, -0.5), st); l((0.0, 3.0), (-3.5, 8.0), st); l((0.0, 3.0), (3.5, 8.0), st); }
        "animate" => icon(p, "animate", c, col),
        "undo" | "redo" => { let f = if id == "redo" { -1.0 } else { 1.0 }; let v: Vec<Pos2> = arc(0.0, 1.0, 5.5, -FRAC_PI_2 * 1.2, FRAC_PI_2 * 1.0).into_iter().map(|q| pos2(c.x + (q.x - c.x) * f, q.y)).collect(); p.add(Shape::line(v, st)); let tip = pt(-5.0 * f, -4.0); p.add(Shape::convex_polygon(vec![tip + vec2(2.0 * f, -3.2), tip + vec2(-2.2 * f, 0.4), tip + vec2(2.8 * f, 2.6)], col, Stroke::NONE)); }
        "delete" => { l((-5.5, -3.5), (5.5, -3.5), st); l((-2.0, -5.5), (2.0, -5.5), st); p.add(Shape::closed_line(vec![pt(-4.5, -3.5), pt(-3.8, 7.0), pt(3.8, 7.0), pt(4.5, -3.5)], st)); l((-1.4, -1.0), (-1.2, 4.5), thin); l((1.4, -1.0), (1.2, 4.5), thin); }
        "duplicate" => { p.rect_stroke(Rect::from_min_size(pt(-7.0, -7.0), vec2(9.5, 9.5)), 0.0, thin, StrokeKind::Inside); p.rect_filled(Rect::from_min_size(pt(-2.5, -2.5), vec2(9.5, 9.5)), 0.0, soft); p.rect_stroke(Rect::from_min_size(pt(-2.5, -2.5), vec2(9.5, 9.5)), 0.0, st, StrokeKind::Inside); }
        "layers" => { for (k, o) in [4.0f32, 0.0, -4.0].iter().enumerate() { let cl = if k == 2 { col } else { a(col, 150) }; p.add(Shape::closed_line(vec![pt(0.0, o - 3.2), pt(7.5, *o), pt(0.0, o + 3.2), pt(-7.5, *o)], Stroke::new(1.2, cl))); } }
        "box" => { p.rect_filled(Rect::from_center_size(c, vec2(13.0, 10.0)), 0.0, a(col, 40)); p.rect_stroke(Rect::from_center_size(c, vec2(13.0, 10.0)), 0.0, Stroke::new(1.3, col), StrokeKind::Inside); }
        "physics" => { p.add(Shape::line((0..=14).map(|i| { let t = i as f32 / 14.0; pt(-7.0 + 14.0 * t, (t * 3.0 * PI).sin() * 4.5 * (1.0 - t * 0.5)) }).collect(), st)); }
        "grid" => { for k in [-4.0f32, 0.0, 4.0] { l((k, -7.0), (k, 7.0), thin); l((-7.0, k), (7.0, k), thin); } }
        "plus" => { l((0.0, -6.0), (0.0, 6.0), st); l((-6.0, 0.0), (6.0, 0.0), st); }
        // small-button marks: chevrons, close, minus (one stroke weight, so every panel's arrows match)
        "up" | "down" | "left" | "right" => { let k = |x: f32, y: f32| match id { "up" => (x, -y), "left" => (-y, x), "right" => (y, x), _ => (x, y) }; p.add(Shape::line(vec![pt(k(-4.5, -2.2).0, k(-4.5, -2.2).1), pt(k(0.0, 2.6).0, k(0.0, 2.6).1), pt(k(4.5, -2.2).0, k(4.5, -2.2).1)], Stroke::new(1.7, col))); }
        "close" => { l((-4.2, -4.2), (4.2, 4.2), Stroke::new(1.7, col)); l((4.2, -4.2), (-4.2, 4.2), Stroke::new(1.7, col)); }
        "minus" => { l((-6.0, 0.0), (6.0, 0.0), st); }
        // Level tools: clip (a brush sliced by a dashed plane), measure (tape), poly shape (outline with points), sculpt (hill and brush ring), scatter (dots), entity (diamond), trigger (dashed box)
        "clip" => { p.add(Shape::closed_line(vec![pt(-7.0, -6.0), pt(7.0, -6.0), pt(7.0, 6.0), pt(-7.0, 6.0)], thin)); for k in 0..4 { let t = k as f32 / 4.0; let (x0, y0) = (-9.0 + 18.0 * t, 9.0 - 18.0 * t); l((x0, y0), (x0 + 2.6, y0 - 2.6), st); } }
        "measure" => { p.rect_stroke(Rect::from_min_size(pt(-8.0, -3.0), vec2(16.0, 6.0)), 1.0, st, StrokeKind::Inside); for k in 0..5 { let x = -6.0 + k as f32 * 3.0; l((x, -3.0), (x, if k % 2 == 0 { 0.5 } else { -0.8 }), thin); } }
        "poly" => { let q = [pt(-7.0, 5.0), pt(-5.0, -6.0), pt(3.0, -4.0), pt(7.0, 2.0), pt(1.0, 6.5)]; p.add(Shape::closed_line(q.to_vec(), st)); for v in q { p.circle_filled(v, 1.7, col); } }
        "sculpt" => { p.add(Shape::line((0..=14).map(|i| { let t = i as f32 / 14.0; pt(-8.0 + 16.0 * t, 5.0 - (t * PI).sin().powf(1.6) * 9.0) }).collect(), st)); l((-8.0, 6.0), (8.0, 6.0), thin); }
        "scatter" => { for (x, y, r) in [(-5.0f32, -4.0f32, 1.8f32), (3.0, -6.0, 1.4), (6.0, 1.0, 1.8), (-1.0, 2.0, 2.2), (-6.5, 5.0, 1.3), (3.5, 6.0, 1.3)] { p.circle_filled(pt(x, y), r, col); } }
        "entity" => { p.add(Shape::convex_polygon(vec![pt(0.0, -7.5), pt(7.0, 0.0), pt(0.0, 7.5), pt(-7.0, 0.0)], soft, st)); p.circle_filled(c, 1.8, col); }
        "trigger" => { for (a0, b0) in [((-7.0, -7.0), (-2.0, -7.0)), ((2.0, -7.0), (7.0, -7.0)), ((7.0, -7.0), (7.0, -2.0)), ((7.0, 2.0), (7.0, 7.0)), ((7.0, 7.0), (2.0, 7.0)), ((-2.0, 7.0), (-7.0, 7.0)), ((-7.0, 7.0), (-7.0, 2.0)), ((-7.0, -2.0), (-7.0, -7.0))] { l(a0, b0, st); } p.circle_filled(c, 2.0, col); }
        "decal" => { p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 14.0)), 1.0, thin, StrokeKind::Inside); p.circle_filled(pt(-1.0, 1.0), 4.0, soft); p.circle_stroke(pt(-1.0, 1.0), 4.0, st); p.circle_filled(pt(4.0, -4.0), 1.4, col); }
        "menu" => { for y in [-4.5f32, 0.0, 4.5] { l((-6.5, y), (6.5, y), st); } }
        "wind" => { for (y, len) in [(-4.5f32, 12.0f32), (0.0, 15.0), (4.5, 10.0)] { p.add(Shape::line((0..=10).map(|i| { let t = i as f32 / 10.0; pt(-7.5 + len * t, y - (t * 5.0).sin() * 1.4) }).collect(), st)); } p.circle_filled(pt(6.0, -4.5), 1.1, col); }
        "camera" => { p.rect_stroke(Rect::from_center_size(pt(-1.5, 0.0), vec2(11.0, 9.0)), 1.5, st, StrokeKind::Inside); p.add(Shape::convex_polygon(vec![pt(4.5, -1.5), pt(8.5, -4.0), pt(8.5, 4.0), pt(4.5, 1.5)], soft, thin)); p.circle_filled(pt(-1.5, 0.0), 1.7, col); }
        "camview" => { for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { p.add(Shape::line(vec![pt(sx * 7.5, sy * 3.0), pt(sx * 7.5, sy * 5.5), pt(sx * 4.5, sy * 5.5)], st)); } p.circle_stroke(c, 2.0, thin); }
        "anchor" => { p.circle_stroke(pt(0.0, -5.0), 2.0, st); l((0.0, -3.0), (0.0, 6.0), st); l((-3.0, -0.5), (3.0, -0.5), thin); p.add(Shape::line(arc(0.0, 1.0, 6.0, 0.2, PI - 0.2), st)); }
        "fxlayer" => { p.rect_stroke(Rect::from_min_size(pt(-8.0, -1.0), vec2(16.0, 7.5)), 1.0, thin, StrokeKind::Inside); p.add(Shape::convex_polygon(vec![pt(0.0, -8.5), pt(1.4, -4.4), pt(5.5, -3.0), pt(1.4, -1.6), pt(0.0, 2.5), pt(-1.4, -1.6), pt(-5.5, -3.0), pt(-1.4, -4.4)], soft, st)); }
        "filter" => { p.circle_stroke(pt(-2.5, 0.0), 5.5, st); p.circle_filled(pt(2.5, 0.0), 5.5, soft); p.circle_stroke(pt(2.5, 0.0), 5.5, thin); }
        "blend" => { p.circle_filled(pt(-2.5, 0.0), 4.8, a(col, 110)); p.circle_stroke(pt(2.5, 0.0), 4.8, thin); }
        "switch" => { p.add(Shape::closed_line(vec![pt(-8.0, 6.0), pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0)], thin)); for (i, x) in [-4.5f32, 0.0, 4.5].iter().enumerate() { if i == 1 { p.circle_filled(pt(*x, 1.5), 1.9, col); } else { p.circle_stroke(pt(*x, 1.5), 1.6, Stroke::new(1.0, a(col, 150))); } } }
        "create" => { p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 14.0)), 2.0, thin, StrokeKind::Inside); l((0.0, -4.0), (0.0, 4.0), st); l((-4.0, 0.0), (4.0, 0.0), st); }
        "overlays" => { p.rect_stroke(Rect::from_min_size(pt(-7.5, -7.5), vec2(11.0, 11.0)), 1.0, thin, StrokeKind::Inside); p.rect_filled(Rect::from_min_size(pt(-3.5, -3.5), vec2(11.0, 11.0)), 1.0, soft); p.rect_stroke(Rect::from_min_size(pt(-3.5, -3.5), vec2(11.0, 11.0)), 1.0, st, StrokeKind::Inside); }
        "wire" => { p.add(Shape::closed_line(vec![pt(-7.0, -6.0), pt(7.0, -6.0), pt(7.0, 6.0), pt(-7.0, 6.0)], thin)); l((-7.0, -6.0), (7.0, 6.0), thin); l((0.0, -6.0), (0.0, 6.0), thin); l((-7.0, 0.0), (7.0, 0.0), thin); for (x, y) in [(-7.0, -6.0), (7.0, 6.0), (0.0, 0.0)] { p.circle_filled(pt(x, y), 1.5, col); } }
        "pen" => { p.add(Shape::closed_line(vec![pt(-7.0, 7.0), pt(-6.0, 2.5), pt(3.0, -6.5), pt(6.5, -3.0), pt(-2.5, 6.0)], thin)); l((0.5, -4.0), (4.0, -0.5), thin); }
        "nib" => { p.add(Shape::closed_line(vec![pt(0.0, 8.0), pt(-5.0, -0.5), pt(-3.0, -7.5), pt(3.0, -7.5), pt(5.0, -0.5)], thin)); l((0.0, 8.0), (0.0, 1.0), thin); p.circle_filled(pt(0.0, -0.5), 1.5, col); }
        "eraser" => { p.add(Shape::closed_line(vec![pt(-8.0, 2.0), pt(0.0, -6.0), pt(7.0, 1.0), pt(1.0, 7.0), pt(-3.0, 7.0)], thin)); l((-4.0, -2.0), (3.0, 5.0), thin); l((-3.0, 7.0), (8.0, 7.0), thin); }
        "bucket" => { p.add(Shape::closed_line(vec![pt(-6.0, -2.5), pt(5.0, -2.5), pt(3.5, 7.0), pt(-4.5, 7.0)], thin)); p.add(Shape::line(vec![pt(-6.0, -2.5), pt(-0.5, -8.0), pt(5.0, -2.5)], thin)); p.rect_filled(Rect::from_min_max(pt(-5.0, 2.0), pt(4.2, 6.5)), 0.0, soft); }
        "sparkle" => { for (x, y, r) in [(-3.0f32, -2.0f32, 5.0f32), (4.5, 4.0, 3.0)] { p.add(Shape::convex_polygon(vec![pt(x, y - r), pt(x + r * 0.28, y - r * 0.28), pt(x + r, y), pt(x + r * 0.28, y + r * 0.28), pt(x, y + r), pt(x - r * 0.28, y + r * 0.28), pt(x - r, y), pt(x - r * 0.28, y - r * 0.28)], soft, thin)); } }
        _ => { p.circle_stroke(c, 5.0, st); }
    }
}
/// The ember accent at alpha `al` (chips, washes).
pub fn a_ember(al: u8) -> Color32 { a(EMBER, al) }

/// Square icon button for toolbars. `selected` = ember-tinted pill. Tooltip: title + shortcut, then a one-line description.
pub fn tool_button(ui: &mut egui::Ui, id: &str, selected: bool, title: &str, shortcut: &str, desc: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), egui::Sense::click()); resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, title)); let p = ui.painter(); let on = ui.is_enabled(); let hot = resp.hovered() && on; let down = resp.is_pointer_button_down_on() && on;
    if selected { p.rect_filled(rect, 6.0, a(EMBER, 30)); p.rect_stroke(rect, 6.0, Stroke::new(1.0, a(EMBER, 110)), StrokeKind::Inside); }
    else if down { p.rect_filled(rect, 6.0, Color32::from_rgb(91, 72, 67)); } else if hot { p.rect_filled(rect, 6.0, INK3); }
    if resp.has_focus() { p.rect_stroke(rect, 6.0, Stroke::new(1.0, BONE), StrokeKind::Inside); }
    let col = if !on { a(BONE3, 150) } else if selected { EMBER_HI } else if hot { Color32::WHITE } else { BONE2 };
    glyph(p, id, rect.center() - vec2(0.0, 0.5), col);
    resp.on_hover_ui(|ui| { ui.horizontal(|ui| { ui.label(egui::RichText::new(title).font(FontId::new(13.0, semibold())).color(BONE)); if !shortcut.is_empty() { ui.label(egui::RichText::new(shortcut).monospace().color(BONE3)); } }); if !desc.is_empty() { ui.label(egui::RichText::new(desc).small().color(BONE2)); } })
}
/// Icon + text toggle (mode switch, menu buttons). Same look as `tool_button` but wider.
pub fn icon_text_button(ui: &mut egui::Ui, id: &str, text: &str, selected: bool, tip: &str) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::new(13.0, semibold()), BONE); let w = 35.0 + gal.size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), egui::Sense::click()); resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, text)); let p = ui.painter(); let hot = resp.hovered(); let down = resp.is_pointer_button_down_on();
    if selected { p.rect_filled(rect, 6.0, a(EMBER, 30)); p.rect_stroke(rect, 6.0, Stroke::new(1.0, a(EMBER, 110)), StrokeKind::Inside); }
    else if down { p.rect_filled(rect, 6.0, Color32::from_rgb(91, 72, 67)); } else if hot { p.rect_filled(rect, 6.0, INK3); }
    if resp.has_focus() { p.rect_stroke(rect, 6.0, Stroke::new(1.0, BONE), StrokeKind::Inside); }
    let col = if selected { EMBER_HI } else if hot { Color32::WHITE } else { BONE2 };
    glyph(p, id, pos2(rect.min.x + 15.0, rect.center().y - 0.5), col);
    p.text(pos2(rect.min.x + 28.0, rect.center().y), egui::Align2::LEFT_CENTER, text, FontId::new(13.0, semibold()), if selected { BONE } else { col });
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

// ---- semantic tokens (shell toasts, Library / Dialogue / Music)
/// Side-panel background.
pub const PANEL_BG: Color32 = Color32::from_rgb(27, 21, 20);
/// Card / list-row backgrounds: idle, hovered, selected.
pub const CARD: Color32 = Color32::from_rgb(35, 28, 26);
pub const CARD_HOVER: Color32 = Color32::from_rgb(45, 36, 34);
pub const CARD_SEL: Color32 = Color32::from_rgb(78, 46, 32);
/// Recessed wells: thumbnails, portraits, waveform backgrounds.
pub const WELL: Color32 = Color32::from_rgb(43, 34, 32);
/// Neutral borders on framed boxes.
pub const FRAME: Color32 = Color32::from_rgb(112, 88, 79);
/// Highlight drawing colour (waveforms, envelopes, glyphs).
pub const GOLD: Color32 = Color32::from_rgb(232, 182, 94);
/// Destructive actions and error text.
pub const DANGER: Color32 = Color32::from_rgb(240, 96, 74);
/// Warnings.
pub const WARN: Color32 = Color32::from_rgb(240, 184, 64);
/// Primary-action button fill (ember, darkened so white text reads).
pub const ACTION_FILL: Color32 = Color32::from_rgb(220, 92, 32);

/// Text typed into a number field. Rejects NaN and infinity (which `str::parse` accepts and which would spread through the scene and break the save file) and takes a decimal comma.
pub fn parse_number(text: &str) -> Option<f64> { let t: String = text.chars().filter(|c| !c.is_whitespace()).map(|c| match c { '\u{2212}' => '-', ',' => '.', c => c }).collect(); t.parse::<f64>().ok().filter(|v| v.is_finite()) }
/// Every number field in the app goes through this.
pub fn drag_value<'a, N: egui::emath::Numeric>(v: &'a mut N) -> egui::DragValue<'a> { egui::DragValue::new(v).custom_parser(parse_number) }
pub fn slider<'a, N: egui::emath::Numeric>(v: &'a mut N, range: std::ops::RangeInclusive<N>) -> egui::Slider<'a> { egui::Slider::new(v, range).custom_parser(parse_number) }

/// Color button for values kept as display (sRGB) numbers, which is what the engines and our shaders expect. egui's float buttons assume linear and would show and store a different color.
pub fn color_rgb(ui: &mut egui::Ui, c: &mut [f32; 3]) -> egui::Response { let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8; let mut b = [to(c[0]), to(c[1]), to(c[2])]; let r = ui.color_edit_button_srgb(&mut b); if r.changed() { *c = [b[0] as f32 / 255.0, b[1] as f32 / 255.0, b[2] as f32 / 255.0]; } r }
/// [`color_rgb`] with alpha.
pub fn color_rgba(ui: &mut egui::Ui, c: &mut [f32; 4]) -> egui::Response { let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8; let mut b = egui::Color32::from_rgba_unmultiplied(to(c[0]), to(c[1]), to(c[2]), to(c[3])); let r = egui::color_picker::color_edit_button_srgba(ui, &mut b, egui::color_picker::Alpha::OnlyBlend); if r.changed() { let u = b.to_srgba_unmultiplied(); *c = [u[0] as f32 / 255.0, u[1] as f32 / 255.0, u[2] as f32 / 255.0, u[3] as f32 / 255.0]; } r }

// ---- module UI kit (2026-11-17 redesign): every module uses these, so the same thing looks and sits the same everywhere -----------------
// Layout rule: a module's top bar = [module-specific mode switch / document name] ... [secondary actions] [⋯ more] [ONE primary action].
// The primary action (usually Export or Record or Render) is always the right-most, ember-filled button, and the only filled one on screen.

/// The one filled, ember call-to-action of a view (Export, Render, Record...). 28 px tall, white bold text, optional glyph.
pub fn primary_button(ui: &mut egui::Ui, glyph_id: &str, text: &str, tip: &str) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::new(13.0, semibold()), Color32::WHITE); let gw = if glyph_id.is_empty() { 0.0 } else { 22.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(gal.size().x + 24.0 + gw, 28.0), egui::Sense::click()); let p = ui.painter(); let on = ui.is_enabled();
    let fill = if !on { a(ACTION_FILL, 90) } else if resp.is_pointer_button_down_on() { EMBER_DIM } else if resp.hovered() { EMBER } else { ACTION_FILL };
    p.rect_filled(rect, 6.0, fill); p.line_segment([rect.left_top() + vec2(6.0, 0.5), rect.right_top() + vec2(-6.0, 0.5)], Stroke::new(1.0, a(EMBER_HI, 120)));   // lit top edge (bevel, not a gradient)
    if !glyph_id.is_empty() { glyph(p, glyph_id, pos2(rect.min.x + 16.0, rect.center().y - 0.5), Color32::WHITE); }
    p.galley(pos2(rect.min.x + 12.0 + gw, rect.center().y - gal.size().y / 2.0), gal, Color32::WHITE);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
/// A plain text button for secondary actions (no fill until hovered).
pub fn quiet_button(ui: &mut egui::Ui, text: &str, tip: &str) -> egui::Response {
    let r = ui.add(egui::Button::new(egui::RichText::new(text).color(BONE)).frame_when_inactive(false).min_size(vec2(0.0, 28.0)));
    if tip.is_empty() { r } else { r.on_hover_text(tip) }
}
/// Apple-style segmented control for 2-5 modes. Returns true when the choice changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str, &str)]) -> bool {
    let font = FontId::new(12.5, semibold()); let ws: Vec<f32> = items.iter().map(|(_, t, _)| ui.painter().layout_no_wrap(t.to_string(), font.clone(), BONE).size().x + 22.0).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(ws.iter().sum::<f32>() + 4.0, 28.0), egui::Sense::hover()); let p = ui.painter().clone();
    p.rect_filled(rect, 7.0, INK0); p.rect_stroke(rect, 7.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let mut x = rect.min.x + 2.0; let mut changed = false;
    for (i, (v, t, tip)) in items.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.min.y + 2.0), vec2(ws[i], 24.0)); x += ws[i];
        let resp = ui.interact(r, ui.scope_id().with(("seg", i, *t)), egui::Sense::click()); let on = *value == *v;
        if on { p.rect_filled(r, 5.0, INK3); p.rect_stroke(r, 5.0, Stroke::new(1.0, a(EMBER, 120)), StrokeKind::Inside); } else if resp.hovered() { p.rect_filled(r, 5.0, INK2); }
        p.text(r.center(), egui::Align2::CENTER_CENTER, *t, font.clone(), if on { BONE } else if resp.hovered() { Color32::WHITE } else { BONE2 });
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(*tip) };
        if resp.clicked() && !on { *value = *v; changed = true; }
    }
    changed
}
/// "⋯" overflow menu: rare or advanced actions live here instead of crowding the bar.
pub fn more_menu(ui: &mut egui::Ui, tip: &str, add: impl FnOnce(&mut egui::Ui)) {
    let r = tool_button(ui, "menu", false, if tip.is_empty() { "More" } else { tip }, "", "");
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_min_width(220.0); add(ui); });
}
/// A small square button showing one of Kiln's vector marks (see [`glyph`]): up, down, left, right, close, plus, minus, undo, redo,
/// play, delete... Use it instead of typing "^", "v", "x", "▲" or "✕" into a button, so every panel's small buttons look the same.
pub fn icon_btn(ui: &mut egui::Ui, id: &str, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::click()); resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), if tip.is_empty() { id } else { tip })); let on = ui.is_enabled(); let hot = resp.hovered() && on;
    if ui.is_rect_visible(rect) { let p = ui.painter();
        if resp.is_pointer_button_down_on() && on { p.rect_filled(rect, 5.0, INK2); } else if hot { p.rect_filled(rect, 5.0, INK3); }
        glyph(p, id, rect.center(), if !on { a(BONE3, 90) } else if hot { BONE } else { BONE2 }); }
    let resp = if hot { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
/// [`icon_btn`] that is greyed out and inert unless `enabled`.
pub fn icon_btn_if(ui: &mut egui::Ui, enabled: bool, id: &str, tip: &str) -> egui::Response { ui.add_enabled_ui(enabled, |ui| icon_btn(ui, id, tip)).inner }
/// A drop-down opened from an [`icon_btn`] (in place of `menu_button("▾")` or `menu_button("+")`).
pub fn icon_menu(ui: &mut egui::Ui, id: &str, tip: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::InnerResponse<()> {
    let r = icon_btn(ui, id, tip); egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_min_width(160.0); add(ui); }); egui::InnerResponse::new((), r)
}
/// A clickable heading with a chevron that shows whether its contents are open (right = closed, down = open).
pub fn disclosure(ui: &mut egui::Ui, open: bool, text: egui::RichText) -> egui::Response {
    ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.0; let (r, a0) = ui.allocate_exact_size(vec2(16.0, 20.0), egui::Sense::click()); let b = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
        let hot = a0.hovered() || b.hovered(); glyph(ui.painter(), if open { "down" } else { "right" }, r.center(), if hot { BONE } else { BONE2 }); a0.union(b) }).inner
}
/// A panel inside a panel (an effect, a mask, a keyform...): a tone step with room round the text, no outline.
pub fn group() -> egui::Frame { egui::Frame::new().fill(INK2).corner_radius(6).inner_margin(egui::Margin { left: 12, right: 10, top: 8, bottom: 10 }) }
/// Small caps section label inside a panel.
pub fn section(ui: &mut egui::Ui, title: &str) { ui.add_space(8.0); ui.label(egui::RichText::new(title.to_uppercase()).size(10.0).extra_letter_spacing(1.4).color(BONE3)); ui.add_space(2.0); }
/// A module's top bar: `left` (mode switch, document name, tools) and `right` (laid out right-to-left: put the primary button FIRST so it is right-most).
pub fn top_bar(ui: &mut egui::Ui, id: &str, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    egui::Panel::top(egui::Id::unique(id).with("kiln_top_bar")).frame(bar_card()).show(ui, |ui| {
        heat_lines(ui, ui.max_rect().expand2(vec2(10.0, 6.0)), 0.4);   // the forge's heat shows faintly through the module's bar
        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; left(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.spacing_mut().item_spacing.x = 6.0; right(ui); }); });
    });
}

// ---- the forge's heat: slow ember isolines rising from below (stage background, empty states) ----------------------------------------------
static HEAT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// Turn the moving heat lines on or off (Preferences). Off = nothing is drawn.
pub fn set_heat(on: bool) { HEAT_ON.store(on, std::sync::atomic::Ordering::Relaxed); }
pub fn heat_on() -> bool { HEAT_ON.load(std::sync::atomic::Ordering::Relaxed) }
/// Contour lines of one drifting heat field behind the whole window, shown over `rect` in ember: brightest towards the bottom of the window
/// (the fire), fainter towards the top. The field lives in window coordinates, so every place that shows it (header, stage, empty states,
/// dialogs) reveals the same lines and they meet seamlessly; callers only pick the strength (1 = normal, 0.3 = barely there).
/// One mesh, marching squares on a 24 px grid; the mesh is cached per rect for each 1/25 s tick, and a repaint is asked at ~25 fps only
/// while the window has focus. Preferences → "Moving heat lines" turns every use off.
pub fn heat_lines(ui: &egui::Ui, rect: Rect, strength: f32) {
    if !heat_on() || rect.width() < 40.0 || rect.height() < 40.0 || strength <= 0.0 { return; }
    let ctx = ui.ctx(); let (t, focused, screen) = ctx.input(|i| (i.time, i.focused, i.content_rect()));
    if focused { ctx.request_repaint_after(std::time::Duration::from_millis(40)); }
    // one mesh per rect and per 1/25 s tick; a small ring of the latest ones (a resize makes new rects, old ones simply fall out)
    let tick = (t * 25.0).floor() as i64; let key = [rect.min.x, rect.min.y, rect.max.x, rect.max.y, strength, screen.width(), screen.height()].map(f32::to_bits);
    let hit = HEAT_CACHE.lock().ok().and_then(|c| c.iter().find(|e| e.0 == key && e.1 == tick).map(|e| e.2.clone()));
    let mesh = hit.unwrap_or_else(|| { let mut m = egui::Mesh::default(); heat_mesh(&mut m, rect, screen, tick as f32 / 25.0, strength); let m = std::sync::Arc::new(m);
        if let Ok(mut c) = HEAT_CACHE.lock() { c.retain(|e| e.0 != key); c.push((key, tick, m.clone())); if c.len() > 12 { c.remove(0); } } m });
    if !mesh.is_empty() { ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).add(Shape::Mesh(mesh)); }
}
static HEAT_CACHE: std::sync::Mutex<Vec<([u32; 7], i64, std::sync::Arc<egui::Mesh>)>> = std::sync::Mutex::new(Vec::new());
/// The heat behind a dialog's contents (call first thing inside `Window::show`): faint, so text stays easy to read.
pub fn window_heat(ui: &egui::Ui) { let r = ui.max_rect().expand(ui.spacing().window_margin.leftf()); heat_lines(ui, r, 0.35); }
/// A loading / progress screen over `rect`: the heat at full strength, a spinner and one line saying what is happening.
pub fn loading(ui: &mut egui::Ui, rect: Rect, text: &str) {
    heat_lines(ui, rect, 1.0); let c = rect.center();
    ui.put(Rect::from_center_size(c - vec2(0.0, 16.0), vec2(28.0, 28.0)), egui::Spinner::new().size(24.0).color(EMBER_HI));
    ui.painter().text(c + vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, text, FontId::new(13.0, FontFamily::Proportional), BONE2);
}
/// Kiln's small brick motif: a scrap of running bond (two courses, five bricks) in `rect`, for headers and empty slots.
pub fn brick_motif(p: &Painter, rect: Rect, col: Color32) {
    let (bw, bh) = ((rect.width() - 2.0) / 2.5, (rect.height() - 1.0) / 2.0); let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
    for (row, xs) in [(0.0f32, [0.0f32, 1.0, 2.0]), (1.0, [-0.5, 0.5, 1.5])] { for k in xs { let x = rect.min.x + k * (bw + 1.0); let y = rect.min.y + row * (bh + 1.0);
        clip.rect_filled(Rect::from_min_size(pos2(x, y), vec2(bw, bh)), 1.0, if row == 0.0 { col } else { a(col, (col.a() as f32 * 0.7) as u8) }); } }
}
fn heat_mesh(mesh: &mut egui::Mesh, rect: Rect, screen: Rect, t: f32, strength: f32) {
    // grid snapped to the window, so neighbouring rects sample the same points
    let cell = 24.0f32; let x0 = ((rect.min.x - screen.min.x) / cell).floor() * cell + screen.min.x; let y0 = ((rect.min.y - screen.min.y) / cell).floor() * cell + screen.min.y;
    let cols = ((rect.max.x - x0) / cell).ceil() as usize; let rows = ((rect.max.y - y0) / cell).ceil() as usize;
    let (tt, rise) = (t * 0.075, t * 7.0);   // slow drift; the whole field climbs ~7 px/s like warm air
    let (sw, sh) = (screen.width(), screen.height());
    let field = |x: f32, y: f32| { let (x, y) = (x - screen.min.x, y - screen.min.y + rise); (x * 0.0105 + tt).sin() + (y * 0.0085 - tt * 0.7).sin() + ((x + y) * 0.006 + tt * 0.4).sin() + ((x - sw * 0.5).hypot(y - sh * 1.1) * 0.011 - tt * 0.5).sin() * 1.4 };
    let g: Vec<f32> = (0..=rows).flat_map(|j| (0..=cols).map(move |i| (i, j))).map(|(i, j)| field(x0 + i as f32 * cell, y0 + j as f32 * cell)).collect();
    let at = |i: usize, j: usize| g[j * (cols + 1) + i];
    let h = sh.max(1.0);
    // alpha by height in the window: strong near the bottom (the hearth), a third of that at the top
    let alpha = |y: f32, bright: bool| { let u = ((y - screen.min.y) / h).clamp(0.0, 1.0); let k = (u / 0.85).clamp(0.0, 1.0); let k = k * k * (3.0 - 2.0 * k); ((if bright { 88.0 } else { 44.0 }) * (0.4 + 0.6 * k) * strength).min(255.0) as u8 };
    let mut seg = |a: Pos2, b: Pos2, bright: bool| {
        let d = b - a; let l = d.length(); if l < 0.01 { return; } let n = vec2(-d.y, d.x) / l; let w = if bright { 0.75 } else { 0.5 }; let f = w + 0.9;
        let (ca, cb) = (alpha(a.y, bright), alpha(b.y, bright)); if ca == 0 && cb == 0 { return; }
        let col = |al: u8| Color32::from_rgba_unmultiplied(255, 122, 46, al); let z = Color32::TRANSPARENT; let base = mesh.vertices.len() as u32;
        for (p, c) in [(a + n * f, z), (a + n * w, col(ca)), (a - n * w, col(ca)), (a - n * f, z), (b + n * f, z), (b + n * w, col(cb)), (b - n * w, col(cb)), (b - n * f, z)] { mesh.colored_vertex(p, c); }
        for k in 0..3u32 { mesh.add_triangle(base + k, base + k + 1, base + k + 4); mesh.add_triangle(base + k + 1, base + k + 5, base + k + 4); }
    };
    let levels = 9;
    for l in 0..levels {
        let iso = -3.2 + 6.4 * l as f32 / (levels - 1) as f32; let bright = l % 4 == 1;
        for j in 0..rows { for i in 0..cols {
            let (x, y) = (x0 + i as f32 * cell, y0 + j as f32 * cell); let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            let idx = ((a > iso) as u8) << 3 | ((b > iso) as u8) << 2 | ((c > iso) as u8) << 1 | (d > iso) as u8; if idx == 0 || idx == 15 { continue; }
            let lerp = |x1: f32, y1: f32, x2: f32, y2: f32, v1: f32, v2: f32| { let k = (iso - v1) / if (v2 - v1).abs() < 1e-9 { 1e-9 } else { v2 - v1 }; pos2(x1 + (x2 - x1) * k, y1 + (y2 - y1) * k) };
            let tp = lerp(x, y, x + cell, y, a, b); let rt = lerp(x + cell, y, x + cell, y + cell, b, c); let bt = lerp(x, y + cell, x + cell, y + cell, d, c); let lf = lerp(x, y, x, y + cell, a, d);
            match idx { 1 | 14 => seg(lf, bt, bright), 2 | 13 => seg(bt, rt, bright), 3 | 12 => seg(lf, rt, bright), 4 | 11 => seg(tp, rt, bright), 5 => { seg(tp, lf, bright); seg(bt, rt, bright); }
                10 => { seg(tp, rt, bright); seg(lf, bt, bright); } 6 | 9 => seg(tp, bt, bright), _ => seg(tp, lf, bright) }
        } }
    }
}

#[cfg(test)]
mod heat_tests {
    /// The heat must stay cheap: one full-HD field (the biggest case, drawn ~25 times a second) well under a millisecond or two.
    #[test] fn heat_mesh_is_cheap() {
        let screen = super::Rect::from_min_size(super::pos2(0.0, 0.0), super::vec2(1920.0, 1080.0)); let t0 = std::time::Instant::now(); let mut n = 0;
        for k in 0..50 { let mut m = super::egui::Mesh::default(); super::heat_mesh(&mut m, screen, screen, k as f32 * 0.04, 1.0); n += m.vertices.len(); }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / 50.0; eprintln!("heat_mesh 1920x1080: {ms:.3} ms, {} vertices", n / 50); assert!(n > 0); assert!(ms < 8.0, "{ms} ms");
    }
}

// ---- scrolling (2026-11-17: the owner asked for visible, themed scrollbars and scroll buttons on timelines and layer lists)
/// A themed scrollbar for custom-painted views (timelines, dope sheets): arrow buttons at both ends, a recessed track and a warm handle
/// that turns ember while hovered or dragged. `pos` runs 0..=total-view (any unit); clicking the track pages. Returns true when it moved.
pub fn scrollbar(ui: &mut egui::Ui, id: &str, rect: Rect, vertical: bool, pos: &mut f32, view: f32, total: f32) -> bool {
    let max = (total - view).max(0.0); let before = *pos; *pos = pos.clamp(0.0, max);
    let p = ui.painter().with_clip_rect(rect.expand(1.0)); let a = 12.0_f32.min(if vertical { rect.height() } else { rect.width() } / 4.0);
    let (b0, b1, track) = if vertical { (Rect::from_min_size(rect.min, vec2(rect.width(), a)), Rect::from_min_max(pos2(rect.min.x, rect.max.y - a), rect.max), Rect::from_min_max(pos2(rect.min.x, rect.min.y + a + 1.0), pos2(rect.max.x, rect.max.y - a - 1.0))) }
        else { (Rect::from_min_size(rect.min, vec2(a, rect.height())), Rect::from_min_max(pos2(rect.max.x - a, rect.min.y), rect.max), Rect::from_min_max(pos2(rect.min.x + a + 1.0, rect.min.y), pos2(rect.max.x - a - 1.0, rect.max.y))) };
    p.rect_filled(track, 4.0, INK0); p.rect_stroke(track, 4.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let step = (view * 0.15).max(max / 200.0).max(1e-4);
    for (k, b) in [b0, b1].into_iter().enumerate() {
        let r = ui.interact(b, egui::Id::unique((id, "arrow", k)), egui::Sense::click_and_drag()); let hot = r.hovered() || r.is_pointer_button_down_on();
        if r.is_pointer_button_down_on() { *pos = (*pos + if k == 0 { -step * 0.25 } else { step * 0.25 }).clamp(0.0, max); ui.ctx().request_repaint(); }
        let c = b.center(); let s = a * 0.28; let col = if max <= 0.0 { BONE3.gamma_multiply(0.4) } else if hot { EMBER_HI } else { BONE2 };
        let pts = match (vertical, k) { (true, 0) => [c + vec2(-s, s * 0.6), c + vec2(s, s * 0.6), c + vec2(0.0, -s * 0.7)], (true, _) => [c + vec2(-s, -s * 0.6), c + vec2(s, -s * 0.6), c + vec2(0.0, s * 0.7)],
            (false, 0) => [c + vec2(s * 0.6, -s), c + vec2(s * 0.6, s), c + vec2(-s * 0.7, 0.0)], _ => [c + vec2(-s * 0.6, -s), c + vec2(-s * 0.6, s), c + vec2(s * 0.7, 0.0)] };
        p.add(egui::Shape::convex_polygon(pts.to_vec(), col, Stroke::NONE)); r.on_hover_text(if k == 0 { "Scroll back" } else { "Scroll on" });
    }
    let len = if vertical { track.height() } else { track.width() }; if len < 8.0 { return *pos != before; }
    let frac = if total > 0.0 { (view / total).clamp(0.05, 1.0) } else { 1.0 }; let hl = (len * frac).max(20.0).min(len); let room = len - hl;
    let at = if max > 0.0 { *pos / max * room } else { 0.0 };
    let handle = if vertical { Rect::from_min_size(pos2(track.min.x + 2.0, track.min.y + at), vec2(track.width() - 4.0, hl)) } else { Rect::from_min_size(pos2(track.min.x + at, track.min.y + 2.0), vec2(hl, track.height() - 4.0)) };
    let tr = ui.interact(track, egui::Id::unique((id, "track")), egui::Sense::click_and_drag());
    if tr.dragged() && room > 0.0 { let d = if vertical { tr.drag_delta().y } else { tr.drag_delta().x }; *pos = (*pos + d / room * max).clamp(0.0, max); }
    else if tr.clicked() && let Some(q) = tr.interact_pointer_pos() { let v = if vertical { q.y } else { q.x }; let (lo, hi) = if vertical { (handle.min.y, handle.max.y) } else { (handle.min.x, handle.max.x) }; if v < lo { *pos = (*pos - view).max(0.0); } else if v > hi { *pos = (*pos + view).min(max); } }
    let hot = tr.hovered() || tr.dragged();
    if max > 0.0 { p.rect_filled(handle, 3.0, if tr.dragged() { EMBER } else if hot { Color32::from_rgb(120, 92, 84) } else { INK3.gamma_multiply(1.6) }); p.rect_stroke(handle, 3.0, Stroke::new(1.0, Color32::from_white_alpha(if hot { 50 } else { 22 })), egui::StrokeKind::Inside); }
    *pos != before
}

/// A list that always shows its (themed) scrollbar when it overflows, with a small row of scroll buttons under it
/// (to the top, up, down, to the end). Use it for layer and bone lists.
pub fn scroll_list<R>(ui: &mut egui::Ui, id: &str, max_h: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let key = egui::Id::unique(("scroll_list_want", id));
    let mut sa = egui::ScrollArea::vertical().id_salt(id).max_height((max_h - 32.0).max(40.0)).auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
    if let Some(w) = ui.data_mut(|d| d.remove_temp::<f32>(key)) { sa = sa.vertical_scroll_offset(w); }
    let out = sa.show(ui, add);
    let (off, maxo) = (out.state.clamped_offset().y, (out.content_size.y - out.inner_rect.height()).max(0.0));
    if maxo > 1.0 { let page = out.inner_rect.height() * 0.8; let mut want = None;
        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 2.0;
            let b = |ui: &mut egui::Ui, t: &str, tip: &str, en: bool| ui.add_enabled(en, egui::Button::new(egui::RichText::new(t).size(11.0)).min_size(vec2(26.0, 18.0))).on_hover_text(tip).clicked();
            if b(ui, "⇑", "To the top", off > 0.5) { want = Some(0.0); } if b(ui, "▲", "Scroll up", off > 0.5) { want = Some((off - page).max(0.0)); }
            if b(ui, "▼", "Scroll down", off < maxo - 0.5) { want = Some((off + page).min(maxo)); } if b(ui, "⤓", "To the end", off < maxo - 0.5) { want = Some(maxo); }
            ui.label(egui::RichText::new(format!("{:.0}%", off / maxo * 100.0)).size(10.5).color(BONE3)); });
        if let Some(w) = want { ui.data_mut(|d| d.insert_temp(key, w)); ui.ctx().request_repaint(); } }
    out.inner
}

#[cfg(test)]
mod glyph_tests {
    /// Every character inside a string literal anywhere in the source has a glyph in the fonts the UI draws with
    /// (Kiln Icons, Inter, Inter Medium, Chakra Petch, JetBrains Mono, egui's built-in fallbacks): no empty boxes.
    #[test] fn every_ui_character_has_a_glyph() {
        use ab_glyph::Font;
        let defs = egui::FontDefinitions::default();
        let mut fonts: Vec<Vec<u8>> = [&include_bytes!("../assets/fonts/KilnIcons.ttf")[..], include_bytes!("../assets/fonts/Inter-Regular.ttf"), include_bytes!("../assets/fonts/Inter-Medium.ttf"), include_bytes!("../assets/fonts/ChakraPetch-Regular.ttf"), include_bytes!("../assets/fonts/JetBrainsMono.ttf")].iter().map(|b| b.to_vec()).collect();
        for d in defs.font_data.values() { fonts.push((*d.font).as_ref().to_vec()); }
        let parsed: Vec<ab_glyph::FontRef> = fonts.iter().filter_map(|b| ab_glyph::FontRef::try_from_slice(b).ok()).collect();
        let has = |c: char| parsed.iter().any(|f| f.glyph_id(c).0 != 0);
        let mut missing: std::collections::BTreeMap<char, String> = Default::default();
        fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, out); } else if p.extension().is_some_and(|x| x == "rs") { out.push(p); } } }
        let mut files = vec![]; walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        for p in files { let Ok(t) = std::fs::read_to_string(&p) else { continue };
            for (ln, line) in t.lines().enumerate() { let mut inside = false; let mut esc = false;
                for c in line.chars() { if inside { if esc { esc = false; } else if c == '\\' { esc = true; } else if c == '"' { inside = false; } else if (c as u32) > 127 && !c.is_control() && c != '\u{fe0f}' && c != '\u{200d}' && !has(c) { missing.entry(c).or_insert_with(|| format!("{}:{}", p.display(), ln + 1)); } }
                    else if c == '"' { inside = true; } else if c == '/' && line.contains("//") && !inside { break; } } } }
        assert!(missing.is_empty(), "characters with no glyph (they draw as empty boxes): {:?}", missing);
    }
}
