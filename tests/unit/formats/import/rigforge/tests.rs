    use super::*;
    #[test] fn sprite_frames_keep_their_folder_and_the_resource_is_named_after_the_file() {
        let own = format!("hero/{}.tres", crate::export::slug(&asset_name("hero")));
        let out = game_files(vec![("hero/walk.png".into(), vec![1]), (own, vec![2])], "hero");
        assert_eq!(out.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["hero/walk.png", "hero/hero.tres"]);
        assert!(out.iter().all(|f| f.kind == "animations"));
    }
