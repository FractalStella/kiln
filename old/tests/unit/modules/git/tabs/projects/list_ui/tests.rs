use super::*;

#[test]
fn a_removed_project_leaves_the_list_and_can_come_back() {
    let root = std::env::temp_dir().join("kiln_no_such_projects");
    let mut page = with_root(root.clone());
    page.cfg = Default::default();
    page.list = vec![folder::in_workspace(&root.join("one")), folder::in_workspace(&root.join("two"))];
    assert_eq!(page.matches(), [0, 1]);
    page.cfg.hidden.insert(Projects::key(&root.join("one")));
    assert_eq!(page.matches(), [1]);
    page.select_first();
    assert_eq!(page.sel, Some(root.join("two")));
    page.filter = Filter::Removed;
    assert_eq!(page.matches(), [0]);
    // With all of them off the list, the button in the empty screen leads to them.
    page.filter = Filter::All;
    page.cfg.hidden.insert(Projects::key(&root.join("two")));
    assert!(page.no_match().is_some());
    page.clear_search();
    assert_eq!(page.matches(), [0, 1]);
    assert!(page.filter == Filter::Removed);
}
