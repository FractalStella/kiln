#[test]
fn an_input_action_missing_from_the_input_map_is_warned_about() {
    let actions = vec!["jump".to_string(), "move_left".to_string(), "move_right".to_string()];
    let text = "func _process(_d):\n\tif Input.is_action_just_pressed(\"jump\"):\n\t\tpass\n\tvar x := Input.get_axis(\"move_left\", \"move_rigth\")\n\tif Input.is_action_pressed(\"ui_accept\") or event.is_action(&\"dash\"):\n\t\tpass\n\t# Input.is_action_pressed(\"ignored\")\n\tvar j := Input.get_joy_axis(0, 1)\n";
    let found = super::unknown_action_diags(text, &actions);
    let names: Vec<String> = found.iter().map(|d| d.msg.split('"').nth(1).unwrap_or("").to_string()).collect();
    assert_eq!(names, vec!["move_rigth".to_string(), "dash".to_string()], "{found:?}");
    assert_eq!(found[0].line, 3);
    assert_eq!(&text.lines().nth(3).unwrap()[found[0].col as usize..found[0].end as usize], "move_rigth");
    assert!(found.iter().all(|d| d.warn));
}

#[test]
fn a_res_path_that_is_not_in_the_project_is_warned_about() {
    let dir = std::env::temp_dir().join(format!("kiln-missing-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("levels")).unwrap();
    std::fs::write(dir.join("levels/one.tscn"), "").unwrap();
    let text = "func next():\n\tget_tree().change_scene_to_file(\"res://levels/one.tscn\")\n\tget_tree().change_scene_to_file(\"res://levels/two.tscn\")\n\tvar l = load(\"res://levels/level_%d.tscn\" % n)\n\tvar k = load(\"res://levels/\" + name)\n\t# load(\"res://gone.png\")\n";
    let found = super::missing_file_diags(&dir, text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].line, 2);
    assert!(found[0].msg.starts_with("res://levels/two.tscn"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_group_nobody_uses_is_warned_about_but_known_groups_are_not() {
    let dir = std::env::temp_dir().join(format!("kiln-groups-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(dir.join("game.kgame"), "config_version=5\n").unwrap();
    std::fs::write(
        dir.join("main.tscn"),
        "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node\"]\n\n[node name=\"E\" type=\"Node\" parent=\".\" groups=[\"enemies\"]]\n",
    )
    .unwrap();
    std::fs::write(dir.join("scripts/boss.gd"), "func _ready():\n\tadd_to_group(\"bosses\")\n").unwrap();
    let text = "func f():\n\tget_tree().get_nodes_in_group(\"enemies\")\n\tget_tree().get_nodes_in_group(\"bosses\")\n\tget_tree().get_nodes_in_group(\"enemys\")\n\tis_in_group(name)\n";
    let found = super::unknown_group_diags(&dir, text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].line, 3);
    assert_eq!(&text.lines().nth(3).unwrap()[found[0].col as usize..found[0].end as usize], "enemys");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_animation_no_scene_has_is_warned_about_but_known_ones_are_not() {
    let dir = std::env::temp_dir().join(format!("kiln-anims-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("game.kgame"), "config_version=5\n").unwrap();
    std::fs::write(
        dir.join("main.tscn"),
        "[gd_scene format=3]\n\n[sub_resource type=\"Animation\" id=\"Animation_a\"]\n\n[sub_resource type=\"AnimationLibrary\" id=\"AnimationLibrary_b\"]\n_data = {\n&\"RESET\": SubResource(\"Animation_a\"),\n&\"walk\": SubResource(\"Animation_a\"),\n&\"old\": SubResource(\"33\")\n}\n\n[sub_resource type=\"SpriteFrames\" id=\"SpriteFrames_c\"]\nanimations = [{\n\"frames\": [],\n\"loop\": true,\n\"name\": &\"idle\",\n\"speed\": 5.0\n}]\n\n[node name=\"Main\" type=\"Node\"]\n",
    )
    .unwrap();
    let text = "func f():\n\t$AnimationPlayer.play(\"walk\")\n\t$AnimationPlayer.play(\"old\")\n\t$Sprite.play(\"idle\")\n\t$AnimationPlayer.play(\"wlak\")\n\t$AnimationPlayer.play(name)\n";
    let found = super::unknown_animation_diags(&dir, text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(&text.lines().nth(found[0].line as usize).unwrap()[found[0].col as usize..found[0].end as usize], "wlak");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_animation_in_a_binary_file_is_known() {
    let dir = std::env::temp_dir().join(format!("kiln-anims-binary-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let warned = || super::unknown_animation_diags(&dir, "func f():\n\t$AnimationPlayer.play(\"moves/run\")\n").len();
    let json = br#"{"animations":[{"name":"run"}]}"#;
    let glb = [&b"glTF\x02\0\0\0\0\0\0\0"[..], &(json.len() as u32).to_le_bytes(), b"JSON", json].concat();
    for (file, bytes, wanted) in [
        ("moves.res", b"RSRC\0\0run\0".to_vec(), 0),
        ("moves.res", b"RSRC\0\0walk\0".to_vec(), 1),
        ("moves.res", b"RSCC\0\0packed".to_vec(), 0),
        ("hero.glb", glb.clone(), 0),
        ("hero.glb", String::from_utf8_lossy(&glb).replace("run", "hop").into_bytes(), 1),
    ] {
        std::fs::write(dir.join(file), &bytes).unwrap();
        assert_eq!(warned(), wanted, "{file} {:?}", String::from_utf8_lossy(&bytes));
        std::fs::remove_file(dir.join(file)).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn emit_signal_with_the_wrong_number_of_values_is_warned_about() {
    let text = "signal hit(damage, who)\nsignal died()\nfunc f():\n\temit_signal(\"hit\", 3, self)\n\temit_signal(\"hit\", 3)\n\temit_signal(\"died\")\n\temit_signal(\"died\", 1)\n\temit_signal(\"other\", 1)\n";
    let found = super::signal_argument_diags(text);
    let lines: Vec<u32> = found.iter().map(|d| d.line).collect();
    assert_eq!(lines, vec![4, 6], "{found:?}");
    assert!(super::signal_argument_diags("signal open\nfunc f():\n\temit_signal(\"open\", 1)\n").is_empty());
}
