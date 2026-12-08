use super::*;
use glam::Vec3;

impl Engine {
    #[cfg(test)]
    pub(crate) fn stage_tool(&self) -> u8 {
        self.xf.tool
    }

    pub(super) fn view_keys(&mut self, ctx: &egui::Context, response: &egui::Response, is3d: bool) {
        let focus_ok: bool = ctx.memory(|memory| memory.focused().is_none() || memory.has_focus(response.id));
        if !response.hovered() || !focus_ok {
            return;
        }
        let freelook: bool = ctx.input(|input| input.pointer.button_down(egui::PointerButton::Secondary));
        if freelook {
            return;
        }
        let plain = |key: egui::Key| -> bool { ctx.input(|input| input.key_pressed(key) && !input.modifiers.any()) };
        let settings: &super::settings::Settings = &self.xf.x.settings;
        let tool_keys: [(egui::Key, u8); 5] = [
            (settings.key("tool_select"), 0),
            (settings.key("tool_move"), 1),
            (settings.key("tool_rotate"), 2),
            (settings.key("tool_scale"), 3),
            (settings.key("tool_rect"), 4),
        ];
        let (snap_key, local_key, poly_key, ortho_key): (egui::Key, egui::Key, egui::Key, egui::Key) =
            (settings.key("snap"), settings.key("local"), settings.key("poly"), settings.key("ortho"));
        let view_keys: [(egui::Key, Vec3); 3] =
            [(settings.key("view_front"), Vec3::Z), (settings.key("view_right"), Vec3::X), (settings.key("view_top"), Vec3::Y)];
        for (key, tool) in tool_keys {
            if plain(key) {
                self.xf.tool = tool;
            }
        }
        if plain(snap_key) {
            self.xf.snap = !self.xf.snap;
        }
        if plain(local_key) {
            self.xf.local = !self.xf.local;
        }
        if plain(poly_key) {
            self.xf.x.poly.on = !self.xf.x.poly.on;
            self.xf.x.poly.for_sel.clear();
        }
        if !is3d {
            return;
        }
        if plain(ortho_key) {
            self.xf.nav.ortho = !self.xf.nav.ortho;
        }
        for (key, axis) in view_keys {
            let (pressed, opposite): (bool, bool) =
                ctx.input(|input| (input.key_pressed(key) && !input.modifiers.alt && !input.modifiers.shift, input.modifiers.command));
            if pressed {
                nav::look_along(&mut self.cam3, if opposite { -axis } else { axis });
                self.send_cams();
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage_keys/tests.rs"]
mod tests;
