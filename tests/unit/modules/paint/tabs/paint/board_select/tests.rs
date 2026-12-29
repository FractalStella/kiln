use super::super::links_ui::tests::paint_ui;
use super::super::nodes::Kind;
use super::*;
use crate::modules::{Shared, TabCtx};
use egui::{Event, Modifiers, pos2};

fn links(paint: &Paint) -> Vec<[i32; 2]> {
    paint.joined.links.nodes.iter().map(|n| n.at).collect()
}

fn drag(h: &mut egui_kittest::Harness<(Paint, Shared)>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for k in 1..=4 {
        h.hover_at(from.lerp(to, k as f32 / 4.0));
        h.step();
    }
    h.drop_at(to);
    h.run_steps(2);
}

#[test]
fn a_box_picks_nodes_which_move_copy_and_go_together() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (gpu, rs) = (&gpu, &rs);
    let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
    let mut cx = TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 };
    paint.add_tex(&mut cx, "a", 200, 300, vec![255; 200 * 300 * 4]);
    paint.board.board_on = true;
    paint.joined.links.add_node(Kind::Note, [500, 0], 240);
    paint.joined.links.add_node(Kind::Note, [800, 0], 240);
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1600.0, 900.0)).build_ui_state(
        |ui, (paint, shared): &mut (Paint, Shared)| paint_ui(ui, paint, &mut TabCtx { gpu, rs, shared, dt: 0.016 }),
        (paint, shared),
    );
    h.run_steps(3);
    h.state_mut().0.fit_board();
    h.run_steps(3);

    // From under the two nodes, on the empty board, to above them.
    let rects: Vec<ERect> = h.state().0.joined.links.nodes.iter().map(|n| h.state().0.node_rect(n)).collect();
    let all = rects[0].union(rects[1]);
    let start = all.right_bottom() + vec2(20.0, 20.0);
    let paint = &h.state().0;
    let (view, tool) = (paint.view.canvas_rect, paint.tool.name());
    let (begins, taken) = (paint.band_starts(start), paint.board_takes(start));
    let over = h.ctx.layer_id_at(start);
    drag(&mut h, start, pos2(all.left() + 5.0, all.top() + 5.0));
    let picked = h.state().0.board.sel.nodes.set.len();
    assert_eq!(picked, 2, "the box picks both: from {start}, view {view}, {tool}, begins {begins}, taken {taken}, over {over:?}");

    let before = links(&h.state().0);
    let from = rects[0].center_top() + vec2(0.0, 8.0);
    drag(&mut h, from, from + vec2(0.0, 60.0));
    let after = links(&h.state().0);
    assert!(after[0][1] > before[0][1], "the dragged node moved");
    assert_eq!(after[0][1] - before[0][1], after[1][1] - before[1][1], "and the other picked one with it");

    h.state_mut().0.duplicate_picked();
    h.run_steps(2);
    assert_eq!(h.state().0.joined.links.nodes.len(), 4);
    assert!(h.state_mut().0.delete_picked(None), "the copies are picked");
    h.run_steps(2);
    assert_eq!(links(&h.state().0), after);
    assert_eq!(h.state().0.canvases.open.len(), 1, "no canvas goes");

    // Shift+click picks one more, and takes it off again.
    let rects: Vec<ERect> = h.state().0.joined.links.nodes.iter().map(|n| h.state().0.node_rect(n)).collect();
    let click = |h: &mut egui_kittest::Harness<(Paint, Shared)>, at: Pos2, mods: Modifiers| {
        h.event(Event::ModifiersChanged(mods));
        // Not `drag`: a button held as long as that one holds it is no click.
        h.hover_at(at);
        h.step();
        h.drag_at(at);
        h.drop_at(at);
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run_steps(2);
    };
    click(&mut h, rects[0].center_top() + vec2(0.0, 8.0), Modifiers::NONE);
    assert_eq!(h.state().0.board.sel.nodes.set.len(), 1);
    click(&mut h, rects[1].center_top() + vec2(0.0, 8.0), Modifiers::SHIFT);
    assert_eq!(h.state().0.board.sel.nodes.set.len(), 2);
    click(&mut h, rects[1].center_top() + vec2(0.0, 8.0), Modifiers::SHIFT);
    assert_eq!(h.state().0.board.sel.nodes.set.len(), 1);
}

#[test]
fn a_group_and_a_hidden_preview_are_undo_steps_and_kept() {
    let mut links = super::super::links::Links::default();
    let id = links.add_node(Kind::Palette, [0, 0], 240);
    let before = links.clone();
    links.groups.push(crate::ui::nodekit::NodeGroup { name: "Colours".into(), members: vec![id], collapsed: false });
    links.node_mut(id).unwrap().folded = true;
    let (was, now) = before.change(&links).unwrap();

    let saved = serde_json::to_string(&links).unwrap();
    assert_eq!(serde_json::from_str::<super::super::links::Links>(&saved).unwrap(), links);

    links.put(&was, |_| true);
    assert!(links.groups.is_empty() && !links.node(id).unwrap().folded);
    links.put(&now, |_| true);
    assert_eq!(links.groups.len(), 1);
    // A group made since, on another canvas, stays when this step is undone.
    let other = links.add_node(Kind::Palette, [300, 0], 240);
    crate::ui::nodekit::group(&mut links.groups, &[other].into());
    links.put(&was, |_| true);
    assert_eq!(links.groups.len(), 1);
    links.put(&now, |_| true);
    crate::ui::nodekit::forget_member(&mut links.groups, other);
    links.remove_node(id);
    assert!(links.groups.is_empty(), "a group with no node left goes");
}

#[test]
fn a_collapsed_group_shows_only_the_wires_that_leave_it() {
    use super::super::links::End;
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut paint = Paint::new(&gpu, &rs);
    let links = &mut paint.joined.links;
    let [first, second, outside] = [0, 1, 2].map(|n| links.add_node(Kind::Filter, [n * 300, 0], 240));
    links.connect(End::Node(first), End::Node(second)).unwrap();
    links.connect(End::Node(second), End::Node(outside)).unwrap();
    let mut groups = vec![];
    crate::ui::nodekit::group(&mut groups, &[first, second].into());
    groups[0].collapsed = true;
    paint.joined.links.groups = groups;

    let dots = paint.box_dots(&paint.joined.links.groups[0]);
    assert_eq!(dots.len(), 1, "the wire between the two is not shown");
    assert!(dots[0].way.goes_out() && dots[0].end == End::Node(second));
    paint.place_dots();
    let [inner, outer] = [paint.joined.links.arrows[0], paint.joined.links.arrows[1]];
    assert!(paint.dots_of(&inner).is_none() && paint.dots_of(&outer).is_some());
}
