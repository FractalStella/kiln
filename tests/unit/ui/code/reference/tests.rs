use super::*;
use egui_kittest::{Harness, kittest::Queryable};

fn page(target: Option<Target>, size: egui::Vec2) -> Harness<'static, Reference> {
    docs::blocking();
    let mut reference = Reference::default();
    if let Some(target) = target {
        reference.go(target);
    }
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(|ui, reference: &mut Reference| reference.page(ui), reference);
    harness.run_steps(6);
    harness
}

#[test]
fn pages_never_overlap_text() {
    let member = |class: &str, name: &str| Some(Target::Member(class.into(), name.into()));
    let class = |name: &str| Some(Target::Class(name.into()));
    let pages = [
        None,
        member("CharacterBody2D", "move_and_slide"),
        class("Node2D"),
        member("KilnBattle", "run"),
        class("KilnInventory"),
        Some(Target::Entry("cmd:battle".into())),
        class("Vector2"),
    ];
    for target in pages {
        let harness = page(target.clone(), egui::vec2(1100.0, 700.0));
        let bad = theme::text_overlaps(harness.output());
        assert!(bad.is_empty(), "{target:?} has overlapping text: {bad:?}");
    }
}

#[test]
fn clicking_a_member_opens_its_page_and_back_returns() {
    let inventory = Target::Class("KilnInventory".into());
    let mut harness = page(Some(inventory.clone()), egui::vec2(1100.0, 760.0));
    harness.query_all_by_label_contains("give(").next().expect("the give member row").scroll_to_me();
    harness.run_steps(8);
    harness.query_all_by_label_contains("give(").next().unwrap().click();
    harness.run_steps(4);
    assert_eq!(harness.state().cur, Some(Target::Member("KilnInventory".into(), "give".into())));
    harness.query_all_by_label_contains("Back").next().expect("a Back button").click();
    harness.run_steps(4);
    assert_eq!(harness.state().cur, Some(inventory));
}
