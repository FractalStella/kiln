use super::*;

#[test]
fn every_page_stands_once_in_the_list() {
    let listed: Vec<Page> = Page::GROUPS.iter().flat_map(|g| g.iter().copied()).collect();
    assert_eq!(listed, Page::ALL);
}

#[test]
fn a_search_finds_the_page_of_a_setting() {
    let hits = |search: &str| Page::ALL.into_iter().filter(|p| p.found(search)).collect::<Vec<_>>();
    assert_eq!(hits("mute"), [Page::Sound]);
    assert_eq!(hits("Interface si"), [Page::Text]);
    assert_eq!(hits("blender"), [Page::Tools]);
    assert_eq!(hits("github"), [Page::Computer]);
    assert_eq!(hits("licen"), [Page::About]);
    assert_eq!(hits("").len(), Page::ALL.len());
    assert!(hits("zebra").is_empty());
}
