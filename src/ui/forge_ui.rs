//! Widgets for the panels that were built as plain stacks of rows: fired-brick choices, slabs with a recessed icon well,
//! heat meters, chips, callouts, switches and rich tooltips. They follow the Design system note: soot surfaces, one ember accent,
//! bevels (lit top edge, dark bottom edge), recessed wells, no flat cards or gradients.
use crate::theme::{
    self, ACCENT, ACCENT_FILL, BACKGROUND, BORDER, DANGER, DECORATION, INFO, SUCCESS, SURFACE, SURFACE_RAISED, SURFACE_SUNKEN, TEXT,
    TEXT_MUTED, TEXT_SECONDARY, a,
};
use eframe::egui::{
    self, Align2, Color32, FontId, Painter, Rect, Response, RichText, Sense, Stroke, StrokeKind, epaint::Shadow, pos2, vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Ember,
    Moss,
    Gold,
    Rust,
    Teal,
}

pub fn tone_color(t: Tone) -> Color32 {
    match t {
        Tone::Plain => TEXT_SECONDARY,
        Tone::Ember => ACCENT,
        Tone::Moss => SUCCESS,
        Tone::Gold => DECORATION,
        Tone::Rust => DANGER,
        Tone::Teal => INFO,
    }
}

/// A tooltip with a title, a plain sentence and an optional shortcut. Use it on everything that is not obvious.
pub fn tip(resp: Response, title: &str, body: &str) -> Response {
    resp.on_hover_ui(|ui| {
        ui.set_max_width(320.0);
        ui.label(RichText::new(title).font(FontId::new(crate::theme::text::BODY, theme::semibold())).color(TEXT));
        if !body.is_empty() {
            ui.label(RichText::new(body).size(crate::theme::text::BODY).color(TEXT_SECONDARY));
        }
    })
}

/// Icons for the places the old glyph set has nothing for. Falls back to `theme::glyph`.
pub fn icon(p: &Painter, name: &str, c: egui::Pos2, col: Color32) {
    let st = Stroke::new(1.6, col);
    match name {
        "chip" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(12.0, 12.0)), 2.0, st, StrokeKind::Middle);
            for d in [-4.0, 0.0, 4.0] {
                p.line_segment([c + vec2(d, -9.0), c + vec2(d, -6.0)], st);
                p.line_segment([c + vec2(d, 6.0), c + vec2(d, 9.0)], st);
                p.line_segment([c + vec2(-9.0, d), c + vec2(-6.0, d)], st);
                p.line_segment([c + vec2(6.0, d), c + vec2(9.0, d)], st);
            }
            p.rect_filled(Rect::from_center_size(c, vec2(4.0, 4.0)), 1.0, col);
        }
        "bolt" => {
            p.add(egui::Shape::line(
                vec![
                    c + vec2(2.0, -9.0),
                    c + vec2(-5.0, 1.0),
                    c + vec2(0.0, 1.0),
                    c + vec2(-2.0, 9.0),
                    c + vec2(6.0, -2.0),
                    c + vec2(1.0, -2.0),
                    c + vec2(2.0, -9.0),
                ],
                st,
            ));
        }
        "flame" => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    c + vec2(0.0, -9.0),
                    c + vec2(6.0, -1.0),
                    c + vec2(5.0, 6.0),
                    c + vec2(0.0, 9.0),
                    c + vec2(-5.0, 6.0),
                    c + vec2(-6.0, 0.0),
                    c + vec2(-2.0, -3.0),
                ],
                a(col, 50),
                st,
            ));
            p.circle_filled(c + vec2(0.0, 4.0), 2.2, col);
        }
        "crown" => {
            p.add(egui::Shape::line(
                vec![
                    c + vec2(-8.0, 6.0),
                    c + vec2(-8.0, -4.0),
                    c + vec2(-4.0, 1.0),
                    c + vec2(0.0, -6.0),
                    c + vec2(4.0, 1.0),
                    c + vec2(8.0, -4.0),
                    c + vec2(8.0, 6.0),
                    c + vec2(-8.0, 6.0),
                ],
                st,
            ));
        }
        "phone" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 17.0)), 2.5, st, StrokeKind::Middle);
            p.circle_filled(c + vec2(0.0, 6.0), 1.2, col);
        }
        "globe" => {
            p.circle_stroke(c, 8.0, st);
            p.line_segment([c + vec2(-8.0, 0.0), c + vec2(8.0, 0.0)], Stroke::new(1.0, col));
            p.add(egui::Shape::line(vec![c + vec2(0.0, -8.0), c + vec2(-4.0, 0.0), c + vec2(0.0, 8.0)], Stroke::new(1.0, col)));
            p.add(egui::Shape::line(vec![c + vec2(0.0, -8.0), c + vec2(4.0, 0.0), c + vec2(0.0, 8.0)], Stroke::new(1.0, col)));
        }
        "pixels" => {
            for (x, y, on) in [(-5.0, -5.0, true), (1.0, -5.0, false), (-5.0, 1.0, false), (1.0, 1.0, true)] {
                let r = Rect::from_min_size(c + vec2(x, y), vec2(5.0, 5.0));
                if on {
                    p.rect_filled(r, 1.0, col);
                } else {
                    p.rect_stroke(r, 1.0, Stroke::new(1.2, col), StrokeKind::Inside);
                }
            }
        }
        "frame" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(18.0, 14.0)), 2.0, st, StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 6.0)), 1.0, Stroke::new(1.2, col), StrokeKind::Middle);
        }
        "gauge" => {
            p.add(egui::Shape::line(
                (0..=8)
                    .map(|i| {
                        let t = std::f32::consts::PI * (1.0 + i as f32 / 8.0);
                        c + vec2(t.cos(), t.sin()) * 8.5 + vec2(0.0, 3.0)
                    })
                    .collect(),
                st,
            ));
            p.line_segment([c + vec2(0.0, 3.0), c + vec2(4.0, -3.0)], st);
        }
        "book" => {
            p.rect_stroke(Rect::from_min_max(c + vec2(-8.0, -8.0), c + vec2(1.0, 8.0)), 1.5, st, StrokeKind::Middle);
            p.rect_stroke(Rect::from_min_max(c + vec2(1.0, -8.0), c + vec2(8.0, 8.0)), 1.5, st, StrokeKind::Middle);
        }
        "plug" => {
            p.line_segment([c + vec2(-3.0, -9.0), c + vec2(-3.0, -3.0)], st);
            p.line_segment([c + vec2(3.0, -9.0), c + vec2(3.0, -3.0)], st);
            p.rect_stroke(Rect::from_min_max(c + vec2(-6.0, -3.0), c + vec2(6.0, 4.0)), 2.0, st, StrokeKind::Middle);
            p.line_segment([c + vec2(0.0, 4.0), c + vec2(0.0, 9.0)], st);
        }
        "link" => {
            p.rect_stroke(Rect::from_center_size(c + vec2(-3.0, 0.0), vec2(10.0, 7.0)), 3.5, st, StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c + vec2(3.0, 0.0), vec2(10.0, 7.0)), 3.5, st, StrokeKind::Middle);
        }
        "layers2" => {
            for k in 0..3 {
                let y = -5.0 + k as f32 * 5.0;
                p.add(egui::Shape::convex_polygon(
                    vec![c + vec2(0.0, y - 3.0), c + vec2(8.0, y), c + vec2(0.0, y + 3.0), c + vec2(-8.0, y)],
                    a(col, 30),
                    Stroke::new(1.2, col),
                ));
            }
        }
        "check" => {
            p.add(egui::Shape::line(vec![c + vec2(-6.0, 0.0), c + vec2(-2.0, 5.0), c + vec2(7.0, -6.0)], Stroke::new(2.0, col)));
        }
        _ => theme::glyph(p, name, c, col),
    }
}

fn bevel(p: &Painter, r: Rect, radius: f32, hot: bool, down: bool) {
    p.add(
        Shadow { offset: [0, 3], blur: 10, spread: 0, color: crate::theme::a(crate::theme::BACKGROUND, if hot { 120 } else { 90 }) }
            .as_shape(r, radius as u8),
    );
    p.rect_filled(
        r,
        radius,
        if down {
            crate::theme::SURFACE
        } else if hot {
            SURFACE_RAISED
        } else {
            SURFACE
        },
    );
    p.line_segment(
        [r.left_top() + vec2(radius, 0.5), r.right_top() + vec2(-radius, 0.5)],
        Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, if down { 6 } else { 24 })),
    );
    p.line_segment(
        [r.left_bottom() + vec2(radius, -0.5), r.right_bottom() + vec2(-radius, -0.5)],
        Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 150)),
    );
}

fn well(p: &Painter, r: Rect, icon_id: &str, col: Color32) {
    p.rect_filled(r, 7.0, BACKGROUND);
    p.rect_stroke(r, 7.0, Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 160)), StrokeKind::Inside);
    p.line_segment(
        [r.left_bottom() + vec2(6.0, -0.5), r.right_bottom() + vec2(-6.0, -0.5)],
        Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 14)),
    );
    icon(p, icon_id, r.center(), col);
}

pub struct Brick<'a> {
    pub title: &'a str,
    pub tagline: &'a str,
    pub icon: &'a str,
    pub glaze: Color32,
    pub tip_title: &'a str,
    pub tip_body: &'a str,
}

/// One fired brick: the choice tile used on Home, as a reusable widget. Returns the response; `selected` lights the ember edge.
pub fn brick(ui: &mut egui::Ui, width: f32, b: &Brick, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 62.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, b.title));
    let (hot, down) = (resp.hovered(), resp.is_pointer_button_down_on());
    let p = ui.painter();
    bevel(p, rect, 9.0, hot, down);
    if selected {
        p.rect_filled(rect.shrink(1.0), 8.0, a(ACCENT, 26));
    }
    p.rect_stroke(
        rect,
        9.0,
        if selected {
            Stroke::new(1.5, a(ACCENT, 220))
        } else if hot {
            Stroke::new(1.5, a(ACCENT, 150))
        } else {
            Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 16))
        },
        StrokeKind::Inside,
    );
    p.rect_filled(
        Rect::from_min_size(rect.left_top() + vec2(0.0, 12.0), vec2(3.5, rect.height() - 24.0)),
        2.0,
        a(b.glaze, if hot || selected { 255 } else { 190 }),
    );
    let wd = 40.0;
    let wr = Rect::from_min_size(pos2(rect.left() + 14.0, rect.center().y - wd * 0.5), vec2(wd, wd));
    well(p, wr, b.icon, if selected || hot { ACCENT } else { b.glaze });
    let tx = wr.right() + 12.0;
    let room = rect.right() - tx - 10.0;
    theme::text_fit(
        p,
        pos2(tx, rect.center().y - 10.0),
        Align2::LEFT_CENTER,
        b.title,
        FontId::new(crate::theme::text::HEADING, theme::medium()),
        if hot || selected { crate::theme::TEXT } else { TEXT },
        room,
        false,
    );
    theme::text_fit(
        p,
        pos2(tx, rect.center().y + 11.0),
        Align2::LEFT_CENTER,
        b.tagline,
        FontId::proportional(crate::theme::text::BODY),
        if selected { ACCENT } else { TEXT_SECONDARY },
        room,
        false,
    );
    if b.tip_title.is_empty() { resp } else { tip(resp, b.tip_title, b.tip_body) }
}

/// Lays bricks out in as many columns as fit (each at least `min_w` wide). Returns the index that was clicked.
pub fn bricks(ui: &mut egui::Ui, min_w: f32, items: &[Brick], selected: Option<usize>) -> Option<usize> {
    let gap = 8.0;
    let avail = ui.available_width().max(min_w);
    let cols = (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, items.len().max(1));
    let w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
    let mut hit = None;
    for (r, row) in items.chunks(cols).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (c, b) in row.iter().enumerate() {
                if brick(ui, w, b, selected == Some(r * cols + c)).clicked() {
                    hit = Some(r * cols + c);
                }
            }
        });
    }
    hit
}

/// A panel section: SURFACE_SUNKEN face, lit edge, a recessed well with an icon and the title in the display face.
pub fn slab<R>(ui: &mut egui::Ui, title: &str, subtitle: &str, icon_id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let frame = egui::Frame::NONE
        .fill(SURFACE_SUNKEN)
        .corner_radius(10)
        .stroke(Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 16)))
        .inner_margin(egui::Margin { left: 14, right: 14, top: 10, bottom: 12 })
        .outer_margin(egui::Margin { left: 0, right: 0, top: 0, bottom: 8 });
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                well(ui.painter(), r, icon_id, ACCENT);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let head = ui.label(RichText::new(title).font(FontId::new(crate::theme::text::HEADING, theme::display())).color(TEXT));
                    if !subtitle.is_empty() {
                        head.on_hover_text(subtitle);
                    }
                });
            });
            let y = ui.cursor().top() + 2.0;
            ui.painter().line_segment(
                [pos2(ui.max_rect().left(), y), pos2(ui.max_rect().right(), y)],
                Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 120)),
            );
            ui.painter().line_segment(
                [pos2(ui.max_rect().left(), y + 1.0), pos2(ui.max_rect().right(), y + 1.0)],
                Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 10)),
            );
            ui.add_space(8.0);
            add(ui)
        })
        .inner
}

/// A slab that folds away. `open` is remembered by the caller.
pub fn slab_fold<R>(
    ui: &mut egui::Ui,
    open: &mut bool,
    title: &str,
    subtitle: &str,
    icon_id: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let p = ui.painter();
    bevel(p, rect, 10.0, resp.hovered(), false);
    well(p, Rect::from_min_size(rect.left_top() + vec2(14.0, 9.0), vec2(26.0, 26.0)), icon_id, ACCENT);
    p.text(
        pos2(rect.left() + 52.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::new(crate::theme::text::HEADING, theme::display()),
        TEXT,
    );
    theme::glyph(
        p,
        if *open { "down" } else { "right" },
        pos2(rect.right() - 20.0, rect.center().y),
        if resp.hovered() { ACCENT } else { TEXT_SECONDARY },
    );
    let resp = if subtitle.is_empty() { resp } else { tip(resp, title, subtitle) };
    if resp.clicked() {
        *open = !*open;
    }
    ui.add_space(2.0);
    if *open {
        let r = egui::Frame::NONE
            .fill(SURFACE_SUNKEN)
            .corner_radius(10)
            .stroke(Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 16)))
            .inner_margin(egui::Margin::same(14))
            .outer_margin(egui::Margin { left: 0, right: 0, top: 0, bottom: 8 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui)
            });
        Some(r.inner)
    } else {
        ui.add_space(6.0);
        None
    }
}

/// A bold band that folds what comes under it: a caret, then the icon and the title in the middle. `paint_icon`
/// draws the icon at the point it is given. The open state is kept in egui's memory under `id`; `noun` names what
/// folds in the tooltip ("class", "group"). True while open. Forge's inspector classes and Paint's brush groups.
pub fn fold_band_with(
    ui: &mut egui::Ui,
    id: egui::Id,
    title: &str,
    colour: Color32,
    noun: &str,
    paint_icon: impl FnOnce(&Painter, egui::Pos2),
) -> bool {
    let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(true);
    ui.add_space(6.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, if resp.hovered() { SURFACE } else { SURFACE_RAISED });
    let font = FontId::new(crate::theme::text::BODY, theme::semibold());
    let text_w = painter.layout_no_wrap(title.to_string(), font.clone(), TEXT).size().x;
    let start = rect.center().x - (text_w + 22.0) * 0.5;
    paint_icon(painter, pos2(start + 8.0, rect.center().y));
    painter.text(pos2(start + 22.0, rect.center().y), Align2::LEFT_CENTER, title, font, TEXT);
    let c = pos2(rect.left() + 12.0, rect.center().y);
    let caret = if open {
        vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
    } else {
        vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
    };
    painter.add(egui::Shape::convex_polygon(caret, colour, Stroke::NONE));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, title));
    let now = if resp.clicked() { !open } else { open };
    if resp.clicked() {
        ui.data_mut(|d| d.insert_temp(id, now));
    }
    resp.on_hover_text(if now { format!("Click to fold this {noun}") } else { format!("Click to open this {noun}") });
    ui.add_space(2.0);
    now
}

/// [`fold_band_with`] with one of the theme's icons (`theme::glyph`) in `colour`.
pub fn fold_band(ui: &mut egui::Ui, id: egui::Id, title: &str, icon_id: &str, colour: Color32, noun: &str) -> bool {
    fold_band_with(ui, id, title, colour, noun, |p, at| theme::glyph(p, icon_id, at, colour))
}

/// A row with the label in a fixed column (with an explanation on hover) and the control after it.
pub fn field<R>(ui: &mut egui::Ui, label: &str, tip_body: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let l = left_label(ui, label, theme::LABEL_W, theme::ROW_H, TEXT_SECONDARY);
        if !tip_body.is_empty() {
            tip(l, label, tip_body);
        }
        add(ui)
    })
    .inner
}

/// A label that starts at the left edge of its column and is cut with an ellipsis when it does not fit.
pub fn left_label(ui: &mut egui::Ui, text: &str, w: f32, h: f32, col: Color32) -> Response {
    ui.allocate_ui_with_layout(vec2(w, h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.add(
            egui::Label::new(RichText::new(text).font(FontId::new(crate::theme::text::BODY, theme::medium())).color(col))
                .truncate()
                .sense(Sense::hover()),
        )
        .clone()
    })
    .inner
}

/// A value shown in a recessed well; ember when it differs from what the project has.
pub fn value(ui: &mut egui::Ui, text: &str, hot: bool) -> Response {
    let g = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::monospace(crate::theme::text::BODY),
        if hot { ACCENT } else { TEXT_SECONDARY },
    );
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 5.0, BACKGROUND);
    p.rect_stroke(
        r,
        5.0,
        Stroke::new(1.0, if hot { a(ACCENT, 90) } else { crate::theme::a(crate::theme::BACKGROUND, 140) }),
        StrokeKind::Inside,
    );
    p.galley(pos2(r.left() + 8.0, r.center().y - g.size().y * 0.5), g, crate::theme::TEXT);
    resp
}

/// Eight small bricks lit from the bottom: how hard something works the machine.
pub fn heat_meter(ui: &mut egui::Ui, level: usize, of: usize, title: &str, body: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(of as f32 * 11.0 + 2.0, 14.0), Sense::hover());
    let p = ui.painter();
    for i in 0..of {
        let c = Rect::from_min_size(r.left_top() + vec2(1.0 + i as f32 * 11.0, 2.0), vec2(9.0, 10.0));
        if i < level {
            let t = i as f32 / (of.max(2) - 1) as f32;
            let col = Color32::from_rgb(
                (ACCENT_FILL.r() as f32 + (ACCENT.r() as f32 - ACCENT_FILL.r() as f32) * t) as u8,
                (ACCENT_FILL.g() as f32 + (ACCENT.g() as f32 - ACCENT_FILL.g() as f32) * t) as u8,
                (ACCENT_FILL.b() as f32 + (ACCENT.b() as f32 - ACCENT_FILL.b() as f32) * t) as u8,
            );
            p.rect_filled(c, 2.0, col);
            p.line_segment(
                [c.left_top() + vec2(2.0, 0.5), c.right_top() + vec2(-2.0, 0.5)],
                Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 60)),
            );
        } else {
            p.rect_filled(c, 2.0, BACKGROUND);
            p.rect_stroke(c, 2.0, Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 120)), StrokeKind::Inside);
        }
    }
    tip(resp, title, body)
}

/// A small tag: state, kind, count.
pub fn chip(ui: &mut egui::Ui, text: &str, tone: Tone) -> Response {
    let col = tone_color(tone);
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::new(crate::theme::text::SMALL, theme::medium()), col);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 18.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 9.0, a(col, 26));
    p.rect_stroke(r, 9.0, Stroke::new(1.0, a(col, 90)), StrokeKind::Inside);
    p.galley(pos2(r.left() + 7.0, r.center().y - g.size().y * 0.5), g, col);
    resp
}

/// A note with a coloured bar on the left. Use instead of coloured loose text.
pub fn callout(ui: &mut egui::Ui, tone: Tone, text: &str) {
    let col = tone_color(tone);
    let r = egui::Frame::NONE.fill(SURFACE).corner_radius(6).inner_margin(egui::Margin { left: 12, right: 10, top: 7, bottom: 7 }).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).size(crate::theme::text::BODY).color(TEXT_SECONDARY));
        },
    );
    let rect = r.response.rect;
    ui.painter().rect_filled(Rect::from_min_size(rect.left_top() + vec2(0.0, 3.0), vec2(3.0, (rect.height() - 6.0).max(2.0))), 2.0, col);
    ui.add_space(4.0);
}

/// A row card: a recessed icon well on the left and free content beside it. `lit` puts an ember edge on it.
pub fn card<R>(ui: &mut egui::Ui, icon_id: &str, icon_col: Color32, lit: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card_marked(ui, icon_id, icon_col, lit, false, add)
}

/// [`card`] with the red corner of something not reworked yet (`theme::not_reworked_corner`) when `not_reworked`.
pub fn card_marked<R>(
    ui: &mut egui::Ui,
    icon_id: &str,
    icon_col: Color32,
    lit: bool,
    not_reworked: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let frame = egui::Frame::NONE
        .fill(SURFACE_SUNKEN)
        .corner_radius(10)
        .stroke(Stroke::new(1.0, if lit { a(ACCENT, 110) } else { crate::theme::a(crate::theme::TEXT, 16) }))
        .inner_margin(egui::Margin { left: 10, right: 12, top: 9, bottom: 10 })
        .outer_margin(egui::Margin { left: 0, right: 0, top: 0, bottom: 6 });
    let r = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (w, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            well(ui.painter(), w, icon_id, icon_col);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.set_width((ui.available_width() - 2.0).max(60.0));
                add(ui)
            })
            .inner
        })
        .inner
    });
    let rect = r.response.rect;
    ui.painter().line_segment(
        [rect.left_top() + vec2(10.0, 0.5), rect.right_top() + vec2(-10.0, 0.5)],
        Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 14)),
    );
    if not_reworked {
        crate::theme::not_reworked_corner(ui.painter(), rect);
    }
    r.inner
}

/// What a panel shows when it has nothing yet: an icon well, one line of what this is, and what to do first.
pub fn empty(ui: &mut egui::Ui, icon_id: &str, title: &str, body: &str) {
    let w = ui.available_width().min(420.0);
    egui::Frame::NONE
        .fill(BACKGROUND)
        .corner_radius(10)
        .stroke(Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 140)))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            // A stroked Frame adds its border and margins to set_width: subtract them, or the box overflows narrow panels.
            ui.set_width((w - 30.0).max(80.0));
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                well(ui.painter(), r, icon_id, TEXT_MUTED);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(title).font(FontId::new(crate::theme::text::BODY, theme::semibold())).color(TEXT));
                    if !body.is_empty() {
                        ui.add(egui::Label::new(RichText::new(body).size(crate::theme::text::BODY).color(TEXT_SECONDARY)).wrap());
                    }
                });
            });
        });
    ui.add_space(4.0);
}

/// A pill that toggles a filter on and off, lit in its tone when on. Returns true when clicked.

/// One of several exclusive pills (a tab strip that wraps). Lit with an ember edge when selected.
pub fn tab_chip(ui: &mut egui::Ui, selected: bool, text: &str, tip_body: &str) -> Response {
    let g = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::new(crate::theme::text::BODY, theme::medium()),
        if selected { TEXT } else { TEXT_SECONDARY },
    );
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    let p = ui.painter();
    p.rect_filled(
        r,
        13.0,
        if selected {
            a(ACCENT, 46)
        } else if resp.hovered() {
            SURFACE_RAISED
        } else {
            SURFACE
        },
    );
    p.rect_stroke(
        r,
        13.0,
        Stroke::new(
            1.0,
            if selected {
                a(ACCENT, 190)
            } else if resp.hovered() {
                a(ACCENT, 90)
            } else {
                crate::theme::a(crate::theme::TEXT, 16)
            },
        ),
        StrokeKind::Inside,
    );
    p.galley(pos2(r.left() + 11.0, r.center().y - g.size().y * 0.5), g, TEXT);
    if tip_body.is_empty() { resp } else { tip(resp, text, tip_body) }
}

/// A tab chip with a coloured icon in front of its label.
pub fn tab_chip_icon(ui: &mut egui::Ui, selected: bool, glyph_id: &str, tint: Color32, text: &str, tip_body: &str) -> Response {
    let g = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::new(crate::theme::text::BODY, theme::medium()),
        if selected { TEXT } else { TEXT_SECONDARY },
    );
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    let p = ui.painter();
    p.rect_filled(
        r,
        13.0,
        if selected {
            a(tint, 40)
        } else if resp.hovered() {
            SURFACE_RAISED
        } else {
            SURFACE
        },
    );
    p.rect_stroke(
        r,
        13.0,
        Stroke::new(
            1.0,
            if selected {
                a(tint, 190)
            } else if resp.hovered() {
                a(tint, 90)
            } else {
                crate::theme::a(crate::theme::TEXT, 16)
            },
        ),
        StrokeKind::Inside,
    );
    theme::glyph(p, glyph_id, pos2(r.left() + 16.0, r.center().y), if selected { tint } else { a(tint, 200) });
    p.galley(pos2(r.left() + 29.0, r.center().y - g.size().y * 0.5), g, TEXT);
    if tip_body.is_empty() { resp } else { tip(resp, text, tip_body) }
}

/// A small tag in any colour (node types, labels), same shape as `chip`.
pub fn chip_color(ui: &mut egui::Ui, text: &str, col: Color32) -> Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::new(crate::theme::text::BODY, theme::medium()), col);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 10.0, a(col, 30));
    p.rect_stroke(r, 10.0, Stroke::new(1.0, a(col, 110)), StrokeKind::Inside);
    p.galley(pos2(r.left() + 7.0, r.center().y - g.size().y * 0.5), g, col);
    resp
}

/// A bevelled box that groups a few controls (a list entry, an option). Free content, lit top edge.
pub fn group<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = egui::Frame::NONE
        .fill(SURFACE)
        .corner_radius(9)
        .stroke(Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 14)))
        .inner_margin(egui::Margin::symmetric(9, 8))
        .outer_margin(egui::Margin { left: 0, right: 0, top: 0, bottom: 5 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    let rect = r.response.rect;
    ui.painter().line_segment(
        [rect.left_top() + vec2(9.0, 0.5), rect.right_top() + vec2(-9.0, 0.5)],
        Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 16)),
    );
    r.inner
}

/// A recessed box for code and commands, the same one the Reference uses.
pub fn code_box(ui: &mut egui::Ui, text: &str) {
    let r = egui::Frame::NONE
        .fill(BACKGROUND)
        .corner_radius(8)
        .stroke(Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 160)))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text).monospace().size(crate::theme::text::BODY).color(TEXT)).wrap());
        });
    let rect = r.response.rect;
    ui.painter().line_segment(
        [rect.left_bottom() + vec2(8.0, -0.5), rect.right_bottom() + vec2(-8.0, -0.5)],
        Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 14)),
    );
    ui.add_space(4.0);
}

/// A switch in place of a checkbox. Returns true when it changed.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str, tip_body: &str) -> bool {
    toggle_resp(ui, on, label, tip_body).changed()
}

/// Same switch, returning the response (`changed()` is set when it flipped).
pub fn toggle_resp(ui: &mut egui::Ui, on: &mut bool, label: &str, tip_body: &str) -> Response {
    // The label is cut with "…" when the switch would not fit (narrow side panels); hovering shows it whole.
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), FontId::new(crate::theme::text::BODY, theme::medium()), TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width((ui.available_width() - 48.0).max(24.0));
    let g = ui.painter().layout_job(job);
    let (r, mut resp) = ui.allocate_exact_size(vec2(40.0 + g.size().x + 8.0, 22.0), Sense::click());
    if g.elided {
        resp = resp.on_hover_text(label);
    }
    let name = if !label.is_empty() {
        label
    } else if !tip_body.is_empty() {
        tip_body
    } else {
        "On / off"
    };
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *on, name));
    let p = ui.painter();
    let track = Rect::from_min_size(r.left_top() + vec2(0.0, 3.0), vec2(32.0, 16.0));
    p.rect_filled(track, 8.0, if *on { a(ACCENT, 70) } else { BACKGROUND });
    p.rect_stroke(track, 8.0, Stroke::new(1.0, if *on { a(ACCENT, 190) } else { BORDER }), StrokeKind::Inside);
    let kx = if *on { track.right() - 8.0 } else { track.left() + 8.0 };
    p.circle_filled(pos2(kx, track.center().y), 5.5, if *on { ACCENT } else { TEXT_MUTED });
    p.galley(pos2(r.left() + 40.0, r.center().y - g.size().y * 0.5), g, TEXT);
    let mut resp = if tip_body.is_empty() { resp } else { tip(resp, label, tip_body) };
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp
}

/// A pill choice among a few options, for settings with two to four values.
pub fn pick(ui: &mut egui::Ui, value: &mut String, items: &[(&str, &str, &str)]) -> bool {
    let mut changed = false;
    theme::segmented_str(ui, value, items, &mut changed);
    changed
}

#[cfg(test)]
#[path = "../../tests/unit/ui/forge_ui/tests.rs"]
mod tests;

/// The note every git feature shows while git cannot be used: the install command on Linux (with Copy and Check
/// again), a download button on Windows. Draws nothing once git is ready; returns whether it is.
pub fn git_missing(ui: &mut egui::Ui) -> bool {
    use crate::platform::git::{self, State};
    match git::state() {
        State::Ready(_) => return true,
        State::Checking => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        State::Missing => {
            callout(ui, Tone::Gold, git::install_hint());
            if git::CAN_DOWNLOAD {
                let tip = format!("MinGit {} from GitHub (git-for-windows), about 50 MB", git::MINGIT_VERSION);
                if crate::theme::btn(ui, "Download git").on_hover_text(tip).clicked() {
                    git::download(ui.ctx());
                }
            } else {
                crate::theme::row(ui, |ui| {
                    if let Some(command) = git::install_command() {
                        ui.label(egui::RichText::new(command).monospace());
                        if crate::theme::btn(ui, "Copy").clicked() {
                            ui.ctx().copy_text(command.to_string());
                        }
                    }
                    if crate::theme::btn(ui, "Check again").clicked() {
                        git::check_again();
                    }
                });
            }
        }
        State::Downloading(done) => {
            ui.add(egui::ProgressBar::new(done).text("Downloading git…"));
        }
        State::Failed(why) => {
            callout(ui, Tone::Rust, &why);
            if crate::theme::btn(ui, "Download git again").clicked() {
                git::download(ui.ctx());
            }
        }
    }
    false
}
