use super::*;

#[test]
fn ctrl_and_shift_clicks_select_several_files() {
    let shown: Vec<String> = ["res://a", "res://b", "res://c", "res://d"].iter().map(|s| s.to_string()).collect();
    let (mut picked, mut anchor) = (std::collections::BTreeSet::new(), None);
    select_click(&mut picked, &mut anchor, &shown, "res://b", None, false, false);
    assert!(picked.is_empty());
    select_click(&mut picked, &mut anchor, &shown, "res://d", Some("res://b"), true, false);
    assert_eq!(picked.iter().cloned().collect::<Vec<_>>(), vec!["res://b", "res://d"]);
    select_click(&mut picked, &mut anchor, &shown, "res://a", None, false, true);
    assert_eq!(picked.len(), 4);
    select_click(&mut picked, &mut anchor, &shown, "res://c", None, false, false);
    assert!(picked.is_empty());
}

#[test]
fn dragging_a_selected_item_moves_the_selection_without_nested_doubles() {
    let picked: std::collections::BTreeSet<String> =
        ["res://art", "res://art/a.png", "res://b.png"].iter().map(|s| s.to_string()).collect();
    assert_eq!(drag_set(&picked, "res://b.png"), vec!["res://art".to_string(), "res://b.png".to_string()]);
    assert_eq!(drag_set(&picked, "res://other.png"), vec!["res://other.png".to_string()]);
}

#[test]
fn plain_text_is_a_substring_search() {
    assert!(glob_match("hero", "res://chars/Hero_idle.png"));
    assert!(glob_match("", "anything"));
    assert!(!glob_match("villain", "res://chars/Hero_idle.png"));
}

#[test]
fn globs_match_file_names_and_paths() {
    assert!(glob_match("*.png", "chars/hero.PNG"));
    assert!(!glob_match("*.png", "chars/hero.jpg"));
    assert!(glob_match("hero_*", "chars/hero_idle.png"));
    assert!(glob_match("h?ro*", "chars/hero_idle.png"));
    assert!(glob_match("chars/*.png", "chars/hero.png"));
    assert!(!glob_match("maps/*.png", "chars/hero.png"));
}

#[test]
fn files_sort_into_classes() {
    assert_eq!(file_class(Path::new("a/b.tscn")), FileClass::Scene);
    assert_eq!(file_class(Path::new("a/b.WEBP")), FileClass::Picture);
    assert_eq!(file_class(Path::new("a/b.glb")), FileClass::Model);
    assert_eq!(file_class(Path::new("a/b.ogg")), FileClass::Sound);
    assert_eq!(file_class(Path::new("a/b.kn")), FileClass::Script);
    assert_eq!(file_class(Path::new("a/b.json")), FileClass::Other);
}

#[test]
fn folder_colours_and_icons_are_saved_in_the_project_and_come_back() {
    let dir = std::env::temp_dir().join(format!("kiln-foldericons-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("art")).unwrap();
    std::fs::create_dir_all(dir.join("scenes")).unwrap();
    let mut eng = make();
    eng.proj = Some(dir.clone());
    eng.fcol.ensure(&dir);
    eng.apply_folder_cmd(Some(FolderCmd::Color(dir.join("art"), Some("red".into()))), &mut Vec::new(), &egui::Context::default());
    eng.apply_folder_cmd(Some(FolderCmd::Icon(dir.join("art"), Some("Heart".into()))), &mut Vec::new(), &egui::Context::default());
    let text = std::fs::read_to_string(dir.join(".godot/editor/project_metadata.cfg")).unwrap();
    assert!(
        text.contains("[folder_colors]")
            && text.contains("\"res://art/\"=\"red\"")
            && text.contains("[kiln_folder_icons]")
            && text.contains("Heart"),
        "{text}"
    );
    let mut fresh = super::super::icons::FolderColors::default();
    fresh.ensure(&dir);
    assert_eq!(fresh.color_of(&dir, &dir.join("art")), super::super::icons::palette_color("red").unwrap());
    assert_eq!(fresh.icon_of(&dir.join("art")), "Heart");
    assert_eq!(fresh.icon_of(&dir.join("scenes")), "PackedScene");
    eng.apply_folder_cmd(Some(FolderCmd::Icon(dir.join("art"), None)), &mut Vec::new(), &egui::Context::default());
    eng.apply_folder_cmd(Some(FolderCmd::Color(dir.join("art"), None)), &mut Vec::new(), &egui::Context::default());
    assert_eq!(eng.fcol.icon_of(&dir.join("art")), "ImageTexture");
    assert!(!eng.fcol.has_color_override(&dir.join("art")));
}

#[test]
fn a_duplicated_script_gets_its_own_class_name() {
    use super::super::libx::renamed_script_class;
    use std::path::Path;
    let gd = "class_name Player\nextends CharacterBody2D\n# class_name Player in a comment stays\n";
    let out = renamed_script_class(gd, Path::new("player.gd"), Path::new("player_copy.gd"));
    assert!(out.starts_with("class_name PlayerCopy\n"), "{out}");
    assert!(out.contains("# class_name Player in a comment stays"), "{out}");
    let cs = "public partial class Player : Node\n{\n}\n";
    assert!(renamed_script_class(cs, Path::new("Player.cs"), Path::new("Player_copy.cs")).contains("partial class Player_copy : Node"));
    let plain = "extends Node\n";
    assert_eq!(renamed_script_class(plain, Path::new("a.gd"), Path::new("a_copy.gd")), plain);
}

#[test]
fn deleting_a_folder_closes_the_code_tabs_inside_it() {
    let dir = std::env::temp_dir().join(format!("kiln-forget-deleted-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("old")).unwrap();
    std::fs::create_dir_all(dir.join("keep")).unwrap();
    std::fs::write(dir.join("project.godot"), "config_version=5\n").unwrap();
    let mut eng = make();
    eng.proj = Some(dir.clone());
    for p in ["old/a.gd", "keep/b.gd"] {
        std::fs::write(dir.join(p), "extends Node\n").unwrap();
        let file = eng.new_open_file(dir.join(p), "extends Node\n".into());
        eng.open_files.push(file);
    }
    eng.center = 2;
    eng.xf.tabs = vec!["res://old/x.tscn".into(), "res://keep/y.tscn".into()];
    eng.forget_deleted(&dir.join("old"));
    assert_eq!(eng.open_files.len(), 1);
    assert!(eng.open_files[0].path.ends_with("keep/b.gd"));
    assert_eq!(eng.center, 1);
    assert_eq!(eng.xf.tabs, vec!["res://keep/y.tscn".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn backups_and_temporary_files_are_not_listed() {
    use crate::modules::forge::tabs::forge::watch::is_leftover;
    for name in ["player.gd.bak", "a.tmp", "x.orig", "notes.txt~", "Thumbs.db", ".a.swp"] {
        assert!(is_leftover(name), "{name}");
    }
    for name in ["player.gd", "bak.png", "tmp_scene.tscn", "icon.svg"] {
        assert!(!is_leftover(name), "{name}");
    }
}

#[test]
fn generated_gdscript_folds_under_its_ember_file() {
    let dir: PathBuf = std::env::temp_dir().join(format!("kiln-nest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["player.kn", "player.gd", "lone.gd"] {
        std::fs::write(dir.join(f), "").unwrap();
    }
    let e = |name: &str| Entry {
        payload: format!("res://{name}"),
        title: name.to_string(),
        sub: String::new(),
        glyph: Glyph::Script,
        thumb: None,
        path: Some(dir.join(name)),
        class: FileClass::Script,
        hot: false,
        kids: 0,
        nested: false,
    };
    let list = vec![e("lone.gd"), e("player.gd"), e("player.kn")];
    let closed = nest_generated(list.clone(), &Default::default());
    assert_eq!(closed.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["lone.gd", "player.kn"]);
    assert_eq!(closed[1].kids, 1);
    let open: std::collections::BTreeSet<PathBuf> = [dir.join("player.kn")].into_iter().collect();
    let shown = nest_generated(list, &open);
    assert_eq!(
        shown.iter().map(|x| (x.title.as_str(), x.nested)).collect::<Vec<_>>(),
        [("lone.gd", false), ("player.kn", false), ("player.gd", true)]
    );
    let _ = std::fs::remove_dir_all(&dir);
}
