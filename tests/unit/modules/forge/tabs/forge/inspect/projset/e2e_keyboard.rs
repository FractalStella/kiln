use super::*;
use egui::accesskit::Role;
use egui_kittest::{Harness, kittest::Queryable};
type H<'a> = Harness<'a, (ProjSet, PathBuf)>;
use crate::modules::forge::tabs::forge::pad::TEST_TURN as INPUT;
fn page(sub: Sub, name: &str) -> H<'static> {
    let d = std::env::temp_dir().join(format!("kiln-kbd-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n").unwrap();
    let mut st = ProjSet::default();
    st.sub = sub;
    let mut h = Harness::builder().with_size(egui::vec2(900.0, 600.0)).with_context_setup(|c| theme::apply(c)).build_ui_state(
        |ui, s: &mut (ProjSet, PathBuf)| {
            let p = s.1.clone();
            super::ui(ui, &mut s.0, &p);
        },
        (st, d),
    );
    h.run_steps(3);
    h
}
fn last_field(h: &mut H) {
    let n = h.query_all_by_role(Role::TextInput).last().expect("a text field");
    n.focus();
    h.run_steps(2);
}
fn text(h: &mut H, t: &str) {
    h.query_all_by_role(Role::TextInput).last().unwrap().type_text(t);
    h.run_steps(2);
}
fn key(h: &mut H, k: egui::Key) {
    h.key_press(k);
    h.run_steps(3);
}
fn saved(h: &H) -> String {
    std::fs::read_to_string(h.state().1.join("game.kgame")).unwrap()
}

#[test]
fn e2e_input_three_actions_by_keyboard_only() {
    let _turn = INPUT.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = page(Sub::Controls, "input");
    last_field(&mut h);
    for (name, k, code) in [("jump", egui::Key::Space, 32i64), ("fire", egui::Key::F, 70), ("dash", egui::Key::Q, 81)] {
        text(&mut h, name);
        key(&mut h, egui::Key::Tab);
        key(&mut h, k);
        key(&mut h, egui::Key::Enter);
        assert!(
            h.state().0.actions.iter().any(|a| a.name == name && a.keys == vec![code]),
            "{name} missing after keyboard add: {:?}",
            h.state().0.actions.iter().map(|a| (&a.name, &a.keys)).collect::<Vec<_>>()
        );
    }
    let a = read_actions(&saved(&h));
    assert_eq!(a.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["jump", "fire", "dash"]);
    assert!(h.state().0.new_action.is_empty());
}
#[test]
fn e2e_input_map_listens_for_a_controller_button() {
    let _turn = INPUT.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = page(Sub::Controls, "padlisten");
    h.state_mut().0.actions.push(Action { name: "jump".into(), deadzone: 0.5, ..Default::default() });
    h.state_mut().0.listen_pad = Some(0);
    h.run_steps(2);
    assert!(h.query_all_by_label_contains("Press a button or push a stick").next().is_some(), "no hint while listening for a controller");
    crate::modules::forge::tabs::forge::pad::inject(crate::modules::forge::tabs::forge::pad::PadEv::Button(0, 2, true));
    h.run_steps(3);
    assert_eq!(h.state().0.actions[0].ev, vec![Ev::JoyBtn(2)], "the pressed controller button was not added to the action");
    assert!(h.state().0.listen_pad.is_none());
    let text = std::fs::read_to_string(h.state().1.join("game.kgame")).unwrap();
    assert!(text.contains("InputEventJoypadButton") && text.contains("button_index\":2"), "{text}");
}
#[test]
fn e2e_autoloads_name_path_enter_adds_and_refocuses() {
    let mut h = page(Sub::Loaded, "auto");
    std::fs::write(h.state().1.join("game.gd"), "extends Node\n").unwrap();
    std::fs::write(h.state().1.join("audio.gd"), "extends Node\n").unwrap();
    last_field(&mut h);
    let n = h.query_all_by_role(Role::TextInput).count();
    assert!(n >= 2);
    let first = h.query_all_by_role(Role::TextInput).nth(n - 2).unwrap();
    first.focus();
    h.run_steps(2);
    for (name, path) in [("Game", "res://game.gd"), ("Audio", "audio.gd")] {
        text_at(&mut h, n - 2, name);
        key(&mut h, egui::Key::Enter);
        text_at(&mut h, n - 1, path);
        key(&mut h, egui::Key::Enter);
    }
    assert_eq!(
        h.state().0.autoloads.iter().map(|a| (a.0.as_str(), a.1.as_str())).collect::<Vec<_>>(),
        vec![("Game", "res://game.gd"), ("Audio", "res://audio.gd")]
    );
    assert!(saved(&h).contains("[autoload]"));
}
fn text_at(h: &mut H, i: usize, t: &str) {
    let n = h.query_all_by_role(Role::TextInput).count();
    let _ = n;
    let node = h.query_all_by_role(Role::TextInput).nth(i).unwrap();
    if !node.is_focused() {
        node.focus();
        h.run_steps(2);
    }
    h.query_all_by_role(Role::TextInput).nth(i).unwrap().type_text(t);
    h.run_steps(2);
}
#[test]
fn e2e_groups_and_translations_enter_adds() {
    let mut h = page(Sub::Groups, "groups");
    let n = h.query_all_by_role(Role::TextInput).count();
    h.query_all_by_role(Role::TextInput).nth(n - 2).unwrap().focus();
    h.run_steps(2);
    text_at(&mut h, n - 2, "enemies");
    key(&mut h, egui::Key::Enter);
    text_at(&mut h, n - 1, "hostile");
    key(&mut h, egui::Key::Enter);
    assert_eq!(h.state().0.groups, vec![("enemies".to_string(), "hostile".to_string())]);
    let mut h = page(Sub::Languages, "loc");
    last_field(&mut h);
    let n = h.query_all_by_role(Role::TextInput).count();
    text_at(&mut h, n - 1, "i18n/text.csv");
    key(&mut h, egui::Key::Enter);
    assert_eq!(h.state().0.trans, vec!["res://i18n/text.csv".to_string()]);
}
#[test]
fn the_key_of_a_new_action_can_be_picked_with_the_mouse() {
    let _turn = INPUT.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = page(Sub::Controls, "keymouse");
    last_field(&mut h);
    text(&mut h, "jump");
    h.get_by_label("Key (Tab)").click();
    h.run_steps(2);
    // The shell takes the focus from every button that a click gave it, except from one that owns the keyboard.
    let focused = h.ctx.memory(|m| m.focused()).expect("the button listens");
    assert!(crate::modules::is_keyboard_owner(focused));
    key(&mut h, egui::Key::Space);
    key(&mut h, egui::Key::Enter);
    assert!(h.state().0.actions.iter().any(|a| a.name == "jump" && a.keys == [32]));
}
