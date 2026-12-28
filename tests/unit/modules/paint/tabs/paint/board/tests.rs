use super::*;

/// The name tab stands on an edge of its canvas at every turn, flipped or not, outside the picture, and its name leans
/// by at most 45 degrees.
#[cfg(feature = "m-engine")]
#[test]
fn name_tabs_stay_on_their_canvas_when_the_view_is_turned_or_flipped() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut paint = Paint::new(&gpu, &rs);
    paint.view.canvas_rect = ERect::from_min_size(pos2(50.0, 30.0), vec2(800.0, 600.0));
    paint.view.page_px = vec2(400.0, 300.0);
    paint.board.board_on = true;
    paint.canvases.cur = Some(1);
    let rects = [(1, [0, 0]), (2, [500, 40])];
    for (id, at) in rects {
        paint.board.board_pos.insert(id, at);
        paint.board.board_rects.push((id, ERect::from_min_size(pos2(at[0] as f32, at[1] as f32), vec2(400.0, 300.0))));
    }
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
