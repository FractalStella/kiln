use super::super::links_ui::tests::paint_ui;
use super::super::*;
use super::*;
use crate::modules::Shared;
use egui_kittest::kittest::Queryable as _;

pub(in crate::modules::paint::tabs::paint) type Bench<'a> = egui_kittest::Harness<'a, (Paint, Shared)>;

const SIDE: usize = 64;

/// Paint with one canvas that has a dot on it.
pub(in crate::modules::paint::tabs::paint) fn bench<'a>(gpu: &'a Gpu, rs: &'a egui_wgpu::RenderState) -> Bench<'a> {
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
pub(in crate::modules::paint::tabs::paint) fn new_canvas(h: &mut Bench) -> u32 {
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    h.run_steps(3);
    h.get_by_label("Create canvas").click();
    h.run_steps(3);
    h.state().0.canvases.cur.unwrap()
}

#[test]
fn only_a_canvas_with_nothing_on_it_is_blank() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut h = bench(&gpu, &rs);
    let drawn = h.state().0.canvases.cur.unwrap();
    let id = new_canvas(&mut h);
    let blank = |h: &mut Bench, id: u32| {
        let (paint, shared) = h.state_mut();
        paint.is_blank(&TabCtx { gpu: &gpu, rs: &rs, shared, dt: 0.016 }, id)
    };
    assert!(blank(&mut h, id) && !blank(&mut h, drawn));
    h.state_mut().0.joined.links.connect(End::Canvas(drawn), End::Canvas(id)).unwrap();
    assert!(!blank(&mut h, id), "it is a page of a booklet");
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
