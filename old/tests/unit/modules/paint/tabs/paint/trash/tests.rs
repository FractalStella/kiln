use super::super::blanks::tests::{Bench, bench, new_canvas};
use super::super::*;
use super::*;
use crate::modules::{Shared, mailbox};
use egui_kittest::kittest::Queryable as _;

/// Deletes the canvas in front, as its dialog does.
fn delete(h: &mut Bench, gpu: &Gpu, rs: &egui_wgpu::RenderState) -> u32 {
    let (paint, shared) = h.state_mut();
    let id = paint.canvases.cur.unwrap();
    let tab = paint.canvases.open.iter().position(|o| *o == id);
    paint.take_out(&mut TabCtx { gpu, rs, shared, dt: 0.016 }, vec![Gone { id, tab }]);
    h.run_steps(3);
    id
}

#[test]
fn a_deleted_canvas_is_saved_and_comes_back_with_its_layers() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let id = new_canvas(&mut h);
    let d = h.state_mut().0.canvases.docs.get_mut(&id).unwrap();
    d.buf.px[..4].copy_from_slice(&[9, 8, 7, 255]);
    d.buf.dirty = Some(d.buf.full());
    Paint::mark_changed(d);
    h.state_mut().0.rules.guides.insert(id, guides::Guides { v: vec![5.0], ..Default::default() });
    h.state_mut().0.joined.links.set_role(id, crate::gfx::booklet::pages::Role::Cover);
    delete(&mut h, &gpu, &rs);
    let (paint, shared) = h.state_mut();
    assert!(shared.texture(id).is_none() && shared.put_by.contains(&id) && paint.canvases.trash.contains_key(&id));

    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 };
    let files: HashMap<String, Vec<u8>> = paint.save_entries(&mut cx).into_iter().collect();
    let mut again = Paint::new(&gpu, &rs);
    again.load_entries(&files, &mut cx);
    assert!(!again.canvases.kept.contains_key(&id) && again.rules.guides.is_empty(), "nothing of it is among the others");
    again.restore(&mut cx, id);
    assert_eq!(again.canvases.cur, Some(id));
    assert_eq!(again.joined.links.role(id), crate::gfx::booklet::pages::Role::Cover);
    let back = again.load_doc(&cx, id).unwrap();
    assert_eq!(back.stack.list.len(), 2, "with its layers");
    assert_eq!(back.stack.flat(&back.buf)[..4], [9, 8, 7, 255]);
    assert!(again.rules.guides.contains_key(&id));
}

#[test]
fn a_restored_canvas_takes_another_number_when_its_own_is_taken() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    new_canvas(&mut h);
    let id = delete(&mut h, &gpu, &rs);
    let (paint, shared) = h.state_mut();
    let mut other = shared.textures[0].clone();
    other.id = id;
    shared.textures.push(other);
    paint.restore(&mut TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 }, id);
    let new = paint.canvases.cur.unwrap();
    assert!(new != id && shared.texture(new).is_some());
    assert_eq!(paint.canvases.docs[&new].id, new);
}

#[test]
fn deleted_canvases_go_for_good_after_thirty_days() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let old = About { when: crate::util::time::unix_now() - (KEPT_DAYS + 1) * DAY, ..Default::default() };
    let new = About { when: crate::util::time::unix_now() - DAY, ..Default::default() };
    let (paint, shared) = h.state_mut();
    let files = [("trash/71.png".to_string(), crate::imgfmt::png(1, 1, &[255; 4], image::ExtendedColorType::Rgba8).unwrap())].into();
    paint.load_trash([(70, old), (71, new)].into(), &files, &mut TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 });
    assert_eq!(paint.canvases.trash.keys().copied().collect::<Vec<_>>(), [71]);
    assert!(shared.next_id >= 71, "no new canvas takes its number");
}

#[test]
fn the_key_restores_the_canvas_deleted_last() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let first = h.state().0.canvases.cur.unwrap();
    let id = new_canvas(&mut h);
    delete(&mut h, &gpu, &rs);
    assert_eq!(h.state().0.canvases.open, [first]);
    // As the shell does for the key.
    h.state_mut().0.queued.push(actions::REOPEN_CANVAS.id);
    h.run_steps(3);
    assert_eq!(h.state().0.canvases.open, [first, id]);
    assert_eq!(h.state().0.canvases.cur, Some(id));
}

#[test]
fn the_cross_on_a_canvas_deletes_it_and_leaves_the_list_open() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let id = new_canvas(&mut h);
    h.state_mut().1.rename_texture(id, "Lantern");
    h.run_steps(2);
    h.get_by_label("Canvas list").click();
    h.run_steps(4);
    h.get_by_label("Delete Lantern").click();
    h.run_steps(4);
    let (paint, shared) = h.state();
    assert!(shared.texture(id).is_none() && paint.canvases.trash.contains_key(&id));
    assert!(h.query_by_label("New canvas…").is_some(), "the list is still open");
}

#[test]
fn the_list_restores_and_undo_puts_back() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let kept = new_canvas(&mut h);
    let id = new_canvas(&mut h);
    delete(&mut h, &gpu, &rs);
    mailbox::post(actions::TAB, PUT_BACK, String::new());
    h.run_steps(3);
    assert_eq!(h.state().0.canvases.cur, Some(id));
    delete(&mut h, &gpu, &rs);
    h.get_by_label("Canvas list").click();
    h.run_steps(4);
    h.get_by_label_contains("Deleted").click();
    // The list scrolls to what was unfolded.
    h.run_steps(60);
    h.get_by_label("Restore").click();
    h.run_steps(4);
    let (paint, shared) = h.state();
    assert!(shared.texture(id).is_some() && paint.canvases.open.contains(&id) && shared.texture(kept).is_some());
}

#[test]
fn the_menus_in_the_list_open_and_leave_it_open() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let id = new_canvas(&mut h);
    h.state_mut().1.rename_texture(id, "Lantern");
    h.run_steps(2);
    h.get_by_label("Canvas list").click();
    h.run_steps(4);
    h.get_by_label_contains("Last used").click();
    h.run_steps(4);
    h.get_by_label("Name").click();
    h.run_steps(4);
    assert!(h.query_by_label("Oldest first").is_none(), "the menu went");
    h.get_by_label("View: Tiles").click();
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Stroke").next().is_some());
    // The tile, which is drawn after anything else of the same name.
    h.get_all_by_label("Lantern").last().unwrap().click_secondary();
    h.run_steps(4);
    let count = h.state().1.textures.len();
    h.get_by_label("Duplicate").click();
    h.run_steps(4);
    assert_eq!(h.state().1.textures.len(), count + 1);
    assert!(h.query_by_label("New canvas…").is_some(), "the list is still open");
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_canvas_list() {
    crate::test_support::shots::window("paint_canvas_list", |gpu, rs| {
        let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
        let mut cx = TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 };
        let now = crate::util::time::unix_now();
        let names =
            ["Rooftop portrait", "Yuzu", "Poison heart", "thumbnail no text", "Campfire", "canvas_8", "canvas_4", "canvas_1", "canvas_2"];
        for (k, name) in names.into_iter().enumerate() {
            let side: usize = if k % 3 == 2 { 64 } else { 256 };
            let mut px = vec![255; side * side * 4];
            // The last two are blank.
            for (i, p) in px.chunks_exact_mut(4).enumerate().filter(|_| k < 7) {
                let (x, y) = (i % side, i / side);
                p.copy_from_slice(&[(x * 255 / side) as u8, (k * 36) as u8, (y * 255 / side) as u8, 255]);
            }
            let id = paint.add_tex(&mut cx, name, side as i32, side as i32, px);
            paint.canvases.used.insert(id, now - k as i64 * DAY);
        }
        let ids = paint.canvases.open.clone();
        paint.select_tex(ids[0]);
        paint.take_out(&mut cx, vec![Gone { id: ids[6], tab: None }]);
        move |ui, gpu, rs| {
            let mut cx = TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 };
            paint.ui(ui, &mut cx);
            // The menu of the canvas button, held open.
            egui::Area::new(egui::Id::unique("shot_canvas_list")).fixed_pos(pos2(420.0, 80.0)).order(egui::Order::Foreground).show(
                ui.ctx(),
                |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        // As a menu does: egui gives a new area 400 points at most.
                        ui.set_max_height(crate::ui::menu::work_area(ui.ctx()).height());
                        paint.gallery(ui, &mut cx, &mut None);
                    });
                },
            );
        }
    });
}
