use super::kinds::Glyph;
use super::scene_ops::project_files;
use super::traits_card::card;
use super::*;
use eframe::egui::{Rect, RichText, Stroke, StrokeKind, pos2, vec2};

const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "webp", "svg", "bmp", "tga", "atlastex"];

fn is_picture(res: &str) -> bool {
    res.rsplit('.').next().is_some_and(|e| PICTURES.contains(&e.to_ascii_lowercase().as_str()))
}

pub(super) fn frame_at(share: (f32, f32), across: u32, down: u32) -> u32 {
    let cell = |v: f32, n: u32| ((v.clamp(0.0, 0.999) * n as f32) as u32).min(n.saturating_sub(1));
    cell(share.1, down.max(1)) * across.max(1) + cell(share.0, across.max(1))
}

fn picture(ctx: &egui::Context, file: &Path) -> Option<egui::TextureHandle> {
    let stamp = std::fs::metadata(file).and_then(|m| m.modified()).ok()?;
    let id = egui::Id::unique(("sprite_card_picture", file));
    if let Some((seen, texture)) = ctx.data(|d| d.get_temp::<(std::time::SystemTime, Option<egui::TextureHandle>)>(id))
        && seen == stamp
    {
        return texture;
    }
    let texture = crate::imgfmt::open(file).ok().map(|img| {
        let side = ctx.input(|i| i.max_texture_side).min(2048) as u32;
        let img = if img.width().max(img.height()) > side { img.thumbnail(side, side) } else { img };
        let rgba = img.to_rgba8();
        crate::ui::texture::upload(
            ctx,
            format!("sprite_card_{}", file.display()),
            [rgba.width() as usize, rgba.height() as usize],
            &rgba,
            egui::TextureOptions::NEAREST,
        )
    });
    ctx.data_mut(|d| d.insert_temp(id, (stamp, texture.clone())));
    texture
}

impl Engine {
    pub(super) fn card_shows_texture(&self) -> bool {
        let class: &str = &self.props_cls;
        if !(super::kinds::is_a(class, "Sprite2D") || super::kinds::is_a(class, "Sprite3D") || super::kinds::is_a(class, "TextureRect")) {
            return false;
        }
        self.props.iter().find(|p| p.n == "texture").is_some_and(|p| p.res.is_empty() || (p.rp.starts_with("res://") && is_picture(&p.rp)))
    }
    pub(super) fn sprite_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(slot) = self.props.iter().find(|p| p.n == "texture") else { return };
        let Some(project) = self.project() else { return };
        let number = |name: &str| self.props.iter().find(|p| p.n == name).and_then(|p| p.s.trim().parse::<i64>().ok());
        let (across, down, frame) = (number("hframes"), number("vframes"), number("frame").unwrap_or(0).max(0) as u32);
        let set = |acts: &mut Vec<Act>, name: &str, text: String| acts.push(Act::SetProp(name.to_string(), text));
        card(ui, "Picture", Glyph::Sprite, |ui| {
            let from = slot.rp.starts_with("res://").then(|| project.join(slot.rp.trim_start_matches("res://")));
            let shown = from.as_deref().and_then(|f| picture(ui.ctx(), f));
            let (cols, rows) = (across.unwrap_or(1).max(1) as u32, down.unwrap_or(1).max(1) as u32);
            let open_id = egui::Id::unique("sprite_card_open");
            let mut open: bool = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
            let choose = |acts: &mut Vec<Act>| {
                acts.push(Act::Ops(super::scene_ops::Cmd::Ask(super::scene_ops::Ask::Pick {
                    title: "Choose a picture".into(),
                    items: project_files(&project, &PICTURES),
                    q: String::new(),
                    kind: super::scene_ops::Pk::LoadRes { path: self.sel.clone(), sub: self.sub.clone(), prop: "texture".into() },
                })))
            };
            let drop_on = |ui: &mut egui::Ui, response: &egui::Response, acts: &mut Vec<Act>| {
                if response.dnd_hover_payload::<String>().is_some_and(|p| is_picture(&p)) {
                    ui.painter().rect_stroke(response.rect, 4.0, Stroke::new(2.0, theme::ACCENT), StrokeKind::Inside);
                }
                if let Some(dropped) = response.dnd_release_payload::<String>()
                    && is_picture(&dropped)
                {
                    set(acts, "texture", (*dropped).clone());
                }
            };
            ui.horizontal(|ui| {
                let (small, response) = crate::theme::kit::hand_drawn(ui, vec2(34.0, 24.0), egui::Sense::click(), "Sprite preview");
                ui.painter().rect_filled(small, 3.0, theme::BACKGROUND);
                if let Some(t) = &shown {
                    let s = t.size_vec2();
                    let k = (small.width() / s.x).min(small.height() / s.y);
                    ui.painter().image(
                        t.id(),
                        Rect::from_center_size(small.center(), s * k),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        crate::theme::TEXT,
                    );
                }
                drop_on(ui, &response, acts);
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Click to choose a picture, or drag one here from the Library")
                    .clicked()
                {
                    choose(acts);
                }
                if crate::theme::btn_any(ui, if slot.res.is_empty() { "Choose picture…" } else { "Change…" }).clicked() {
                    choose(acts);
                }
                if !slot.res.is_empty()
                    && crate::theme::kit::selectable_label(ui, open, if open { "Hide preview" } else { "Preview" })
                        .on_hover_text("Show the picture large: remove it, or pick a frame of a sprite sheet")
                        .clicked()
                {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(open_id, open));
                }
            });
            if !open || slot.res.is_empty() {
                return;
            }
            let wide = ui.available_width();
            let size = match &shown {
                Some(t) => {
                    let s = t.size_vec2();
                    let k = (wide / s.x).min(200.0 / s.y);
                    vec2(s.x * k, s.y * k)
                }
                None => vec2(wide, 40.0),
            };
            let (area, response) = crate::theme::kit::hand_drawn(ui, vec2(wide, size.y), egui::Sense::click(), "Sprite picture");
            let view = Rect::from_center_size(area.center(), size);
            let painter = ui.painter_at(area);
            painter.rect_filled(area, 4.0, theme::BACKGROUND);
            match &shown {
                Some(t) => {
                    painter.image(t.id(), view, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                    if cols * rows > 1 {
                        let cell = vec2(view.width() / cols as f32, view.height() / rows as f32);
                        for c in 1..cols {
                            let x = view.left() + c as f32 * cell.x;
                            painter.line_segment(
                                [pos2(x, view.top()), pos2(x, view.bottom())],
                                Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.7)),
                            );
                        }
                        for r in 1..rows {
                            let y = view.top() + r as f32 * cell.y;
                            painter.line_segment(
                                [pos2(view.left(), y), pos2(view.right(), y)],
                                Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.7)),
                            );
                        }
                        let at = frame.min(cols * rows - 1);
                        painter.rect_stroke(
                            Rect::from_min_size(view.min + vec2((at % cols) as f32 * cell.x, (at / cols) as f32 * cell.y), cell),
                            0.0,
                            Stroke::new(2.0, theme::ACCENT),
                            StrokeKind::Inside,
                        );
                    }
                }
                None => {
                    painter.text(
                        area.center(),
                        egui::Align2::CENTER_CENTER,
                        "This slot holds something that is not a picture file",
                        egui::FontId::proportional(crate::theme::text::BODY),
                        theme::TEXT_SECONDARY,
                    );
                }
            }
            drop_on(ui, &response, acts);
            if response.clicked() {
                match response.interact_pointer_pos() {
                    Some(at) if cols * rows > 1 && shown.is_some() && view.contains(at) => set(
                        acts,
                        "frame",
                        frame_at(((at.x - view.left()) / view.width(), (at.y - view.top()) / view.height()), cols, rows).to_string(),
                    ),
                    _ => choose(acts),
                }
            }
            response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if cols * rows > 1 {
                "Click a square to show that frame"
            } else {
                "Click to choose another picture"
            });
            ui.horizontal(|ui| {
                if crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove").color(crate::theme::DANGER)).clicked() {
                    acts.push(Act::SetProp("texture".into(), String::new()));
                }
                if let Some(t) = &shown {
                    let s = t.size();
                    ui.label(RichText::new(format!("{} × {} px", s[0], s[1])).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                }
            });
            if let (Some(mut h), Some(mut v)) = (across, down) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Sheet").size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY))
                        .on_hover_text("A sprite sheet holds many frames in one picture. Say how many there are across and down");
                    if ui.add(crate::theme::kit::DragValue::new(&mut h).range(1..=256).speed(0.05).suffix(" across")).changed() {
                        set(acts, "hframes", h.to_string());
                    }
                    if ui.add(crate::theme::kit::DragValue::new(&mut v).range(1..=256).speed(0.05).suffix(" down")).changed() {
                        set(acts, "vframes", v.to_string());
                    }
                });
                if h * v > 1 {
                    ui.label(
                        RichText::new(format!("Showing frame {} of {}", frame + 1, h * v))
                            .size(crate::theme::text::SMALL)
                            .color(theme::TEXT_MUTED),
                    );
                }
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/sprite_card/tests.rs"]
mod tests;
