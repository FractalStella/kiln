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
