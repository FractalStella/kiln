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
        let plain = |key: egui::Key| -> bool { ctx.input(|input| input.key_pressed(key) && !input.modifiers.any()) };
        for (key, tool) in [(egui::Key::Q, 0_u8), (egui::Key::W, 1), (egui::Key::E, 2), (egui::Key::R, 3)] {
            if plain(key) {
                self.xf.tool = tool;
            }
        }
        if plain(egui::Key::Y) {
            self.xf.snap = !self.xf.snap;
        }
        if plain(egui::Key::Z) {
            self.xf.local = !self.xf.local;
        }
        if !is3d {
            return;
        }
        if plain(egui::Key::Num5) {
            self.xf.nav.ortho = !self.xf.nav.ortho;
        }
        for (key, axis) in [(egui::Key::Num1, Vec3::Z), (egui::Key::Num3, Vec3::X), (egui::Key::Num7, Vec3::Y)] {
            let (pressed, opposite): (bool, bool) = ctx.input(|input| (input.key_pressed(key) && !input.modifiers.alt && !input.modifiers.shift, input.modifiers.command));
            if pressed {
                nav::look_along(&mut self.cam3, if opposite { -axis } else { axis });
                self.send_cams();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2, Event, Key, Modifiers, PointerButton, RawInput, Rect};

    fn key_event(key: Key, modifiers: Modifiers) -> Event {
        Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers }
    }

    fn frame(ctx: &egui::Context, engine: &mut Engine, events: Vec<Event>) {
        let mut raw: RawInput = RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)));
        let held: Option<Modifiers> = events.iter().find_map(|event| if let Event::Key { modifiers, .. } = event { Some(*modifiers) } else { None });
        raw.events = events;
        if let Some(modifiers) = held {
            raw.events.insert(0, Event::ModifiersChanged(modifiers));
        }
        let _ = ctx.run_ui(raw, |ui| {
            let response: egui::Response = ui.allocate_response(vec2(800.0, 600.0), egui::Sense::click_and_drag());
            engine.view_keys(ui.ctx(), &response, true);
        });
    }

    fn hovering_engine() -> (egui::Context, Engine) {
        let ctx: egui::Context = egui::Context::default();
        let mut engine: Engine = make();
        for _ in 0..3 {
            frame(&ctx, &mut engine, vec![Event::PointerMoved(pos2(300.0, 300.0))]);
        }
        (ctx, engine)
    }

    #[test]
    fn q_w_e_r_pick_the_tools() {
        let (ctx, mut engine) = hovering_engine();
        for (key, tool) in [(Key::E, 2_u8), (Key::R, 3), (Key::Q, 0), (Key::W, 1)] {
            frame(&ctx, &mut engine, vec![Event::PointerMoved(pos2(300.0, 300.0)), key_event(key, Modifiers::NONE)]);
            assert_eq!(engine.xf.tool, tool);
        }
    }

    #[test]
    fn tool_keys_are_ignored_while_the_right_button_flies() {
        let (ctx, mut engine) = hovering_engine();
        engine.xf.tool = 1;
        let press: Event = Event::PointerButton { pos: pos2(300.0, 300.0), button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE };
        frame(&ctx, &mut engine, vec![press]);
        frame(&ctx, &mut engine, vec![key_event(Key::E, Modifiers::NONE)]);
        assert_eq!(engine.xf.tool, 1);
    }

    #[test]
    fn y_and_z_toggle_snap_and_local() {
        let (ctx, mut engine) = hovering_engine();
        frame(&ctx, &mut engine, vec![key_event(Key::Y, Modifiers::NONE)]);
        frame(&ctx, &mut engine, vec![key_event(Key::Z, Modifiers::NONE)]);
        assert!(engine.xf.snap && engine.xf.local);
        frame(&ctx, &mut engine, vec![key_event(Key::Z, Modifiers::COMMAND)]);
        assert!(engine.xf.local);
    }

    #[test]
    fn digits_snap_the_camera_to_the_standard_views() {
        let (ctx, mut engine) = hovering_engine();
        frame(&ctx, &mut engine, vec![key_event(Key::Num7, Modifiers::NONE)]);
        assert!(engine.cam3[1] > 1.5);
        frame(&ctx, &mut engine, vec![key_event(Key::Num1, Modifiers::NONE)]);
        assert!(engine.cam3[0].abs() < 1e-4 && engine.cam3[1].abs() < 1e-4);
        frame(&ctx, &mut engine, vec![key_event(Key::Num1, Modifiers::COMMAND)]);
        assert!((engine.cam3[0].abs() - std::f32::consts::PI).abs() < 1e-3);
        frame(&ctx, &mut engine, vec![key_event(Key::Num3, Modifiers::NONE)]);
        assert!((engine.cam3[0] - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
    }

    #[test]
    fn five_toggles_orthographic() {
        let (ctx, mut engine) = hovering_engine();
        frame(&ctx, &mut engine, vec![key_event(Key::Num5, Modifiers::NONE)]);
        assert!(engine.xf.nav.ortho);
        frame(&ctx, &mut engine, vec![key_event(Key::Num5, Modifiers::NONE)]);
        assert!(!engine.xf.nav.ortho);
    }

    #[test]
    fn keys_do_nothing_when_the_view_is_not_hovered() {
        let ctx: egui::Context = egui::Context::default();
        let mut engine: Engine = make();
        engine.xf.tool = 1;
        for _ in 0..3 {
            frame(&ctx, &mut engine, vec![Event::PointerMoved(pos2(900.0, 700.0))]);
        }
        frame(&ctx, &mut engine, vec![key_event(Key::R, Modifiers::NONE)]);
        assert_eq!(engine.xf.tool, 1);
    }
}
