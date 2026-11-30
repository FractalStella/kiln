use super::*;
#[test]
fn segmented_choices_wrap_instead_of_being_cut() {
    assert_eq!(super::segmented_rows(&[50.0, 50.0, 50.0], 120.0), vec![(0, 0.0, 0), (1, 50.0, 0), (2, 0.0, 1)]);
    assert_eq!(super::segmented_rows(&[200.0], 100.0), vec![(0, 0.0, 0)]);
}
#[test]
fn spacing_rules_keep_a_minimum_gap_and_row_height() {
    let mut s = egui::Style::default();
    spacing_rules(&mut s);
    assert!(s.spacing.item_spacing.x >= 8.0 && s.spacing.item_spacing.y >= 8.0);
    assert!(s.spacing.interact_size.y >= 28.0);
    assert!(s.spacing.button_padding.x >= 10.0);
}
#[test]
fn adjacent_buttons_never_touch() {
    let mut h = egui_kittest::Harness::builder().with_size(vec2(500.0, 120.0)).with_context_setup(|c| apply(c)).build_ui(|ui| {
        row(ui, |ui| {
            ui.label("path");
            let _ = sbtn(ui, "Browse");
            let _ = sbtn(ui, "Clear");
            let _ = ui.button("Reset");
        });
    });
    h.run();
    use egui_kittest::kittest::Queryable;
    let r = |h: &egui_kittest::Harness<'_>, l: &str| h.get_by_label(l).rect();
    let (b, c, d) = (r(&h, "Browse"), r(&h, "Clear"), r(&h, "Reset"));
    assert!(c.min.x - b.max.x >= 8.0 - 0.01 && d.min.x - c.max.x >= 8.0 - 0.01, "{b:?} {c:?} {d:?}");
    assert!(h.get_by_label("path").rect().max.x + 7.99 <= b.min.x);
}
