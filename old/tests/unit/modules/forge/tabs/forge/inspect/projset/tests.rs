use super::*;
const T: &str = "config_version=5\n\n[application]\n\nconfig/name=\"X\"\n\n[input]\n\njump={\n\"deadzone\": 0.5,\n\"events\": [Object(InputEventKey,\"resource_local_to_scene\":false,\"physical_keycode\":32,\"keycode\":0,\"script\":null)\n, Object(InputEventJoypadButton,\"button_index\":0,\"script\":null)]\n}\n\n[layer_names]\n\n2d_physics/layer_1=\"Walls\"\n3d_physics/layer_2=\"Foes\"\n\n[rendering]\n\nx=1\n";
#[test]
fn actions_parse_and_roundtrip() {
    let a = read_actions(T);
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].keys, vec![32]);
    assert_eq!(a[0].other, 1);
    assert_eq!(write_actions(T, &a), T.to_string().replacen("\n\n[layer_names]", "\n\n[layer_names]", 1));
    let mut b = a.clone();
    b[0].keys.push(65);
    b.push(Action { name: "run".into(), deadzone: 0.5, keys: vec![4194325], ..Default::default() });
    let w = write_actions(T, &b);
    let back = read_actions(&w);
    assert_eq!(back.len(), 2);
    assert_eq!(back[0].keys, vec![32, 65]);
    assert_eq!(back[0].other, 1);
    assert_eq!(back[1].keys, vec![4194325]);
    assert!(w.contains("[application]") && w.contains("[rendering]") && w.contains("Walls"));
}
#[test]
fn layers_roundtrip() {
    let v = read_layers(T, "2d_physics");
    assert_eq!(v[0], "Walls");
    assert_eq!(read_layers(T, "3d_physics")[1], "Foes");
    let mut n = v.clone();
    n[2] = "Coins".into();
    let w = write_layers(T, "2d_physics", &n);
    assert_eq!(read_layers(&w, "2d_physics")[2], "Coins");
    assert_eq!(read_layers(&w, "3d_physics")[1], "Foes");
    assert!(w.contains("[rendering]"));
    let e = write_layers("a=1\n", "2d_render", &["Sky".into()]);
    assert!(e.contains("[layer_names]") && e.contains("2d_render/layer_1=\"Sky\""));
}
#[test]
fn autoloads_read() {
    let t = "[autoload]\n\nKilnSave=\"*res://addons/kiln_save/save.gd\"\n";
    assert_eq!(read_autoloads(t), vec![("KilnSave".to_string(), "res://addons/kiln_save/save.gd".to_string())]);
}
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn dump_sample_project() {
    let d = std::path::PathBuf::from(std::env::var("KILN_DUMP").unwrap());
    std::fs::create_dir_all(&d).unwrap();
    let acts = vec![Action { name: "jump".into(), deadzone: 0.5, keys: vec![32, 65], ..Default::default() }];
    std::fs::write(d.join("game.kgame"), write_actions("config_version=5\n", &acts)).unwrap();
}

#[test]
fn editing_an_action_keeps_the_modifiers_of_its_other_keys() {
    let save = "Object(InputEventKey,\"resource_local_to_scene\":false,\"resource_name\":\"\",\"device\":-1,\"window_id\":0,\"alt_pressed\":false,\"shift_pressed\":false,\"ctrl_pressed\":true,\"meta_pressed\":false,\"pressed\":false,\"keycode\":0,\"physical_keycode\":83,\"key_label\":0,\"unicode\":0,\"location\":0,\"echo\":false,\"script\":null)";
    let raw = format!("save={{\n\"deadzone\": 0.5,\n\"events\": [{save}]\n}}\n");
    let mut action = parse_action("save", &raw);
    assert_eq!(action.keys, vec![83]);
    action.keys.push(4194332);
    let text = action_text(&action);
    assert!(text.contains(save), "{text}");
    assert!(text.contains("\"physical_keycode\":4194332"), "{text}");
}

#[test]
fn autoloads_get_godot_names_and_refuse_clashes() {
    assert_eq!(autoload_default_name("res://game_state.gd"), "GameState");
    let dir = std::env::temp_dir().join(format!("kiln-autoload-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("player.gd"), "class_name Player\nextends Node\n").unwrap();
    let script = dir.join("player.gd");
    assert!(autoload_name_problem("Game State", &script, &[], &dir).is_some());
    assert!(autoload_name_problem("Music", &script, &["Music".into()], &dir).is_some());
    assert!(autoload_name_problem("Player", &script, &[], &dir).is_some());
    assert!(autoload_name_problem("GameState", &script, &[], &dir).is_none());
    // An Ember script loads under its own class name, but not under that of another script.
    let game = dir.join("game.ember");
    std::fs::write(&game, "class Game : Node {\n}\n").unwrap();
    assert!(autoload_name_problem("Game", &game, &[], &dir).is_none());
    assert!(autoload_name_problem("Game", &script, &[], &dir).is_some());
    assert!(autoload_name_problem("Player", &game, &[], &dir).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edit_keeps_what_another_page_added() {
    let dir = tempfile::tempdir().unwrap();
    let file = crate::project::godot::settings_file(dir.path());
    std::fs::write(&file, "config_version=5\n\n[autoload]\n\nMusic=\"*res://music.gd\"\n").unwrap();
    let mut pages = ProjSet::default();
    pages.refresh(dir.path());
    std::fs::write(&file, "config_version=5\n\n[autoload]\n\nMusic=\"*res://music.gd\"\nKilnSave=\"*res://save.gd\"\n").unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
    pages.refresh(dir.path());
    let mut list = pages.autoloads.clone();
    list.push(("Game".into(), "res://game.gd".into(), true));
    pages.edit(dir.path(), |t| write_autoloads3(t, &list));
    let names: Vec<String> = pages.autoloads.iter().map(|a| a.0.clone()).collect();
    assert_eq!(names, ["Music", "KilnSave", "Game"]);
}

#[test]
fn a_changed_setting_and_a_typed_layer_name_survive_a_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let file = crate::project::godot::settings_file(dir.path());
    std::fs::write(&file, "config_version=5\n\n[application]\n\nconfig/name=\"Old\"\n").unwrap();
    let mut pages = ProjSet::default();
    pages.refresh(dir.path());
    pages.g.load(dir.path());
    pages.layers[0] = "Walls".into();
    pages.g.set_val(dir.path(), "application/config/name", "\"New\"");
    pages.refresh(dir.path());
    assert!(pages.g.loaded, "a page's own change does not read the page again");
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
    pages.refresh(dir.path());
    assert!(!pages.g.loaded, "a change from elsewhere does");
    assert_eq!(pages.layers[0], "Walls");
    let names = pages.layers.clone();
    pages.edit(dir.path(), |t| write_layers(t, "2d_physics", &names));
    assert_eq!(read_layers(&std::fs::read_to_string(&file).unwrap(), "2d_physics")[0], "Walls");
}
