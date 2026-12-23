use super::*;

#[test]
fn the_layout_places_every_panel_once() {
    let t = default_tree();
    let mut names = t.panels();
    names.extend(t.hidden.iter().cloned());
    names.sort();
    let mut all: Vec<String> = PANELS.iter().map(|p| p.0.to_string()).collect();
    all.sort();
    assert_eq!(names, all);
    assert_eq!(t.edge(Side::Left).unwrap().names(), [FILES]);
    assert_eq!(t.edge(Side::Right).unwrap().names(), [OUTLINE]);
}

#[test]
fn a_hidden_panel_comes_back_on_its_own_side() {
    let mut t = default_tree();
    for p in [TASKS, SNIPPETS, SIZES] {
        bring_back(&mut t, p);
    }
    assert!(t.hidden.is_empty());
    assert!(t.edge(Side::Bottom).unwrap().names().contains(&TASKS.to_string()));
    t.hide(FILES);
    assert!(t.edge(Side::Left).is_none());
    bring_back(&mut t, FILES);
    assert_eq!(t.edge(Side::Left).unwrap().names(), [FILES]);
}

#[test]
fn asking_for_a_panel_shows_it_in_front() {
    let ctx = egui::Context::default();
    assert!(is_front(&ctx, PROBLEMS) && !is_front(&ctx, TERMINAL));
    front(&ctx, TERMINAL);
    assert!(is_front(&ctx, TERMINAL));
    assert!(!is_shown(&ctx, TASKS));
    front(&ctx, TASKS);
    assert!(is_front(&ctx, TASKS));
    toggle(&ctx, TASKS);
    assert!(!is_shown(&ctx, TASKS));
}
