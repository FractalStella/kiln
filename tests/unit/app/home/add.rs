use crate::suite;

#[test]
fn forge_comes_first_in_its_group_and_a_name_first_in_a_search() {
    let missing: Vec<&'static suite::Module> = suite::MODULES.iter().collect();
    let ids = |query: &str| super::found(&missing, query).iter().map(|m| m.id).collect::<Vec<_>>();
    let all = super::found(&missing, "");
    assert_eq!(all.len(), missing.len());
    assert_eq!(all.iter().find(|m| m.group == "game").map(|m| m.id), Some("engine"), "Forge is where to start");
    // Others say "story" or "history" in what they are about.
    assert_eq!(super::found(&missing, "Story").first().map(|m| m.title), Some("Story"));
    assert!(ids("code").first() == Some(&"code") && ids("code").len() < all.len());
    assert!(ids("no such thing").is_empty());
}

#[test]
fn a_plain_click_goes_back_to_home_and_ctrl_click_stays() {
    assert!(!super::stays_open(false));
    assert!(super::stays_open(true));
}
