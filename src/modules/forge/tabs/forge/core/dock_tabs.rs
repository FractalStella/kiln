use super::*;
use eframe::egui::{Color32, FontId, Rect, Sense, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Family {
    Files,
    Animate,
    Tiles,
    Audio,
    Output,
    Changes,
}

pub(super) const FAMILIES: [(Family, &str, &str); 6] = [
    (Family::Files, "Files", "Scenes, pictures, models, sounds, scripts, cast and moments  Ctrl+Space"),
    (Family::Animate, "Animate", "Timelines, state maps and sprite frames"),
    (Family::Tiles, "Tiles", "Make a tile set from a picture and paint tiles"),
    (Family::Audio, "Audio", "Buses, volume and effects"),
    (Family::Output, "Output", "Messages, problems, the debugger and speed"),
    (Family::Changes, "Changes", "Changes and commits"),
];

pub(super) fn family_of(bottom: Bottom) -> Family {
    match bottom {
        Bottom::Library => Family::Files,
        Bottom::Anim | Bottom::States | Bottom::Frames => Family::Animate,
        Bottom::Tiles => Family::Tiles,
        Bottom::Audio => Family::Audio,
        Bottom::Output | Bottom::Problems | Bottom::Debug | Bottom::Profiler => Family::Output,
        Bottom::Git => Family::Changes,
    }
}

pub(super) fn members(family: Family) -> &'static [(Bottom, &'static str, &'static str)] {
    match family {
        Family::Animate => &[
            (Bottom::Anim, "Timeline", "AnimationPlayer timelines and curves"),
            (Bottom::States, "States", "Edit the states of an AnimationTree"),
            (Bottom::Frames, "Sprite frames", "Sprite animations from a sprite sheet"),
        ],
        Family::Output => &[
            (Bottom::Output, "Messages", "Engine and game output"),
            (Bottom::Problems, "Problems", "Script errors and warnings"),
            (Bottom::Debug, "Debugger", "Breakpoints, call stack, variables, the running game"),
            (Bottom::Profiler, "Speed", "Frame time, draw calls, memory and watches while the game runs"),
        ],
        _ => &[],
    }
}

pub(super) fn open(family: Family, current: Bottom, last: &[Bottom; 2]) -> Bottom {
    if family_of(current) == family {
        return current;
    }
    match family {
        Family::Files => Bottom::Library,
        Family::Animate => {
            if family_of(last[0]) == family {
                last[0]
            } else {
                Bottom::Anim
            }
        }
        Family::Tiles => Bottom::Tiles,
        Family::Audio => Bottom::Audio,
        Family::Output => {
            if family_of(last[1]) == family {
                last[1]
            } else {
                Bottom::Output
            }
        }
        Family::Changes => Bottom::Git,
    }
}

fn family_tint(family: Family) -> Color32 {
    match family {
        Family::Files => Color32::from_rgb(240, 190, 80),
        Family::Animate => Color32::from_rgb(110, 205, 130),
        Family::Tiles => Color32::from_rgb(175, 135, 240),
        Family::Audio => Color32::from_rgb(100, 205, 200),
        Family::Output => Color32::from_rgb(125, 170, 255),
        Family::Changes => Color32::from_rgb(235, 140, 90),
    }
}

fn mark(painter: &egui::Painter, family: Family, c: egui::Pos2, colour: Color32) {
    let stroke = Stroke::new(1.3, colour);
    let at = |x: f32, y: f32| c + Vec2::new(x, y);
    let path = |points: Vec<egui::Pos2>| {
        painter.add(egui::Shape::line(points, stroke));
    };
    match family {
        Family::Files => {
            path(vec![at(-4.5, -6.0), at(1.5, -6.0), at(5.0, -2.5), at(5.0, 6.0), at(-4.5, 6.0), at(-4.5, -6.0)]);
            path(vec![at(1.0, -6.0), at(1.0, -2.0), at(5.0, -2.0)]);
        }
        Family::Animate => {
            painter.rect_stroke(Rect::from_center_size(c, Vec2::new(13.0, 11.0)), 2.0, stroke, egui::StrokeKind::Middle);
            for x in [-3.0, 3.0] {
                path(vec![at(x, -5.5), at(x, 5.5)]);
            }
        }
        Family::Tiles => {
            for (x, y) in [(-3.5, -3.5), (3.5, -3.5), (-3.5, 3.5), (3.5, 3.5)] {
                painter.rect_stroke(Rect::from_center_size(at(x, y), Vec2::splat(5.0)), 1.0, stroke, egui::StrokeKind::Middle);
            }
        }
        Family::Audio => {
            path(vec![at(-6.0, -2.5), at(-3.0, -2.5), at(1.0, -6.0), at(1.0, 6.0), at(-3.0, 2.5), at(-6.0, 2.5), at(-6.0, -2.5)]);
            path(vec![at(4.0, -3.0), at(5.5, 0.0), at(4.0, 3.0)]);
        }
        Family::Output => {
            for y in [-4.0, 0.0, 4.0] {
                path(vec![at(-5.5, y), at(5.5, y)]);
            }
        }
        Family::Changes => {
            for point in [at(-3.5, -4.5), at(-3.5, 4.5), at(4.5, -2.5)] {
                painter.circle_stroke(point, 1.9, stroke);
            }
            path(vec![at(-3.5, -2.5), at(-3.5, 2.5)]);
            path(vec![at(4.5, -0.5), at(3.0, 2.0), at(-3.0, 3.0)]);
        }
    }
}

impl Engine {
    pub(super) fn error_count(&self) -> usize {
        let open: usize = self.open_files.iter().map(|file| file.diags.iter().filter(|d| !d.warn).count()).sum();
        let rest: usize = self
            .project_diags
            .iter()
            .filter(|(path, _)| !self.open_files.iter().any(|file| &file.path == path))
            .filter(|(_, d)| !d.warn)
            .count();
        let logged: usize = self
            .host
            .as_ref()
            .and_then(|host| host.log.lock().ok().map(|log| log.iter().filter(|line| line.contains("SCRIPT ERROR")).count()))
            .unwrap_or(0);
        open + rest + logged
    }

    pub(super) fn dock_tabs(&mut self, ui: &mut egui::Ui) {
        let errors = self.error_count();
        let active = family_of(self.bottom);
        let font = FontId::new(crate::theme::text::BODY, theme::semibold());
        let mut picked: Option<Family> = None;
        let widths: Vec<f32> = FAMILIES
            .iter()
            .map(|(family, text, _)| {
                ui.painter().layout_no_wrap(text.to_string(), font.clone(), theme::BONE).size().x
                    + 40.0
                    + if *family == Family::Output && errors > 0 { 24.0 } else { 0.0 }
            })
            .collect();
        let with_icons = widths.iter().sum::<f32>() + 10.0 <= ui.available_width();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
            for (index, (family, text, tip)) in FAMILIES.iter().enumerate() {
                let width = widths[index] - if with_icons { 0.0 } else { 20.0 };
                let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 29.0), Sense::click());
                let on = active == *family;
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, *text));
                let painter = ui.painter();
                if on {
                    painter.rect_filled(rect, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, theme::INK2);
                    painter.hline(rect.left() + 4.0..=rect.right() - 4.0, rect.top() + 1.0, Stroke::new(2.0, family_tint(*family)));
                } else if response.hovered() {
                    painter.rect_filled(rect, 6.0, theme::INK1);
                }
                let colour = if on {
                    theme::BONE
                } else if response.hovered() {
                    Color32::WHITE
                } else {
                    theme::BONE2
                };
                let mut x = rect.left() + 10.0;
                if with_icons {
                    mark(
                        painter,
                        *family,
                        egui::pos2(x + 6.0, rect.center().y),
                        if on { family_tint(*family) } else { family_tint(*family).gamma_multiply(0.75) },
                    );
                    x += 20.0;
                }
                let used = painter.text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, *text, font.clone(), colour);
                if *family == Family::Output && errors > 0 {
                    let badge = Rect::from_center_size(egui::pos2(used.right() + 14.0, rect.center().y), Vec2::new(18.0, 15.0));
                    painter.rect_filled(badge, 7.5, theme::RUST);
                    painter.text(
                        badge.center(),
                        egui::Align2::CENTER_CENTER,
                        if errors > 99 { "99".to_string() } else { errors.to_string() },
                        FontId::new(crate::theme::text::SMALL, theme::semibold()),
                        theme::INK0,
                    );
                }
                if response.on_hover_text(*tip).clicked() {
                    picked = Some(*family);
                }
            }
            if active == Family::Animate {
                let spare = ui.available_size_before_wrap().x - 372.0;
                if spare > 8.0 {
                    ui.add_space(spare);
                    self.anim_modes(ui);
                } else {
                    self.anim_modes_short(ui);
                }
            }
        });
        let line = ui.cursor().top() - 1.0;
        ui.painter().hline(ui.max_rect().x_range(), line, Stroke::new(1.0, theme::LINE));
        ui.add_space(4.0);
        if let Some(family) = picked {
            self.bottom = open(family, self.bottom, &self.xf.x.dock_last);
        }
        match family_of(self.bottom) {
            Family::Animate => self.xf.x.dock_last[0] = self.bottom,
            Family::Output => self.xf.x.dock_last[1] = self.bottom,
            _ => {}
        }
    }

    pub(super) fn sub_tabs(&mut self, ui: &mut egui::Ui) {
        let list = members(family_of(self.bottom));
        if list.is_empty() {
            return;
        }
        let mut chosen = self.bottom;
        theme::segmented(ui, &mut chosen, list);
        self.bottom = chosen;
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/dock_tabs/tests.rs"]
mod tests;
