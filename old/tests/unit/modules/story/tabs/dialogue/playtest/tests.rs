use super::*;
use egui_kittest::{Harness, kittest::Queryable};

type H = Harness<'static, DialogueTab>;

fn playing(size: egui::Vec2) -> H {
    let mut story = DialogueTab::new();
    make_sample(&mut story.d, &mut |_, _| 1);
    story.fix_refs();
    story.start_test(false);
    story.stage.shown = 1e9;
    let mut h: H = Harness::builder()
        .with_size(size)
        .with_context_setup(|c| {
            c.set_fonts(theme::fonts(true));
            theme::apply(c);
        })
        .build_ui_state(|ui, t: &mut DialogueTab| t.playtest(ui), story);
    h.run_steps(3);
    h
}

#[test]
fn the_columns_fill_the_panel() {
    assert_eq!(columns(1000.0).iter().sum::<f32>() + 2.0 * size::GAP_L, 1000.0);
    assert!(columns(0.0).iter().all(|w| *w >= 0.0));
}

#[test]
fn space_goes_on_and_back_undoes_it() {
    let mut h = playing(vec2(1000.0, 200.0));
    let first = h.state().stage.full.clone();
    assert!(!first.is_empty());
    h.key_press(egui::Key::Space);
    h.run_steps(2);
    assert_eq!(h.state().past.len(), 1);
    h.get_by_label("Back").click();
    h.run_steps(2);
    assert!(h.state().past.is_empty());
    assert_eq!(h.state().stage.full, first);
}

#[test]
fn a_click_on_the_scene_goes_on() {
    let mut h = playing(vec2(1000.0, 200.0));
    h.get_by_label("Continue the scene").click();
    h.run_steps(2);
    assert_eq!(h.state().past.len(), 1);
}

#[test]
fn a_number_picks_an_answer() {
    let mut h = playing(vec2(1000.0, 200.0));
    h.state_mut().stage.choices = vec!["Yes".into(), "No".into()];
    h.key_press(egui::Key::Num3);
    h.run_steps(2);
    assert!(h.state().past.is_empty(), "there is no third answer");
    h.key_press(egui::Key::Num2);
    h.run_steps(2);
    assert_eq!(h.state().past.len(), 1);
}

#[test]
fn nothing_overlaps_in_a_wide_or_a_narrow_panel() {
    for size in [vec2(1000.0, 200.0), vec2(328.0, 500.0)] {
        let mut h = playing(size);
        h.state_mut().stage.choices = vec!["Where is the fuel?".into(), "Is anyone else here?".into()];
        h.state_mut().stage.tags = vec!["mood=sad".into()];
        h.run_steps(2);
        let bad = crate::theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "{size:?}: {bad:?}");
    }
}

/// Puts the play test at the first choice of the conversation, as "From the selected node" does.
fn at_a_choice(story: &mut DialogueTab) {
    let choice = story.d.graphs[0].nodes.iter().find(|n| n.ty == Ty::Choice).unwrap();
    story.sel = choice.id.clone();
    story.start_test(true);
}

#[test]
fn a_test_can_start_at_a_choice() {
    let mut story = DialogueTab::new();
    make_sample(&mut story.d, &mut |_, _| 1);
    story.fix_refs();
    at_a_choice(&mut story);
    assert!(story.stage.active && !story.stage.choices.is_empty());
    story.advance();
    assert!(story.past.is_empty(), "nothing went on, so there is nothing to go back to");
}
