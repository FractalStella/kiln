use super::thumbs::{THUMB_EVERY, ThumbWait, thumb_wait};
use super::*;
#[test]
fn the_mode_menu_offers_every_blend_mode_once() {
    let mut all: Vec<usize> = MODE_GROUPS.iter().flat_map(|g| g.iter()).map(|m| *m as usize).collect();
    all.sort_unstable();
    assert_eq!(all, (0..layers::MODES.len()).collect::<Vec<_>>());
}

#[test]
fn the_line_under_a_name_says_how_the_layer_shows() {
    let mut s = layers::Stack::default();
    assert_eq!(look_line(&s.list[0], None).0, "100 % Normal");
    (s.list[0].mode, s.list[0].opacity) = (1, 0.6);
    assert_eq!(look_line(&s.list[0], None).0, "60 % Multiply");
    (s.list[0].mode, s.list[0].opacity, s.list[0].folder) = (0, 1.0, true);
    assert_eq!(look_line(&s.list[0], None).0, "100 % Pass through");
}

#[test]
fn the_line_of_a_linked_layer_says_where_it_is_edited() {
    let mut s = layers::Stack::default();
    let l = &mut s.list[0];
    let from = super::super::links::End::Canvas(7);
    (l.linked, l.wired) = (Some(layers::Linked::new(from, Default::default(), (4, 4), (4, 4))), true);
    let line = |s: &layers::Stack, canvas| look_line(&s.list[0], Some(&Origin { canvas, name: "Sketch".into() })).0;
    assert_eq!(line(&s, Some(7)), "Edited on Sketch · 100 % Normal");
    assert_eq!(line(&s, None), "Made by Sketch · 100 % Normal");
    s.list[0].guide = true;
    assert_eq!(line(&s, Some(7)), "Guide · Edited on Sketch · 100 % Normal");
    (s.list[0].guide, s.list[0].wired) = (false, false);
    assert_eq!(look_line(&s.list[0], None).0, "Was linked · 100 % Normal", "its wire is gone");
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
    paint.adjust_open(doc.as_mut().unwrap(), adjust::Kind::HueSat);
    paint.adjust.hsbc = [90.0, 0.0, 0.0, 0.0];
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
            seen = crate::ui::key_list::went_down(ui.ctx(), egui::Key::Delete);
        });
        seen
    };
    assert!(seen(egui::Key::Delete));
    assert!(!seen(egui::Key::Enter), "Enter in the command palette is not Delete");
}

/// A picture of the Layers panel for `tools/shots.sh`, in a dock as wide as it starts and in the narrowest one: clipped
/// layers, folders, blend modes; then its list of blend modes, and two layers being dragged into a folder.
#[test]
#[ignore = "screenshots: run by tools/shots.sh"]
fn shots_layers() {
    use crate::modules::{Shared, TabCtx};
    use crate::test_support::shots;
    let (gpu, rs) = shots::gpu();
    let size = shots::SIZES[0];
    let Some(dir) = shots::dir(size) else { return };
    for (width, name) in [(size::DOCK_SIDE.default, "wide"), (size::DOCK_SIDE.min, "narrow")] {
        let mut shared = Shared::default();
        let mut paint = Paint::new(&gpu, &rs);
        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
        let id = paint.add_tex(&mut cx, "layers", 64, 64, [210u8, 190, 170, 255].repeat(64 * 64));
        let mut doc = paint.load_doc(&cx, id).unwrap();
        paint.canvases.cur = Some(id);
        let spot = |k: usize| -> Vec<u8> {
            (0..64 * 64).flat_map(|i| [(k * 40) as u8, 90, 160, if (i % 64) / 8 % 3 == k % 3 { 255 } else { 0 }]).collect()
        };
        let layers = [
            ("Skin", 0, 1.0, false),
            ("Skin shade", 1, 0.6, true),
            ("Blush on both cheeks", 10, 1.0, true),
            ("Hair", 0, 1.0, false),
            ("Hair light", 23, 0.45, true),
            ("Line art", 0, 1.0, false),
        ];
        for (k, (name, mode, opacity, clipped)) in layers.into_iter().enumerate() {
            doc.stack.add(&mut doc.buf, Some(spot(k)), Some(name.into()));
            let l = &mut doc.stack.list[k + 1];
            (l.mode, l.opacity, l.clipped) = (mode, opacity, clipped);
        }
        let uid = |d: &Doc, name: &str| d.stack.list.iter().find(|l| l.name == name).unwrap().uid;
        let face = [uid(&doc, "Skin"), uid(&doc, "Skin shade"), uid(&doc, "Blush on both cheeks")];
        doc.stack.group(&mut doc.buf, &face);
        let k = doc.stack.list.iter().position(|l| l.name == "Hair").unwrap();
        doc.stack.switch(&mut doc.buf, k);
        doc.stack.add_correction(&mut doc.buf, layers::Correction::new(Kind::Curves, &Params::default()).unwrap());
        let k = doc.stack.active;
        doc.stack.list[k].clipped = true;
        let k = doc.stack.list.iter().position(|l| l.name == "Hair light").unwrap();
        doc.stack.switch(&mut doc.buf, k);
        paint.layer_list.layer_marks = [uid(&doc, "Hair"), uid(&doc, "Line art")].into();
        paint.layer_list.layer_marks_doc = Some(id);
        let mut driver = shots::Driver::themed(&rs, size);
        let mut draw = |ui: &mut egui::Ui| {
            ui.painter().rect_filled(ui.max_rect(), 0.0, crate::theme::BACKGROUND);
            let dock = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(width, 460.0));
            ui.painter().rect_filled(dock, 0.0, crate::theme::DOCK);
            let inner = egui::UiBuilder::new().max_rect(dock.shrink2(egui::vec2(size::INSET, 0.0)));
            paint.layer_panel(&mut ui.new_child(inner), &mut doc);
        };
        driver.run(8, vec![], &mut draw);
        driver.save(&dir.join(format!("window_paint_layers_{name}.png")));
        let place = |driver: &shots::Driver, label: &str| driver.nodes().into_iter().find(|n| n.label == label).map(|n| n.rect.center());
        if let Some(at) = place(&driver, "Lighter colour") {
            driver.click(at, egui::PointerButton::Primary, &mut draw);
            driver.save(&dir.join(format!("window_paint_layers_{name}_modes.png")));
            driver.escape(&mut draw);
        }
        let (Some(hair), Some(folder)) = (place(&driver, "Hair"), place(&driver, "Folder 1")) else {
            panic!("the rows are named: {:?}", driver.nodes());
        };
        let press =
            egui::Event::PointerButton { pos: hair, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() };
        driver.run(1, vec![egui::Event::PointerMoved(hair), press], &mut draw);
        driver.run(2, vec![egui::Event::PointerMoved(hair + egui::vec2(0.0, 20.0))], &mut draw);
        driver.run(4, vec![egui::Event::PointerMoved(folder)], &mut draw);
        driver.save(&dir.join(format!("window_paint_layers_{name}_drag.png")));
        // The settings of the correction layer.
        paint.layer_list.layer_drag = None;
        let k = doc.stack.list.iter().position(|l| l.correction.is_some()).unwrap();
        doc.stack.switch(&mut doc.buf, k);
        let mut driver = shots::Driver::themed(&rs, size);
        let mut draw = |ui: &mut egui::Ui| {
            let dock = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(width, 460.0));
            ui.painter().rect_filled(dock, 0.0, crate::theme::DOCK);
            paint.layer_settings_page(&mut ui.new_child(egui::UiBuilder::new().max_rect(dock)), &mut doc);
        };
        driver.run(8, vec![], &mut draw);
        driver.save(&dir.join(format!("window_paint_layers_{name}_settings.png")));
    }
}
