use super::*;

fn two_artboards(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Paint {
    let mut paint = Paint::new(gpu, rs);
    paint.view.canvas_rect = ERect::from_min_size(pos2(50.0, 30.0), vec2(800.0, 600.0));
    (paint.view.zoom, paint.view.pan) = (1.0, vec2(150.0, 150.0));
    paint.view.page_px = vec2(400.0, 300.0);
    paint.board.board_on = true;
    paint.canvases.cur = Some(1);
    let rects = [(1, [0, 0]), (2, [500, 40])];
    for (id, at) in rects {
        paint.board.board_pos.insert(id, at);
        paint.board.all_rects.push((id, ERect::from_min_size(pos2(at[0] as f32, at[1] as f32), vec2(400.0, 300.0))));
    }
    paint.see_canvases();
    paint
}

/// The name tab stands on an edge of its canvas at every turn, flipped or not, outside the picture, and its name leans
/// by at most 45 degrees.
#[test]
fn name_tabs_stay_on_their_canvas_when_the_view_is_turned_or_flipped() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut paint = two_artboards(&gpu, &rs);
    for step in 0..48 {
        if step == 24 {
            paint.mirror_view();
        }
        for (id, r) in paint.board.board_rects.clone() {
            let (head, corners) = (paint.header_of(r), paint.board_corners(r));
            let what = format!("canvas {id}, step {step}: {head:?} on {corners:?}");
            assert!(head.angle.abs() <= std::f32::consts::FRAC_PI_4 + 0.001, "{what}");
            for end in [head.point(0.0, 0.0), head.point(head.width, 0.0)] {
                assert!(corners.iter().any(|c| c.distance(end) < 0.05), "both ends are corners of the canvas; {what}");
            }
            let middle = head.point(head.width * 0.5, HEAD * 0.5);
            assert!(head.contains(middle) && paint.over_header(middle), "{what}");
            assert!(!paint.board_hit(r, middle), "the tab is beside the picture, not over it; {what}");
            assert!(!head.contains(head.point(head.width * 0.5, HEAD + 1.0)) && !head.contains(head.point(-1.0, 1.0)), "{what}");
        }
        paint.rotate_view(ROTATE_STEP);
    }
}

/// A turned tab is dragged from its very edge, slowly, outward: the pointer leaves the tab before egui calls it a drag.
/// The empty corner of its bounds takes nothing.
#[test]
fn a_turned_name_tab_is_dragged_from_its_edge() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = two_artboards(&gpu, &rs);
    paint.rotate_view(ROTATE_STEP);
    let head = paint.header_of(paint.board.board_rects[0].1);
    let cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1000.0, 700.0)).build_ui_state(
        |ui, paint: &mut Paint| {
            // As `place_on_board` does each frame.
            for (id, r) in &mut paint.board.all_rects {
                let at = paint.board.board_pos[&*id];
                *r = ERect::from_min_size(pos2(at[0] as f32, at[1] as f32), r.size());
            }
            paint.see_canvases();
            paint.board_ui(ui, &cx);
        },
        paint,
    );
    let drag = |h: &mut egui_kittest::Harness<Paint>, x: f32, y: f32| {
        h.hover_at(head.point(x, y));
        h.step();
        h.drag_at(head.point(x, y));
        h.step();
        for up in [2.0, 4.0, 6.0, 20.0, 40.0] {
            h.hover_at(head.point(x, y + up));
            h.step();
        }
        h.drop_at(head.point(x, y + 40.0));
        h.step();
    };
    // Above the low end of the tab: inside its bounds, not on it.
    drag(&mut h, head.width - 20.0, HEAD + 6.0);
    assert_eq!(h.state().board.board_pos[&1], [0, 0], "a press beside the tab moves nothing");
    drag(&mut h, 200.0, HEAD - 1.0);
    let moved = h.state().board.board_pos[&1];
    assert!(moved[0].abs() <= 1 && (-40..=-25).contains(&moved[1]), "the canvas moves along its own up, as the pointer did: {moved:?}");
    assert_eq!(h.state().board.board_pos[&2], [500, 40]);
    assert_eq!((h.state().board.head_held, h.state().board.board_acc), (None, egui::Vec2::ZERO));
}

// QA-0287: a new node out of sight moves the view and leaves the zoom.
#[test]
fn a_view_moves_no_more_than_it_must() {
    let area = |x: f32, y: f32, w: f32, h: f32| ERect::from_min_size(pos2(x, y), vec2(w, h));
    let view = area(0.0, 0.0, 1000.0, 800.0);
    assert_eq!(into_view(area(100.0, 100.0, 200.0, 200.0), view), vec2(0.0, 0.0), "already in sight");
    assert_eq!(into_view(area(100.0, 900.0, 200.0, 200.0), view), vec2(0.0, -300.0 - HEAD), "below");
    assert_eq!(into_view(area(-500.0, 100.0, 200.0, 200.0), view), vec2(500.0 + HEAD, 0.0), "to the left");
    assert_eq!(into_view(area(100.0, 100.0, 200.0, 2000.0), view), vec2(0.0, -100.0 + HEAD), "too tall: its top");
}
