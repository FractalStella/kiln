use super::*;
use eframe::egui::{Event, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};

#[test]
fn effects_have_names_in_words() {
    assert_eq!(effect_name("AudioEffectLowPassFilter"), "Low pass filter");
    assert_eq!(effect_name("Reverb"), "Reverb");
    assert_eq!(effect_name("AudioEffectEQ10"), "EQ10");
}

/// One frame of the panel; the names of the calls to the engine.
fn frame(ctx: &egui::Context, engine: &mut Engine, events: Vec<Event>) -> Vec<&'static str> {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 200.0))), events, ..Default::default() };
    let mut acts = vec![];
    let out = theme::run_headless(ctx, input, |ui| engine.audio_panel(ui, &mut acts));
    assert_eq!(theme::text_overlaps(&out), Vec::<String>::new());
    let name = |act: Act| if let Act::Call(name, ..) = act { Some(name) } else { None };
    acts.into_iter().filter_map(name).collect()
}

#[test]
fn a_change_is_kept_in_the_project_once_the_pointer_is_let_go() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut engine = make();
    engine.xf.ainfo = json!({"buses": [
        {"n": "Master", "db": 0.0, "mute": false, "solo": false, "send": "", "fx": []},
        {"n": "Music", "db": -6.0, "mute": false, "solo": false, "send": "Master", "fx": [{"c": "AudioEffectReverb", "on": true, "p": []}]},
    ]});
    assert!(frame(&ctx, &mut engine, vec![]).is_empty());
    engine.bus_change(json!([1, "db", -3.0]), &mut vec![]);
    let at = pos2(990.0, 190.0);
    let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    assert!(frame(&ctx, &mut engine, vec![Event::PointerMoved(at), button(true)]).is_empty(), "still held");
    engine.buses_came(Value::Null);
    assert!(engine.xf.ainfo.is_object(), "an older list does not undo what is being changed");
    assert_eq!(frame(&ctx, &mut engine, vec![button(false)]), vec!["bus_save"]);
    assert!(frame(&ctx, &mut engine, vec![]).is_empty(), "once");
}
