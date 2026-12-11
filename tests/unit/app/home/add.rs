use crate::suite;

#[test]
fn forge_comes_first_in_the_game_group_and_search_narrows_it() {
    let game = suite::group("game").unwrap();
    let missing: Vec<&'static suite::Module> = suite::MODULES.iter().filter(|m| m.group == "game").collect();
    let all = super::addable(&missing, game, "");
    assert_eq!(all.first().map(|m| m.id), Some("engine"), "Forge is where to start");
    assert_eq!(all.len(), missing.len());
    let code = super::addable(&missing, game, "code");
    assert!(code.iter().any(|m| m.id == "code") && code.len() < all.len());
    assert!(super::addable(&missing, game, "no such thing").is_empty());
    let art = suite::group("art").unwrap();
    assert!(super::addable(&missing, art, "").is_empty(), "a module only shows in its own group");
}

#[test]
fn a_plain_click_goes_back_to_home_and_ctrl_click_stays() {
    assert!(!super::stays_open(false));
    assert!(super::stays_open(true));
}
