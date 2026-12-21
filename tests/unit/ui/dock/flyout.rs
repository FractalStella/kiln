use super::*;

#[test]
fn shows_the_lit_tool_first() {
    assert_eq!(shown(Some(2), Some(1), 4), 2);
}

#[test]
fn shows_the_last_used_tool_when_none_is_lit() {
    assert_eq!(shown(None, Some(3), 4), 3);
}

#[test]
fn falls_back_to_the_first_tool() {
    assert_eq!(shown(None, None, 4), 0);
    assert_eq!(shown(None, Some(9), 4), 0);
}

#[test]
fn a_short_press_is_not_a_hold() {
    assert!(!held(Some(1.0), 1.0 + HOLD / 2.0));
    assert!(held(Some(1.0), 1.0 + HOLD));
    assert!(!held(None, 5.0));
}

#[test]
fn last_tool_is_kept_per_group() {
    let ctx = egui::Context::default();
    assert_eq!(last(&ctx, "test_col", 2), None);
    set_last(&ctx, "test_col", 2, 5);
    assert_eq!(last(&ctx, "test_col", 2), Some(5));
    assert_eq!(last(&ctx, "test_col", 0), Some(0));
    assert_eq!(last(&ctx, "other_col", 2), None);
}

#[test]
fn flyout_rows_fit_long_keys() {
    let short = row_size(10.0);
    let long = row_size(400.0);
    assert_eq!(short.height(), size::ROW);
    assert!(long.width() > short.width());
}

fn items() -> Vec<Item> {
    ["Brush", "Eraser", "Smudge"].iter().map(|n| Item { name: n.to_string(), keys: "P".into(), hint: format!("{n} hint") }).collect()
}

#[test]
fn right_click_opens_the_group_and_a_row_picks() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let picked = std::cell::Cell::new(None);
    let mut h = Harness::builder().with_size(vec2(400.0, 400.0)).build_ui(|ui| {
        theme::apply(ui.ctx());
        let mut icon = |p: &egui::Painter, _: usize, c: Pos2, col: Color32| {
            p.circle_filled(c, 4.0, col);
        };
        if let (Some(i), _) = group(ui, "flyout_t", 0, theme::GROUP_2, &items(), None, None, &mut icon) {
            picked.set(Some(i));
        }
    });
    h.run();
    assert!(h.query_by_label("Smudge").is_none(), "the flyout starts closed");
    h.get_by_label("Brush").click_secondary();
    h.run();
    h.get_by_label("Smudge").click();
    h.run();
    assert_eq!(picked.get(), Some(2));
    assert_eq!(last(&h.ctx, "flyout_t", 0), Some(2));
}
