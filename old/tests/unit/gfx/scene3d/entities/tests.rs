use super::*;
#[test]
#[ignore = "needs KILN_LEVEL_OUT"]
fn level_extras_bundle() {
    let Ok(out) = std::env::var("KILN_LEVEL_OUT") else { return };
    let mut s = BuildScene::default();
    s.name = "extras".into();
    let mut sh = Shared::default();
    let mut sel = Sel::default();
    let t = sh.add_texture("bricks", 4, 4, vec![200; 64]);
    let m = s.new_material("bricks", Some(t));
    let floor = s.add_mesh_object("Floor", emesh::make_box(20.0, 0.5, 20.0));
    {
        let o = s.obj_mut(floor).unwrap();
        o.collision = Collision::Trimesh;
        for f in o.mesh_mut().faces.iter_mut() {
            f.m = Some(m);
            f.tx.world = true;
        }
    }
    let at = |x: f32, z: f32| ops::Place { x, y: 0.25, z, rot_y: 0.0, snap: false };
    for (c, x) in [
        ("Trigger", -4.0),
        ("Door", 0.0),
        ("Button", 2.0),
        ("Pickup", 4.0),
        ("Checkpoint", 6.0),
        ("KillZone", -6.0),
        ("Teleport", -8.0),
        ("TeleportTarget", 8.0),
        ("Relay", 9.0),
        ("Platform", -2.0),
        ("Ladder", 3.0),
        ("EnemySpawn", 5.0),
        ("Sound", 7.0),
    ] {
        add(&mut s, &mut sel, &mut sh, c, &at(x, 0.0)).unwrap();
    }
    let byname = |s: &BuildScene, n: &str| s.objects.iter().find(|o| o.name == n).unwrap().id;
    let tr = byname(&s, "Trigger");
    s.obj_mut(tr).unwrap().props.insert("target".into(), "Door, Relay".into());
    let tp = byname(&s, "Teleport");
    s.obj_mut(tp).unwrap().props.insert("target".into(), "TeleportTarget".into());
    let sp = s.add_object("PlayerSpawn", ObjKind::Spawn);
    s.obj_mut(sp).unwrap().pos = [0.0, 0.3, 5.0];
    let d = s.add_mesh_object("Decal", {
        let mut q = emesh::make_plane(1.0, 1.0, 1, 1);
        for f in q.faces.iter_mut() {
            f.m = Some(m);
        }
        q
    });
    s.obj_mut(d).unwrap().props.insert("decal".into(), "1".into());
    s.nav = Some(super::super::terrain::NavOpts::default());
    s.bake_gi = true;
    let files = glb::godot_bundle(&s, &sh, "res://lvl").unwrap();
    let dir = std::path::Path::new(&out).join("lvl");
    std::fs::create_dir_all(&dir).unwrap();
    glb::write_files(&dir, &files).unwrap();
    let tscn = String::from_utf8(files.iter().find(|f| f.0 == "extras.tscn").unwrap().1.clone()).unwrap();
    println!("{tscn}");
    assert!(
        tscn.contains("KilnEntities")
            && tscn.contains("type=\"Decal\"")
            && tscn.contains("NavigationRegion3D")
            && tscn.contains("LightmapGI")
    );
}

#[test]
fn entities_export_as_package_nodes() {
    let mut s = BuildScene::default();
    let mut sh = Shared::default();
    let mut sel = Sel::default();
    let at = |x: f32| ops::Place { x, y: 0.25, z: 0.0, rot_y: 0.0, snap: false };
    for (c, x) in [("Trigger", -4.0), ("Door", 0.0), ("Relay", 2.0), ("Teleport", 4.0), ("TeleportTarget", 6.0), ("EnemySpawn", 8.0)] {
        add(&mut s, &mut sel, &mut sh, c, &at(x)).unwrap();
    }
    let id = |s: &BuildScene, n: &str| s.objects.iter().find(|o| o.name == n).unwrap().id;
    let tr = id(&s, "Trigger");
    s.obj_mut(tr).unwrap().props.insert("target".into(), "Door, Relay, Nobody".into());
    let tp = id(&s, "Teleport");
    s.obj_mut(tp).unwrap().props.insert("target".into(), "TeleportTarget".into());
    let (ext, nodes, _) = godot(&s, "res://levels", "ke");
    assert!(ext.iter().any(|e| e.contains("res://addons/kiln_entities/kiln_entities.gd")));
    assert!(ext.iter().any(|e| e.contains("kiln_door.gd")) && ext.iter().any(|e| e.contains("kiln_trigger.gd")));
    assert_eq!(ext.iter().filter(|e| e.contains("kiln_entities.gd")).count(), 1, "one ext_resource per script");
    assert!(nodes.contains("[node name=\"KilnEntities\" type=\"Node3D\" parent=\".\"]"));
    assert!(nodes.contains("[node name=\"Trigger\" type=\"Area3D\" parent=\"KilnEntities\"]"));
    assert!(
        nodes.contains("targets = Array[NodePath]([NodePath(\"../Door\"), NodePath(\"../Relay\")])"),
        "unknown target names are dropped:\n{nodes}"
    );
    assert!(nodes.contains("target = NodePath(\"../TeleportTarget\")"));
    assert!(nodes.contains("model = NodePath(\"../../Level/"), "a door moves its model in the level");
    assert!(nodes.contains("count = 1\n") && !nodes.contains("data = "));
    let files = package_files("");
    assert!(files.iter().any(|f| f.0 == "addons/kiln_entities/kiln_door.gd"));
    assert!(files.iter().any(|f| f.0 == "addons/kiln_entities/kiln_plugin.json"));
}

#[test]
fn a_link_follows_its_target_when_it_is_renamed() {
    let (mut s, mut sel, mut sh) = (BuildScene::default(), Sel::default(), Shared::default());
    let at = ops::Place { x: 0.0, y: 0.0, z: 0.0, rot_y: 0.0, snap: false };
    let trigger = add(&mut s, &mut sel, &mut sh, "Trigger", &at).unwrap();
    let door = add(&mut s, &mut sel, &mut sh, "Door", &at).unwrap();
    s.obj_mut(trigger).unwrap().props.insert("target".into(), "Door, Relay".into());
    assert_eq!(rename(&mut s, door, "Gate"), "Gate");
    assert_eq!(targets(s.obj(trigger).unwrap()), ["Gate", "Relay"]);
    assert_eq!(s.obj(door).unwrap().name, "Gate");
}

#[test]
fn sounds_with_the_same_name_do_not_replace_each_other() {
    let mut used = HashMap::new();
    let mut place = |p: &str| sound_path(std::path::Path::new(p), &mut used);
    assert_eq!(place("a/hit.wav"), ("sounds/hit.wav".into(), true));
    assert_eq!(place("b/hit.wav"), ("sounds/hit_2.wav".into(), true));
    assert_eq!(place("a/hit.wav"), ("sounds/hit.wav".into(), false));
}
