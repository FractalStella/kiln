use super::super::links_ui::tests::paint_ui;
use super::super::*;
use super::*;
use crate::modules::{Shared, mailbox};
use egui_kittest::kittest::Queryable as _;

type Bench<'a> = egui_kittest::Harness<'a, (Paint, Shared)>;

const SIDE: usize = 64;

/// Paint with one canvas that has a dot on it.
fn bench<'a>(gpu: &'a Gpu, rs: &'a egui_wgpu::RenderState) -> Bench<'a> {
    let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
    let mut px = vec![255; SIDE * SIDE * 4];
    px[0] = 0;
    paint.add_tex(&mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, "drawn", SIDE as i32, SIDE as i32, px);
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1400.0, 900.0)).build_ui_state(
        |ui, (paint, shared): &mut (Paint, Shared)| {
            paint_ui(ui, paint, &mut TabCtx { gpu, rs, shared, dt: 0.016 });
            // As the shell does after a tab was drawn.
            shared.sync_events();
        },
        (paint, shared),
    );
    h.run_steps(3);
    h
}

/// A canvas from the New canvas window, as the user makes one.
fn new_canvas(h: &mut Bench) -> u32 {
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    h.run_steps(3);
    h.get_by_label("Create canvas").click();
    h.run_steps(3);
    let id = h.state().0.canvases.cur.unwrap();
    assert!(h.state().0.canvases.fresh.contains(&id), "it was never drawn on");
    id
}

fn close(h: &mut Bench, id: u32) {
    let (paint, _) = h.state_mut();
    let tab = paint.canvases.open.iter().position(|o| *o == id).unwrap();
    paint.canvases.open.remove(tab);
    let place = paint.board.board_pos.get(&id).copied();
    paint.canvases.closed.push(Closed { id, tab: Some(tab), place });
    let other = paint.canvases.open[0];
    paint.select_tex(other);
    h.run_steps(3);
}

fn there(h: &Bench, id: u32) -> bool {
    h.state().1.texture(id).is_some()
}

#[test]
fn a_new_canvas_closed_blank_goes_and_undo_brings_it_back() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let id = new_canvas(&mut h);
    let name = h.state().1.texture(id).unwrap().name.clone();
    close(&mut h, id);
    assert!(!there(&h, id), "nothing was on it");
    assert!(!h.state().0.canvases.docs.contains_key(&id));
    mailbox::post(actions::TAB, PUT_BACK, String::new());
    h.run_steps(3);
    let (paint, shared) = h.state();
    assert_eq!(shared.texture(id).map(|t| t.name.clone()), Some(name));
    assert_eq!(paint.canvases.cur, Some(id), "it is in front again");
    assert_eq!(paint.canvases.open.iter().position(|o| *o == id), Some(1), "in its old place");
    assert_eq!(paint.canvases.docs[&id].stack.list.len(), 2, "with its layers");
}

#[test]
fn closing_a_tab_with_the_mouse_removes_a_blank_canvas() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let id = new_canvas(&mut h);
    let name = h.state().1.texture(id).unwrap().name.clone();
    h.get_all_by_label(&name).next().unwrap().click_secondary();
    h.run_steps(3);
    h.get_by_label("Close tab").click();
    h.run_steps(4);
    assert!(!there(&h, id));
}

#[test]
fn a_canvas_with_anything_to_lose_stays_when_closed() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let drawn = h.state().0.canvases.cur.unwrap();

    let id = new_canvas(&mut h);
    let d = h.state_mut().0.canvases.docs.get_mut(&id).unwrap();
    d.stack.add(&mut d.buf, None, None);
    d.stack.track(true);
    close(&mut h, id);
    assert!(there(&h, id), "a layer was added");

    let id = new_canvas(&mut h);
    h.state_mut().0.joined.links.connect(End::Canvas(drawn), End::Canvas(id)).unwrap();
    close(&mut h, id);
    assert!(there(&h, id), "it is a page of a booklet");

    let id = new_canvas(&mut h);
    let shared = &mut h.state_mut().1;
    shared.seen_to = shared.next_id;
    close(&mut h, id);
    assert!(there(&h, id), "a material may use it");

    let id = new_canvas(&mut h);
    h.state_mut().0.canvases.fresh.clear();
    close(&mut h, id);
    assert!(there(&h, id), "it was in the project before: only the list offers it");
}

#[test]
fn several_removed_at_once_come_back_in_their_order() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let drawn = h.state().0.canvases.cur.unwrap();
    let (a, b) = (new_canvas(&mut h), new_canvas(&mut h));
    let paint = &mut h.state_mut().0;
    paint.canvases.open = vec![drawn];
    paint.canvases.closed = [(a, 0), (b, 1)].map(|(id, tab)| Closed { id, tab: Some(tab), place: None }).into();
    paint.select_tex(drawn);
    h.run_steps(3);
    assert!(!there(&h, a) && !there(&h, b));
    mailbox::post(actions::TAB, PUT_BACK, String::new());
    h.run_steps(3);
    assert_eq!(h.state().0.canvases.open, [a, b, drawn]);
}

#[test]
fn a_canvas_another_module_may_use_is_not_saved_as_untouched() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let id = new_canvas(&mut h);
    let fresh = |h: &mut Bench| {
        let (paint, shared) = h.state_mut();
        let files = paint.save_entries(&mut TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 });
        let state = &files.iter().find(|(name, _)| name == "state.json").unwrap().1;
        serde_json::from_slice::<Saved>(state).unwrap().fresh.contains(&id)
    };
    assert!(fresh(&mut h));
    let shared = &mut h.state_mut().1;
    shared.seen_to = shared.next_id;
    assert!(!fresh(&mut h), "Paint was not drawn since");
}

#[test]
fn the_list_offers_only_blank_canvases_and_deletes_the_ticked_ones() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let drawn = h.state().0.canvases.cur.unwrap();
    let (keep, go) = (new_canvas(&mut h), new_canvas(&mut h));
    h.state_mut().0.canvases.fresh.clear();
    {
        let (paint, shared) = h.state_mut();
        paint.ask_blanks(&TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 }, &mut None);
        let Some(Dialog::Blanks(rows)) = &mut paint.dialog else { panic!("no list") };
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), [keep, go]);
        rows[0].goes = false;
    }
    h.run_steps(3);
    h.get_by_label("Delete 1 canvas").click();
    h.run_steps(4);
    assert!(there(&h, drawn) && there(&h, keep) && !there(&h, go));
    assert!(h.state().0.canvases.open.contains(&h.state().0.canvases.cur.unwrap()));
}

#[test]
fn a_blank_stack_has_at_most_one_colour_under_clear_layers() {
    let paper = || layers::Stack::with_background(8, 8, vec![200; 8 * 8 * 4]);
    let (stack, buf) = paper();
    assert!(stack.blank(&buf));
    let (stack, mut buf) = paper();
    buf.px[7] = 1;
    assert!(!stack.blank(&buf), "a dot on the layer to draw on");
    let (mut stack, buf) = paper();
    stack.list[1].opacity = 0.5;
    assert!(!stack.blank(&buf), "a layer with a setting");
}

#[test]
#[ignore = "screenshots: set KILN_SHOTS and VK_ICD_FILENAMES (lavapipe) to run"]
fn shots_paint_blank_canvases() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (mut paint, mut shared) = (Paint::new(&gpu, &rs), Shared::default());
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    {
        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
        for name in ["canvas_1", "canvas_2", "canvas_4"] {
            paint.add_tex(&mut cx, name, 256, 256, vec![255; 256 * 256 * 4]);
        }
        paint.ask_blanks(&cx, &mut None);
    }
    crate::modules::forge::tabs::forge::shots::png(
        &rs,
        &ctx,
        (1600, 900),
        &std::path::Path::new(&dir).join("paint_blank_canvases.png"),
        |ui| {
            paint.ui(ui, &mut TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 });
        },
    );
}
