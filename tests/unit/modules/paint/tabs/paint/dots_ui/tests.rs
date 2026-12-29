use super::super::nodes::Kind;
use super::*;

/// Two canvases with room for names between them, the first one feeding a palette and a recolour node.
fn board(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> (Paint, u32) {
    let mut paint = Paint::new(gpu, rs);
    paint.view.canvas_rect = ERect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 900.0));
    (paint.view.zoom, paint.view.pan) = (1.0, vec2(150.0, 100.0));
    paint.view.page_px = vec2(400.0, 300.0);
    paint.board.board_on = true;
    paint.canvases.cur = Some(1);
    for (id, at) in [(1, [0, 0]), (2, [600, 40])] {
        paint.board.board_pos.insert(id, at);
        paint.board.board_rects.push((id, ERect::from_min_size(pos2(at[0] as f32, at[1] as f32), vec2(400.0, 300.0))));
    }
    let links = &mut paint.joined.links;
    let (palette, recolour) = (links.add_node(Kind::Palette, [0, 400], 220), links.add_node(Kind::Recolour, [300, 400], 220));
    links.connect(End::Canvas(1), End::Node(palette)).unwrap();
    links.connect(End::Canvas(2), End::Node(palette)).unwrap();
    links.connect(End::Node(palette), End::Node(recolour)).unwrap();
    (paint, palette)
}

/// Wires come in at the left and go out at the right, off every paper, however the view is turned; a flipped view
/// mirrors that with the rest of the board.
#[test]
fn dots_stand_beside_the_paper_at_every_turn() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (mut paint, _) = board(&gpu, &rs);
    for flip in [false, true] {
        for turn in 0..24 {
            paint.view.rot = turn as f32 * std::f32::consts::TAU / 24.0;
            paint.place_dots();
            for dot in &paint.joined.dots {
                assert_eq!(dot.out.x > 0.0, dot.way.goes_out() != flip, "turn {turn}, flipped {flip}: {dot:?}");
                if let End::Canvas(id) = dot.end {
                    assert!(!paint.board_hit(paint.board_rect(id).unwrap(), dot.at), "turn {turn}: {dot:?}");
                }
            }
        }
        paint.view.flip_view = true;
    }
}

/// A booklet read from right to left has its pins the other way round; its pictures still go out at the right.
#[test]
fn only_the_pins_follow_the_reading_direction() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (mut paint, _) = board(&gpu, &rs);
    paint.joined.links.right_to_left = true;
    paint.place_dots();
    let out = |way: Way| paint.joined.dots.iter().find(|d| d.end == End::Canvas(1) && d.way == way).unwrap().out.x;
    assert!(out(Way::Out) < 0.0 && out(Way::In) > 0.0 && out(Way::Give) > 0.0);
}

#[test]
fn a_dot_that_takes_many_has_a_row_for_each_wire_and_one_more() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (mut paint, palette) = board(&gpu, &rs);
    let node = paint.joined.links.node(palette).unwrap().clone();
    let rows = |paint: &Paint| paint.node_dots(&node).into_iter().filter(|d| d.way == Way::In).collect::<Vec<_>>();
    assert_eq!(
        rows(&paint).iter().map(|d| (d.wire.map(|w| w.from), d.adds)).collect::<Vec<_>>(),
        [(Some(End::Canvas(1)), false), (Some(End::Canvas(2)), false), (None, true)]
    );
    for zoom in [1.0, 0.2] {
        paint.view.zoom = zoom;
        paint.place_dots();
        let dots: Vec<&Placed> = paint.joined.dots.iter().filter(|d| d.end == End::Node(palette) && d.way == Way::In).collect();
        // A node's dots shrink with it.
        let clear = dots.windows(2).all(|w| w[1].at.y - w[0].at.y >= DOT_R * 2.0 * w[0].scale());
        assert!(clear, "the dots keep clear of each other at zoom {zoom}: {dots:?}");
        assert!(paint.joined.links.arrows.iter().all(|a| zoom < 1.0 || paint.dots_of(a).is_some()));
    }
}

/// The pen paints on every paper: a dot of a canvas behind another one takes nothing.
#[test]
fn a_dot_behind_a_paper_takes_no_press() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (mut paint, _) = board(&gpu, &rs);
    paint.place_dots();
    let picture = |p: &Paint| *p.joined.dots.iter().find(|d| d.end == End::Canvas(1) && d.way == Way::Give).unwrap();
    let at = picture(&paint).at;
    assert_eq!(paint.dot_at(at, 1.0), Some(picture(&paint)));
    paint.board.board_rects[1].1 = ERect::from_min_size(pos2(405.0, 0.0), vec2(400.0, 300.0));
    paint.place_dots();
    let at = picture(&paint).at;
    assert_eq!(paint.dot_at(at, 1.0), None);
}
