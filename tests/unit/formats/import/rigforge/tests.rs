use super::*;
#[test]
fn sprite_frames_keep_their_folder_and_the_resource_is_named_after_the_file() {
    let own = format!("hero/{}.tres", crate::export::slug(&asset_name("hero")));
    let out = game_files(vec![("hero/walk.png".into(), vec![1]), (own, vec![2])], "hero");
    assert_eq!(out, [("hero/walk.png".to_string(), vec![1]), ("hero/hero.tres".to_string(), vec![2])]);
}
