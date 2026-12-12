//! Where the canvas sits on screen: pan, zoom, flip and turn (QA-0143), and the maps between screen points and pixels.
use super::*;

/// The turn buttons' step, as most painting apps rotate the view.
pub(super) const TURN_STEP: f32 = std::f32::consts::PI / 12.0;

impl Paint {
    /// The canvas's middle on screen; the view turns about it.
    fn view_middle(&self) -> Pos2 {
        self.canvas_rect.min + self.pan + self.board_offset() + self.view_wh * self.zoom * 0.5
    }
    /// The turn in use: the board lays every canvas out straight, so it shows them unturned.
    pub(super) fn turn_now(&self) -> f32 {
        if self.board_on { 0.0 } else { self.view_turn }
    }
    /// The screen point of canvas pixel position (x, y).
    pub(super) fn screen_of(&self, x: f32, y: f32) -> Pos2 {
        let x = if self.flip_view { self.view_wh.x - x } else { x };
        let local = vec2(x, y) * self.zoom - self.view_wh * self.zoom * 0.5;
        self.view_middle() + egui::emath::Rot2::from_angle(self.turn_now()) * local
    }
    pub(super) fn to_texel_f(&self, p: Pos2) -> (f32, f32) {
        let local = egui::emath::Rot2::from_angle(-self.turn_now()) * (p - self.view_middle());
        let at = (local + self.view_wh * self.zoom * 0.5) / self.zoom;
        (if self.flip_view { self.view_wh.x - at.x } else { at.x }, at.y)
    }
    /// Zooms by `f`, keeping the pixel under `p` where it is.
    pub(super) fn zoom_at(&mut self, p: Pos2, f: f32) {
        let nz = (self.zoom * f).clamp(0.02, 128.0);
        if self.turn_now() == 0.0 {
            self.pan = crate::ui::canvas2d::zoom_about(self.pan, p - self.canvas_rect.min, self.zoom, nz);
            self.zoom = nz;
            return;
        }
        let (x, y) = self.to_texel_f(p);
        self.zoom = nz;
        let drift = p - self.screen_of(x, y);
        self.pan += drift;
    }
    /// Turns the view to `angle` radians, keeping the canvas's middle where it is; kept within half a turn either way.
    pub(super) fn turn_to(&mut self, angle: f32) {
        if self.board_on {
            return;
        }
        use std::f32::consts::{PI, TAU};
        let a = (angle + PI).rem_euclid(TAU) - PI;
        // Snaps to straight when within a hair, so stepping back and forth lands on 0 exactly.
        self.view_turn = if a.abs() < 1e-4 { 0.0 } else { a };
    }
    /// The turn in whole degrees, as the status bar and the turn menu show it.
    pub(super) fn turn_degrees(&self) -> i32 {
        self.view_turn.to_degrees().round() as i32
    }
    /// The turn menu beside Flip view: turn by a step either way, any angle on the slider, and back to straight.
    pub(super) fn turn_menu(&mut self, ui: &mut egui::Ui) {
        let desc = "Turns the view, not the picture: any angle, a step either way, or back to straight. Or hold Shift+Space and drag";
        let keys = super::actions::keys(&super::actions::TURN_RIGHT);
        let why = "The board shows every canvas straight: turn the board off to rotate";
        let resp = crate::theme::enabled_group(ui, !self.board_on, why, |ui| {
            crate::theme::tool_button(ui, "rotate", self.turn_now() != 0.0, "Rotate view", &keys, desc)
        })
        .inner;
        egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.horizontal(|ui| {
                if crate::theme::icon_btn(ui, "undo", &super::actions::tip(&super::actions::TURN_LEFT)).clicked() {
                    self.turn_to(self.view_turn - TURN_STEP);
                }
                let mut deg = self.view_turn.to_degrees();
                if ui.add(crate::theme::slider(&mut deg, -180.0..=180.0).suffix("°").step_by(1.0)).changed() {
                    self.turn_to(deg.to_radians());
                }
                if crate::theme::icon_btn(ui, "redo", &super::actions::tip(&super::actions::TURN_RIGHT)).clicked() {
                    self.turn_to(self.view_turn + TURN_STEP);
                }
            });
            let straight = self.view_turn != 0.0;
            if crate::theme::enabled_group(ui, straight, "The view is already straight", |ui| {
                crate::theme::icon_text_button(ui, "sync", &super::actions::menu_label(&super::actions::TURN_RESET), false, "")
            })
            .inner
            .clicked()
            {
                self.view_turn = 0.0;
                ui.close();
            }
            ui.label(
                egui::RichText::new("Or hold Shift+Space and drag on the canvas")
                    .size(crate::theme::text::SMALL)
                    .color(crate::theme::TEXT_MUTED),
            );
        });
    }
}
