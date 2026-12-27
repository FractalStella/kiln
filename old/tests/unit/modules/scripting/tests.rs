use super::*;

#[test]
fn a_moved_folder_takes_what_is_in_it_and_nothing_else() {
    let (from, to) = (Path::new("/game/player"), Path::new("/game/hero"));
    assert_eq!(moved_path(Path::new("/game/player/arm.gd"), from, to), Some("/game/hero/arm.gd".into()));
    assert_eq!(moved_path(from, from, to), Some(to.into()));
    assert_eq!(moved_path(Path::new("/game/player.gd"), from, to), None);
}
