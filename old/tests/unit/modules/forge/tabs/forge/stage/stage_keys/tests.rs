use super::*;
use eframe::egui::{Event, Key, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};

fn key_event(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers }
}

fn frame(ctx: &egui::Context, engine: &mut Engine, events: Vec<Event>) {
    let mut raw: RawInput = RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)));
    let held: Option<Modifiers> =
        events.iter().find_map(|event| if let Event::Key { modifiers, .. } = event { Some(*modifiers) } else { None });
    // Let go again, or the next press of the same key counts as the keyboard repeating it.
    let released: Vec<Event> = events
        .iter()
        .filter_map(|event| match event {
            Event::Key { key, modifiers, .. } => {
                Some(Event::Key { key: *key, physical_key: Some(*key), pressed: false, repeat: false, modifiers: *modifiers })
            }
            _ => None,
        })
        .collect();
    raw.events = events;
    raw.events.extend(released);
    if let Some(modifiers) = held {
        raw.events.insert(0, Event::ModifiersChanged(modifiers));
    }
    let _ = crate::theme::run_headless(&ctx, raw, |ui| {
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
    let press: Event =
        Event::PointerButton { pos: pos2(300.0, 300.0), button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE };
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
