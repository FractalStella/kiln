use super::*;

#[test]
fn kiln_files_are_kept_out_of_git_once() {
    let dir = std::env::temp_dir().join(format!("kiln-ignore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".gitignore"), ".godot/\n").unwrap();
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
