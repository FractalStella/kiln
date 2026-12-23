use super::*;
use crate::ui::window;
use eframe::egui::{Pos2, Rect, Stroke, pos2, vec2};

#[derive(Clone)]
pub struct Arrange {
    pub ruler_on: bool,
    pub ruler: Option<((f32, f32), (f32, f32))>,
    pub rot_step: f32,
    pub scale_step: f32,
    pub snap_open: bool,
    pub under_mouse: Vec<String>,
    pub surface: bool,
    pub smart: bool,
    pub smart_sent: bool,
    pub own_origins: bool,
    pub own_sent: bool,
    pub pivot_next: bool,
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
            under_mouse: vec![],
            surface: false,
            smart: false,
            smart_sent: false,
            own_origins: false,
            own_sent: false,
            pivot_next: false,
            list_at: None,
        }
    }
}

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

    /// The Arrange drop-down was removed (user, 2026-12-21): its entries live in the tool column, the selection's
    /// buttons and keys. This keeps the host's smart snap in step with the tool column's switch.
    pub(super) fn arrange_sync(&mut self) {
        if self.xf.x.arrange.smart != self.xf.x.arrange.smart_sent {
            self.xf.x.arrange.smart_sent = self.xf.x.arrange.smart;
            let on: bool = self.xf.x.arrange.smart;
            self.call("snap", json!([{"smart": on}]), Rk::Quiet);
        }
        if self.xf.x.arrange.own_origins != self.xf.x.arrange.own_sent {
            self.xf.x.arrange.own_sent = self.xf.x.arrange.own_origins;
            let own: bool = self.xf.x.arrange.own_origins;
            self.call("snap", json!([{"own": own}]), Rk::Quiet);
        }
    }

    /// One game pixel is one screen pixel of the 2D view (Ctrl+1).
    pub(super) fn zoom_full_size(&mut self) {
        let (width, height): (f32, f32) = (self.frame_size.0 as f32, self.frame_size.1 as f32);
        let old: f32 = self.cam2[0].max(0.001);
        self.cam2[1] = width * 0.5 - (width * 0.5 - self.cam2[1]) / old;
        self.cam2[2] = height * 0.5 - (height * 0.5 - self.cam2[2]) / old;
        self.cam2[0] = 1.0;
        self.send_cams();
    }

    pub(super) fn arrange_windows(&mut self, ctx: &egui::Context) {
        if self.xf.x.arrange.snap_open {
            let mut open: bool = true;
            window::Window::new("Snap settings").collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
                theme::dialog_look(ui);
                egui::Grid::new("snap_settings").num_columns(2).show(ui, |ui| {
                    ui.label("Move step");
                    ui.add(crate::theme::kit::DragValue::new(&mut self.xf.step).range(0.01..=1000.0).speed(0.1));
                    ui.end_row();
                    ui.label("Turn step");
                    ui.add(crate::theme::kit::DragValue::new(&mut self.xf.x.arrange.rot_step).range(0.1..=180.0).speed(0.5).suffix("°"));
                    ui.end_row();
                    ui.label("Size step");
                    ui.add(crate::theme::kit::DragValue::new(&mut self.xf.x.arrange.scale_step).range(0.01..=10.0).speed(0.01));
                    ui.end_row();
                });
                crate::forge_ui::toggle(ui, &mut self.xf.snap, &keymap::KEYS.row("Snapping on", "snap"), "");
            });
            self.xf.x.arrange.snap_open = open;
        }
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
                let text: String = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).unwrap_or_default();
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
            Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.7)),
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
        painter.line_segment([a, b], Stroke::new(2.0, theme::ACCENT));
        for end in [a, b] {
            painter.circle_filled(end, 3.5, theme::ACCENT);
        }
        let galley = painter.layout_no_wrap(length, egui::FontId::monospace(crate::theme::text::BODY), theme::TEXT);
        let middle: Pos2 = a + (b - a) * 0.5 + vec2(0.0, -16.0);
        let backing: Rect = Rect::from_center_size(middle, galley.size() + vec2(10.0, 6.0));
        painter.rect_filled(backing, 3.0, theme::BACKGROUND);
        painter.galley(backing.min + vec2(5.0, 3.0), galley, theme::TEXT);
    }
}
