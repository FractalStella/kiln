//! What is left of the widgets Forge brought along: heat meters, chips, callouts, switches and rich
//! tooltips. They are moving into the kit one by one (docs/refactor.md, "One UI kit"): add nothing here.
use crate::theme::{
    self, ACCENT, ACCENT_FILL, BACKGROUND, CONTROL, DANGER, DECORATION, DOCK, INFO, SUCCESS, TEXT, TEXT_MUTED, TEXT_SECONDARY, a,
};
use eframe::egui::{self, Color32, FontId, Painter, Rect, Response, RichText, Sense, Stroke, StrokeKind, epaint::Shadow, pos2, vec2};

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

fn well(p: &Painter, r: Rect, icon_id: &str, col: Color32) {
    p.rect_filled(r, 7.0, BACKGROUND);
    p.rect_stroke(r, 7.0, Stroke::new(1.0, crate::theme::a(crate::theme::SHADOW, 160)), StrokeKind::Inside);
    p.line_segment(
        [r.left_bottom() + vec2(6.0, -0.5), r.right_bottom() + vec2(-6.0, -0.5)],
        Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 14)),
    );
    icon(p, icon_id, r.center(), col);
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
            p.rect_stroke(c, 2.0, Stroke::new(1.0, crate::theme::a(crate::theme::SHADOW, 120)), StrokeKind::Inside);
        }
    }
    tip(resp, title, body)
}

/// A tone is also the ink of a `kit::chip`.
impl From<Tone> for Color32 {
    fn from(t: Tone) -> Self {
        tone_color(t)
    }
}

/// A note with a coloured bar on the left. Use instead of coloured loose text.
pub fn callout(ui: &mut egui::Ui, tone: Tone, text: &str) {
    let col = tone_color(tone);
    let r = egui::Frame::NONE.fill(DOCK).corner_radius(6).inner_margin(egui::Margin { left: 12, right: 10, top: 7, bottom: 7 }).show(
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

/// What a panel shows when it has nothing yet: an icon well, one line of what this is, and what to do first.
pub fn empty(ui: &mut egui::Ui, icon_id: &str, title: &str, body: &str) {
    let w = ui.available_width().min(420.0);
    egui::Frame::NONE
        .fill(BACKGROUND)
        .corner_radius(10)
        .stroke(Stroke::new(1.0, crate::theme::a(crate::theme::SHADOW, 140)))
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
            CONTROL
        } else {
            DOCK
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

/// `kit::switch` under its old name, returning whether it changed. New code calls `kit::switch`.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str, tip_body: &str) -> bool {
    theme::kit::switch(ui, on, label, tip_body).changed()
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
            ui.add(crate::theme::look::progress(done).text("Downloading git…"));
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
