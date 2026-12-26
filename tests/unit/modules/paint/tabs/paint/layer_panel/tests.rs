use super::thumbs::{THUMB_EVERY, ThumbWait, thumb_wait};
use super::*;
#[test]
fn a_dragged_layer_drops_on_the_row_under_the_pointer_and_clamps_past_the_ends() {
    let row = |k: usize, top: f32| (k, egui::Rect::from_min_size(egui::pos2(0.0, top), egui::vec2(100.0, 40.0)));
    let rows = [row(2, 0.0), row(1, 40.0), row(0, 80.0)];
    assert_eq!(drop_slot(&rows, -30.0), Some(2));
    assert_eq!(drop_slot(&rows, 10.0), Some(2));
    assert_eq!(drop_slot(&rows, 41.0), Some(1));
    assert_eq!(drop_slot(&rows, 119.0), Some(0));
    assert_eq!(drop_slot(&rows, 500.0), Some(0));
    assert_eq!(drop_slot(&[], 5.0), None);
}
#[test]
fn a_drop_on_a_folder_goes_inside_from_the_lower_half_and_over_it_from_the_upper_half() {
    use layers::Place;
    assert_eq!(drop_place(true, true, true), Place::Into);
    assert_eq!(drop_place(true, false, false), Place::Above);
    assert_eq!(drop_place(false, true, true), Place::Above);
    assert_eq!(drop_place(false, false, false), Place::Below);
}

#[test]
fn menu_labels_count_the_picked_layers() {
    assert_eq!(for_picks("Delete", 1, "layer"), "Delete layer");
    assert_eq!(for_picks("Group", 3, "folder"), "Group 3 layers");
}

#[test]
fn a_menu_acts_on_every_pick_only_from_a_picked_row() {
    assert_eq!(targets(&[4, 7], 7), vec![4, 7]);
    assert_eq!(targets(&[4, 7], 9), vec![9]);
    assert_eq!(targets(&[4], 4), vec![4]);
}

#[test]
fn shift_click_picks_every_listed_row_between() {
    let rows = [9, 5, 3, 1];
    assert_eq!(crate::util::list::range_between(&rows, 5, 1), vec![5, 3, 1]);
    assert_eq!(crate::util::list::range_between(&rows, 1, 9), vec![9, 5, 3, 1]);
    assert_eq!(crate::util::list::range_between(&rows, 2, 3), vec![3], "a current layer folded away picks the clicked row alone");
}
#[test]
fn a_changing_preview_is_remade_at_most_every_quarter_second() {
    use std::time::Duration;
    assert_eq!(thumb_wait(3, Duration::from_millis(10), 3), ThumbWait::Ready);
    assert_eq!(thumb_wait(3, Duration::from_millis(100), 4), ThumbWait::Later(THUMB_EVERY - Duration::from_millis(100)));
    assert_eq!(thumb_wait(3, THUMB_EVERY, 4), ThumbWait::Remake);
}

/// The Layer menu and the frames change layers as the panel's buttons do: a filter still open goes first, so its preview
/// is not left in the layer with no undo step.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn the_layer_menu_leaves_no_filter_preview_behind() {
    use crate::modules::paint::tabs::paint::adjust;
    use crate::modules::{Shared, TabCtx};
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 32, 32, [0u8, 0, 255, 255].repeat(32 * 32));
    let mut doc = paint.load_doc(&cx, id);
    let ctx = egui::Context::default();
    let clean = doc.as_ref().unwrap().buf.px.clone();
    paint.adjust.hsbc = [90.0, 0.0, 0.0, 0.0];
    paint.adjust_open(doc.as_mut().unwrap(), adjust::Kind::HueSat);
    paint.adjust_tick(&ctx, &mut doc);
    let d = doc.as_mut().unwrap();
    assert_ne!(d.buf.px, clean, "the preview shows");
    let k = d.stack.active;
    paint.layer_menu(&ctx, d, Menu::Above, k, &[]);
    assert!(paint.live.is_none());
    assert_eq!(d.stack.pixels(k, &d.buf).px, clean, "the layer under the new one is as it was");
}

/// Delete with the pointer over the Layers panel is the layer's, and never erases its pixels.
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn delete_over_the_layers_asks_for_the_layer_and_keeps_its_pixels() {
    use crate::modules::{Shared, TabCtx};
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 4, 4, [0u8, 0, 255, 255].repeat(4 * 4));
    let mut doc = paint.load_doc(&cx, id).unwrap();
    let before = doc.buf.px.clone();
    paint.select_all(&mut doc);
    paint.queued.push("erase_selection");
    paint.layer_list.under_pointer = true;
    paint.run_queued(Some(&mut doc));
    assert!(paint.layer_list.delete_wanted);
    assert_eq!(doc.buf.px, before);
    paint.layer_list.delete_wanted = false;
    paint.queued.push("erase_selection");
    paint.run_queued(Some(&mut doc));
    assert!(!paint.layer_list.delete_wanted, "away from the panel it is the picture's again");
    assert_ne!(doc.buf.px, before);
}

#[test]
fn delete_counts_as_pressed_after_an_action_took_it() {
    let press = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    let seen = |key| {
        let ctx = egui::Context::default();
        let mut seen = false;
        let _ = ctx.run_ui(egui::RawInput { events: vec![press(key)], ..Default::default() }, |ui| {
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
            seen = delete_pressed(ui.ctx());
        });
        seen
    };
    assert!(seen(egui::Key::Delete));
    assert!(!seen(egui::Key::Enter), "Enter in the command palette is not Delete");
}
