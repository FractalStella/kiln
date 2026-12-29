use super::*;

fn settle(turns: &mut [f32], turned: usize) -> usize {
    let mut frames = 0;
    while advance(turns, turned, None, 1.0 / 60.0) {
        assert!(turns.windows(2).all(|p| p[0] >= p[1]), "a leaf passed through the one before it: {turns:?}");
        frames += 1;
        assert!(frames < 600, "still turning: {turns:?}");
    }
    frames
}

#[test]
fn pages_turn_one_after_another_and_never_through_each_other() {
    let mut turns = [0.0; 12];
    let one = settle(&mut turns, 1);
    assert_eq!((turns[0], turns[1]), (1.0, 0.0));
    let all = settle(&mut turns, 12);
    assert!(turns.iter().all(|t| *t == 1.0));
    assert!(all < one * 4, "many pages do not take long: {all} frames, one takes {one}");
    settle(&mut turns, 3);
    assert_eq!(turns.iter().sum::<f32>(), 3.0);
}

/// Turning back while pages are still on their way.
#[test]
fn a_change_of_mind_halfway_settles_too() {
    let mut turns = [0.0; 6];
    for _ in 0..25 {
        advance(&mut turns, 6, None, 1.0 / 60.0);
    }
    settle(&mut turns, 2);
    assert_eq!(turns, [1.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_held_page_waits_for_the_hand() {
    let mut turns = [0.3, 0.0];
    advance(&mut turns, 0, Some(0), 1.0);
    assert_eq!(turns, [0.3, 0.0]);
}

#[test]
fn a_page_follows_the_hand_from_where_it_is_held() {
    assert_eq!(turn_at(0.8, 0.8), 0.0);
    assert!((turn_at(0.8, 0.0) - 0.5).abs() < 0.001);
    assert_eq!(turn_at(0.8, -0.9), 1.0);
    assert_eq!(turn_at(-0.8, -0.8), 1.0, "a turned page starts turned");
}

#[test]
fn the_place_names_the_pages_that_show() {
    assert_eq!([place(8, 0), place(8, 2), place(8, 4)], ["Page 1 of 8", "Pages 4–5 of 8", "Page 8 of 8"]);
}

#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole tab headless, run by tools/test.sh window"]
fn the_preview_opens_turns_and_closes() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (mut paint, mut shared) = (Paint::new(&gpu, &rs), Shared::default());
    let ids = super::super::links_ui::tests::sample_book(&mut paint, &mut TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 }, 4);
    paint.select_tex(ids[0]);
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1200.0, 800.0)).build_ui_state(
        |ui, (paint, shared): &mut (Paint, Shared)| paint.ui(ui, &mut TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 }),
        (paint, shared),
    );
    h.run_steps(3);
    h.state_mut().0.toggle_preview();
    h.run_steps(3);
    let turned = |h: &egui_kittest::Harness<(Paint, Shared)>| h.state().0.preview.shown.as_ref().unwrap().turned;
    assert_eq!(turned(&h), 0);
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(2);
    assert_eq!(turned(&h), 1);
    h.key_press(egui::Key::End);
    h.run_steps(2);
    assert_eq!(turned(&h), 4);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().0.preview.open && h.state().0.preview.shown.is_none());
}

#[cfg(feature = "m-engine")]
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_booklet() {
    for (name, turned, part) in [("cover", 0, 0.0), ("open", 2, 0.0), ("turning", 2, 0.42)] {
        crate::test_support::shots::window(&format!("paint_booklet_{name}"), |gpu, rs| {
            let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
            let ids = super::super::links_ui::tests::sample_book(&mut paint, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, 8);
            paint.select_tex(ids[0]);
            paint.preview.open = true;
            move |ui, gpu, rs| {
                if let Some(p) = &mut paint.preview.shown {
                    p.turned = turned;
                    p.turns = (0..p.turns.len()).map(|i| if i < turned { 1.0 } else { 0.0 }).collect();
                    if part > 0.0 {
                        p.turns[turned] = part;
                        p.hold = None;
                    }
                }
                paint.ui(ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.0 });
            }
        });
    }
}
