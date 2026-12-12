use super::*;
#[test]
fn forge_follows_the_kiln_project() {
    let (a, b) = (PathBuf::from("/p/a/Game"), PathBuf::from("/elsewhere/Other"));
    let folder = PathBuf::from("/p/a");
    let games = vec![a.clone()];
    assert_eq!(
        follow(true, false, Some(&b), Some(&folder), &games),
        Follow::Open(a.clone()),
        "a remembered game from elsewhere is replaced"
    );
    assert_eq!(follow(false, true, Some(&a), Some(&folder), &games), Follow::Keep);
    assert_eq!(follow(false, true, Some(&b), Some(&folder), &[]), Follow::Close, "a project without a game shows none");
    assert_eq!(follow(true, false, Some(&b), None, &[]), Follow::Close, "with no project Forge does not pick a game by itself");
    assert_eq!(follow(true, true, Some(&b), None, &[]), Follow::Keep, "a game the user just opened stays");
    assert_eq!(follow(false, true, Some(&a), None, &[]), Follow::Close, "leaving a project closes its game");
    assert_eq!(follow(false, false, None, None, &[]), Follow::Keep);
}

#[test]
fn a_game_shows_its_icon_as_its_picture() {
    let game = std::env::temp_dir().join(format!("kiln-gate-picture-{}", std::process::id()));
    std::fs::create_dir_all(&game).unwrap();
    assert!(game_picture(&game).is_none());
    std::fs::write(
        game.join("icon.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"32\" height=\"32\"><rect width=\"32\" height=\"32\" fill=\"#ff0000\"/></svg>",
    )
    .unwrap();
    let picture = game_picture(&game).unwrap();
    assert_eq!(picture.get_pixel(picture.width() / 2, picture.height() / 2).0, [255, 0, 0, 255]);
    let _ = std::fs::remove_dir_all(&game);
}

#[test]
fn the_game_opened_last_comes_first() {
    let root = std::env::temp_dir().join(format!("kiln_gate_order_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (a, b, c) = (root.join("a"), root.join("b"), root.join("c"));
    for g in [&a, &b, &c] {
        std::fs::create_dir_all(g.join(".kiln")).unwrap();
    }
    mark_opened(&a);
    std::thread::sleep(std::time::Duration::from_millis(20));
    mark_opened(&c);
    let mut games = vec![a.clone(), b.clone(), c.clone()];
    by_last_use(&mut games);
    assert_eq!(games, vec![c, a, b], "newest first, never-opened games last");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_game_brought_in_is_moved_into_the_project() {
    let root = std::env::temp_dir().join(format!("kiln_bring_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let project = root.join("Project");
    let outside = root.join("elsewhere").join("Racer");
    std::fs::create_dir_all(project.join("Racer")).unwrap();
    std::fs::create_dir_all(outside.join("scenes")).unwrap();
    std::fs::write(outside.join("project.godot"), "config_version=5\n").unwrap();
    std::fs::write(outside.join("scenes").join("a.tscn"), "x").unwrap();

    let moved = bring_in(&project, &outside).expect("bring in");
    assert_eq!(moved, project.join("Racer 2"), "the name is taken, so it gets a number");
    assert!(moved.join("scenes").join("a.tscn").is_file(), "everything came along");
    assert!(!outside.exists(), "moved, not copied");
    assert!(moved.join("project.kiln").is_file() && !moved.join("project.godot").exists(), "project.godot became project.kiln");
    assert_eq!(bring_in(&project, &moved).unwrap(), moved, "a game already inside stays where it is");
    assert!(bring_in(&project, &root.join("elsewhere")).is_err(), "a folder with no game is refused");
    let _ = std::fs::remove_dir_all(&root);
}
