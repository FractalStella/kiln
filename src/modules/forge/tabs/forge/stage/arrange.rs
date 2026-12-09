use super::*;
use eframe::egui::{Pos2, Rect, Stroke, pos2, vec2};

#[derive(Clone)]
pub struct Arrange {
    pub ruler_on: bool,
    pub ruler: Option<((f32, f32), (f32, f32))>,
    pub rot_step: f32,
    pub scale_step: f32,
    pub snap_open: bool,
    pub transform: Option<[f32; 9]>,
    pub under_mouse: Vec<String>,
    pub surface: bool,
    pub smart: bool,
    pub smart_sent: bool,
    pub own_origins: bool,
    pub pivot_next: bool,
    pub pan_mode: bool,
    pub list_select: bool,
    pub list_at: Option<eframe::egui::Pos2>,
}

impl Default for Arrange {
    fn default() -> Self {
        Arrange {
            ruler_on: false,
            ruler: None,
            rot_step: 15.0,
            scale_step: 0.1,
            snap_open: false,
            transform: None,
            under_mouse: vec![],
            surface: false,
            smart: false,
            smart_sent: false,
            own_origins: false,
            pivot_next: false,
            pan_mode: false,
            list_select: false,
            list_at: None,
        }
    }
}

const NO_CHANGE: [f32; 9] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

impl Engine {
    pub(super) fn arrange_targets(&self) -> Vec<String> {
        if !self.xf.multi.is_empty() {
            return self.xf.multi.clone();
        }
        if self.sel.is_empty() || self.sel == "." {
            return vec![];
        }
        vec![self.sel.clone()]
    }

    pub(super) fn arrange_menu(&mut self, ui: &mut egui::Ui, area: Rect, is3d: bool) {
        let button: Rect = Rect::from_min_size(pos2(area.center().x + 118.0, area.top() + 9.0), vec2(96.0, 30.0));
        let targets: Vec<String> = self.arrange_targets();
        let any: bool = !targets.is_empty();
        let mut calls: Vec<(&'static str, Value)> = vec![];
        let mut centre: bool = false;
        let mut full_size: bool = false;
        let arrange_resp = super::stage_overlay::toolbar_menu_icon(
            ui,
            button,
            "layers",
            egui::Color32::from_rgb(100, 205, 200),
            "Arrange: lock, group, snap and measure",
        );
        egui::Popup::menu(&arrange_resp).show(|ui| {
            for (label, on) in [("Lock selected", true), ("Unlock selected", false)] {
                if ui.add_enabled(any, egui::Button::new(label)).on_disabled_hover_text("Select one or more nodes first").clicked() {
                    for path in &targets {
                        calls.push(("lock", json!([path, on])));
                    }
                    ui.close();
                }
            }
            if ui
                .add_enabled(any, egui::Button::new("Group selected"))
                .on_disabled_hover_text("Select one or more nodes first")
                .on_hover_text("Clicking any child in the view picks the selected node instead")
                .clicked()
            {
                calls.push(("edit_group", json!([targets.clone(), true])));
                ui.close();
            }
            if ui.add_enabled(any, egui::Button::new("Ungroup selected")).on_disabled_hover_text("Select one or more nodes first").clicked()
            {
                calls.push(("edit_group", json!([targets.clone(), false])));
                ui.close();
            }
            ui.separator();
            if is3d
                && ui
                    .add_enabled(any, egui::Button::new("Snap to the floor"))
                    .on_disabled_hover_text("Select one or more nodes first")
                    .on_hover_text("Drop the selection onto whatever is under it, or onto height 0")
                    .clicked()
            {
                calls.push(("floor", json!([targets.clone()])));
                ui.close();
            }
            if ui
                .checkbox(&mut self.xf.x.arrange.own_origins, "Turn and resize each around itself")
                .on_hover_text("Off: several selected nodes turn and grow around their shared middle")
                .changed()
            {
                let own: bool = self.xf.x.arrange.own_origins;
                calls.push(("snap", json!([{"own": own}])));
            }
            if !is3d {
                ui.checkbox(&mut self.xf.x.arrange.smart, "Smart snap")
                    .on_hover_text("Dragged nodes line up with the edges and middles of others, and with the screen");
                if ui
                    .add_enabled(any, egui::Button::new("Set the pivot with the next click"))
                    .on_disabled_hover_text("Select one or more nodes first")
                    .clicked()
                {
                    self.xf.x.arrange.pivot_next = true;
                    ui.close();
                }
                if ui
                    .add_enabled(any, egui::Button::new("Make bones from the selection"))
                    .on_disabled_hover_text("Select one or more nodes first")
                    .on_hover_text("Select the parts of a limb from its start to its end")
                    .clicked()
                {
                    calls.push(("make_bones", json!([targets.clone()])));
                    ui.close();
                }
                if ui
                    .add_enabled(any, egui::Button::new("Centre on the selection"))
                    .on_disabled_hover_text("Select one or more nodes first")
                    .clicked()
                {
                    centre = true;
                    ui.close();
                }
                if crate::theme::btn(ui, "Zoom to 100%").on_hover_text("One game pixel is one screen pixel of the view").clicked() {
                    full_size = true;
                    ui.close();
                }
                ui.separator();
            }
            if is3d {
                ui.checkbox(&mut self.xf.x.arrange.surface, "Surface snap while moving")
                    .on_hover_text("A dragged node sticks to whatever is under the pointer");
            }
            if ui
                .add_enabled(any, egui::Button::new("Transform…"))
                .on_disabled_hover_text("Select one or more nodes first")
                .on_hover_text("Move, turn and resize the selection by exact amounts")
                .clicked()
            {
                self.xf.x.arrange.transform = Some(NO_CHANGE);
                ui.close();
            }
            if crate::theme::btn(ui, "Snap settings…").clicked() {
                self.xf.x.arrange.snap_open = true;
                ui.close();
            }
            ui.separator();
            if ui.checkbox(&mut self.xf.x.arrange.ruler_on, "Ruler: drag to measure").changed() {
                self.xf.x.arrange.ruler = None;
                ui.close();
            }
        });
        for (method, args) in calls {
            self.call(method, args, Rk::Mut);
            self.need_refresh = true;
        }
        let (width, height): (f32, f32) = (self.frame_size.0 as f32, self.frame_size.1 as f32);
        if centre {
            let world: Vec<f32> =
                self.info["gw"].as_array().map(|list| list.iter().map(|n| n.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default();
            if world.len() == 6 {
                self.cam2[1] = width * 0.5 - world[4] * self.cam2[0];
                self.cam2[2] = height * 0.5 - world[5] * self.cam2[0];
                self.send_cams();
            }
        }
        if full_size {
            let old: f32 = self.cam2[0].max(0.001);
            self.cam2[1] = width * 0.5 - (width * 0.5 - self.cam2[1]) / old;
            self.cam2[2] = height * 0.5 - (height * 0.5 - self.cam2[2]) / old;
            self.cam2[0] = 1.0;
            self.send_cams();
        }
        if self.xf.x.arrange.smart != self.xf.x.arrange.smart_sent {
            self.xf.x.arrange.smart_sent = self.xf.x.arrange.smart;
            let on: bool = self.xf.x.arrange.smart;
            self.call("snap", json!([{"smart": on}]), Rk::Quiet);
        }
    }

    pub(super) fn arrange_windows(&mut self, ctx: &egui::Context, is3d: bool) {
        if self.xf.x.arrange.snap_open {
            let mut open: bool = true;
            egui::Window::new("Snap settings").collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
                theme::dialog_look(ui);
                egui::Grid::new("snap_settings").num_columns(2).show(ui, |ui| {
                    ui.label("Move step");
                    ui.add(egui::DragValue::new(&mut self.xf.step).range(0.01..=1000.0).speed(0.1));
                    ui.end_row();
                    ui.label("Turn step");
                    ui.add(egui::DragValue::new(&mut self.xf.x.arrange.rot_step).range(0.1..=180.0).speed(0.5).suffix("°"));
                    ui.end_row();
                    ui.label("Size step");
                    ui.add(egui::DragValue::new(&mut self.xf.x.arrange.scale_step).range(0.01..=10.0).speed(0.01));
                    ui.end_row();
                });
                crate::forge_ui::toggle(ui, &mut self.xf.snap, "Snapping on  Y", "");
            });
            self.xf.x.arrange.snap_open = open;
        }
        let Some(mut values) = self.xf.x.arrange.transform else { return };
        let mut open: bool = true;
        let mut apply: bool = false;
        let targets: Vec<String> = self.arrange_targets();
        egui::Window::new("Transform the selection").collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            theme::dialog_look(ui);
            for (row, name) in ["Move by", "Turn by", "Resize by"].iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_sized([70.0, theme::ROW_H], egui::Label::new(*name));
                    for axis in 0..3 {
                        let flat_unused: bool = !is3d && ((row == 1 && axis != 2) || (row != 1 && axis == 2));
                        if flat_unused {
                            continue;
                        }
                        ui.label(["x", "y", "z"][axis]);
                        let drag = egui::DragValue::new(&mut values[row * 3 + axis]).speed(if row == 1 { 0.5 } else { 0.05 });
                        ui.add(if row == 1 { drag.suffix("°") } else { drag });
                    }
                });
            }
            ui.add_space(6.0);
            if ui
                .add_enabled(!targets.is_empty(), egui::Button::new("Apply"))
                .on_disabled_hover_text("Select one or more nodes first")
                .clicked()
            {
                apply = true;
            }
        });
        if apply {
            self.call("transform_by", json!([targets, values[0..3], values[3..6], values[6..9]]), Rk::Mut);
            self.need_refresh = true;
        }
        self.xf.x.arrange.transform = if open && !apply { Some(values) } else { None };
    }

    pub(super) fn draw_screen_frame(&self, painter: &egui::Painter, mapper: &nav::Mapper) {
        if !self.xf.nav.show_frame {
            return;
        }
        let Some(project) = self.project() else { return };
        let id: egui::Id = egui::Id::unique(("screen_size", &project));
        let cached: Option<(Instant, (f32, f32))> = painter.ctx().data(|data| data.get_temp(id));
        let size: (f32, f32) = match cached {
            Some((at, size)) if at.elapsed() < Duration::from_secs(5) => size,
            _ => {
                let text: String = std::fs::read_to_string(project.join("project.godot")).unwrap_or_default();
                let read = |name: &str, fallback: f32| pcfg::get(&text, name).and_then(|v| v.trim().parse().ok()).unwrap_or(fallback);
                let size: (f32, f32) =
                    (read("display/window/size/viewport_width", 1152.0), read("display/window/size/viewport_height", 648.0));
                painter.ctx().data_mut(|data| data.insert_temp(id, (Instant::now(), size)));
                size
            }
        };
        let (left, top): (f32, f32) = mapper.to_screen(0.0, 0.0);
        let (right, bottom): (f32, f32) = mapper.to_screen(size.0, size.1);
        painter.rect_stroke(
            Rect::from_min_max(pos2(left, top), pos2(right, bottom)),
            0.0,
            Stroke::new(1.0, theme::EMBER.gamma_multiply(0.7)),
            egui::StrokeKind::Middle,
        );
    }

    pub(super) fn plane_handles(origin: Pos2, ends: &[Vec<f32>], origin_view: &[f32], scale: f32) -> [Option<[Pos2; 4]>; 3] {
        let mut out: [Option<[Pos2; 4]>; 3] = [None, None, None];
        let direction = |axis: usize| -> Option<egui::Vec2> {
            let end: &Vec<f32> = ends.get(axis)?;
            let delta: egui::Vec2 = vec2(end.first()? - origin_view.first()?, end.get(1)? - origin_view.get(1)?);
            (delta.length() > 0.5).then(|| delta.normalized())
        };
        for (normal, slot) in out.iter_mut().enumerate() {
            let (Some(first), Some(second)) = (direction((normal + 1) % 3), direction((normal + 2) % 3)) else { continue };
            if (first.x * second.y - first.y * second.x).abs() < 0.25 {
                continue;
            }
            let at = |a: f32, b: f32| origin + (first * a + second * b) * scale;
            *slot = Some([at(16.0, 16.0), at(30.0, 16.0), at(30.0, 30.0), at(16.0, 30.0)]);
        }
        out
    }

    pub(super) fn inside_handle(corners: &[Pos2; 4], point: Pos2) -> bool {
        let mut sign: f32 = 0.0;
        for index in 0..4 {
            let (a, b): (Pos2, Pos2) = (corners[index], corners[(index + 1) % 4]);
            let side: f32 = (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x);
            if side.abs() < 1e-3 {
                continue;
            }
            if sign != 0.0 && side.signum() != sign {
                return false;
            }
            sign = side.signum();
        }
        true
    }

    pub(super) fn draw_ruler(&self, painter: &egui::Painter, to_screen: &dyn Fn(f32, f32) -> Pos2, is3d: bool) {
        if !self.xf.x.arrange.ruler_on {
            return;
        }
        let Some((from, to)) = self.xf.x.arrange.ruler else { return };
        let length: String = if is3d {
            let (width, height): (f32, f32) = (self.frame_size.0 as f32, self.frame_size.1 as f32);
            let start: glam::Vec3 = nav::ground_point(&self.cam3, from.0, from.1, width, height, self.xf.nav.ortho, 0.0);
            let end: glam::Vec3 = nav::ground_point(&self.cam3, to.0, to.1, width, height, self.xf.nav.ortho, 0.0);
            format!("{:.2} m along the floor", start.distance(end))
        } else {
            let zoom: f32 = self.cam2[0].max(0.001);
            let (across, down): (f32, f32) = ((to.0 - from.0) / zoom, (to.1 - from.1) / zoom);
            format!("{:.1} px  ({:.1} × {:.1})", (across * across + down * down).sqrt(), across.abs(), down.abs())
        };
        let (a, b): (Pos2, Pos2) = (to_screen(from.0, from.1), to_screen(to.0, to.1));
        painter.line_segment([a, b], Stroke::new(2.0, theme::EMBER_HI));
        for end in [a, b] {
            painter.circle_filled(end, 3.5, theme::EMBER_HI);
        }
        let galley = painter.layout_no_wrap(length, egui::FontId::monospace(crate::theme::text::BODY), theme::BONE);
        let middle: Pos2 = a + (b - a) * 0.5 + vec2(0.0, -16.0);
        let backing: Rect = Rect::from_center_size(middle, galley.size() + vec2(10.0, 6.0));
        painter.rect_filled(backing, 3.0, theme::INK0);
        painter.galley(backing.min + vec2(5.0, 3.0), galley, theme::BONE);
    }
}
