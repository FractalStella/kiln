use super::*;
const PLAYER: &str = "[gd_scene load_steps=5 format=3 uid=\"uid://abc\"]\n\n[ext_resource type=\"Script\" uid=\"uid://s1\" path=\"res://player/controller.gd\" id=\"1_a\"]\n[ext_resource type=\"PackedScene\" path=\"res://models/hero.glb\" id=\"2_b\"]\n[ext_resource type=\"Texture2D\" path=\"res://art/hat.png\" id=\"3_c\"]\n\n[sub_resource type=\"CapsuleShape3D\" id=\"CapsuleShape3D_1\"]\nradius = 0.4\n\n[node name=\"Player\" type=\"CharacterBody3D\"]\nscript = ExtResource(\"1_a\")\n\n[node name=\"Collision\" type=\"CollisionShape3D\" parent=\".\"]\nshape = SubResource(\"CapsuleShape3D_1\")\n\n[node name=\"Model\" parent=\".\" instance=ExtResource(\"2_b\")]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0.5, 0)\n\n[node name=\"Camera\" type=\"Camera3D\" parent=\".\"]\n\n[node name=\"Hat\" type=\"Sprite3D\" parent=\"Model\"]\ntexture = ExtResource(\"3_c\")\n\n[connection signal=\"ready\" from=\"Model\" to=\".\" method=\"_on_model_ready\"]\n";
fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-parts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn game(name: &str) -> PathBuf {
    let d = tmp(name);
    for dir in ["scenes", "player", "models", "art"] {
        std::fs::create_dir_all(d.join(dir)).unwrap();
    }
    std::fs::write(d.join("project.godot"), "config_version=5\n[application]\nconfig/name=\"Game\"\n").unwrap();
    std::fs::write(d.join("scenes/player.tscn"), PLAYER).unwrap();
    std::fs::write(d.join("player/controller.gd"), "extends CharacterBody3D\nconst Cfg = preload(\"res://player/config.gd\")\n@onready var model = $Model\nfunc _physics_process(_d):\n\tmove_and_slide()\n").unwrap();
    std::fs::write(d.join("player/config.gd"), "extends RefCounted\nconst SPEED = 5.0\n").unwrap();
    std::fs::write(d.join("models/hero.glb"), b"glb-bytes").unwrap();
    std::fs::write(d.join("art/hat.png"), b"png-bytes").unwrap();
    d
}
fn spec(excluded: &[&str]) -> SaveSpec {
    SaveSpec {
        name: "Character controller".into(),
        description: "Walks".into(),
        scene: Some("res://scenes/player.tscn".into()),
        excluded_nodes: excluded.iter().map(|s| s.to_string()).collect(),
        placeholders: true,
        project_name: "Game".into(),
        ..Default::default()
    }
}

#[test]
fn scene_text_round_trips_and_lists_nodes_with_paths() {
    let doc = parse_tscn(PLAYER);
    assert_eq!(to_text(&parse_tscn(&to_text(&doc))), to_text(&doc));
    let n = nodes(&doc);
    assert_eq!(n.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), vec![".", "Collision", "Model", "Camera", "Model/Hat"]);
    assert_eq!(n[0].script.as_deref(), Some("res://player/controller.gd"));
    assert_eq!(n[2].instance.as_deref(), Some("res://models/hero.glb"));
    assert!(n[2].visual && n[4].visual && !n[1].visual);
    assert_eq!(n[4].depth, 2);
}
#[test]
fn excluding_a_branch_leaves_a_placeholder_and_cleans_up() {
    let mut doc = parse_tscn(PLAYER);
    strip_nodes(&mut doc, &["Model".to_string()].into_iter().collect(), true);
    let t = to_text(&doc);
    assert!(
        t.contains("[node name=\"Model\" type=\"Node3D\" parent=\".\"]")
            && t.contains("transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0.5, 0)"),
        "{t}"
    );
    assert!(!t.contains("Hat") && !t.contains("hero.glb") && !t.contains("hat.png") && !t.contains("[connection"), "{t}");
    assert!(t.contains("controller.gd") && t.contains("CapsuleShape3D") && t.contains("load_steps=3"), "{t}");
}
#[test]
fn excluding_without_placeholders_removes_the_node() {
    let mut doc = parse_tscn(PLAYER);
    strip_nodes(&mut doc, &["Model".to_string()].into_iter().collect(), false);
    assert!(!to_text(&doc).contains("name=\"Model\"") && nodes(&doc).len() == 3);
}
#[test]
fn the_root_cannot_be_excluded() {
    let mut doc = parse_tscn(PLAYER);
    strip_nodes(&mut doc, &[".".to_string()].into_iter().collect(), false);
    assert_eq!(nodes(&doc).len(), 5);
}
#[test]
fn excluding_a_file_removes_what_points_at_it() {
    let mut doc = parse_tscn(PLAYER);
    drop_resources(&mut doc, &["res://art/hat.png".to_string()].into_iter().collect());
    let t = to_text(&doc);
    assert!(!t.contains("hat.png") && !t.contains("texture =") && t.contains("name=\"Hat\""));
    let mut d2 = parse_tscn(PLAYER);
    drop_resources(&mut d2, &["res://models/hero.glb".to_string()].into_iter().collect());
    assert!(to_text(&d2).contains("name=\"Model\" type=\"Node3D\" parent=\".\""));
}
#[test]
fn dependencies_follow_scenes_and_scripts() {
    let d = game("deps");
    let (deps, _) = dependencies(&d, &["res://scenes/player.tscn".into()]);
    let r: Vec<&str> = deps.iter().map(|x| x.res.as_str()).collect();
    for need in
        ["res://scenes/player.tscn", "res://player/controller.gd", "res://player/config.gd", "res://models/hero.glb", "res://art/hat.png"]
    {
        assert!(r.contains(&need), "{need} {r:?}");
    }
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn dependencies_note_the_plugins_a_script_uses() {
    let d = game("kits");
    std::fs::write(d.join("player/config.gd"), "extends Node\nfunc go():\n\tKilnSave.set_var(\"a\", 1)\n").unwrap();
    let (_, kits) = dependencies(&d, &["res://scenes/player.tscn".into()]);
    assert!(kits.contains(&"save".to_string()), "{kits:?}");
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn warnings_name_scripts_that_use_left_out_nodes() {
    let d = game("warn");
    let doc = parse_tscn(PLAYER);
    let w = node_warnings(&d, &doc, &["Model".to_string()].into_iter().collect());
    assert_eq!(w.len(), 1);
    assert!(w[0].contains("controller.gd") && w[0].contains("Model"));
    assert!(node_warnings(&d, &doc, &["Camera".to_string()].into_iter().collect()).is_empty());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn saving_leaves_game_specific_things_out_and_adding_it_elsewhere_works() {
    let a = game("save-a");
    let store = tmp("store");
    let part = save_part(&a, &store, &spec(&["Model"])).unwrap();
    assert_eq!((part.version, part.id.as_str(), part.kind.as_str()), (1, "character-controller", "scene"));
    let rels: Vec<&str> = part.files.iter().map(|f| f.rel.as_str()).collect();
    assert!(
        rels.contains(&"scenes/player.tscn")
            && rels.contains(&"player/controller.gd")
            && rels.contains(&"player/config.gd")
            && !rels.contains(&"models/hero.glb")
            && !rels.contains(&"art/hat.png"),
        "{rels:?}"
    );
    let b = tmp("save-b");
    std::fs::write(b.join("project.godot"), "config_version=5\n").unwrap();
    let inst = install(&b, &store, "character-controller").unwrap();
    assert_eq!(inst.scene, "res://shared/character-controller/scenes/player.tscn");
    let scene = std::fs::read_to_string(b.join("shared/character-controller/scenes/player.tscn")).unwrap();
    assert!(
        scene.contains("res://shared/character-controller/player/controller.gd")
            && !scene.contains("uid=")
            && scene.contains("name=\"Model\" type=\"Node3D\" parent=\".\""),
        "{scene}"
    );
    assert!(
        std::fs::read_to_string(b.join("shared/character-controller/player/controller.gd"))
            .unwrap()
            .contains("res://shared/character-controller/player/config.gd")
    );
    assert!(install(&b, &store, "character-controller").is_err());
    assert!(registry(&b).contains_key("character-controller"));
    assert_eq!(part_of_path(&b, "res://shared/character-controller/scenes/player.tscn").unwrap().0, "character-controller");
    for d in [a, b, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn leaving_a_file_out_also_clears_what_uses_it() {
    let a = game("save-file");
    let store = tmp("store-file");
    let mut sp = spec(&[]);
    sp.excluded_files.insert("res://art/hat.png".into());
    let part = save_part(&a, &store, &sp).unwrap();
    assert!(!part.files.iter().any(|f| f.rel == "art/hat.png"));
    assert!(!std::fs::read_to_string(store.join(&part.id).join("files/scenes/player.tscn")).unwrap().contains("hat.png"));
    for d in [a, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn a_scripts_only_part_installs_with_its_neighbours() {
    let a = game("scripts");
    let store = tmp("store-scripts");
    let sp = SaveSpec {
        name: "Config".into(),
        scripts: vec!["res://player/controller.gd".into()],
        project_name: "Game".into(),
        ..Default::default()
    };
    let part = save_part(&a, &store, &sp).unwrap();
    assert_eq!(part.kind, "scripts");
    let rels: Vec<&str> = part.files.iter().map(|f| f.rel.as_str()).collect();
    assert!(
        rels.contains(&"player/controller.gd") && rels.contains(&"player/config.gd") && !rels.contains(&"scenes/player.tscn"),
        "{rels:?}"
    );
    for d in [a, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn pulling_updates_untouched_files_and_protects_changed_ones() {
    let a = game("pull-a");
    let store = tmp("store-pull");
    save_part(&a, &store, &spec(&["Model"])).unwrap();
    let b = tmp("pull-b");
    std::fs::write(b.join("project.godot"), "config_version=5\n").unwrap();
    install(&b, &store, "character-controller").unwrap();
    std::fs::write(a.join("player/config.gd"), "extends RefCounted\nconst SPEED = 9.0\n").unwrap();
    std::fs::write(a.join("player/controller.gd"), "extends CharacterBody3D\nconst Cfg = preload(\"res://player/config.gd\")\nfunc _physics_process(_d):\n\tmove_and_slide()\n\tprint(1)\n").unwrap();
    let mut sp = spec(&["Model"]);
    sp.update_of = Some("character-controller".into());
    sp.note = "Faster".into();
    let v2 = save_part(&a, &store, &sp).unwrap();
    assert_eq!(v2.version, 2);
    assert_eq!(v2.history.len(), 2);
    assert!(history_zip(&store, "character-controller", 1).is_file());
    std::fs::write(b.join("shared/character-controller/player/controller.gd"), "extends CharacterBody3D\n# my tweak\n").unwrap();
    let (plan, _) = plan_pull(&b, &store, "character-controller").unwrap();
    let status = |r: &str| plan.iter().find(|i| i.rel == r).unwrap().status;
    assert_eq!(status("player/config.gd"), PullStatus::Update);
    assert_eq!(status("player/controller.gd"), PullStatus::Conflict);
    assert_eq!(status("scenes/player.tscn"), PullStatus::Same);
    assert_eq!(apply_pull(&b, &store, "character-controller", &BTreeSet::new()).unwrap(), 1);
    assert!(std::fs::read_to_string(b.join("shared/character-controller/player/config.gd")).unwrap().contains("9.0"));
    assert!(std::fs::read_to_string(b.join("shared/character-controller/player/controller.gd")).unwrap().contains("my tweak"));
    assert_eq!(registry(&b)["character-controller"].version, 2);
    let take: BTreeSet<String> = ["player/controller.gd".to_string()].into_iter().collect();
    apply_pull(&b, &store, "character-controller", &take).unwrap();
    assert!(std::fs::read_to_string(b.join("shared/character-controller/player/controller.gd")).unwrap().contains("print(1)"));
    assert!(
        b.join("shared/character-controller/player/controller.gd.mine").is_file()
            || b.join("shared/character-controller/player/controller.mine").is_file()
    );
    for d in [a, b, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn improving_the_copy_in_a_game_updates_the_saved_part_and_keeps_placeholders_empty() {
    let a = game("push-a");
    let store = tmp("store-push");
    save_part(&a, &store, &spec(&["Model"])).unwrap();
    let b = tmp("push-b");
    std::fs::write(b.join("project.godot"), "config_version=5\n").unwrap();
    std::fs::create_dir_all(b.join("models")).unwrap();
    install(&b, &store, "character-controller").unwrap();
    assert!(plan_push(&b, &store, "character-controller").unwrap().is_empty());
    let scene_path = b.join("shared/character-controller/scenes/player.tscn");
    let filled = std::fs::read_to_string(&scene_path).unwrap() + "\n[node name=\"Mesh\" type=\"MeshInstance3D\" parent=\"Model\"]\n";
    std::fs::write(&scene_path, filled).unwrap();
    std::fs::write(b.join("shared/character-controller/player/config.gd"), "extends RefCounted\nconst SPEED = 7.5\n").unwrap();
    std::fs::write(b.join("shared/character-controller/player/jump.gd"), "extends Node\n").unwrap();
    let plan = plan_push(&b, &store, "character-controller").unwrap();
    let kind = |r: &str| plan.iter().find(|i| i.rel == r).map(|i| i.change);
    assert_eq!(kind("player/config.gd"), Some("changed"));
    assert_eq!(kind("player/jump.gd"), Some("new"));
    assert_eq!(kind("scenes/player.tscn"), None, "{plan:?}");
    let skip: BTreeSet<String> = BTreeSet::new();
    let p = push(&b, &store, "character-controller", &skip, "Better speed", "Game B").unwrap();
    assert_eq!(p.version, 2);
    assert!(p.files.iter().any(|f| f.rel == "player/jump.gd"));
    assert_eq!(p.history.last().unwrap().project, "Game B");
    let stored_scene = std::fs::read_to_string(store.join("character-controller/files/scenes/player.tscn")).unwrap();
    assert!(
        !stored_scene.contains("Mesh") && stored_scene.contains("res://player/controller.gd") && !stored_scene.contains("res://shared/"),
        "{stored_scene}"
    );
    assert!(std::fs::read_to_string(store.join("character-controller/files/player/config.gd")).unwrap().contains("7.5"));
    assert!(plan_push(&b, &store, "character-controller").unwrap().is_empty());
    let (plan_a, _) = {
        let c = tmp("push-c");
        std::fs::write(c.join("project.godot"), "config_version=5\n").unwrap();
        let _ = install(&c, &store, "character-controller").unwrap();
        let r = plan_pull(&c, &store, "character-controller").unwrap();
        let _ = std::fs::remove_dir_all(&c);
        r
    };
    assert!(plan_a.iter().all(|i| i.status == PullStatus::Same));
    for d in [a, b, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn real_scenes_parse_round_trip_and_survive_stripping() {
    for text in [
        include_str!("../../../../../../../tools/parity/3d/main.tscn"),
        include_str!("../../../../../../dogfood/keeper_main.tscn"),
        include_str!("../../../../../../../src/modules/story/tabs/dialogue/addon/example__dialogue_box.tscn"),
    ] {
        let doc = parse_tscn(text);
        let n = nodes(&doc);
        assert_eq!(n.len(), text.lines().filter(|l| l.starts_with("[node ")).count());
        assert_eq!(to_text(&parse_tscn(&to_text(&doc))), to_text(&doc));
        if let Some(victim) = n.iter().find(|x| x.depth == 1) {
            let mut d2 = doc.clone();
            strip_nodes(&mut d2, &[victim.path.clone()].into_iter().collect(), true);
            let again = nodes(&parse_tscn(&to_text(&d2)));
            assert!(again.len() <= n.len() && again.iter().any(|x| x.path == victim.path), "{}", victim.path);
        }
    }
}
#[test]
fn a_scene_changed_in_both_games_is_combined_when_pulling() {
    let a = game("merge-a");
    let store = tmp("store-merge");
    save_part(&a, &store, &spec(&["Model"])).unwrap();
    let b = tmp("merge-b");
    std::fs::write(b.join("project.godot"), "config_version=5\n").unwrap();
    install(&b, &store, "character-controller").unwrap();
    let bscene = b.join("shared/character-controller/scenes/player.tscn");
    std::fs::write(
        &bscene,
        std::fs::read_to_string(&bscene).unwrap() + "\n[node name=\"Mesh\" type=\"MeshInstance3D\" parent=\"Model\"]\nvisible = true\n",
    )
    .unwrap();
    std::fs::write(
        a.join("scenes/player.tscn"),
        std::fs::read_to_string(a.join("scenes/player.tscn")).unwrap()
            + "\n[node name=\"Crouch\" type=\"Node\" parent=\".\"]\nspeed = 2.0\n",
    )
    .unwrap();
    std::fs::write(a.join("player/config.gd"), "extends RefCounted\nconst SPEED = 6.0\n").unwrap();
    let mut sp = spec(&["Model"]);
    sp.update_of = Some("character-controller".into());
    save_part(&a, &store, &sp).unwrap();
    let (plan, _) = plan_pull(&b, &store, "character-controller").unwrap();
    let it = plan.iter().find(|i| i.rel == "scenes/player.tscn").unwrap();
    assert_eq!(it.status, PullStatus::Merge, "{plan:?}");
    assert!(it.note.contains("added"), "{}", it.note);
    apply_pull(&b, &store, "character-controller", &BTreeSet::new()).unwrap();
    let merged = std::fs::read_to_string(&bscene).unwrap();
    assert!(
        merged.contains("name=\"Mesh\"")
            && merged.contains("name=\"Crouch\"")
            && merged.contains("res://shared/character-controller/player/controller.gd"),
        "{merged}"
    );
    assert!(bscene.with_extension("tscn.mine").is_file());
    assert_eq!(registry(&b)["character-controller"].version, 2);
    let (after, _) = plan_pull(&b, &store, "character-controller").unwrap();
    assert!(after.iter().all(|i| i.status != PullStatus::Conflict && i.status != PullStatus::Merge), "{after:?}");
    for d in [a, b, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn a_script_edited_in_both_games_is_combined_line_by_line() {
    let a = game("smerge-a");
    let store = tmp("store-smerge");
    std::fs::write(a.join("player/config.gd"), "extends RefCounted\nconst SPEED = 5.0\nconst JUMP = 3.0\nconst GRAVITY = 9.0\n").unwrap();
    save_part(&a, &store, &spec(&[])).unwrap();
    let b = tmp("smerge-b");
    std::fs::write(b.join("project.godot"), "config_version=5\n").unwrap();
    install(&b, &store, "character-controller").unwrap();
    std::fs::write(
        b.join("shared/character-controller/player/config.gd"),
        "extends RefCounted\nconst SPEED = 5.0\nconst JUMP = 3.0\nconst GRAVITY = 12.0\n",
    )
    .unwrap();
    std::fs::write(a.join("player/config.gd"), "extends RefCounted\nconst SPEED = 7.0\nconst JUMP = 3.0\nconst GRAVITY = 9.0\n").unwrap();
    let mut sp = spec(&[]);
    sp.update_of = Some("character-controller".into());
    save_part(&a, &store, &sp).unwrap();
    let (plan, _) = plan_pull(&b, &store, "character-controller").unwrap();
    assert_eq!(plan.iter().find(|i| i.rel == "player/config.gd").unwrap().status, PullStatus::Merge);
    apply_pull(&b, &store, "character-controller", &BTreeSet::new()).unwrap();
    let m = std::fs::read_to_string(b.join("shared/character-controller/player/config.gd")).unwrap();
    assert!(m.contains("SPEED = 7.0") && m.contains("GRAVITY = 12.0"), "{m}");
    let take: BTreeSet<String> = BTreeSet::new();
    let _ = take;
    for d in [a, b, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn the_base_comes_from_the_history_when_the_library_moved_on_two_versions() {
    let a = game("hist-a");
    let store = tmp("store-hist");
    save_part(&a, &store, &spec(&[])).unwrap();
    let b = tmp("hist-b");
    std::fs::write(b.join("project.godot"), "config_version=5\n").unwrap();
    install(&b, &store, "character-controller").unwrap();
    for v in [6.0, 7.0] {
        std::fs::write(a.join("player/config.gd"), format!("extends RefCounted\nconst SPEED = {v}\n")).unwrap();
        let mut sp = spec(&[]);
        sp.update_of = Some("character-controller".into());
        save_part(&a, &store, &sp).unwrap();
    }
    std::fs::write(b.join("shared/character-controller/player/config.gd"), "extends RefCounted\nconst SPEED = 4.0\n").unwrap();
    let (plan, part) = plan_pull(&b, &store, "character-controller").unwrap();
    assert_eq!(part.version, 3);
    assert_eq!(plan.iter().find(|i| i.rel == "player/config.gd").unwrap().status, PullStatus::Conflict);
    std::fs::write(b.join("shared/character-controller/player/config.gd"), "# mine\nextends RefCounted\nconst SPEED = 5.0\n").unwrap();
    let (plan2, _) = plan_pull(&b, &store, "character-controller").unwrap();
    assert_eq!(plan2.iter().find(|i| i.rel == "player/config.gd").unwrap().status, PullStatus::Merge);
    apply_pull(&b, &store, "character-controller", &BTreeSet::new()).unwrap();
    let m = std::fs::read_to_string(b.join("shared/character-controller/player/config.gd")).unwrap();
    assert!(m.starts_with("# mine") && m.contains("SPEED = 7"), "{m}");
    for d in [a, b, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn sending_improvements_back_is_refused_while_the_library_is_newer() {
    let a = game("block-a");
    let store = tmp("store-block");
    save_part(&a, &store, &spec(&[])).unwrap();
    let b = tmp("block-b");
    std::fs::write(b.join("project.godot"), "config_version=5\n").unwrap();
    install(&b, &store, "character-controller").unwrap();
    let mut sp = spec(&[]);
    sp.update_of = Some("character-controller".into());
    save_part(&a, &store, &sp).unwrap();
    assert!(format!("{:#}", plan_push(&b, &store, "character-controller").unwrap_err()).contains("newer version"));
    assert!(push(&b, &store, "character-controller", &BTreeSet::new(), "", "B").is_err());
    apply_pull(&b, &store, "character-controller", &BTreeSet::new()).unwrap();
    assert!(plan_push(&b, &store, "character-controller").is_ok());
    for d in [a, b, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn parts_list_in_name_order_and_can_be_deleted() {
    let a = game("list");
    let store = tmp("store-list");
    save_part(&a, &store, &spec(&[])).unwrap();
    let mut s2 = spec(&[]);
    s2.name = "Alpha".into();
    save_part(&a, &store, &s2).unwrap();
    assert_eq!(list(&store).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["Alpha", "Character controller"]);
    let mut s3 = spec(&[]);
    s3.name = "Alpha".into();
    assert_eq!(save_part(&a, &store, &s3).unwrap().id, "alpha-2");
    delete_part(&store, "alpha").unwrap();
    assert_eq!(list(&store).len(), 2);
    assert!(delete_part(&store, "../x").is_err());
    for d in [a, store] {
        let _ = std::fs::remove_dir_all(&d);
    }
}
#[test]
fn path_rewriting_respects_name_boundaries() {
    let map =
        vec![("res://a.gd".to_string(), "res://p/a.gd".to_string()), ("res://a.gdshader".to_string(), "res://p/a.gdshader".to_string())];
    assert_eq!(
        rewrite_paths("load(\"res://a.gd\") load(\"res://a.gdshader\") res://a.gdx", &map),
        "load(\"res://p/a.gd\") load(\"res://p/a.gdshader\") res://a.gdx"
    );
}

#[test]
fn an_asset_moves_between_libraries_and_old_versions_come_back() {
    let d = std::env::temp_dir().join(format!("kiln-kasset-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (store, other) = (d.join("store"), d.join("other"));
    std::fs::create_dir_all(store.join("chest").join("files")).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(store.join("chest/files/chest.gd"), "extends Node\n# v1\n").unwrap();
    let mut part = Part {
        id: "chest".into(),
        name: "Chest".into(),
        version: 1,
        files: vec![PartFile { rel: "chest.gd".into(), kind: "script".into(), hash: String::new() }],
        ..Default::default()
    };
    write_part(&store, &part).unwrap();
    snapshot(&store, &part).unwrap();
    std::fs::write(store.join("chest/files/chest.gd"), "extends Node\n# v2\n").unwrap();
    part.version = 2;
    write_part(&store, &part).unwrap();
    assert_eq!(history_versions(&store, "chest"), vec![1]);
    let back = restore_version(&store, "chest", 1).unwrap();
    assert_eq!(back.version, 3);
    assert!(std::fs::read_to_string(store.join("chest/files/chest.gd")).unwrap().contains("v1"));
    let file = d.join("chest.kasset");
    export_kasset(&store, "chest", &file).unwrap();
    let got = import_kasset(&other, &file).unwrap();
    assert_eq!((got.id.as_str(), got.version), ("chest", 3));
    assert!(other.join("chest/files/chest.gd").is_file());
    assert!(import_kasset(&other, &file).is_err(), "the same version is not imported twice");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_header_like_line_inside_a_text_value_stays_text() {
    let text = "[gd_scene format=3]\n\n[node name=\"Talk\" type=\"Label\"]\ntext = \"Hello\n[node name=\\\"x\\\"]\n[resource]\nbye\"\n\n[node name=\"After\" type=\"Node2D\" parent=\".\"]\n";
    let doc = parse_tscn(text);
    let nodes: Vec<&Section> = doc.sections.iter().filter(|s| s.tag == "node").collect();
    assert_eq!(nodes.len(), 2, "{:?}", doc.sections.iter().map(|s| &s.tag).collect::<Vec<_>>());
    assert!(nodes[0].body.iter().any(|l| l == "[resource]"));
    assert_eq!(to_text(&doc).trim_end(), text.trim_end());
}

#[test]
fn an_unbalanced_quote_falls_back_to_line_headers() {
    let text = "[gd_scene format=3]\n\n[node name=\"A\" type=\"Node\"]\nnote = \"oops\n\n[node name=\"B\" type=\"Node\" parent=\".\"]\n";
    let doc = parse_tscn(text);
    assert_eq!(doc.sections.iter().filter(|s| s.tag == "node").count(), 2);
}
