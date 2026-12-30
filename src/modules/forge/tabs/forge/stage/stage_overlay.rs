use super::*;
use crate::gfx::gfx3d::viewcube;
use eframe::egui::{Rect, RichText, pos2, vec2};

/// The tools of the scene, by `xf.tool`: their actions in `keymap::KEYS`.
pub(super) const TOOL_KEYS: [&str; 5] = ["tool_select", "tool_move", "tool_rotate", "tool_scale", "tool_rect"];

impl Engine {
    pub(super) fn fly(&mut self, ctx: &egui::Context, is3d: bool) {
        if self.playing || !is3d || self.view_drag != Some(view::Drag::Look) {
            self.xf.nav.velocity = [0.0, 0.0, 0.0];
            return;
        }
        let (dt, fast): (f32, bool) = ctx.input(|input| (input.stable_dt.min(0.05), input.modifiers.shift));
        let held = |id: &str| -> f32 { keymap::KEYS.key(id).is_some_and(|key| ctx.input(|input| input.key_down(key))) as i32 as f32 };
        let forward_axis: f32 = held("fly_forward") - held("fly_back");
        let right_axis: f32 = held("fly_right") - held("fly_left");
        let up_axis: f32 = held("fly_up") - held("fly_down");
        let wanted: [f32; 3] = [forward_axis, right_axis, up_axis];
        let mut velocity: [f32; 3] = self.xf.nav.velocity;
        if self.xf.nav.inertia {
            let blend: f32 = (dt * 9.0).min(1.0);
            for index in 0..3 {
                velocity[index] += (wanted[index] - velocity[index]) * blend;
            }
        } else {
            velocity = wanted;
        }
        self.xf.nav.velocity = velocity;
        if velocity.iter().all(|part| part.abs() < 0.01) {
            return;
        }
        let speed: f32 = self.xf.nav.fly_speed * if fast { 3.5 } else { 1.0 };
        nav::fly(&mut self.cam3, dt, velocity[0], velocity[1], velocity[2], speed);
        self.send_cams();
        ctx.request_repaint();
    }

    /// Which editor drawings show in the view, and the running game's debug drawing.
    pub(super) fn gizmos_menu(&mut self, ui: &mut egui::Ui, is3d: bool) {
        let resp = crate::ui::menu::sub(ui, "axes", "Gizmos", |ui| {
            crate::theme::section(ui, "In the view");
            if !is3d {
                crate::ui::menu::check(ui, &mut self.xf.nav.show_frame, "Screen edge")
                    .on_hover_text("The area the game window shows at the start");
            }
            crate::ui::menu::check(ui, &mut self.xf.nav.gizmos, "Show gizmos");
            theme::enabled_group(ui, self.xf.nav.gizmos, "Turn on Show gizmos first", |ui| {
                for ((kind, name, covers), shown) in nav::GIZMO_KINDS.iter().zip(&mut self.xf.nav.gizmo_kinds) {
                    // Nothing is drawn for a sound in 2D.
                    if is3d || *kind != "sounds" {
                        crate::ui::menu::check(ui, shown, name).on_hover_text(*covers);
                    }
                }
            });
            crate::theme::section(ui, "In the running game");
            self.running_game_toggles(ui);
        });
        resp.response.on_hover_text("Choose which helpers are drawn");
    }

    fn selection_crumbs(&mut self, ui: &mut egui::Ui, area: Rect, is3d: bool) {
        let steps = crumbs(self.scene.as_ref().map_or("", |s| s.path.as_str()), &self.sel);
        if steps.len() < 2 || area.width() < 360.0 {
            return;
        }
        let gap = theme::size::GAP_L;
        // Clear of the left ruler's numbers.
        let ruler = if !is3d && self.xf.nav.rulers { grid2d::RULER_WIDTH } else { 0.0 };
        let strip = Rect::from_min_max(
            pos2(area.left() + ruler + gap, area.bottom() - gap - theme::size::CONTROL),
            pos2(area.right() - gap, area.bottom() - gap),
        );
        let mut row = ui.new_child(egui::UiBuilder::new().max_rect(strip));
        row.set_clip_rect(strip.intersect(area));
        let mut go: Option<String> = None;
        row.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let skip = steps.len().saturating_sub(5);
            for (i, (name, path)) in steps.iter().enumerate().skip(skip) {
                if i > skip {
                    ui.label(RichText::new("›").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                }
                let last = i + 1 == steps.len();
                let text =
                    RichText::new(name).size(crate::theme::text::BODY).color(if last { theme::ACCENT } else { theme::TEXT_SECONDARY });
                if ui.add(crate::theme::kit::Button::new(text).fill(theme::FIELD.gamma_multiply(0.9))).on_hover_text("Select").clicked() {
                    go = Some(path.clone());
                }
            }
        });
        if let Some(path) = go {
            self.select(path);
        }
    }

    pub(super) fn view_overlay(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, resp: &egui::Response, is3d: bool) {
        if self.xf.nav.cinematic {
            // The Game tab's camera view has no editor buttons.
            return;
        }
        let area: Rect = resp.rect;
        let painter: egui::Painter = ui.painter().clone();
        if is3d {
            let cube_area: Rect = Rect::from_min_size(area.right_top() + vec2(-112.0, theme::size::GAP_M), vec2(104.0, 130.0));
            if let Some(axis) = viewcube::draw(ui, cube_area, &|axis| nav::project_axis(&self.cam3, axis)) {
                nav::look_along(&mut self.cam3, axis);
                self.send_cams();
            }
        }
        if let Some(at) = self.xf.x.arrange.list_at {
            let under: Vec<String> = self.xf.x.arrange.under_mouse.clone();
            if !under.is_empty() {
                let mut chosen: Option<String> = None;
                let shown = egui::Area::new(egui::Id::unique("list_select_popup"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(at + vec2(8.0, 8.0))
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.label(RichText::new("Nodes under the pointer").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                            for path in &under {
                                if crate::theme::btn_any(ui, if path == "." { "The scene root" } else { path.as_str() }).clicked() {
                                    chosen = Some(path.clone());
                                }
                            }
                        });
                    });
                let outside: bool = ctx.input(|i| i.pointer.primary_pressed()) && !shown.response.hovered() && !resp.hovered();
                if let Some(path) = chosen {
                    self.xf.x.arrange.list_at = None;
                    self.xf.x.arrange.under_mouse.clear();
                    self.run(Act::Select(path));
                } else if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.xf.x.arrange.list_at = None;
                }
            }
        }
        if !self.playing {
            self.selection_crumbs(ui, area, is3d);
        }
        if let Some(shown) = self.xf.nav.speed_toast {
            if shown.elapsed() < Duration::from_millis(1200) {
                let text: String = format!("Fly speed {:.2}×", self.xf.nav.fly_speed);
                painter.text(
                    area.center_bottom() + vec2(0.0, -44.0),
                    egui::Align2::CENTER_BOTTOM,
                    text,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::ACCENT,
                );
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if !self.xf.nav.look_through.is_empty() {
            painter.text(
                area.center_top() + vec2(0.0, theme::size::GAP_L),
                egui::Align2::CENTER_TOP,
                format!("Looking through {}", self.xf.nav.look_through),
                egui::FontId::proportional(crate::theme::text::BODY),
                theme::ACCENT,
            );
        }
    }
}

pub(super) fn crumbs(scene: &str, selected: &str) -> Vec<(String, String)> {
    if selected.is_empty() {
        return Vec::new();
    }
    let root = scene.rsplit('/').next().unwrap_or(scene).trim_end_matches(".tscn").trim_end_matches(".scn");
    let mut steps = vec![(root.to_string(), ".".to_string())];
    let mut path = String::new();
    for part in selected.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(part);
        steps.push((part.to_string(), path.clone()));
    }
    steps
}
