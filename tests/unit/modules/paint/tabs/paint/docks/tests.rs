use super::*;

#[test]
fn every_preset_places_every_panel_once() {
    for w in presets() {
        let mut names: Vec<&str> = w.layout.places.iter().map(|p| p.panel.as_str()).collect();
        names.sort_unstable();
        let mut all = PANELS.to_vec();
        all.sort_unstable();
        assert_eq!(names, all, "{}", w.name);
    }
}

#[test]
fn properties_close_the_right_side_after_the_column() {
    let lay: DockLay = ([0, 1, 2, 3], [true, false, false, false]);
    // Tool properties sits under the left column's dock when that column has one (PR 136).
    assert_eq!(side_panels(&lay, &[true; 5], true), vec![0, PROPS]);
    assert_eq!(side_panels(&lay, &[true; 5], false), vec![1, 2, 3]);
    assert_eq!(side_panels(&lay, &[true, true, false, true, false], false), vec![1, 3]);
}

#[test]
fn a_closed_panel_is_left_out_of_both_sides() {
    let lay: DockLay = ([0, 1, 2, 3], [false; COLUMN]);
    assert!(side_panels(&lay, &[false; 5], true).is_empty());
    assert!(side_panels(&lay, &[false; 5], false).is_empty());
}

#[test]
fn pages_lists_every_tab_of_each_dock() {
    let all = pages(&[2, 3]);
    assert!(all.iter().all(|(k, t)| *t < DOCK_TABS[*k].len()));
    assert_eq!(all.len(), DOCK_TABS[2].len() + DOCK_TABS[3].len());
    assert!(pages(&[]).is_empty());
}

#[test]
fn every_dock_has_a_fold_id_and_a_card_id() {
    assert!(FOLD_IDS.iter().all(|s| !s.is_empty()));
    assert!(CARD_IDS.iter().all(|c| !c[0].is_empty()));
}

#[cfg(feature = "m-engine")]
#[test]
fn each_template_applies_its_layout() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut paint = Paint::new(&gpu, &rs);
    let ctx = egui::Context::default();
    for w in presets() {
        paint.apply_layout(&ctx, &w.layout);
        assert_eq!(paint.layout_now(&ctx), w.layout, "{}", w.name);
    }
}

#[test]
fn laptop_stacks_the_left_column_on_the_right() {
    let lay: DockLay = ([0, 1, 2, 3], [true, false, true, false]);
    let s = stacked(lay, true);
    assert!(side_panels(&s, &[true; 5], true).is_empty());
    assert_eq!(side_panels(&s, &[true; 5], false), vec![0, 1, 2, 3, PROPS]);
    assert_eq!(stacked(lay, false), lay);
}

#[test]
fn laptop_upper_dock_holds_colour_brushes_and_tool_properties() {
    let all = pages(&[0, 1, 2, 3, PROPS]);
    let (upper, lower) = split_pages(&all);
    assert!(upper.iter().all(|(k, _)| *k == 0 || *k == 1 || *k == PROPS));
    assert!(lower.iter().all(|(k, _)| *k == 2 || *k == 3));
    assert_eq!(upper.len() + lower.len(), all.len());
}
