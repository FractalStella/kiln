use super::*;
use serde_json::json;

#[test]
fn a_property_edit_names_the_node_then_sets_it() {
    let mut id: i64 = 0;
    let out = messages("set", &json!(["A/B", [], "position", "Vector2(3, 4)"]), &mut id);
    assert_eq!(out.len(), 2);
    assert_eq!(out[1].1[2], Var::Nums(5, vec![3.0, 4.0]));
    assert!(messages("set", &json!(["A", [], "transform", "Transform2D(1, 0, 0, 1, 0, 0)"]), &mut id).len() == 1);
}

#[test]
fn a_moved_node_takes_its_new_parent_place_and_name() {
    let out = messages("reparent", &json!(["A/B", ".", 2, "C"]), &mut 0);
    let said = |text: &str| Var::Str(text.into());
    assert_eq!(out, vec![("scene:live_reparent_node", vec![said("A/B"), said("."), said("C"), Var::Int(2)])]);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_live_edits_reach_a_running_game() {
    let engine: PathBuf = PathBuf::from(std::env::var("KILN_GODOT").expect("KILN_GODOT"));
    let folder: PathBuf = std::env::temp_dir().join(format!("kiln-live-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("game.kgame"), "config_version=5\n\n[application]\n\nrun/main_scene=\"res://main.tscn\"\n").unwrap();
    std::fs::write(folder.join("main.tscn"), "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://watch.gd\" id=\"1\"]\n[ext_resource type=\"GradientTexture1D\" path=\"res://ramp.tres\" id=\"2\"]\n\n[sub_resource type=\"CanvasItemMaterial\" id=\"3\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Box\" type=\"Node2D\" parent=\".\"]\n\n[node name=\"Glow\" type=\"Sprite2D\" parent=\".\"]\nmaterial = SubResource(\"3\")\ntexture = ExtResource(\"2\")\n").unwrap();
    std::fs::write(folder.join("ramp.tres"), "[gd_resource type=\"GradientTexture1D\" format=3]\n\n[resource]\nwidth = 16\n").unwrap();
    std::fs::write(folder.join("watch.gd"), "extends Node2D\n\nvar frames := 0\n\nfunc _process(_d):\n\tframes += 1\n\tif frames == 420:\n\t\tvar names := []\n\t\tfor c in get_children():\n\t\t\tnames.append(str(c.name))\n\t\tvar f := FileAccess.open(\"res://seen.txt\", FileAccess.WRITE)\n\t\tf.store_string(str(get_node(\"Box\").position) + \" \" + str(names) + \" light=\" + str(get_node(\"Glow\").material.light_mode) + \" width=\" + str(get_node(\"Glow\").texture.width))\n\t\tf.close()\n\t\tget_tree().quit()\n").unwrap();
    let server = dbg::Dbg::listen(None).expect("listen");
    let mut game = crate::quiet_command::quiet_command(engine)
        .arg("--headless")
        .arg("--path")
        .arg(&folder)
        .args(["--max-fps", "60", "--remote-debug", &format!("tcp://127.0.0.1:{}", server.port)])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while !server.is_connected() && started.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::thread::sleep(std::time::Duration::from_millis(2500));
    let mut id: i64 = 0;
    server.send("scene:live_set_root", vec![Var::Str("/root".into()), Var::Str("res://main.tscn".into())]);
    for (method, args) in [
        ("set", json!(["Box", [], "position", "Vector2(7, 9)"])),
        ("add", json!([".", "Node2D", "Added"])),
        ("dup", json!(["Box", "Box2", 1])),
        ("set", json!(["Glow", ["material"], "light_mode", "2"])),
        ("set", json!(["@res:res://ramp.tres", [], "width", "40"])),
    ] {
        for (name, data) in messages(method, &args, &mut id) {
            server.send(name, data);
        }
    }
    while game.try_wait().ok().flatten().is_none() {
        while let Ok(m) = server.rx.try_recv() {
            if m.name == "error" || m.name == "output" {
                eprintln!("GAME {} {}", m.name, m.data.iter().map(|d| d.show()).collect::<Vec<_>>().join(" "));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let seen: String = std::fs::read_to_string(folder.join("seen.txt")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(seen.contains("(7.0, 9.0)") && seen.contains("Added"), "{seen}");
    assert!(seen.contains("Box2") && seen.contains("light=2") && seen.contains("width=40"), "{seen}");
}

#[test]
fn duplicates_and_inner_edits_reach_the_running_game() {
    let mut id = 0;
    let names = |list: Vec<(&'static str, Vec<Var>)>| list.into_iter().map(|m| m.0).collect::<Vec<_>>();
    assert_eq!(names(messages("dup", &json!(["Box", "Box3", 1]), &mut id)), vec!["scene:live_duplicate_node", "scene:live_reparent_node"]);
    let placed = messages("dup", &json!(["Holder/Box", "Box3", 1]), &mut id);
    let moved = ["Holder/Box3", "Holder", "Box3"].map(|t| Var::Str(t.into())).into_iter().chain([Var::Int(1)]).collect();
    assert_eq!(placed[1], ("scene:live_reparent_node", moved));
    assert_eq!(
        names(messages("set", &json!(["Box", ["material"], "albedo_color", "Color(1, 0, 0, 1)"]), &mut id)),
        vec!["scene:live_node_path", "scene:live_node_call"]
    );
    assert_eq!(
        names(messages("set", &json!(["@res:res://a.tres", [], "radius", "3"]), &mut id)),
        vec!["scene:live_res_path", "scene:live_res_prop"]
    );
}

#[test]
fn a_new_node_gets_the_name_it_has_in_forge() {
    let said = |list: [&str; 3]| list.map(|text| Var::Str(text.into())).to_vec();
    assert_eq!(
        messages("add", &json!(["Hall", "Node2D", "Door2"]), &mut 0),
        [("scene:live_create_node", said(["Hall", "Node2D", "Door2"]))]
    );
    assert_eq!(
        messages("instance", &json!([".", "res://door.tscn", "Door3"]), &mut 0),
        [("scene:live_instantiate_node", said([".", "res://door.tscn", "Door3"]))]
    );
}
