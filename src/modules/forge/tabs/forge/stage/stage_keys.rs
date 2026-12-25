use super::keymap::KEYS;
use super::*;
use glam::Vec3;

impl Engine {
    pub(super) fn view_keys(&mut self, ctx: &egui::Context, response: &egui::Response, is3d: bool) {
        let focus_ok: bool = ctx.memory(|memory| memory.focused().is_none() || memory.has_focus(response.id));
        if !response.hovered() || !focus_ok {
            return;
        }
        let freelook: bool = ctx.input(|input| input.pointer.button_down(egui::PointerButton::Secondary));
        if freelook {
            return;
        }
        for (id, tool) in super::stage_overlay::TOOL_KEYS.into_iter().zip(0u8..) {
            if KEYS.pressed(ctx, id) {
                self.xf.tool = tool;
                self.drop_pick_tool();
            }
        }
        if KEYS.pressed(ctx, "snap") {
            self.xf.snap = !self.xf.snap;
        }
        if KEYS.pressed(ctx, "local") {
            self.xf.local = !self.xf.local;
        }
        if KEYS.pressed(ctx, "poly") {
            self.xf.x.poly.on = !self.xf.x.poly.on;
            self.xf.x.poly.for_sel.clear();
        }
        if !is3d {
            return;
        }
        if KEYS.pressed(ctx, "ortho") {
            self.xf.nav.ortho = !self.xf.nav.ortho;
        }
        for (id, axis) in [("view_front", Vec3::Z), ("view_right", Vec3::X), ("view_top", Vec3::Y)] {
            let opposite: bool = KEYS.pressed_plus(ctx, id, egui::Modifiers::COMMAND);
            if opposite || KEYS.pressed(ctx, id) {
                nav::look_along(&mut self.cam3, if opposite { -axis } else { axis });
                self.send_cams();
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/stage_keys/tests.rs"]
mod tests;
