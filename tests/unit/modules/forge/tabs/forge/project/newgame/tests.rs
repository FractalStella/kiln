use super::*;

fn temp(label: &str) -> PathBuf {
    let dir: PathBuf = std::env::temp_dir().join(format!("kiln-newgame-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn two_d_projects_keep_pixels_sharp() {
    let t = TEMPLATES.iter().find(|t| t.starter == Starter::TwoD).unwrap();
    let f = project_file("X", t);
    assert!(f.contains("default_texture_filter=0") && f.contains("snap_2d_transforms_to_pixel=true"));
    let t3 = TEMPLATES.iter().find(|t| t.starter == Starter::ThreeD).unwrap();
    assert!(!project_file("X", t3).contains("default_texture_filter"));
}
#[test]
fn names_become_folder_safe() {
    assert_eq!(clean_name("  My  Project: part/1 "), "My Project- part-1");
    assert_eq!(clean_name("Game 1.3"), "Game 1-3");
    assert_eq!(clean_name("v1..2"), "v1-2");
    assert_eq!(clean_name("///"), "");
}

#[test]
fn template_ids_are_unique() {
    for (index, template) in TEMPLATES.iter().enumerate() {
        assert!(TEMPLATES.iter().skip(index + 1).all(|other| other.id != template.id));
    }
    assert_eq!(TEMPLATES.len(), 3);
}

#[test]
fn every_template_is_blank() {
    let root: PathBuf = temp("all");
    for template in TEMPLATES {
        let dest: PathBuf = create(&root, template.title, template, false).unwrap();
        assert!(dest.join("game.kgame").is_file() && dest.join("scenes/main.tscn").is_file(), "{}", template.id);
        let text: String = std::fs::read_to_string(dest.join("game.kgame")).unwrap();
        assert!(text.contains(&format!("config/name=\"{}\"", template.title)));
        assert!(!text.contains("autoload"), "{} must start without systems", template.id);
        assert!(!dest.join("addons").exists() && !dest.join("kiln").exists() && !dest.join("events").exists(), "{}", template.id);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn scenes_match_their_kind() {
    assert!(scene_text(Starter::TwoD).contains("Camera2D"));
    assert!(scene_text(Starter::ThreeD).contains("Camera3D") && scene_text(Starter::ThreeD).contains("DirectionalLight3D"));
    assert!(!scene_text(Starter::Empty).contains("Camera"));
}

#[test]
fn existing_projects_are_not_overwritten() {
    let root: PathBuf = temp("clash");
    let blank: &Template = TEMPLATES.last().unwrap();
    create(&root, "Same", blank, false).unwrap();
    assert!(create(&root, "Same", blank, false).is_err());
    assert!(create(&root, "   ", blank, false).is_err());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn every_new_project_gets_the_kiln_logo_as_its_icon_and_old_ones_without_an_icon_do_too() {
    let dir = std::env::temp_dir().join(format!("kiln-icon-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let made = create(&dir, "IconGame", &TEMPLATES[0], false).expect("create");
    assert_eq!(std::fs::read_to_string(made.join("icon.svg")).unwrap(), KILN_LOGO);
    assert!(std::fs::read_to_string(made.join("game.kgame")).unwrap().contains("config/icon=\"res://icon.svg\""));
    let old = dir.join("OldGame");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("game.kgame"), "config_version=5\n\n[application]\n\nconfig/name=\"Old\"\n").unwrap();
    ensure_default_icon(&old);
    assert!(
        std::fs::read_to_string(old.join("game.kgame")).unwrap().contains("res://kiln_icon.svg") && old.join("kiln_icon.svg").is_file()
    );
    let custom = dir.join("Custom");
    std::fs::create_dir_all(&custom).unwrap();
    std::fs::write(custom.join("game.kgame"), "config_version=5\n\n[application]\n\nconfig/icon=\"res://mine.png\"\n").unwrap();
    ensure_default_icon(&custom);
    assert!(!custom.join("kiln_icon.svg").exists(), "an explicit icon must be left alone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kiln_files_are_kept_out_of_git_once_and_missing_packages_are_named() {
    let dir = std::env::temp_dir().join(format!("kiln-ignore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".gitignore"), ".godot/\n").unwrap();
    std::fs::write(dir.join("game.kgame"), "[autoload]\nKilnSave=\"*res://addons/kiln_save/save.gd\"\n").unwrap();
    assert!(keep_generated_out_of_git(&dir));
    let text = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
    assert!(
        text.contains("addons/")
            && text.contains("kiln/builds.json")
            && text.contains("kiln/thumbs/")
            && text.contains("kiln_samples/")
            && text.contains("builds/"),
        "{text}"
    );
    assert_eq!(text.matches(".godot/").count(), 1, "{text}");
    assert!(!keep_generated_out_of_git(&dir), "second call must change nothing");
    assert_eq!(missing_packages(&dir).len(), 1);
    std::fs::create_dir_all(dir.join("addons/kiln_save")).unwrap();
    assert!(missing_packages(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_game_inside_a_larger_repository_keeps_only_kilns_own_files_out() {
    use crate::platform::git::{init, run};
    let top = std::env::temp_dir().join(format!("kiln-ignore-larger-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let game = top.join("games").join("moss");
    for file in ["addons/kiln_save/save.gd", "addons/their_tool/tool.gd", "kiln/thumbs/a.png", "main.gd"] {
        let file = game.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "x").unwrap();
    }
    init(&top).unwrap();
    run(&top, &["add", "-A"]).unwrap();
    std::fs::write(game.join("kiln/thumbs/a.png"), "newer than what is staged").unwrap();
    assert!(keep_generated_out_of_git(&game));
    let kept = run(&game, &["ls-files"]).unwrap();
    assert_eq!(kept.lines().collect::<Vec<_>>(), ["addons/their_tool/tool.gd", "main.gd"]);
    assert!(game.join("addons/kiln_save/save.gd").is_file(), "the files stay on disk");
    let new = run(&game, &["ls-files", "--others", "--exclude-standard"]).unwrap();
    assert_eq!(new.trim(), ".gitignore");
    assert!(!keep_generated_out_of_git(&game), "second call must change nothing");
    let _ = std::fs::remove_dir_all(&top);
}

#[test]
fn the_old_line_for_all_add_ons_gives_way_to_kilns_packages() {
    let dir = std::env::temp_dir().join(format!("kiln-ignore-old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    crate::platform::git::init(&dir).unwrap();
    let file = dir.join(".gitignore");
    std::fs::write(&file, ".godot/\naddons/\nmine.txt\n").unwrap();
    assert!(keep_generated_out_of_git(&dir));
    let text = std::fs::read_to_string(&file).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(!lines.contains(&"addons/") && lines.contains(&"addons/kiln_*/") && lines.contains(&"mine.txt"), "{text}");
    assert!(!keep_generated_out_of_git(&dir), "second call must change nothing");
    std::fs::write(&file, format!("{text}addons/\n")).unwrap();
    assert!(keep_generated_out_of_git(&dir), "also beside the new line");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_ignore_line_also_covers_what_is_in_the_folder_it_names() {
    assert!(covers("/addons/", "addons/kiln_*/") && covers(".godot", ".godot/") && covers("kiln", "kiln/web/"));
    assert!(!covers("", "builds/") && !covers(".kiln/", ".kiln_preview/") && !covers("# builds/", "builds/"));
}
