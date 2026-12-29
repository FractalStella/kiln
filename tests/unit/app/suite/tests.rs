use super::*;
#[test]
fn table_is_consistent() {
    let mut ids: Vec<&str> = MODULES.iter().map(|m| m.id).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    let mut exts: Vec<&str> = MODULES.iter().map(|m| m.ext).filter(|e| !e.is_empty()).collect();
    let en = exts.len();
    exts.sort();
    exts.dedup();
    assert_eq!(exts.len(), en, "two modules share a file extension");
    for m in MODULES {
        assert!(group(m.group).is_some(), "{} has no group", m.id);
        assert!(m.tagline.len() <= 21, "{} tagline too long for its brick", m.id);
        assert!(!m.tabs.is_empty());
        for t in m.tabs {
            assert!(ALL_TABS.contains(t), "{t}");
        }
    }
    for t in ALL_TABS {
        assert!(MODULES.iter().any(|m| m.tabs.contains(t)), "{t} belongs to no module");
    }
    assert_eq!(tab_ids().len(), ALL_TABS.len());
    assert!(is_project(Path::new("a.KILN")));
    assert!(!is_project(Path::new("game/game.kgame")), "a game's settings file is not a Kiln file");
    assert!(is_project(Path::new("x.kfont")));
    assert!(!is_project(Path::new("a.png")));
    assert_eq!(module_for(Path::new("a.KRIG")).map(|m| m.id), Some("rig"));
    assert_eq!(module_for(Path::new("walk.kanim")).map(|m| m.id), Some("model"));
    assert_eq!(module("foley").map(|m| m.id), Some("audio"));
    assert_eq!(tab_for(Path::new("a.KANIM")), Some("model"));
    assert!(!is_project(Path::new("a.kroom")) && !is_project(Path::new("a.kpose")), "Rooms and Pose are gone");
    assert_eq!(module_for(Path::new("a.kbuild")).map(|m| m.id), Some("level"));
    assert!(hidden("audio") && !built("audio"));
    assert_eq!(module_for(Path::new("jump.ksfx")).map(|m| m.id), None, "a hidden module opens no files");
}

#[test]
fn what_the_top_bar_holds_is_a_module_that_home_does_not_list() {
    for id in ["projects", "team", "customize"] {
        assert!(is_panel(id) && built(id) && reachable(id), "{id}");
    }
    assert!(!is_panel("board") && !is_panel("paint"));
}

// The shell used two hand-written tables (drop_targets, and ink/csv for files Kiln
// is asked to open) before modules declared `opens`; every type keeps its modules.
#[test]
fn opens_covers_the_old_tables() {
    let old: &[(&[&str], &[&str])] = &[
        (&crate::imgfmt::EXTS, &["paint", "ref", "notes", "mind", "cut"]),
        (&["psd", "psb", "clip"], &["paint", "rig"]),
        (&["wav", "mp3", "ogg", "flac", "m4a"], &["audio", "cut"]),
        (&["mp4", "mov", "mkv", "webm", "avi"], &["cut"]),
        (&["md", "markdown", "txt"], &["notes", "scribe", "mind"]),
        (&["glb", "gltf", "fbx", "vrm", "obj"], &["model", "rig"]),
        (&["stl", "ply", "dae", "usd", "usda", "usdc", "usdz", "abc"], &["model"]),
        (&["ink"], &["story"]),
        (&["csv", "tsv"], &["database"]),
    ];
    for (exts, ids) in old {
        let mut want: Vec<&str> = ids.iter().copied().filter(|id| built(id)).collect();
        want.sort();
        for ext in *exts {
            let mut got: Vec<&str> = opening(ext).iter().map(|m| m.id).collect();
            got.sort();
            assert_eq!(got, want, "{ext}");
        }
    }
    assert_eq!(opening("PNG").len(), opening("png").len(), "case does not matter");
}

#[test]
fn every_group_has_its_own_colour_and_modules_take_it() {
    for (i, a) in GROUPS.iter().enumerate() {
        assert!(GROUPS[i + 1..].iter().all(|b| b.colour != a.colour && b.id != a.id), "{} shares a colour or id", a.id);
    }
    let paint = module("paint").unwrap();
    assert_eq!(colour_of("paint"), group(paint.group).map(|g| g.colour));
    assert_eq!(colour_of("paint"), colour_of("vector"), "two art modules, one colour");
    assert_ne!(colour_of("paint"), colour_of("audio"));
    assert_eq!(colour_of("no-such-module"), None);
}

#[test]
fn work_from_a_tab_that_is_gone_is_noticed() {
    let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    assert_eq!(retired_work(names(&["model/build.json", "rooms/room.json", "pose/mesh/0.json"]).iter()), ["Pose", "Rooms"]);
    assert_eq!(retired_work(names(&["copy/model~2/rooms/room.json"]).iter()), ["Rooms"]);
    assert_eq!(retired_file(Path::new("a.KPOSE")), Some("Pose"));
    assert!(retired_work(names(&["model/pose/x.json", "shared.json"]).iter()).is_empty());
}
