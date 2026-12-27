use super::*;
#[test]
fn background_work_reports_back_and_quitting_waits_for_it() {
    let mut slot = Some(start(|| {
        std::thread::sleep(std::time::Duration::from_millis(40));
        7
    }));
    assert!(waiting() > 0);
    assert!(done(&mut slot).is_none());
    wait();
    assert_eq!(done(&mut slot), Some(Some(7)));
    assert!(slot.is_none() && done(&mut slot).is_none());
    let mut broken: Option<Pending<u8>> = Some(start(|| panic!("on purpose")));
    wait();
    assert_eq!(done(&mut broken), Some(None));
}
fn temp(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-autoexp-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("kiln/story")).unwrap();
    std::fs::create_dir_all(d.join(".git")).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n").unwrap();
    d
}
#[test]
fn saved_work_reaches_the_game_and_comes_back_after_a_clone() {
    let d = temp("flow");
    let source = d.join("kiln/story/tale.inkjson");
    std::fs::write(&source, "v1").unwrap();
    let files = |t: &str| vec![ForgeFile::new("sprites", "a.png", t.as_bytes().to_vec())];
    let r = apply(&d, &d, &source, &files("one"), false).unwrap();
    assert_eq!(r.written, ["assets/sprites/a.png"]);
    assert!(std::fs::read_to_string(d.join(".gitignore")).unwrap().contains("/assets/sprites/a.png"));
    std::fs::write(d.join("assets/sprites/a.png.import"), "uid").unwrap();
    assert_eq!(apply(&d, &d, &source, &files("two"), false).unwrap().written.len(), 1);
    assert_eq!(std::fs::read_to_string(d.join("assets/sprites/a.png.import")).unwrap(), "uid", "Godot's settings file is never touched");
    assert!(stale(&d).is_empty());
    apply(
        &d,
        &d,
        &source,
        &[ForgeFile::new("sprites", "a.png.import", b"fresh".to_vec()), ForgeFile::new("sprites", "a.png", b"two".to_vec())],
        false,
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(d.join("assets/sprites/a.png.import")).unwrap(), "uid");
    assert!(!std::fs::read_to_string(d.join(".gitignore")).unwrap().contains("a.png.import"));
    assert_eq!(res_dir(&d, &d, "sprites"), "res://assets/sprites");
    assert_eq!(res_dir(&d, &d, ""), "res:");
    std::fs::remove_file(d.join("assets/sprites/a.png")).unwrap();
    std::fs::remove_dir_all(d.join(".kiln")).unwrap();
    assert_eq!(stale(&d), vec![source.clone()]);
    assert_eq!(apply(&d, &d, &source, &files("two"), false).unwrap().written.len(), 1);
    std::fs::write(d.join("assets/sprites/a.png"), "edited by hand").unwrap();
    let r = apply(&d, &d, &source, &files("three"), false).unwrap();
    assert_eq!((r.written.len(), r.kept.len()), (0, 1));
    assert_eq!(std::fs::read_to_string(d.join("assets/sprites/a.png")).unwrap(), "edited by hand");
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn a_file_that_one_save_leaves_out_is_still_kilns() {
    let d = temp("left-out");
    let source = d.join("kiln/story/hero.kpaint");
    std::fs::write(&source, "v1").unwrap();
    let file = |name: &str, t: &str| ForgeFile::new("sprites", name, t.as_bytes().to_vec());
    apply(&d, &d, &source, &[file("hero.png", "one"), file("hero sword.png", "one")], false).unwrap();
    apply(&d, &d, &source, &[file("hero.png", "two")], false).unwrap();
    apply(&d, &d, &source, &[file("hero.png", "two")], false).unwrap();
    let ignored = std::fs::read_to_string(d.join(".gitignore")).unwrap();
    assert!(ignored.contains("hero.png") && !ignored.contains("hero sword.png"), "a rebuild cannot make it, so Git keeps it");
    let r = apply(&d, &d, &source, &[file("hero.png", "two"), file("hero sword.png", "three")], false).unwrap();
    assert_eq!((r.written.len(), r.kept.len()), (1, 0), "it is written again, not taken for somebody's own work");
    assert_eq!(std::fs::read_to_string(d.join("assets/sprites/hero sword.png")).unwrap(), "three");
    // Deleted by hand while left out: no longer waited for.
    std::fs::remove_file(d.join("assets/sprites/hero sword.png")).unwrap();
    apply(&d, &d, &source, &[file("hero.png", "four")], false).unwrap();
    assert!(stale(&d).is_empty());
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn removing_a_source_gives_its_files_back_to_git() {
    let d = temp("gone");
    let source = d.join("kiln/story/old.inkjson");
    std::fs::write(&source, "s").unwrap();
    apply(&d, &d, &source, &[ForgeFile::new("sprites", "kept.png", b"x".to_vec())], false).unwrap();
    std::fs::remove_file(&source).unwrap();
    assert!(forget_missing(&d).unwrap());
    assert!(
        d.join("assets/sprites/kept.png").is_file()
            && !std::fs::read_to_string(d.join(".gitignore")).unwrap().contains("kept.png")
            && list(&d).sources.is_empty()
    );
    assert!(!forget_missing(&d).unwrap());
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn godot_ids_and_import_settings_come_back_after_they_are_lost() {
    let d = temp("ids");
    let source = d.join("kiln/story/s.inkjson");
    std::fs::write(&source, "s").unwrap();
    let files = || {
        vec![
            ForgeFile::new("sprites", "a.png", b"pic".to_vec()),
            ForgeFile::new("levels", "m.tscn", b"[gd_scene format=3]\n[node name=\"M\" type=\"Node\"]\n".to_vec()),
        ]
    };
    apply(&d, &d, &source, &files(), false).unwrap();
    let side = d.join("assets/sprites/a.png.import");
    let scene = d.join("assets/levels/m.tscn");
    std::fs::write(&side, "[remap]\nuid=\"uid://first\"\n[params]\nfilter=false\n").unwrap();
    std::fs::write(&scene, with_header_uid(&std::fs::read(&scene).unwrap(), "uid://level")).unwrap();
    assert!(keep_godot_ids(&d).unwrap().is_empty());
    assert!(std::fs::read_to_string(d.join("kiln/godot_ids.json")).unwrap().contains("uid://first"));
    std::fs::remove_file(&side).unwrap();
    assert_eq!(keep_godot_ids(&d).unwrap(), ["assets/sprites/a.png.import"]);
    assert!(std::fs::read_to_string(&side).unwrap().contains("filter=false"));
    std::fs::write(&side, "[remap]\nuid=\"uid://second\"\n").unwrap();
    keep_godot_ids(&d).unwrap();
    assert!(std::fs::read_to_string(&side).unwrap().contains("uid://first"), "a replaced ID is put back");
    std::fs::write(&side, "[remap]\nuid=\"uid://first\"\n[params]\nfilter=true\n").unwrap();
    assert!(keep_godot_ids(&d).unwrap().is_empty());
    assert!(std::fs::read_to_string(d.join("kiln/godot_ids.json")).unwrap().contains("filter=true"), "a changed setting is remembered");
    for gone in [&side, &scene, &d.join("assets/sprites/a.png")] {
        std::fs::remove_file(gone).unwrap();
    }
    std::fs::remove_dir_all(d.join(".kiln")).unwrap();
    let report = apply(&d, &d, &source, &files(), false).unwrap();
    assert!(report.kept.is_empty(), "{report:?}");
    assert!(std::fs::read_to_string(&scene).unwrap().starts_with("[gd_scene format=3 uid=\"uid://level\"]"));
    assert!(std::fs::read_to_string(&side).unwrap().contains("filter=true"));
    let again = apply(&d, &d, &source, &files(), false).unwrap();
    assert!(again.written.is_empty() && again.kept.is_empty(), "{again:?}");
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn renaming_a_source_takes_its_game_files_along() {
    let d = temp("ren");
    let old = d.join("kiln/story/old name.inkjson");
    std::fs::write(&old, "s").unwrap();
    apply(&d, &d, &old, &[ForgeFile::new("sprites", "old name.png", b"x".to_vec())], false).unwrap();
    std::fs::write(d.join("assets/sprites/old name.png.import"), "uid=\"uid://keep\"").unwrap();
    let new = d.join("kiln/story/new.inkjson");
    std::fs::rename(&old, &new).unwrap();
    assert_eq!(rename_source(&d, &old, &new).unwrap(), ["assets/sprites/new.png"]);
    assert!(
        d.join("assets/sprites/new.png").is_file()
            && d.join("assets/sprites/new.png.import").is_file()
            && !d.join("assets/sprites/old name.png").exists()
    );
    assert!(std::fs::read_to_string(d.join(".gitignore")).unwrap().contains("/assets/sprites/new.png"));
    assert!(apply(&d, &d, &new, &[ForgeFile::new("sprites", "new.png", b"y".to_vec())], false).unwrap().kept.is_empty());
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn a_file_kiln_did_not_make_is_left_alone() {
    let d = temp("own");
    let source = d.join("kiln/story/x.inkjson");
    std::fs::write(&source, "s").unwrap();
    std::fs::create_dir_all(d.join("assets/sprites")).unwrap();
    std::fs::write(d.join("assets/sprites/hero.png"), "mine").unwrap();
    let r = apply(&d, &d, &source, &[ForgeFile::new("sprites", "hero.png", b"theirs".to_vec())], false).unwrap();
    assert_eq!(r.kept.len(), 1);
    assert_eq!(std::fs::read_to_string(d.join("assets/sprites/hero.png")).unwrap(), "mine");
    assert!(!std::fs::read_to_string(d.join(".gitignore")).unwrap_or_default().contains("hero.png"));
    assert!(target(&d, &d, &ForgeFile::new("", "../out", vec![])).is_none());
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn the_ignore_block_is_rewritten_in_place() {
    let first = with_block("builds/\n", &BTreeSet::from(["a.png".to_string()]));
    assert!(first.starts_with("builds/\n.kiln/\n") && first.contains("/a.png"));
    let again = with_block(&first, &BTreeSet::new());
    assert_eq!(again, "builds/\n.kiln/\n");
}
#[test]
fn a_project_inside_a_larger_repository_keeps_what_kiln_makes_out_of_git() {
    let top = std::env::temp_dir().join(format!("kiln-autoexp-larger-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let project = top.join("games").join("moss");
    std::fs::create_dir_all(&project).unwrap();
    ignore(&project, false).unwrap();
    assert!(!project.join(".gitignore").exists(), "git does not track it");
    crate::platform::git::init(&top).unwrap();
    ignore(&project, false).unwrap();
    assert_eq!(std::fs::read_to_string(project.join(".gitignore")).unwrap(), ".kiln/\n");
    let _ = std::fs::remove_dir_all(top);
}
