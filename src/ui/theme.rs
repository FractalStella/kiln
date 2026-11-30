use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextStyle, epaint::Shadow, pos2, vec2,
};

pub const DEEP: Color32 = Color32::from_rgb(11, 8, 8);
pub const INK0: Color32 = Color32::from_rgb(9, 7, 6);
pub const INK1: Color32 = Color32::from_rgb(17, 13, 12);
pub const INK2: Color32 = Color32::from_rgb(27, 21, 19);
pub const INK3: Color32 = Color32::from_rgb(43, 33, 30);
pub const LINE: Color32 = Color32::from_rgb(52, 40, 35);
pub const BONE: Color32 = Color32::from_rgb(246, 236, 224);
pub const BONE2: Color32 = Color32::from_rgb(206, 189, 175);
pub const BONE3: Color32 = Color32::from_rgb(150, 130, 119);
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
    let r = Rect::from_center_size(rect.center(), vec2(w, 150.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(title).size(20.0).color(BONE));
            if !body.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(body).color(BONE2));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let bw: f32 = buttons.iter().map(|b| b.len() as f32 * 7.5 + 30.0).sum();
                ui.add_space(((ui.available_width() - bw) / 2.0).max(0.0));
                for (i, b) in buttons.iter().enumerate() {
                    let btn = egui::Button::new(egui::RichText::new(*b).strong()).min_size(vec2(0.0, 30.0));
                    if ui.add(if i == 0 { btn.fill(ACTION_FILL) } else { btn }).clicked() {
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
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 16)))
        .shadow(Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(70) })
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
        (TextStyle::Heading, FontId::new(14.0, semibold())),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(13.0, FontFamily::Name("medium".into()))),
        (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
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
    style.animation_time = 0.09;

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
        FontId::new(16.5, FontFamily::Name("logo".into())),
        BONE,
    );
}

fn icon(p: &Painter, id: &str, c: Pos2, col: Color32) {
    let st = Stroke::new(1.6, col);
    let l = |a: (f32, f32), b: (f32, f32)| p.line_segment([pos2(c.x + a.0, c.y + a.1), pos2(c.x + b.0, c.y + b.1)], st);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    match id {
        "rig2d" => {
            p.circle_stroke(pt(-6.0, 6.0), 3.0, st);
            p.circle_stroke(pt(6.0, -6.0), 2.4, st);
            l((-4.0, 4.0), (4.0, -4.0));
            l((1.0, 8.0), (7.0, 4.0));
        }
        "build" => {
            p.add(Shape::closed_line(vec![pt(0.0, -9.0), pt(8.0, -4.5), pt(8.0, 4.5), pt(0.0, 9.0), pt(-8.0, 4.5), pt(-8.0, -4.5)], st));
            l((0.0, 0.0), (0.0, 9.0));
            l((0.0, 0.0), (8.0, -4.5));
            l((0.0, 0.0), (-8.0, -4.5));
        }
        "world" => {
            p.circle_stroke(pt(0.0, 1.0), 4.2, st);
            for k in 0..8 {
                let t = k as f32 * std::f32::consts::FRAC_PI_4;
                l((t.cos() * 6.5, 1.0 + t.sin() * 6.5), (t.cos() * 9.0, 1.0 + t.sin() * 9.0));
            }
        }
        "animate" => {
            l((-9.0, 5.0), (9.0, 5.0));
            for x in [-6.0f32, 0.0, 6.0] {
                p.add(Shape::convex_polygon(
                    vec![pt(x, -4.0), pt(x + 3.0, -1.0), pt(x, 2.0), pt(x - 3.0, -1.0)],
                    if x == 0.0 { col } else { a(col, 120) },
                    st,
                ));
            }
        }
        "paint" => {
            for (i, j, f) in [
                (0, 0, true),
                (1, 0, false),
                (2, 0, false),
                (0, 1, false),
                (1, 1, true),
                (2, 1, false),
                (0, 2, false),
                (1, 2, false),
                (2, 2, true),
            ] {
                let r = Rect::from_min_size(pt(-8.0 + i as f32 * 6.0, -8.0 + j as f32 * 6.0), vec2(5.0, 5.0));
                if f {
                    p.rect_filled(r, 0.0, col);
                } else {
                    p.rect_stroke(r, 0.0, Stroke::new(1.0, a(col, 150)), StrokeKind::Inside);
                }
            }
        }
        "generate" => {
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let x = -9.0 + i as f32 * 1.125;
                    pt(x, (i as f32 * 0.9).sin() * 4.0 * (1.0 - (i as f32 - 8.0).abs() / 12.0))
                })
                .collect();
            p.add(Shape::line(pts, st));
            for (x, y) in [(-6.0, 7.0), (0.0, -8.0), (6.0, 7.0)] {
                p.circle_filled(pt(x, y), 1.4, col);
            }
        }
        "patterns" => {
            for (i, j) in [(0, 0), (1, 1)] {
                p.rect_filled(Rect::from_min_size(pt(-8.0 + i as f32 * 8.5, -8.0 + j as f32 * 8.5), vec2(7.5, 7.5)), 0.0, col);
            }
            for (i, j) in [(1, 0), (0, 1)] {
                p.rect_stroke(
                    Rect::from_min_size(pt(-8.0 + i as f32 * 8.5, -8.0 + j as f32 * 8.5), vec2(7.5, 7.5)),
                    0.0,
                    st,
                    StrokeKind::Inside,
                );
            }
        }
        "shaders" => {
            p.circle_stroke(pt(0.0, 0.0), 8.0, st);
            p.add(Shape::line(
                (0..=6)
                    .map(|i| {
                        let t = 3.6 + i as f32 * 0.35;
                        pt(t.cos() * 5.0, t.sin() * 5.0)
                    })
                    .collect(),
                Stroke::new(1.4, col),
            ));
            p.circle_filled(pt(-2.5, -2.5), 1.4, col);
        }
        "nodes" => {
            p.rect_stroke(Rect::from_min_size(pt(-9.0, -8.0), vec2(7.0, 5.0)), 1.0, st, StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_size(pt(2.0, 3.0), vec2(7.0, 5.0)), 1.0, st, StrokeKind::Inside);
            p.add(Shape::line(vec![pt(-2.0, -5.5), pt(1.0, -5.5), pt(0.0, 5.5), pt(2.0, 5.5)], Stroke::new(1.2, col)));
        }
        "dialogue" => {
            p.add(Shape::closed_line(
                vec![pt(-9.0, -7.0), pt(9.0, -7.0), pt(9.0, 3.0), pt(0.0, 3.0), pt(-5.0, 8.0), pt(-4.0, 3.0), pt(-9.0, 3.0)],
                st,
            ));
            for x in [-4.0, 0.0, 4.0] {
                p.circle_filled(pt(x, -2.0), 1.1, col);
            }
        }
        "music" => {
            p.add(Shape::ellipse_filled(pt(-3.0, 6.0), vec2(4.0, 3.0), col));
            l((0.5, 6.0), (0.5, -8.0));
            l((0.5, -8.0), (7.0, -4.0));
        }
        "studio" => {
            p.rect_stroke(Rect::from_min_size(pt(-3.5, -9.0), vec2(7.0, 11.0)), 3.5, st, StrokeKind::Inside);
            l((-6.5, -1.0), (-6.5, 1.0));
            l((6.5, -1.0), (6.5, 1.0));
            p.add(Shape::line(vec![pt(-6.5, 1.0), pt(-4.5, 4.5), pt(0.0, 5.5), pt(4.5, 4.5), pt(6.5, 1.0)], st));
            l((0.0, 5.5), (0.0, 9.0));
            l((-4.0, 9.0), (4.0, 9.0));
        }
        "daw" => {
            for (i, (x, w)) in [(-9.0f32, 7.0f32), (-1.0, 10.0), (-6.0, 6.0)].iter().enumerate() {
                p.rect_filled(Rect::from_min_size(pt(*x, -8.0 + i as f32 * 6.0), vec2(*w, 4.0)), 1.0, col);
            }
            l((3.0, -9.0), (3.0, 9.0));
        }
        "font" => {
            l((-8.0, 7.0), (-2.5, -8.0));
            l((-2.5, -8.0), (3.0, 7.0));
            l((-6.0, 2.0), (1.0, 2.0));
            p.circle_stroke(pt(6.5, 4.0), 2.6, st);
            l((9.2, 1.0), (9.2, 7.0));
        }
        "library" => {
            for (i, (h, w)) in [(15.0, 4.5), (11.0, 4.5), (17.0, 4.5)].iter().enumerate() {
                let x = -8.0 + i as f32 * 6.0;
                p.rect_stroke(Rect::from_min_size(pt(x, 8.0 - h), vec2(*w, *h)), 0.0, st, StrokeKind::Inside);
            }
        }
        _ => {
            p.circle_stroke(c, 7.0, st);
        }
    }
}

pub fn kind_icon(ui: &mut egui::Ui, kind: &str, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let st = Stroke::new(1.3, col);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    match kind {
        "mesh" => {
            p.add(Shape::closed_line(vec![pt(0.0, -6.5), pt(5.6, -3.2), pt(5.6, 3.2), pt(0.0, 6.5), pt(-5.6, 3.2), pt(-5.6, -3.2)], st));
            p.line_segment([pt(0.0, 0.0), pt(0.0, 6.5)], st);
            p.line_segment([pt(0.0, 0.0), pt(5.6, -3.2)], st);
            p.line_segment([pt(0.0, 0.0), pt(-5.6, -3.2)], st);
        }
        "light" => {
            p.circle_filled(c, 2.6, col);
            for k in 0..8 {
                let t = k as f32 * std::f32::consts::FRAC_PI_4;
                p.line_segment([pt(t.cos() * 4.4, t.sin() * 4.4), pt(t.cos() * 6.8, t.sin() * 6.8)], st);
            }
        }
        "spawn" => {
            p.add(Shape::convex_polygon(vec![pt(0.0, -6.5), pt(5.0, 6.0), pt(0.0, 3.0), pt(-5.0, 6.0)], a(col, 90), st));
        }
        "bone" => {
            p.circle_stroke(pt(-4.5, 4.5), 2.4, st);
            p.circle_stroke(pt(4.5, -4.5), 1.8, st);
            p.line_segment([pt(-3.0, 3.0), pt(3.2, -3.2)], st);
        }
        "camera" => {
            p.rect_stroke(Rect::from_center_size(pt(-1.0, 0.0), vec2(9.0, 7.0)), 1.0, st, StrokeKind::Inside);
            p.add(Shape::closed_line(vec![pt(3.5, -1.5), pt(7.0, -3.5), pt(7.0, 3.5), pt(3.5, 1.5)], st));
        }
        _ => {
            p.add(Shape::closed_line(vec![pt(0.0, -6.0), pt(6.0, 0.0), pt(0.0, 6.0), pt(-6.0, 0.0)], st));
        }
    }
}
fn icon_button(ui: &mut egui::Ui, tip: &str, draw: impl FnOnce(&Painter, Pos2, bool)) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 18.0), egui::Sense::click());
    let hot = resp.hovered();
    if hot {
        ui.painter().rect_filled(rect, 4.0, INK3);
    }
    draw(ui.painter(), rect.center(), hot);
    resp.on_hover_text(tip)
}
pub fn eye_toggle(ui: &mut egui::Ui, on: bool) -> egui::Response {
    icon_button(ui, "Show / hide", |p, c, hot| {
        let col = if on { if hot { Color32::WHITE } else { BONE2 } } else { BONE3 };
        let st = Stroke::new(1.3, col);
        if on {
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    pos2(c.x - 7.0 + 14.0 * t, c.y - (t * std::f32::consts::PI).sin() * 4.2)
                })
                .chain((0..=12).rev().map(|i| {
                    let t = i as f32 / 12.0;
                    pos2(c.x - 7.0 + 14.0 * t, c.y + (t * std::f32::consts::PI).sin() * 4.2)
                }))
                .collect();
            p.add(Shape::closed_line(pts, st));
            p.circle_filled(c, 2.2, col);
        } else {
            p.line_segment([pos2(c.x - 7.0, c.y), pos2(c.x + 7.0, c.y)], st);
            p.line_segment([pos2(c.x - 5.0, c.y + 3.0), pos2(c.x + 5.0, c.y + 3.0)], Stroke::new(1.0, a(col, 120)));
        }
    })
}
pub fn collider_toggle(ui: &mut egui::Ui, role: u8, tip: &str) -> egui::Response {
    icon_button(ui, tip, |p, c, hot| {
        let green = Color32::from_rgb(90, 225, 130);
        let col = match role {
            0 => {
                if hot {
                    BONE2
                } else {
                    Color32::from_rgb(102, 81, 76)
                }
            }
            _ => green,
        };
        let st = Stroke::new(1.3, col);
        let r = Rect::from_center_size(c, vec2(10.0, 10.0));
        p.rect_stroke(r, 1.0, st, StrokeKind::Inside);
        if role == 1 {
            p.rect_filled(r.shrink(2.5), 0.5, col);
        }
        if role == 2 {
            p.line_segment([r.left_top(), r.right_bottom()], Stroke::new(1.0, col));
            p.line_segment([r.right_top(), r.left_bottom()], Stroke::new(1.0, col));
        }
    })
}
pub fn fixed_panel<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let rect = ui.max_rect();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(*ui.layout()));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    let sw = (rect.width() - 150.0).min(child.spacing().slider_width).max(50.0);
    child.spacing_mut().slider_width = sw;
    let r = add(&mut child);
    #[cfg(test)]
    {
        let over = child.min_rect().width() - rect.width();
        if over > 1.0 {
            if let Ok(mut l) = PANEL_OVERFLOW.lock() {
                l.push((rect.left(), over));
            }
        }
    }
    ui.advance_cursor_after_rect(rect);
    r
}
#[cfg(test)]
pub static PANEL_OVERFLOW: std::sync::Mutex<Vec<(f32, f32)>> = std::sync::Mutex::new(Vec::new());
pub fn tab_bar(ui: &mut egui::Ui, items: &[&str], cur: usize) -> Option<usize> {
    let mut out = None;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::hover());
    let line = ui.painter();
    line.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, LINE));
    let mut size = 13.0f32;
    let measure = |size: f32| -> Vec<f32> {
        items.iter().map(|l| line.layout_no_wrap(l.to_string(), FontId::new(size, semibold()), BONE).size().x).collect()
    };
    let mut texts = measure(size);
    while size > 10.0 && texts.iter().sum::<f32>() + 10.0 * items.len() as f32 > rect.width() {
        size -= 0.5;
        texts = measure(size);
    }
    let spare = (rect.width() - texts.iter().sum::<f32>()).max(0.0) / items.len().max(1) as f32;
    let mut left = rect.left();
    for (i, l) in items.iter().enumerate() {
        let w = texts[i] + spare;
        let r = Rect::from_min_size(pos2(left, rect.top()), vec2(w, 30.0));
        left += w;
        let resp = ui.interact(r, ui.scope_id().with(("tab_bar", i)), egui::Sense::click());
        let on = i == cur;
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            *l,
            FontId::new(size, if on { semibold() } else { FontFamily::Proportional }),
            if on {
                BONE
            } else if resp.hovered() {
                BONE
            } else {
                BONE2
            },
        );
        if on {
            ui.painter().rect_filled(Rect::from_min_max(pos2(r.min.x + 6.0, r.max.y - 2.0), pos2(r.max.x - 6.0, r.max.y)), 1.0, EMBER);
        } else if resp.hovered() {
            ui.painter().rect_filled(r.shrink2(vec2(2.0, 3.0)), 6.0, a(BONE, 10));
        }
        if resp.has_focus() {
            ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, BONE), StrokeKind::Inside);
        }
        if resp.clicked() {
            out = Some(i);
        }
    }
    out
}
pub fn lock_toggle(ui: &mut egui::Ui, on: bool) -> egui::Response {
    icon_button(ui, "Lock / unlock: locked items cannot be picked or moved on the canvas", |p, c, hot| {
        let col = if on {
            EMBER_HI
        } else if hot {
            BONE2
        } else {
            Color32::from_rgb(102, 81, 76)
        };
        let st = Stroke::new(1.3, col);
        p.rect_stroke(Rect::from_min_size(pos2(c.x - 4.5, c.y - 1.0), vec2(9.0, 6.5)), 1.0, st, StrokeKind::Inside);
        if on {
            p.rect_filled(Rect::from_min_size(pos2(c.x - 4.5, c.y - 1.0), vec2(9.0, 6.5)), 1.0, a(col, 90));
        }
        let top = if on { c.y - 5.5 } else { c.y - 6.5 };
        p.line_segment([pos2(c.x - 2.8, c.y - 1.0), pos2(c.x - 2.8, top + 1.5)], st);
        p.line_segment([pos2(c.x + 2.8, c.y - 1.0), pos2(c.x + 2.8, if on { top + 1.5 } else { c.y - 3.5 })], st);
        p.line_segment([pos2(c.x - 2.8, top + 1.5), pos2(c.x + 2.8, top + 1.5)], st);
    })
}

pub fn radio_eye(ui: &mut egui::Ui, on: bool) -> egui::Response {
    icon_button(ui, "show this option", |p, c, hot| {
        let col = if on {
            EMBER_HI
        } else if hot {
            BONE2
        } else {
            BONE3
        };
        p.circle_stroke(c, 5.5, Stroke::new(1.3, col));
        if on {
            p.circle_filled(c, 3.0, col);
        }
    })
}
pub fn switch_icon(ui: &mut egui::Ui, col: Color32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 16.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let st = Stroke::new(1.3, col);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    p.add(Shape::closed_line(vec![pt(-8.0, 6.0), pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0)], st));
    for (i, x) in [-4.5f32, 0.0, 4.5].iter().enumerate() {
        if i == 1 {
            p.circle_filled(pt(*x, 1.5), 1.9, col);
        } else {
            p.circle_stroke(pt(*x, 1.5), 1.6, Stroke::new(1.0, a(col, 150)));
        }
    }
    resp.on_hover_text("Swap set: exactly one option is shown");
}
pub fn drive_icon(ui: &mut egui::Ui, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let st = Stroke::new(1.3, col);
    p.line_segment([pos2(c.x - 6.5, c.y), pos2(c.x + 6.5, c.y)], st);
    p.rect_filled(Rect::from_center_size(pos2(c.x + 2.0, c.y), vec2(4.0, 9.0)), 0.0, col);
}
pub fn glyph(p: &Painter, id: &str, c: Pos2, col: Color32) {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let st = Stroke::new(1.5, col);
    let thin = Stroke::new(1.1, col);
    let soft = a(col, 70);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    let l = |p0: (f32, f32), p1: (f32, f32), s: Stroke| p.line_segment([pt(p0.0, p0.1), pt(p1.0, p1.1)], s);
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| -> Vec<Pos2> {
        (0..=16)
            .map(|i| {
                let t = a0 + (a1 - a0) * i as f32 / 16.0;
                pt(cx + r * t.cos(), cy + r * t.sin())
            })
            .collect()
    };
    match id {
        "select" => {
            p.add(Shape::convex_polygon(
                vec![pt(-4.5, -7.5), pt(-4.5, 5.5), pt(-1.2, 2.4), pt(1.2, 7.8), pt(3.4, 6.8), pt(1.0, 1.8), pt(5.6, 1.8)],
                soft,
                st,
            ));
        }
        "light" | "lamp" => {
            p.circle_stroke(pt(0.0, -1.5), 4.2, st);
            l((-2.0, 3.6), (2.0, 3.6), thin);
            l((-1.5, 5.6), (1.5, 5.6), thin);
            for k in 0..5 {
                let t = -PI + 0.35 + k as f32 * 0.6;
                p.line_segment([pt(t.cos() * 6.0, -1.5 + t.sin() * 6.0), pt(t.cos() * 7.8, -1.5 + t.sin() * 7.8)], thin);
            }
        }
        "cube" | "obj" => {
            let (f, t, r) = (
                [pt(-6.0, -2.0), pt(1.0, -2.0), pt(1.0, 6.0), pt(-6.0, 6.0)],
                [pt(-6.0, -2.0), pt(-2.0, -6.5), pt(5.0, -6.5), pt(1.0, -2.0)],
                [pt(1.0, -2.0), pt(5.0, -6.5), pt(5.0, 1.5), pt(1.0, 6.0)],
            );
            if id == "cube" {
                p.add(Shape::convex_polygon(f.to_vec(), soft, st));
                p.add(Shape::convex_polygon(t.to_vec(), a(col, 40), st));
                p.add(Shape::convex_polygon(r.to_vec(), a(col, 25), st));
            } else {
                for q in [f, t, r] {
                    p.add(Shape::closed_line(q.to_vec(), thin));
                }
            }
        }
        "extrude" => {
            l((-6.0, 6.0), (6.0, 6.0), st);
            l((-6.0, 6.0), (-6.0, 2.0), thin);
            l((6.0, 6.0), (6.0, 2.0), thin);
            l((-6.0, 2.0), (6.0, 2.0), thin);
            l((0.0, 2.0), (0.0, -7.0), st);
            l((0.0, -7.0), (-3.0, -4.0), st);
            l((0.0, -7.0), (3.0, -4.0), st);
        }
        "inset" => {
            for (a, b, s) in [(6.5, 6.5, st), (3.0, 3.0, thin)] {
                l((-a, -b), (a, -b), s);
                l((a, -b), (a, b), s);
                l((a, b), (-a, b), s);
                l((-a, b), (-a, -b), s);
            }
        }
        "bevel" => {
            l((-7.0, 6.0), (-1.0, 6.0), st);
            l((-1.0, 6.0), (6.0, -1.0), st);
            l((6.0, -1.0), (6.0, -7.0), st);
            l((-1.0, 6.0), (6.0, 6.0), thin);
            l((6.0, 6.0), (6.0, -1.0), thin);
        }
        "loopcut" => {
            l((-6.5, -6.0), (6.5, -6.0), thin);
            l((-6.5, 6.0), (6.5, 6.0), thin);
            l((-6.5, -6.0), (-6.5, 6.0), thin);
            l((6.5, -6.0), (6.5, 6.0), thin);
            l((0.0, -8.0), (0.0, 8.0), st);
        }
        "hole" => {
            l((-6.5, -6.5), (6.5, -6.5), thin);
            l((6.5, -6.5), (6.5, 6.5), thin);
            l((6.5, 6.5), (-6.5, 6.5), thin);
            l((-6.5, 6.5), (-6.5, -6.5), thin);
            p.circle_stroke(pt(0.0, 0.0), 3.6, st);
        }
        "subdiv" => {
            l((-6.5, -6.5), (6.5, -6.5), st);
            l((6.5, -6.5), (6.5, 6.5), st);
            l((6.5, 6.5), (-6.5, 6.5), st);
            l((-6.5, 6.5), (-6.5, -6.5), st);
            l((0.0, -6.5), (0.0, 6.5), thin);
            l((-6.5, 0.0), (6.5, 0.0), thin);
        }
        "collider" => {
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                l((a * 7.0, b * 7.0), (a * 3.0, b * 7.0), st);
                l((a * 7.0, b * 7.0), (a * 7.0, b * 3.0), st);
            }
            p.circle_stroke(pt(0.0, 0.0), 2.2, thin);
        }
        "fog" => {
            l((-7.0, -4.0), (3.0, -4.0), st);
            l((-4.0, 0.0), (7.0, 0.0), st);
            l((-7.0, 4.0), (4.0, 4.0), st);
        }
        "merge" => {
            l((-6.5, -6.5), (0.0, 1.0), st);
            l((6.5, -6.5), (0.0, 1.0), st);
            l((0.0, 1.0), (0.0, 7.0), st);
            p.circle_stroke(pt(0.0, 1.0), 2.0, thin);
        }
        "separate" => {
            for (x, y) in [(-3.5, -3.5), (3.5, 3.5)] {
                l((x - 3.0, y - 3.0), (x + 3.0, y - 3.0), st);
                l((x + 3.0, y - 3.0), (x + 3.0, y + 3.0), st);
                l((x + 3.0, y + 3.0), (x - 3.0, y + 3.0), st);
                l((x - 3.0, y + 3.0), (x - 3.0, y - 3.0), st);
            }
        }
        "mirror" => {
            l((0.0, -8.0), (0.0, 8.0), thin);
            l((-2.5, -5.0), (-2.5, 5.0), st);
            l((-2.5, 5.0), (-7.0, 5.0), st);
            l((-7.0, 5.0), (-2.5, -5.0), st);
            l((2.5, -5.0), (2.5, 5.0), thin);
            l((2.5, 5.0), (7.0, 5.0), thin);
            l((7.0, 5.0), (2.5, -5.0), thin);
        }
        "linked" => {
            p.circle_stroke(pt(-3.5, 0.0), 3.5, st);
            p.circle_stroke(pt(3.5, 0.0), 3.5, st);
        }
        "grow" => {
            l((-2.5, -2.5), (2.5, -2.5), st);
            l((2.5, -2.5), (2.5, 2.5), st);
            l((2.5, 2.5), (-2.5, 2.5), st);
            l((-2.5, 2.5), (-2.5, -2.5), st);
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                l((a * 4.0, b * 4.0), (a * 7.0, b * 7.0), thin);
            }
        }
        "invert" => {
            p.circle_stroke(pt(0.0, 0.0), 6.5, st);
            p.circle_filled(pt(-2.0, 0.0), 3.5, col);
            l((0.0, -6.5), (0.0, 6.5), thin);
        }
        "uv" => {
            l((-6.5, -6.5), (6.5, -6.5), thin);
            l((6.5, -6.5), (6.5, 6.5), thin);
            l((6.5, 6.5), (-6.5, 6.5), thin);
            l((-6.5, 6.5), (-6.5, -6.5), thin);
            l((-3.5, 3.5), (3.5, 2.0), st);
            l((3.5, 2.0), (1.5, -3.5), st);
            l((1.5, -3.5), (-3.5, 3.5), st);
        }
        "knife" => {
            l((-7.0, 7.0), (-2.0, 2.0), Stroke::new(2.4, col));
            l((-2.0, 2.0), (7.0, -7.0), st);
            l((-2.0, 2.0), (2.0, 3.5), thin);
            l((2.0, 3.5), (7.0, -7.0), thin);
        }
        "room" => {
            p.add(Shape::line(vec![pt(-7.0, -5.0), pt(-7.0, 6.0), pt(7.0, 6.0), pt(7.0, -5.0)], st));
            p.add(Shape::line(vec![pt(-7.0, 6.0), pt(-3.0, 2.0), pt(3.0, 2.0), pt(7.0, 6.0)], thin));
            l((-3.0, 2.0), (-3.0, -6.0), thin);
            l((3.0, 2.0), (3.0, -6.0), thin);
        }
        "move" => {
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                l((0.0, 0.0), (dx * 7.0, dy * 7.0), st);
                let (ex, ey) = (dx * 7.0, dy * 7.0);
                p.add(Shape::convex_polygon(
                    vec![
                        pt(ex, ey),
                        pt(ex - dx * 3.0 - dy * 2.5, ey - dy * 3.0 - dx * 2.5),
                        pt(ex - dx * 3.0 + dy * 2.5, ey - dy * 3.0 + dx * 2.5),
                    ],
                    col,
                    Stroke::NONE,
                ));
            }
        }
        "rotate" => {
            p.add(Shape::line(arc(0.0, 0.0, 6.0, -0.4, PI * 1.55), st));
            let e = pt(6.0 * (-0.4f32).cos(), 6.0 * (-0.4f32).sin());
            p.add(Shape::convex_polygon(vec![e + vec2(-3.4, -1.0), e + vec2(2.6, -2.6), e + vec2(0.6, 3.2)], col, Stroke::NONE));
        }
        "scale" => {
            p.rect_stroke(Rect::from_min_max(pt(-7.0, -1.0), pt(1.0, 7.0)), 0.0, thin, StrokeKind::Inside);
            l((-2.0, 2.0), (6.5, -6.5), st);
            p.add(Shape::convex_polygon(vec![pt(7.0, -7.0), pt(1.5, -6.5), pt(6.5, -1.5)], col, Stroke::NONE));
        }
        "pose" => {
            p.circle_stroke(pt(0.0, -5.5), 2.2, st);
            l((0.0, -3.2), (0.0, 2.5), st);
            l((0.0, -1.5), (-5.0, -4.0), st);
            l((0.0, -1.5), (5.0, 0.5), st);
            l((0.0, 2.5), (-3.5, 7.5), st);
            l((0.0, 2.5), (4.0, 7.0), st);
        }
        "brush" | "paint3d" => {
            l((5.5, -7.0), (-1.0, 0.5), Stroke::new(2.2, col));
            p.add(Shape::convex_polygon(vec![pt(-1.5, 0.0), pt(1.0, 2.2), pt(-2.5, 7.0), pt(-6.5, 6.5)], soft, st));
            if id == "paint3d" {
                p.circle_stroke(pt(3.5, 4.0), 3.2, thin);
            }
        }
        "vcolor" => {
            p.add(Shape::closed_line(vec![pt(0.0, -6.5), pt(6.5, 5.5), pt(-6.5, 5.5)], thin));
            p.circle_filled(pt(0.0, -6.5), 2.3, Color32::from_rgb(240, 96, 74));
            p.circle_filled(pt(6.5, 5.5), 2.3, Color32::from_rgb(110, 200, 120));
            p.circle_filled(pt(-6.5, 5.5), 2.3, Color32::from_rgb(90, 140, 240));
        }
        "face" => {
            p.add(Shape::convex_polygon(vec![pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)], a(col, 120), thin));
        }
        "edge" => {
            p.add(Shape::closed_line(vec![pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)], Stroke::new(1.0, a(col, 90))));
            l((5.0, -6.0), (6.0, 5.0), Stroke::new(2.4, col));
        }
        "vertex" => {
            p.add(Shape::closed_line(vec![pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)], Stroke::new(1.0, a(col, 90))));
            for q in [pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)] {
                p.circle_filled(q, 2.0, col);
            }
        }
        "bone" | "bones" => {
            p.add(Shape::convex_polygon(vec![pt(-6.0, 6.0), pt(-2.2, 0.8), pt(6.0, -6.0), pt(0.8, 2.2)], soft, thin));
            p.circle_filled(pt(-6.0, 6.0), 2.4, col);
            p.circle_stroke(pt(6.0, -6.0), 1.6, thin);
        }
        "mesh" => {
            p.add(Shape::closed_line(vec![pt(0.0, -7.5), pt(7.5, 6.0), pt(-7.5, 6.0)], st));
            l((-3.7, -0.8), (3.7, -0.8), thin);
            l((-3.7, -0.8), (0.0, 6.0), thin);
            l((3.7, -0.8), (0.0, 6.0), thin);
            for (x, y) in [(0.0, -7.5), (7.5, 6.0), (-7.5, 6.0)] {
                p.circle_filled(pt(x, y), 1.5, col);
            }
        }
        "weights" => {
            p.circle_stroke(pt(0.0, 0.0), 7.0, thin);
            p.circle_filled(pt(0.0, 0.0), 4.6, a(col, 55));
            p.circle_filled(pt(0.0, 0.0), 2.4, col);
        }
        "pivot" => {
            p.circle_stroke(pt(0.0, 0.0), 4.0, st);
            l((0.0, -8.0), (0.0, -5.0), st);
            l((0.0, 5.0), (0.0, 8.0), st);
            l((-8.0, 0.0), (-5.0, 0.0), st);
            l((5.0, 0.0), (8.0, 0.0), st);
            p.circle_filled(pt(0.0, 0.0), 1.2, col);
        }
        "liquid" => {
            let mut v = vec![pt(0.0, -8.0)];
            v.extend(arc(0.0, 2.2, 5.2, -0.45, PI + 0.45).into_iter().rev());
            p.add(Shape::convex_polygon(v, soft, st));
            p.circle_filled(pt(-1.8, 3.2), 1.1, a(col, 160));
        }
        "text" => {
            l((-6.0, -6.0), (6.0, -6.0), st);
            l((0.0, -6.0), (0.0, 6.0), st);
            l((-2.5, 6.0), (2.5, 6.0), thin);
        }
        "mask" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(15.0, 12.0)), 1.0, st, StrokeKind::Inside);
            p.circle_filled(c, 4.2, soft);
            p.circle_stroke(c, 4.2, thin);
        }
        "assets" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(15.0, 12.0)), 1.0, st, StrokeKind::Inside);
            p.add(Shape::line(vec![pt(-6.5, 4.0), pt(-2.5, -1.0), pt(0.5, 2.5), pt(3.0, 0.0), pt(6.5, 4.0)], thin));
            p.circle_filled(pt(3.5, -2.8), 1.3, col);
        }
        "onion" => {
            p.circle_stroke(pt(-3.0, 0.0), 5.2, Stroke::new(1.2, a(col, 120)));
            p.circle_stroke(pt(3.0, 0.0), 5.2, st);
        }
        "play" => {
            p.add(Shape::convex_polygon(vec![pt(-4.5, -6.5), pt(6.0, 0.0), pt(-4.5, 6.5)], col, Stroke::NONE));
        }
        "stop" => {
            p.rect_filled(Rect::from_center_size(c, vec2(11.0, 11.0)), 0.0, col);
        }
        "pause" => {
            for x in [-3.5f32, 3.5] {
                p.rect_filled(Rect::from_center_size(pt(x, 0.0), vec2(3.6, 12.0)), 1.0, col);
            }
        }
        "step_frame" => {
            p.add(Shape::convex_polygon(vec![pt(-6.0, -6.0), pt(2.5, 0.0), pt(-6.0, 6.0)], col, Stroke::NONE));
            p.rect_filled(Rect::from_center_size(pt(5.0, 0.0), vec2(3.0, 12.0)), 1.0, col);
        }
        "step_into" => {
            l((0.0, -8.0), (0.0, 0.0), st);
            p.add(Shape::line(vec![pt(-4.0, -4.0), pt(0.0, 0.5), pt(4.0, -4.0)], st));
            p.circle_filled(pt(0.0, 5.5), 2.4, col);
        }
        "step_out" => {
            l((0.0, 1.0), (0.0, -7.0), st);
            p.add(Shape::line(vec![pt(-4.0, -3.0), pt(0.0, -7.5), pt(4.0, -3.0)], st));
            p.circle_filled(pt(0.0, 5.5), 2.4, col);
        }
        "step_over" => {
            p.add(Shape::line(arc(0.0, 1.0, 6.5, PI, TAU), st));
            p.add(Shape::line(vec![pt(2.8, -1.0), pt(6.5, 1.5), pt(8.5, -2.8)], st));
            p.circle_filled(pt(0.0, 5.0), 2.4, col);
        }
        "play_scene" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(17.0, 15.0)), 2.0, st, StrokeKind::Inside);
            l((-8.0, -3.5), (8.0, -3.5), thin);
            p.add(Shape::convex_polygon(vec![pt(-2.5, -1.0), pt(3.5, 2.3), pt(-2.5, 5.6)], col, Stroke::NONE));
        }
        "key" => {
            p.add(Shape::convex_polygon(vec![pt(0.0, -6.5), pt(5.5, 0.0), pt(0.0, 6.5), pt(-5.5, 0.0)], soft, st));
        }
        "loop" => {
            p.add(Shape::line(arc(0.0, 0.0, 5.6, -0.6, TAU - 1.0), st));
            let e = pt(5.6 * (-0.6f32).cos(), 5.6 * (-0.6f32).sin());
            p.add(Shape::convex_polygon(vec![e + vec2(-3.0, -2.6), e + vec2(3.2, -1.2), e + vec2(-0.6, 3.4)], col, Stroke::NONE));
        }
        "curve" => {
            p.add(Shape::line(
                (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        pt(-7.0 + 14.0 * t, 6.0 - 12.0 * (t * t * (3.0 - 2.0 * t)))
                    })
                    .collect(),
                st,
            ));
            p.circle_filled(pt(-7.0, 6.0), 1.6, col);
            p.circle_filled(pt(7.0, -6.0), 1.6, col);
        }
        "dope" => {
            for (i, y) in [-5.5f32, 0.0, 5.5].iter().enumerate() {
                l((-8.0, *y), (8.0, *y), Stroke::new(1.0, a(col, 90)));
                let x = [-3.5f32, 2.5, -0.5][i];
                p.add(Shape::convex_polygon(vec![pt(x, y - 2.8), pt(x + 2.8, *y), pt(x, y + 2.8), pt(x - 2.8, *y)], col, Stroke::NONE));
            }
        }
        "lock" => {
            p.rect_filled(Rect::from_min_size(pt(-5.0, -0.5), vec2(10.0, 7.5)), 1.0, soft);
            p.rect_stroke(Rect::from_min_size(pt(-5.0, -0.5), vec2(10.0, 7.5)), 1.0, st, StrokeKind::Inside);
            p.add(Shape::line(arc(0.0, -1.0, 3.2, PI, TAU), st));
        }
        "eye" => {
            let top: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    pt(-8.0 + 16.0 * t, -(t * PI).sin() * 5.0)
                })
                .collect();
            let bot: Vec<Pos2> = (0..=12)
                .rev()
                .map(|i| {
                    let t = i as f32 / 12.0;
                    pt(-8.0 + 16.0 * t, (t * PI).sin() * 5.0)
                })
                .collect();
            p.add(Shape::closed_line(top.into_iter().chain(bot).collect(), thin));
            p.circle_filled(c, 2.4, col);
        }
        "group" => {
            p.add(Shape::convex_polygon(
                vec![pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0), pt(-8.0, 6.0)],
                soft,
                st,
            ));
        }
        "effect" => {
            p.add(Shape::convex_polygon(
                vec![pt(0.0, -8.0), pt(1.9, -1.9), pt(8.0, 0.0), pt(1.9, 1.9), pt(0.0, 8.0), pt(-1.9, 1.9), pt(-8.0, 0.0), pt(-1.9, -1.9)],
                soft,
                thin,
            ));
            p.circle_filled(pt(5.5, -5.5), 1.2, col);
        }
        "open" => {
            p.add(Shape::closed_line(vec![pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(6.0, -3.0), pt(6.0, 6.0), pt(-8.0, 6.0)], st));
            p.add(Shape::line(vec![pt(-8.0, 6.0), pt(-5.0, 0.0), pt(8.5, 0.0), pt(6.0, 6.0)], thin));
        }
        "fit" => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                p.add(Shape::line(vec![pt(sx * 7.0, sy * 3.0), pt(sx * 7.0, sy * 7.0), pt(sx * 3.0, sy * 7.0)], st));
            }
            p.rect_filled(Rect::from_center_size(c, vec2(5.0, 5.0)), 0.0, soft);
        }
        "export" => {
            l((0.0, 3.5), (0.0, -7.0), st);
            p.add(Shape::line(vec![pt(-3.5, -3.5), pt(0.0, -7.2), pt(3.5, -3.5)], st));
            p.add(Shape::line(vec![pt(-7.0, 1.0), pt(-7.0, 7.0), pt(7.0, 7.0), pt(7.0, 1.0)], st));
        }
        "import" => {
            l((0.0, -7.0), (0.0, 3.5), st);
            p.add(Shape::line(vec![pt(-3.5, 0.2), pt(0.0, 3.8), pt(3.5, 0.2)], st));
            p.add(Shape::line(vec![pt(-7.0, 1.0), pt(-7.0, 7.0), pt(7.0, 7.0), pt(7.0, 1.0)], st));
        }
        "setup" => {
            p.circle_stroke(pt(0.0, -5.5), 2.4, st);
            l((0.0, -3.0), (0.0, 3.0), st);
            l((-5.0, -0.5), (5.0, -0.5), st);
            l((0.0, 3.0), (-3.5, 8.0), st);
            l((0.0, 3.0), (3.5, 8.0), st);
        }
        "animate" => icon(p, "animate", c, col),
        "undo" | "redo" => {
            let f = if id == "redo" { -1.0 } else { 1.0 };
            let v: Vec<Pos2> =
                arc(0.0, 1.0, 5.5, -FRAC_PI_2 * 1.2, FRAC_PI_2 * 1.0).into_iter().map(|q| pos2(c.x + (q.x - c.x) * f, q.y)).collect();
            p.add(Shape::line(v, st));
            let tip = pt(-5.0 * f, -4.0);
            p.add(Shape::convex_polygon(
                vec![tip + vec2(2.0 * f, -3.2), tip + vec2(-2.2 * f, 0.4), tip + vec2(2.8 * f, 2.6)],
                col,
                Stroke::NONE,
            ));
        }
        "delete" => {
            l((-5.5, -3.5), (5.5, -3.5), st);
            l((-2.0, -5.5), (2.0, -5.5), st);
            p.add(Shape::closed_line(vec![pt(-4.5, -3.5), pt(-3.8, 7.0), pt(3.8, 7.0), pt(4.5, -3.5)], st));
            l((-1.4, -1.0), (-1.2, 4.5), thin);
            l((1.4, -1.0), (1.2, 4.5), thin);
        }
        "duplicate" => {
            p.rect_stroke(Rect::from_min_size(pt(-7.0, -7.0), vec2(9.5, 9.5)), 0.0, thin, StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(pt(-2.5, -2.5), vec2(9.5, 9.5)), 0.0, soft);
            p.rect_stroke(Rect::from_min_size(pt(-2.5, -2.5), vec2(9.5, 9.5)), 0.0, st, StrokeKind::Inside);
        }
        "layers" => {
            for (k, o) in [4.0f32, 0.0, -4.0].iter().enumerate() {
                let cl = if k == 2 { col } else { a(col, 150) };
                p.add(Shape::closed_line(vec![pt(0.0, o - 3.2), pt(7.5, *o), pt(0.0, o + 3.2), pt(-7.5, *o)], Stroke::new(1.2, cl)));
            }
        }
        "box" => {
            p.rect_filled(Rect::from_center_size(c, vec2(13.0, 10.0)), 0.0, a(col, 40));
            p.rect_stroke(Rect::from_center_size(c, vec2(13.0, 10.0)), 0.0, Stroke::new(1.3, col), StrokeKind::Inside);
        }
        "physics" => {
            p.add(Shape::line(
                (0..=14)
                    .map(|i| {
                        let t = i as f32 / 14.0;
                        pt(-7.0 + 14.0 * t, (t * 3.0 * PI).sin() * 4.5 * (1.0 - t * 0.5))
                    })
                    .collect(),
                st,
            ));
        }
        "grid" => {
            for k in [-4.0f32, 0.0, 4.0] {
                l((k, -7.0), (k, 7.0), thin);
                l((-7.0, k), (7.0, k), thin);
            }
        }
        "plus" => {
            l((0.0, -6.0), (0.0, 6.0), st);
            l((-6.0, 0.0), (6.0, 0.0), st);
        }
        "up" | "down" | "left" | "right" => {
            let k = |x: f32, y: f32| match id {
                "up" => (x, -y),
                "left" => (-y, x),
                "right" => (y, x),
                _ => (x, y),
            };
            p.add(Shape::line(
                vec![pt(k(-4.5, -2.2).0, k(-4.5, -2.2).1), pt(k(0.0, 2.6).0, k(0.0, 2.6).1), pt(k(4.5, -2.2).0, k(4.5, -2.2).1)],
                Stroke::new(1.7, col),
            ));
        }
        "close" => {
            l((-4.2, -4.2), (4.2, 4.2), Stroke::new(1.7, col));
            l((4.2, -4.2), (-4.2, 4.2), Stroke::new(1.7, col));
        }
        "minus" => {
            l((-6.0, 0.0), (6.0, 0.0), st);
        }
        "clip" => {
            p.add(Shape::closed_line(vec![pt(-7.0, -6.0), pt(7.0, -6.0), pt(7.0, 6.0), pt(-7.0, 6.0)], thin));
            for k in 0..4 {
                let t = k as f32 / 4.0;
                let (x0, y0) = (-9.0 + 18.0 * t, 9.0 - 18.0 * t);
                l((x0, y0), (x0 + 2.6, y0 - 2.6), st);
            }
        }
        "measure" => {
            p.rect_stroke(Rect::from_min_size(pt(-8.0, -3.0), vec2(16.0, 6.0)), 1.0, st, StrokeKind::Inside);
            for k in 0..5 {
                let x = -6.0 + k as f32 * 3.0;
                l((x, -3.0), (x, if k % 2 == 0 { 0.5 } else { -0.8 }), thin);
            }
        }
        "poly" => {
            let q = [pt(-7.0, 5.0), pt(-5.0, -6.0), pt(3.0, -4.0), pt(7.0, 2.0), pt(1.0, 6.5)];
            p.add(Shape::closed_line(q.to_vec(), st));
            for v in q {
                p.circle_filled(v, 1.7, col);
            }
        }
        "sculpt" => {
            p.add(Shape::line(
                (0..=14)
                    .map(|i| {
                        let t = i as f32 / 14.0;
                        pt(-8.0 + 16.0 * t, 5.0 - (t * PI).sin().powf(1.6) * 9.0)
                    })
                    .collect(),
                st,
            ));
            l((-8.0, 6.0), (8.0, 6.0), thin);
        }
        "scatter" => {
            for (x, y, r) in
                [(-5.0f32, -4.0f32, 1.8f32), (3.0, -6.0, 1.4), (6.0, 1.0, 1.8), (-1.0, 2.0, 2.2), (-6.5, 5.0, 1.3), (3.5, 6.0, 1.3)]
            {
                p.circle_filled(pt(x, y), r, col);
            }
        }
        "entity" => {
            p.add(Shape::convex_polygon(vec![pt(0.0, -7.5), pt(7.0, 0.0), pt(0.0, 7.5), pt(-7.0, 0.0)], soft, st));
            p.circle_filled(c, 1.8, col);
        }
        "trigger" => {
            for (a0, b0) in [
                ((-7.0, -7.0), (-2.0, -7.0)),
                ((2.0, -7.0), (7.0, -7.0)),
                ((7.0, -7.0), (7.0, -2.0)),
                ((7.0, 2.0), (7.0, 7.0)),
                ((7.0, 7.0), (2.0, 7.0)),
                ((-2.0, 7.0), (-7.0, 7.0)),
                ((-7.0, 7.0), (-7.0, 2.0)),
                ((-7.0, -2.0), (-7.0, -7.0)),
            ] {
                l(a0, b0, st);
            }
            p.circle_filled(c, 2.0, col);
        }
        "decal" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 14.0)), 1.0, thin, StrokeKind::Inside);
            p.circle_filled(pt(-1.0, 1.0), 4.0, soft);
            p.circle_stroke(pt(-1.0, 1.0), 4.0, st);
            p.circle_filled(pt(4.0, -4.0), 1.4, col);
        }
        "menu" => {
            for y in [-4.5f32, 0.0, 4.5] {
                l((-6.5, y), (6.5, y), st);
            }
        }
        "wind" => {
            for (y, len) in [(-4.5f32, 12.0f32), (0.0, 15.0), (4.5, 10.0)] {
                p.add(Shape::line(
                    (0..=10)
                        .map(|i| {
                            let t = i as f32 / 10.0;
                            pt(-7.5 + len * t, y - (t * 5.0).sin() * 1.4)
                        })
                        .collect(),
                    st,
                ));
            }
            p.circle_filled(pt(6.0, -4.5), 1.1, col);
        }
        "camera" => {
            p.rect_stroke(Rect::from_center_size(pt(-1.5, 0.0), vec2(11.0, 9.0)), 1.5, st, StrokeKind::Inside);
            p.add(Shape::convex_polygon(vec![pt(4.5, -1.5), pt(8.5, -4.0), pt(8.5, 4.0), pt(4.5, 1.5)], soft, thin));
            p.circle_filled(pt(-1.5, 0.0), 1.7, col);
        }
        "camview" => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                p.add(Shape::line(vec![pt(sx * 7.5, sy * 3.0), pt(sx * 7.5, sy * 5.5), pt(sx * 4.5, sy * 5.5)], st));
            }
            p.circle_stroke(c, 2.0, thin);
        }
        "anchor" => {
            p.circle_stroke(pt(0.0, -5.0), 2.0, st);
            l((0.0, -3.0), (0.0, 6.0), st);
            l((-3.0, -0.5), (3.0, -0.5), thin);
            p.add(Shape::line(arc(0.0, 1.0, 6.0, 0.2, PI - 0.2), st));
        }
        "fxlayer" => {
            p.rect_stroke(Rect::from_min_size(pt(-8.0, -1.0), vec2(16.0, 7.5)), 1.0, thin, StrokeKind::Inside);
            p.add(Shape::convex_polygon(
                vec![
                    pt(0.0, -8.5),
                    pt(1.4, -4.4),
                    pt(5.5, -3.0),
                    pt(1.4, -1.6),
                    pt(0.0, 2.5),
                    pt(-1.4, -1.6),
                    pt(-5.5, -3.0),
                    pt(-1.4, -4.4),
                ],
                soft,
                st,
            ));
        }
        "filter" => {
            p.circle_stroke(pt(-2.5, 0.0), 5.5, st);
            p.circle_filled(pt(2.5, 0.0), 5.5, soft);
            p.circle_stroke(pt(2.5, 0.0), 5.5, thin);
        }
        "blend" => {
            p.circle_filled(pt(-2.5, 0.0), 4.8, a(col, 110));
            p.circle_stroke(pt(2.5, 0.0), 4.8, thin);
        }
        "switch" => {
            p.add(Shape::closed_line(
                vec![pt(-8.0, 6.0), pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0)],
                thin,
            ));
            for (i, x) in [-4.5f32, 0.0, 4.5].iter().enumerate() {
                if i == 1 {
                    p.circle_filled(pt(*x, 1.5), 1.9, col);
                } else {
                    p.circle_stroke(pt(*x, 1.5), 1.6, Stroke::new(1.0, a(col, 150)));
                }
            }
        }
        "create" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 14.0)), 2.0, thin, StrokeKind::Inside);
            l((0.0, -4.0), (0.0, 4.0), st);
            l((-4.0, 0.0), (4.0, 0.0), st);
        }
        "overlays" => {
            p.rect_stroke(Rect::from_min_size(pt(-7.5, -7.5), vec2(11.0, 11.0)), 1.0, thin, StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(pt(-3.5, -3.5), vec2(11.0, 11.0)), 1.0, soft);
            p.rect_stroke(Rect::from_min_size(pt(-3.5, -3.5), vec2(11.0, 11.0)), 1.0, st, StrokeKind::Inside);
        }
        "wire" => {
            p.add(Shape::closed_line(vec![pt(-7.0, -6.0), pt(7.0, -6.0), pt(7.0, 6.0), pt(-7.0, 6.0)], thin));
            l((-7.0, -6.0), (7.0, 6.0), thin);
            l((0.0, -6.0), (0.0, 6.0), thin);
            l((-7.0, 0.0), (7.0, 0.0), thin);
            for (x, y) in [(-7.0, -6.0), (7.0, 6.0), (0.0, 0.0)] {
                p.circle_filled(pt(x, y), 1.5, col);
            }
        }
        "pen" => {
            p.add(Shape::closed_line(vec![pt(-7.0, 7.0), pt(-6.0, 2.5), pt(3.0, -6.5), pt(6.5, -3.0), pt(-2.5, 6.0)], thin));
            l((0.5, -4.0), (4.0, -0.5), thin);
        }
        "nib" => {
            p.add(Shape::closed_line(vec![pt(0.0, 8.0), pt(-5.0, -0.5), pt(-3.0, -7.5), pt(3.0, -7.5), pt(5.0, -0.5)], thin));
            l((0.0, 8.0), (0.0, 1.0), thin);
            p.circle_filled(pt(0.0, -0.5), 1.5, col);
        }
        "eraser" => {
            p.add(Shape::closed_line(vec![pt(-8.0, 2.0), pt(0.0, -6.0), pt(7.0, 1.0), pt(1.0, 7.0), pt(-3.0, 7.0)], thin));
            l((-4.0, -2.0), (3.0, 5.0), thin);
            l((-3.0, 7.0), (8.0, 7.0), thin);
        }
        "bucket" => {
            p.add(Shape::closed_line(vec![pt(-6.0, -2.5), pt(5.0, -2.5), pt(3.5, 7.0), pt(-4.5, 7.0)], thin));
            p.add(Shape::line(vec![pt(-6.0, -2.5), pt(-0.5, -8.0), pt(5.0, -2.5)], thin));
            p.rect_filled(Rect::from_min_max(pt(-5.0, 2.0), pt(4.2, 6.5)), 0.0, soft);
        }
        "sparkle" => {
            for (x, y, r) in [(-3.0f32, -2.0f32, 5.0f32), (4.5, 4.0, 3.0)] {
                p.add(Shape::convex_polygon(
                    vec![
                        pt(x, y - r),
                        pt(x + r * 0.28, y - r * 0.28),
                        pt(x + r, y),
                        pt(x + r * 0.28, y + r * 0.28),
                        pt(x, y + r),
                        pt(x - r * 0.28, y + r * 0.28),
                        pt(x - r, y),
                        pt(x - r * 0.28, y - r * 0.28),
                    ],
                    soft,
                    thin,
                ));
            }
        }
        _ => {
            p.circle_stroke(c, 5.0, st);
        }
    }
}
pub fn a_ember(al: u8) -> Color32 {
    a(EMBER, al)
}

pub fn tool_button(ui: &mut egui::Ui, id: &str, selected: bool, title: &str, shortcut: &str, desc: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, title));
    let p = ui.painter();
    let on = ui.is_enabled();
    let hot = resp.hovered() && on;
    let down = resp.is_pointer_button_down_on() && on;
    if selected {
        p.rect_filled(rect, 6.0, a(EMBER, 30));
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, a(EMBER, 110)), StrokeKind::Inside);
    } else if down {
        p.rect_filled(rect, 6.0, Color32::from_rgb(74, 57, 51));
    } else if hot {
        p.rect_filled(rect, 6.0, INK3);
    }
    if resp.has_focus() {
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, BONE), StrokeKind::Inside);
    }
    let col = if !on {
        a(BONE3, 150)
    } else if selected {
        EMBER_HI
    } else if hot {
        Color32::WHITE
    } else {
        BONE2
    };
    glyph(p, id, rect.center() - vec2(0.0, 0.5), col);
    resp.on_hover_ui(|ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).font(FontId::new(13.0, semibold())).color(BONE));
            if !shortcut.is_empty() {
                ui.label(egui::RichText::new(shortcut).monospace().color(BONE3));
            }
        });
        if !desc.is_empty() {
            ui.label(egui::RichText::new(desc).small().color(BONE2));
        }
    })
}
pub fn icon_text_button(ui: &mut egui::Ui, id: &str, text: &str, selected: bool, tip: &str) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::new(13.0, semibold()), BONE);
    let w = 35.0 + gal.size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, text));
    let p = ui.painter();
    let hot = resp.hovered();
    let down = resp.is_pointer_button_down_on();
    if selected {
        p.rect_filled(rect, 6.0, a(EMBER, 30));
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, a(EMBER, 110)), StrokeKind::Inside);
    } else if down {
        p.rect_filled(rect, 6.0, Color32::from_rgb(74, 57, 51));
    } else if hot {
        p.rect_filled(rect, 6.0, INK3);
    }
    if resp.has_focus() {
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, BONE), StrokeKind::Inside);
    }
    let col = if selected {
        EMBER_HI
    } else if hot {
        Color32::WHITE
    } else {
        BONE2
    };
    glyph(p, id, pos2(rect.min.x + 15.0, rect.center().y - 0.5), col);
    p.text(
        pos2(rect.min.x + 28.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        FontId::new(13.0, semibold()),
        if selected { BONE } else { col },
    );
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

pub const PANEL_BG: Color32 = Color32::from_rgb(14, 11, 10);
pub const CARD: Color32 = Color32::from_rgb(22, 17, 16);
pub const CARD_HOVER: Color32 = Color32::from_rgb(33, 26, 24);
pub const CARD_SEL: Color32 = Color32::from_rgb(62, 35, 22);
pub const WELL: Color32 = Color32::from_rgb(27, 21, 20);
pub const FRAME: Color32 = Color32::from_rgb(86, 67, 59);
pub const GOLD: Color32 = Color32::from_rgb(232, 182, 94);
pub const DANGER: Color32 = Color32::from_rgb(240, 96, 74);
pub const WARN: Color32 = Color32::from_rgb(240, 184, 64);
pub const SUCCESS: Color32 = Color32::from_rgb(136, 200, 104);
pub const ACTION_FILL: Color32 = Color32::from_rgb(220, 92, 32);

pub fn parse_number(text: &str) -> Option<f64> {
    let t: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '\u{2212}' => '-',
            ',' => '.',
            c => c,
        })
        .collect();
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}
pub fn drag_value<'a, N: egui::emath::Numeric>(v: &'a mut N) -> egui::DragValue<'a> {
    egui::DragValue::new(v).custom_parser(parse_number)
}
pub fn slider<'a, N: egui::emath::Numeric>(v: &'a mut N, range: std::ops::RangeInclusive<N>) -> egui::Slider<'a> {
    egui::Slider::new(v, range).custom_parser(parse_number)
}

pub fn color_rgb(ui: &mut egui::Ui, c: &mut [f32; 3]) -> egui::Response {
    let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut b = [to(c[0]), to(c[1]), to(c[2])];
    let r = ui.color_edit_button_srgb(&mut b);
    if r.changed() {
        *c = [b[0] as f32 / 255.0, b[1] as f32 / 255.0, b[2] as f32 / 255.0];
    }
    r
}
pub fn color_rgba(ui: &mut egui::Ui, c: &mut [f32; 4]) -> egui::Response {
    let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut b = egui::Color32::from_rgba_unmultiplied(to(c[0]), to(c[1]), to(c[2]), to(c[3]));
    let r = egui::color_picker::color_edit_button_srgba(ui, &mut b, egui::color_picker::Alpha::OnlyBlend);
    if r.changed() {
        let u = b.to_srgba_unmultiplied();
        *c = [u[0] as f32 / 255.0, u[1] as f32 / 255.0, u[2] as f32 / 255.0, u[3] as f32 / 255.0];
    }
    r
}

pub const EXPORT_WIDTH: f32 = 300.0;
pub fn export_window(button: &egui::Response, add: impl FnOnce(&mut egui::Ui)) {
    egui::Popup::menu(button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(EXPORT_WIDTH);
        section(ui, "Export");
        add(ui);
    });
}

pub fn main_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.to_string()).strong().color(Color32::WHITE)).fill(ACTION_FILL)
}

pub fn primary_button(ui: &mut egui::Ui, glyph_id: &str, text: &str, tip: &str) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::new(13.0, semibold()), Color32::WHITE);
    let gw = if glyph_id.is_empty() { 0.0 } else { 22.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(gal.size().x + 24.0 + gw, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text));
    let p = ui.painter();
    let on = ui.is_enabled();
    let fill = if !on {
        a(ACTION_FILL, 90)
    } else if resp.is_pointer_button_down_on() {
        EMBER_DIM
    } else if resp.hovered() {
        EMBER
    } else {
        ACTION_FILL
    };
    p.rect_filled(rect, 6.0, fill);
    p.line_segment([rect.left_top() + vec2(6.0, 0.5), rect.right_top() + vec2(-6.0, 0.5)], Stroke::new(1.0, a(EMBER_HI, 120)));
    if !glyph_id.is_empty() {
        glyph(p, glyph_id, pos2(rect.min.x + 16.0, rect.center().y - 0.5), Color32::WHITE);
    }
    p.galley(pos2(rect.min.x + 12.0 + gw, rect.center().y - gal.size().y / 2.0), gal, Color32::WHITE);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
pub fn quiet_button(ui: &mut egui::Ui, text: &str, tip: &str) -> egui::Response {
    let r = ui.add(egui::Button::new(egui::RichText::new(text).color(BONE)).frame_when_inactive(false).min_size(vec2(0.0, 28.0)));
    if tip.is_empty() { r } else { r.on_hover_text(tip) }
}
pub fn small(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    let padding = ui.spacing().button_padding;
    ui.spacing_mut().button_padding = vec2(6.0, 2.0);
    let response = ui.add(egui::Button::new(text).min_size(vec2(20.0, 20.0)));
    ui.spacing_mut().button_padding = padding;
    response
}

pub fn segmented_rows(widths: &[f32], room: f32) -> Vec<(usize, f32, usize)> {
    let mut out = vec![];
    let (mut x, mut row) = (0.0f32, 0usize);
    for (index, width) in widths.iter().enumerate() {
        if x > 0.0 && x + width > room + 0.5 {
            row += 1;
            x = 0.0;
        }
        out.push((index, x, row));
        x += width;
    }
    out
}

pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str, &str)]) -> bool {
    let font = FontId::new(12.5, semibold());
    let natural: Vec<f32> =
        items.iter().map(|(_, t, _)| ui.painter().layout_no_wrap(t.to_string(), font.clone(), BONE).size().x + 22.0).collect();
    let avail: f32 = ui.available_width();
    let room: f32 = (avail - 4.0).max(40.0);
    let shown: Vec<String> = items
        .iter()
        .zip(&natural)
        .map(
            |((_, t, _), w)| {
                if *w > room && avail > 60.0 { elide(ui.painter(), t, &font, (room - 22.0).max(14.0), false) } else { t.to_string() }
            },
        )
        .collect();
    let ws: Vec<f32> = shown.iter().map(|t| ui.painter().layout_no_wrap(t.clone(), font.clone(), BONE).size().x + 22.0).collect();
    let places = segmented_rows(&ws, if avail > 60.0 { room } else { f32::INFINITY });
    let rows = places.last().map_or(1, |p| p.2 + 1);
    let wide = places.iter().map(|(i, x, _)| x + ws[*i]).fold(0.0f32, f32::max);
    let (rect, _) = ui.allocate_exact_size(vec2(wide + 4.0, rows as f32 * 24.0 + 4.0), egui::Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 7.0, INK0);
    p.rect_stroke(rect, 7.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let mut changed = false;
    for (i, (v, t, tip)) in items.iter().enumerate() {
        let (_, x, row) = places[i];
        let r = Rect::from_min_size(pos2(rect.min.x + 2.0 + x, rect.min.y + 2.0 + row as f32 * 24.0), vec2(ws[i], 24.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", i, *t)), egui::Sense::click());
        let on = *value == *v;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, *t));
        if on {
            p.rect_filled(r, 5.0, INK3);
            p.rect_stroke(r, 5.0, Stroke::new(1.0, a(EMBER, 120)), StrokeKind::Inside);
        } else if resp.hovered() {
            p.rect_filled(r, 5.0, INK2);
        }
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            &shown[i],
            font.clone(),
            if on {
                BONE
            } else if resp.hovered() {
                Color32::WHITE
            } else {
                BONE2
            },
        );
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(*tip) };
        if resp.clicked() && !on {
            *value = *v;
            changed = true;
        }
    }
    changed
}
pub fn segmented_str(ui: &mut egui::Ui, value: &mut String, items: &[(&str, &str, &str)], changed: &mut bool) {
    let mut idx = items.iter().position(|i| i.0 == value.as_str()).unwrap_or(0);
    let list: Vec<(usize, &str, &str)> = items.iter().enumerate().map(|(i, it)| (i, it.1, it.2)).collect();
    if segmented(ui, &mut idx, &list) {
        *value = items[idx].0.to_string();
        *changed = true;
    }
}
pub fn more_menu(ui: &mut egui::Ui, tip: &str, add: impl FnOnce(&mut egui::Ui)) {
    let r = tool_button(ui, "menu", false, if tip.is_empty() { "More" } else { tip }, "", "");
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(220.0);
        add(ui);
    });
}
/// Gives a control an accessible name (screen readers and UI tests): the name is the label that sits next to it.
pub fn named(resp: egui::Response, label: &str) -> egui::Response {
    let id = resp.id;
    resp.ctx.accesskit_node_builder(id, |n| n.set_label(label));
    resp
}
pub fn icon_btn(ui: &mut egui::Ui, id: &str, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), if tip.is_empty() { id } else { tip }));
    let on = ui.is_enabled();
    let hot = resp.hovered() && on;
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.is_pointer_button_down_on() && on {
            p.rect_filled(rect, 5.0, INK2);
        } else if hot {
            p.rect_filled(rect, 5.0, INK3);
        }
        glyph(
            p,
            id,
            rect.center(),
            if !on {
                a(BONE3, 90)
            } else if hot {
                BONE
            } else {
                BONE2
            },
        );
    }
    let resp = if hot { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
pub fn icon_btn_if(ui: &mut egui::Ui, enabled: bool, id: &str, tip: &str) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| icon_btn(ui, id, tip)).inner
}
pub fn icon_menu(ui: &mut egui::Ui, id: &str, tip: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::InnerResponse<()> {
    let r = icon_btn(ui, id, tip);
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(160.0);
        add(ui);
    });
    egui::InnerResponse::new((), r)
}
pub fn disclosure(ui: &mut egui::Ui, open: bool, text: egui::RichText) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, a0) = ui.allocate_exact_size(vec2(16.0, 20.0), egui::Sense::click());
        let b = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
        let hot = a0.hovered() || b.hovered();
        glyph(ui.painter(), if open { "down" } else { "right" }, r.center(), if hot { BONE } else { BONE2 });
        a0.union(b)
    })
    .inner
}
pub fn group() -> egui::Frame {
    egui::Frame::new().fill(INK2).corner_radius(3).inner_margin(egui::Margin { left: 12, right: 10, top: 8, bottom: 10 })
}
static ACCENT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn set_accent(colour: Option<Color32>) {
    ACCENT.store(colour.map_or(0, |c| u32::from_be_bytes([255, c.r(), c.g(), c.b()])), std::sync::atomic::Ordering::Relaxed);
}
pub fn accent() -> Color32 {
    let [on, r, g, b] = ACCENT.load(std::sync::atomic::Ordering::Relaxed).to_be_bytes();
    if on == 0 { EMBER } else { Color32::from_rgb(r, g, b) }
}

pub fn section(ui: &mut egui::Ui, title: &str) {
    if ui.layout().main_dir().is_horizontal() {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (notch, _) = ui.allocate_exact_size(vec2(3.0, 12.0), egui::Sense::hover());
        ui.painter().rect_filled(notch, 1.5, accent());
        ui.add(egui::Label::new(egui::RichText::new(title.to_uppercase()).size(11.0).extra_letter_spacing(1.4).color(BONE2)).truncate());
        return;
    }
    ui.add_space(10.0);
    let w = ui.available_width();
    let galley = ui.painter().layout_no_wrap(title.to_uppercase(), FontId::new(11.0, semibold()), BONE2);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 24.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 7.0, INK2);
    p.line_segment([rect.left_top() + vec2(7.0, 0.5), rect.right_top() + vec2(-7.0, 0.5)], Stroke::new(1.0, Color32::from_white_alpha(18)));
    p.line_segment(
        [rect.left_bottom() + vec2(7.0, -0.5), rect.right_bottom() + vec2(-7.0, -0.5)],
        Stroke::new(1.0, Color32::from_black_alpha(140)),
    );
    p.rect_filled(Rect::from_min_size(rect.left_top() + vec2(8.0, 6.0), vec2(3.0, 12.0)), 1.5, accent());
    let max_w = (w - 28.0).max(20.0);
    let shown = if galley.size().x > max_w {
        elide(p, &title.to_uppercase(), &FontId::new(11.0, semibold()), max_w, false)
    } else {
        title.to_uppercase()
    };
    p.text(rect.left_center() + vec2(18.0, 0.0), egui::Align2::LEFT_CENTER, shown, FontId::new(11.0, semibold()), BONE2);
    ui.add_space(4.0);
}
pub fn bar_row(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    let key = ui.id().with(("kiln_bar_row_widths", id));
    let avail: f32 = ui.available_width();
    let (nat_l, nat_r): (f32, f32) = ui.data(|d| d.get_temp(key)).unwrap_or((0.0, 0.0));
    if nat_l + nat_r + 14.0 > avail && nat_l > 0.0 {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            left(ui);
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                right(ui);
            });
        });
        if avail > nat_l + nat_r + 14.0 {
            ui.data_mut(|d| d.remove_temp::<(f32, f32)>(key));
            ui.ctx().request_repaint();
        }
    } else {
        let mut widths: (f32, f32) = (0.0, 0.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let x0 = ui.cursor().left();
            left(ui);
            widths.0 = ui.cursor().left() - x0;
            let r = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                right(ui);
            });
            widths.1 = r.response.rect.width().min(avail);
        });
        if widths.0 + widths.1 + 14.0 > avail && widths.0 > 0.0 {
            ui.data_mut(|d| d.insert_temp(key, widths));
            ui.ctx().request_discard("a bar did not fit: wrapping it");
        }
    }
}
pub fn top_bar(ui: &mut egui::Ui, id: &str, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    egui::Panel::top(egui::Id::unique(id).with("kiln_top_bar")).frame(bar_card()).show(ui, |ui| {
        heat_lines(ui, ui.max_rect().expand2(vec2(10.0, 6.0)), 0.4);
        bar_row(ui, id, left, right);
        let under = ui.min_rect().expand2(vec2(10.0, 5.0));
        ui.painter().with_clip_rect(under.expand(2.0)).rect_filled(
            Rect::from_min_max(pos2(under.left(), under.bottom() - 2.0), under.max),
            0.0,
            accent().gamma_multiply(0.75),
        );
    });
}

static HEAT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn set_heat(on: bool) {
    HEAT_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}
pub fn heat_on() -> bool {
    HEAT_ON.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn heat_lines(ui: &egui::Ui, rect: Rect, strength: f32) {
    if !heat_on() || rect.width() < 40.0 || rect.height() < 40.0 || strength <= 0.0 {
        return;
    }
    let (pattern, scale) = crate::backdrop::chosen();
    crate::backdrop::paint(&ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())), ui.ctx(), rect, &pattern, strength * scale);
}
pub fn list_keys(ctx: &egui::Context) -> (bool, bool) {
    if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
        return (false, false);
    }
    ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::Delete), i.consume_key(egui::Modifiers::NONE, egui::Key::F2)))
}
pub fn esc(ctx: &egui::Context) -> bool {
    if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
        return false;
    }
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}
pub fn rename_key(ctx: &egui::Context) -> bool {
    if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
        return false;
    }
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2))
}
pub fn delete_here(ui: &egui::Ui) -> bool {
    if ui.ctx().text_edit_focused() || egui::Popup::is_any_open(ui.ctx()) || !ui.rect_contains_pointer(ui.max_rect()) {
        return false;
    }
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete))
}
pub fn delete_twice(ui: &egui::Ui, what: &str, name: &str) -> bool {
    if !delete_here(ui) {
        return false;
    }
    let id = egui::Id::new(("delete_twice", what.to_string()));
    let now = ui.input(|i| i.time);
    let before: Option<(String, f64)> = ui.data(|d| d.get_temp(id));
    if before.is_some_and(|(n, at)| n == name && now - at < 4.0) {
        ui.data_mut(|d| d.remove_temp::<(String, f64)>(id));
        return true;
    }
    ui.data_mut(|d| d.insert_temp(id, (name.to_string(), now)));
    crate::tabs::notify(crate::tabs::Level::Info, format!("Press Delete again to delete “{name}”"));
    false
}
pub fn focus_field(ctx: &egui::Context, id: &str) {
    ctx.memory_mut(|m| m.request_focus(egui::Id::new(id)));
}
pub fn dialog_look(ui: &mut egui::Ui) {
    window_heat(ui);
    spacing_rules(ui.style_mut());
    ui.add_space(2.0);
}
pub fn window_heat(ui: &egui::Ui) {
    let r = ui.max_rect().expand(ui.spacing().window_margin.leftf());
    heat_lines(ui, r, 0.35);
}
pub fn brick_motif(p: &Painter, rect: Rect, col: Color32) {
    let (bw, bh) = ((rect.width() - 2.0) / 2.5, (rect.height() - 1.0) / 2.0);
    let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
    for (row, xs) in [(0.0f32, [0.0f32, 1.0, 2.0]), (1.0, [-0.5, 0.5, 1.5])] {
        for k in xs {
            let x = rect.min.x + k * (bw + 1.0);
            let y = rect.min.y + row * (bh + 1.0);
            clip.rect_filled(
                Rect::from_min_size(pos2(x, y), vec2(bw, bh)),
                1.0,
                if row == 0.0 { col } else { a(col, (col.a() as f32 * 0.7) as u8) },
            );
        }
    }
}
pub fn scrollbar(ui: &mut egui::Ui, id: &str, rect: Rect, vertical: bool, pos: &mut f32, view: f32, total: f32) -> bool {
    let max = (total - view).max(0.0);
    let before = *pos;
    *pos = pos.clamp(0.0, max);
    let p = ui.painter().with_clip_rect(rect.expand(1.0));
    let a = 12.0_f32.min(if vertical { rect.height() } else { rect.width() } / 4.0);
    let (b0, b1, track) = if vertical {
        (
            Rect::from_min_size(rect.min, vec2(rect.width(), a)),
            Rect::from_min_max(pos2(rect.min.x, rect.max.y - a), rect.max),
            Rect::from_min_max(pos2(rect.min.x, rect.min.y + a + 1.0), pos2(rect.max.x, rect.max.y - a - 1.0)),
        )
    } else {
        (
            Rect::from_min_size(rect.min, vec2(a, rect.height())),
            Rect::from_min_max(pos2(rect.max.x - a, rect.min.y), rect.max),
            Rect::from_min_max(pos2(rect.min.x + a + 1.0, rect.min.y), pos2(rect.max.x - a - 1.0, rect.max.y)),
        )
    };
    p.rect_filled(track, 4.0, INK0);
    p.rect_stroke(track, 4.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let step = (view * 0.15).max(max / 200.0).max(1e-4);
    for (k, b) in [b0, b1].into_iter().enumerate() {
        let r = ui.interact(b, egui::Id::unique((id, "arrow", k)), egui::Sense::click_and_drag());
        let hot = r.hovered() || r.is_pointer_button_down_on();
        if r.is_pointer_button_down_on() {
            *pos = (*pos + if k == 0 { -step * 0.25 } else { step * 0.25 }).clamp(0.0, max);
            ui.ctx().request_repaint();
        }
        let c = b.center();
        let s = a * 0.28;
        let col = if max <= 0.0 {
            BONE3.gamma_multiply(0.4)
        } else if hot {
            EMBER_HI
        } else {
            BONE2
        };
        let pts = match (vertical, k) {
            (true, 0) => [c + vec2(-s, s * 0.6), c + vec2(s, s * 0.6), c + vec2(0.0, -s * 0.7)],
            (true, _) => [c + vec2(-s, -s * 0.6), c + vec2(s, -s * 0.6), c + vec2(0.0, s * 0.7)],
            (false, 0) => [c + vec2(s * 0.6, -s), c + vec2(s * 0.6, s), c + vec2(-s * 0.7, 0.0)],
            _ => [c + vec2(-s * 0.6, -s), c + vec2(-s * 0.6, s), c + vec2(s * 0.7, 0.0)],
        };
        p.add(egui::Shape::convex_polygon(pts.to_vec(), col, Stroke::NONE));
        r.on_hover_text(if k == 0 { "Scroll back" } else { "Scroll on" });
    }
    let len = if vertical { track.height() } else { track.width() };
    if len < 8.0 {
        return *pos != before;
    }
    let frac = if total > 0.0 { (view / total).clamp(0.05, 1.0) } else { 1.0 };
    let hl = (len * frac).max(20.0).min(len);
    let room = len - hl;
    let at = if max > 0.0 { *pos / max * room } else { 0.0 };
    let handle = if vertical {
        Rect::from_min_size(pos2(track.min.x + 2.0, track.min.y + at), vec2(track.width() - 4.0, hl))
    } else {
        Rect::from_min_size(pos2(track.min.x + at, track.min.y + 2.0), vec2(hl, track.height() - 4.0))
    };
    let tr = ui.interact(track, egui::Id::unique((id, "track")), egui::Sense::click_and_drag());
    if tr.dragged() && room > 0.0 {
        let d = if vertical { tr.drag_delta().y } else { tr.drag_delta().x };
        *pos = (*pos + d / room * max).clamp(0.0, max);
    } else if tr.clicked()
        && let Some(q) = tr.interact_pointer_pos()
    {
        let v = if vertical { q.y } else { q.x };
        let (lo, hi) = if vertical { (handle.min.y, handle.max.y) } else { (handle.min.x, handle.max.x) };
        if v < lo {
            *pos = (*pos - view).max(0.0);
        } else if v > hi {
            *pos = (*pos + view).min(max);
        }
    }
    let hot = tr.hovered() || tr.dragged();
    if max > 0.0 {
        p.rect_filled(
            handle,
            3.0,
            if tr.dragged() {
                EMBER
            } else if hot {
                Color32::from_rgb(120, 92, 84)
            } else {
                INK3.gamma_multiply(1.6)
            },
        );
        p.rect_stroke(handle, 3.0, Stroke::new(1.0, Color32::from_white_alpha(if hot { 50 } else { 22 })), egui::StrokeKind::Inside);
    }
    *pos != before
}

pub fn scroll_list<R>(ui: &mut egui::Ui, id: &str, max_h: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let key = egui::Id::unique(("scroll_list_want", id));
    let mut sa = egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height((max_h - 32.0).max(40.0))
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
    if let Some(w) = ui.data_mut(|d| d.remove_temp::<f32>(key)) {
        sa = sa.vertical_scroll_offset(w);
    }
    let out = sa.show(ui, add);
    let (off, maxo) = (out.state.clamped_offset().y, (out.content_size.y - out.inner_rect.height()).max(0.0));
    if maxo > 1.0 {
        let page = out.inner_rect.height() * 0.8;
        let mut want = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let b = |ui: &mut egui::Ui, t: &str, tip: &str, en: bool| {
                ui.add_enabled(en, egui::Button::new(egui::RichText::new(t).size(11.0)).min_size(vec2(26.0, 18.0)))
                    .on_disabled_hover_text(if t == "⇑" || t == "▲" { "Already at the top" } else { "Already at the end" })
                    .on_hover_text(tip)
                    .clicked()
            };
            if b(ui, "⇑", "To the top", off > 0.5) {
                want = Some(0.0);
            }
            if b(ui, "▲", "Scroll up", off > 0.5) {
                want = Some((off - page).max(0.0));
            }
            if b(ui, "▼", "Scroll down", off < maxo - 0.5) {
                want = Some((off + page).min(maxo));
            }
            if b(ui, "⤓", "To the end", off < maxo - 0.5) {
                want = Some(maxo);
            }
            ui.label(egui::RichText::new(format!("{:.0}%", off / maxo * 100.0)).size(10.5).color(BONE3));
        });
        if let Some(w) = want {
            ui.data_mut(|d| d.insert_temp(key, w));
            ui.ctx().request_repaint();
        }
    }
    out.inner
}

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/glyph_tests.rs"]
mod glyph_tests;

pub fn elide(p: &egui::Painter, text: &str, font: &egui::FontId, max_w: f32, middle: bool) -> String {
    let width = |s: &str| p.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x;
    if text.is_empty() || width(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    if max_w < width("…") {
        return String::new();
    }
    let build = |keep: usize| -> String {
        if !middle {
            let mut s: String = chars[..keep.min(n)].iter().collect();
            s.push('…');
            return s;
        }
        let tail = (keep / 2).min(n);
        let head = keep - tail;
        let mut s: String = chars[..head.min(n)].iter().collect();
        s.push('…');
        s.extend(chars[n - tail..].iter());
        s
    };
    let (mut lo, mut hi) = (0usize, n);
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if width(&build(mid)) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    build(lo)
}
pub fn text_fit(
    p: &egui::Painter,
    at: egui::Pos2,
    align: egui::Align2,
    text: &str,
    font: egui::FontId,
    color: Color32,
    max_w: f32,
    middle: bool,
) -> egui::Rect {
    let s = elide(p, text, &font, max_w.max(0.0), middle);
    p.text(at, align, s, font, color)
}

#[cfg(test)]
pub fn text_overlaps(out: &egui::FullOutput) -> Vec<String> {
    fn collect(shape: &Shape, clip: Rect, found: &mut Vec<(Rect, String)>, cropped: &mut Vec<String>) {
        match shape {
            Shape::Vec(list) => {
                for inner in list {
                    collect(inner, clip, found, cropped);
                }
            }
            Shape::Text(text) => {
                let raw: String = text.galley.text().to_string();
                if raw.trim().is_empty() || text.opacity_factor <= 0.01 {
                    return;
                }
                for row in &text.galley.rows {
                    if row.row.glyphs.is_empty() {
                        continue;
                    }
                    let full: Rect = row.rect_without_leading_space().translate(text.pos.to_vec2());
                    let visible: Rect = full.intersect(clip);
                    if visible.width() > 2.0 && visible.height() > 2.0 {
                        found.push((visible, raw.clone()));
                    }
                    let small_box: bool = clip.width() < 260.0 && clip.height() < 260.0 && clip.width() > 8.0;
                    if small_box
                        && full.width() * full.height() > 1.0
                        && (visible.width() * visible.height()) / (full.width() * full.height()) < 0.88
                        && visible.width() > 0.0
                    {
                        cropped.push(format!("{raw:?} is cropped by its box {:?} (text {:?})", clip, full));
                    }
                }
            }
            _ => {}
        }
    }
    let mut found: Vec<(Rect, String)> = Vec::new();
    let mut cropped: Vec<String> = Vec::new();
    for clipped in &out.shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut found, &mut cropped);
    }
    let mut report: Vec<String> = Vec::new();
    for a in 0..found.len() {
        for b in (a + 1)..found.len() {
            let (ra, ta) = &found[a];
            let (rb, tb) = &found[b];
            if ta == tb {
                continue;
            }
            let both: Rect = ra.intersect(*rb);
            if both.width() <= 0.0 || both.height() <= 0.0 {
                continue;
            }
            let area: f32 = both.width() * both.height();
            let small: f32 = (ra.width() * ra.height()).min(rb.width() * rb.height());
            if small > 0.0 && area / small > 0.2 && both.width() > 3.0 && both.height() > 3.0 {
                report.push(format!("{ta:?} {:?} overlaps {tb:?} {:?}", ra, rb));
            }
        }
    }
    let _ = cropped;
    report
}

#[cfg(test)]
pub fn long_text(out: &egui::FullOutput, longest: usize) -> Vec<String> {
    fn walk(shape: &Shape, clip: Rect, longest: usize, found: &mut Vec<String>) {
        match shape {
            Shape::Vec(list) => {
                for inner in list {
                    walk(inner, clip, longest, found);
                }
            }
            Shape::Text(text) => {
                let seen: Rect = text.visual_bounding_rect().intersect(clip);
                if text.opacity_factor <= 0.01 || seen.width() <= 2.0 || seen.height() <= 2.0 {
                    return;
                }
                for piece in text.galley.text().split('\n') {
                    if piece.trim().chars().count() > longest {
                        found.push(piece.trim().to_string());
                    }
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &out.shapes {
        walk(&clipped.shape, clipped.clip_rect, longest, &mut found);
    }
    found
}

#[cfg(test)]
pub fn small_text(out: &egui::FullOutput, floor: f32) -> Vec<String> {
    fn walk(shape: &Shape, clip: Rect, floor: f32, found: &mut Vec<String>) {
        match shape {
            Shape::Vec(list) => {
                for inner in list {
                    walk(inner, clip, floor, found);
                }
            }
            Shape::Text(text) => {
                let seen: Rect = text.visual_bounding_rect().intersect(clip);
                if text.opacity_factor <= 0.01 || seen.width() <= 2.0 || seen.height() <= 2.0 {
                    return;
                }
                for section in &text.galley.job.sections {
                    let piece: &str = &text.galley.job.text[section.byte_range.start.0..section.byte_range.end.0];
                    if section.format.font_id.size < floor && !piece.trim().is_empty() {
                        found.push(format!("{:.1} pt {:?}", section.format.font_id.size, piece.trim()));
                    }
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &out.shapes {
        walk(&clipped.shape, clipped.clip_rect, floor, &mut found);
    }
    found
}

#[cfg(test)]
pub fn text_cropped(out: &egui::FullOutput) -> Vec<String> {
    fn walk(shape: &Shape, clip: Rect, cropped: &mut Vec<String>) {
        match shape {
            Shape::Vec(list) => {
                for inner in list {
                    walk(inner, clip, cropped);
                }
            }
            Shape::Text(text) => {
                let raw: String = text.galley.text().to_string();
                if raw.trim().is_empty() {
                    return;
                }
                for row in &text.galley.rows {
                    if row.row.glyphs.is_empty() {
                        continue;
                    }
                    let full: Rect = row.rect_without_leading_space().translate(text.pos.to_vec2());
                    let visible: Rect = full.intersect(clip);
                    let small_box: bool = clip.width() < 260.0 && clip.height() < 260.0 && clip.width() > 8.0;
                    if small_box
                        && full.width() * full.height() > 1.0
                        && visible.width() > 0.0
                        && (visible.width() * visible.height()) / (full.width() * full.height()) < 0.88
                    {
                        cropped.push(format!("{raw:?} is cropped by its box {:?}", clip));
                    }
                }
            }
            _ => {}
        }
    }
    let mut cropped: Vec<String> = Vec::new();
    for clipped in &out.shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut cropped);
    }
    cropped.sort();
    cropped.dedup();
    cropped
}

#[cfg(test)]
pub fn run_headless(ctx: &egui::Context, input: egui::RawInput, f: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
    let mut out = ctx.run_ui(input, f);
    out.textures_delta.clear();
    out
}

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/overlap_tests.rs"]
mod overlap_tests;

pub const GAP: f32 = 8.0;
pub const ROW_H: f32 = 28.0;
pub const LABEL_W: f32 = 150.0;
pub fn hit_rules(style: &mut egui::Style) {
    style.interaction.interact_radius = 8.0;
    style.interaction.resize_grab_radius_side = 8.0;
    style.interaction.resize_grab_radius_corner = 14.0;
    style.spacing.icon_width = 18.0;
    style.spacing.icon_width_inner = 10.0;
    style.spacing.scroll.handle_min_length = 24.0;
}
pub fn spacing_rules(style: &mut egui::Style) {
    style.spacing.item_spacing = vec2(GAP, GAP);
    style.spacing.button_padding = vec2(12.0, 5.0);
    style.spacing.interact_size = vec2(32.0, ROW_H);
    style.spacing.combo_height = 320.0;
}
pub fn row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.spacing_mut().button_padding = vec2(12.0, 5.0);
        ui.set_min_height(ROW_H);
        add(ui)
    })
    .inner
}
pub fn grid(id: impl std::hash::Hash + std::fmt::Debug) -> egui::Grid {
    egui::Grid::new(id).spacing([GAP * 2.0, GAP]).min_row_height(ROW_H)
}
pub fn cell_label(ui: &mut egui::Ui, text: impl Into<egui::RichText>) -> egui::Response {
    ui.add(egui::Label::new(text.into().color(BONE2)).truncate())
}
pub fn sbtn(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(egui::Button::new(text).min_size(vec2(0.0, 24.0)))
}
pub fn sbtn_on(ui: &mut egui::Ui, on: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add_enabled(on, egui::Button::new(text).min_size(vec2(0.0, 24.0)))
}
pub fn enter_pressed(ui: &egui::Ui) -> bool {
    ui.input(|i| i.key_pressed(egui::Key::Enter))
}
pub fn esc_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
}
pub fn enter_ctx(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Enter))
}
pub fn submitted(ui: &egui::Ui, r: &egui::Response) -> bool {
    r.lost_focus() && enter_pressed(ui)
}
pub fn autofocus(r: &egui::Response) {
    if r.ctx.memory(|m| m.focused().is_none()) {
        r.request_focus();
    }
}
pub fn focus(ctx: &egui::Context, id: egui::Id) {
    ctx.memory_mut(|m| m.request_focus(id));
}

#[cfg(test)]
#[path = "../../tests/unit/ui/theme/spacing_tests.rs"]
mod spacing_tests;
