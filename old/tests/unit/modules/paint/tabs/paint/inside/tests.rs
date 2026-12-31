use super::super::links::{Arrow, End};
use super::super::links_ui::tests::{drawn, paint_ui, sample_book};
use super::super::templates;
use super::*;
use crate::gfx::picture::dots::{Carries, Dot};
use crate::modules::Shared;
use egui::Modifiers;

/// Two filters in a collapsed group, one after the other, between a canvas and a filter outside.
fn board(paint: &mut Paint, canvas: u32) -> [u32; 3] {
    let links = &mut paint.joined.links;
    let ids = [0, 1, 2].map(|n| links.add_node(Kind::Filter, [n * 300, 500], 240));
    links.connect(End::Canvas(canvas), End::Node(ids[0])).unwrap();
    links.connect(End::Node(ids[0]), End::Node(ids[1])).unwrap();
    links.connect(End::Node(ids[1]), End::Node(ids[2])).unwrap();
    nodekit::group(&mut links.groups, &[ids[0], ids[1]].into());
    links.groups[0].collapsed = true;
    ids
}

fn with_board(test: impl FnOnce(&mut egui_kittest::Harness<(Paint, Shared)>, [u32; 3])) {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (gpu, rs) = (&gpu, &rs);
    let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
    paint.add_tex(&mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, "a", 200, 300, vec![255; 200 * 300 * 4]);
    paint.board.board_on = true;
    let canvas = paint.canvases.open[0];
    let ids = board(&mut paint, canvas);
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1600.0, 900.0)).build_ui_state(
        |ui, (paint, shared): &mut (Paint, Shared)| paint_ui(ui, paint, &mut TabCtx { gpu, rs, shared, dt: 0.016 }),
        (paint, shared),
    );
    h.run_steps(3);
    test(&mut h, ids);
}

fn go_in(h: &mut egui_kittest::Harness<(Paint, Shared)>) {
    let paint = &mut h.state_mut().0;
    let g = paint.joined.links.groups[0].clone();
    paint.go_inside(&g);
    h.run_steps(4);
}

#[test]
fn inside_only_the_groups_own_nodes_are_in_sight() {
    with_board(|h, [first, second, outside]| {
        let was = (h.state().0.view.zoom, h.state().0.view.pan);
        go_in(h);
        let paint = &h.state().0;
        assert!(paint.stands(first) && paint.stands(second) && !paint.in_sight(outside));
        // Both wires over the edge end at a port, and the one inside at its nodes.
        assert!(paint.joined.links.arrows.iter().all(|a| paint.dots_of(a).is_some()));
        assert_eq!(paint.joined.dots.iter().filter(|d| matches!(d.end, End::Canvas(_))).count(), 1);
        assert!(paint.joined.links.groups[0].collapsed, "it stays one box on the artboards");

        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        let paint = &h.state().0;
        assert!(paint.board.inside.is_empty() && !paint.stands(first) && paint.stands(outside));
        assert!(paint.view.zoom == was.0 && (paint.view.pan - was.1).length() < 0.1, "back to the view there was");
    });
}

#[test]
fn what_is_added_inside_belongs_to_the_group() {
    with_board(|h, [first, ..]| {
        go_in(h);
        let paint = &mut h.state_mut().0;
        paint.board.sel.nodes.set = [first].into();
        paint.duplicate_picked();
        let new = paint.joined.links.nodes.last().unwrap().id;
        assert!(paint.joined.links.groups[0].members.contains(&new));
    });
}

#[test]
fn a_group_emptied_from_inside_stays() {
    with_board(|h, [first, second, _]| {
        go_in(h);
        h.state_mut().0.remove_nodes(&[first, second].into());
        h.run_steps(2);
        let paint = &h.state().0;
        assert!(paint.joined.links.groups[0].is_empty() && !paint.board.inside.is_empty());

        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
        h.run_steps(2);
        let paint = &h.state().0;
        assert_eq!(paint.joined.links.groups[0].things().count(), 2);
        assert!(!paint.board.inside.is_empty(), "undo leaves one where one was");
    });
}

#[test]
fn another_canvas_brings_one_back_out() {
    with_board(|h, _| {
        go_in(h);
        let paint = &mut h.state_mut().0;
        paint.select_tex(paint.canvases.cur.unwrap());
        h.run_steps(2);
        let paint = &h.state().0;
        assert!(paint.board.inside.is_empty() && !paint.board.bare);
    });
}

/// `count` canvases, the first two of them in a closed group.
fn with_folder(count: usize, test: impl FnOnce(&mut egui_kittest::Harness<(Paint, Shared)>, Vec<u32>)) {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let (gpu, rs) = (&gpu, &rs);
    let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
    for n in 0..count {
        paint.add_tex(&mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, &format!("c{n}"), 200, 300, vec![255; 200 * 300 * 4]);
    }
    paint.board.board_on = true;
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1600.0, 900.0)).build_ui_state(
        |ui, (paint, shared): &mut (Paint, Shared)| paint_ui(ui, paint, &mut TabCtx { gpu, rs, shared, dt: 0.016 }),
        (paint, shared),
    );
    h.run_steps(3);
    let paint = &mut h.state_mut().0;
    let ids = paint.canvases.open.clone();
    let groups = &mut paint.joined.links.groups;
    nodekit::group(groups, &[ids[0] | CANVAS, ids[1] | CANVAS].into());
    groups[0].collapsed = true;
    h.run_steps(3);
    test(&mut h, ids);
}

fn seen(paint: &Paint) -> Vec<u32> {
    paint.board.board_rects.iter().map(|r| r.0).collect()
}

#[test]
fn a_closed_group_puts_its_canvases_away_until_one_goes_in() {
    with_folder(3, |h, ids| {
        let paint = &h.state().0;
        assert_eq!((seen(paint), paint.canvases.cur), (vec![ids[2]], Some(ids[2])));
        assert!(paint.box_rect(&paint.joined.links.groups[0]).is_some());
        go_in(h);
        let paint = &h.state().0;
        assert_eq!(seen(paint), ids[..2]);
        assert!(!paint.board.bare && ids[..2].contains(&paint.canvases.cur.unwrap()), "one paints there");

        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        let paint = &h.state().0;
        assert_eq!((seen(paint), paint.canvases.cur), (vec![ids[2]], Some(ids[2])));
    });
}

#[test]
fn a_canvas_picked_elsewhere_is_gone_to() {
    with_folder(3, |h, ids| {
        h.state_mut().0.select_tex(ids[0]);
        h.run_steps(3);
        let paint = &h.state().0;
        assert_eq!((paint.board.inside.len(), paint.canvases.cur), (1, Some(ids[0])));
        h.state_mut().0.select_tex(ids[2]);
        h.run_steps(3);
        assert!(h.state().0.board.inside.is_empty());
    });
}

#[test]
fn with_every_canvas_put_away_the_board_is_bare() {
    with_folder(2, |h, ids| {
        let paint = &h.state().0;
        assert!(paint.board.bare && seen(paint).is_empty() && paint.board.inside.is_empty());
        go_in(h);
        assert_eq!(seen(&h.state().0), ids);
    });
}

#[test]
fn a_canvas_made_in_a_group_belongs_to_it() {
    with_folder(3, |h, ids| {
        go_in(h);
        let (paint, shared) = h.state_mut();
        let new = shared.add_texture("new", 100, 100, vec![255; 100 * 100 * 4]);
        paint.select_tex(new);
        h.run_steps(3);
        let paint = &h.state().0;
        assert_eq!(seen(paint), [ids[0], ids[1], new]);
        assert!(!paint.board.inside.is_empty());
        let r = |id| paint.board_rect(id).unwrap();
        assert!(!r(new).intersects(r(ids[0])) && !r(new).intersects(r(ids[1])));
    });
}

/// A group as one box with settings of its nodes, and the same group from the inside.
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_inside() {
    for (name, inside) in [("paint_group_box", false), ("paint_group_inside", true)] {
        crate::test_support::shots::window(name, |gpu, rs| {
            let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
            let ids = sample_book(&mut paint, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, 2);
            let t = templates::ready().iter().find(|r| r.template().name == "Night scene").unwrap().template();
            let links = &mut paint.joined.links;
            let new = links.put_template(t, [0, 620], 256);
            for (id, dot) in t.takes(&[Carries::Picture]) {
                links.join(Arrow { into: dot, ..Arrow::new(End::Canvas(ids[1]), End::Node(new[&id])) }).unwrap();
            }
            let (out, dot) = t.gives(&[Carries::Picture]).unwrap();
            let file = links.add_node(Kind::File, [420, 620], 256);
            links.join(Arrow { out: dot, into: Dot::Main, ..Arrow::new(End::Node(new[&out]), End::Node(file)) }).unwrap();
            let named = |node: usize, name: &str| Shown { node: links.nodes[node].id, set: Setting::Key(name.into()) };
            let shown = vec![named(0, "brightness"), named(2, "amount")];
            links.groups[0].shown = shown;
            links.groups[0].collapsed = true;
            let mut frames = 0;
            move |ui, gpu, rs| {
                drawn(&mut paint, ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
                frames += 1;
                let g = paint.joined.links.groups[0].clone();
                if inside && frames == 3 {
                    paint.go_inside(&g);
                } else if !inside && let Some(r) = paint.box_rect(&g) {
                    paint.view.zoom = 1.0;
                    paint.view.pan += paint.view.canvas_rect.min + vec2(260.0, 60.0) - r.min;
                }
            }
        });
    }
}

#[test]
fn a_box_stands_where_its_canvases_are_however_far_off_its_nodes() {
    with_folder(3, |h, ids| {
        let paint = &mut h.state_mut().0;
        let node = paint.joined.links.add_node(Kind::Blend, [-5000, 900], 256);
        paint.joined.links.groups[0].members.push(node);
        let g = paint.joined.links.groups[0].clone();
        let canvases = ids[..2].iter().map(|id| paint.board_rect(*id).unwrap());
        let round = canvases.reduce(|a, b| a.union(b)).unwrap();
        assert_eq!(paint.box_board_rect(&g, &|_| None).unwrap().min, round.min);
    });
}

#[test]
fn a_canvas_dropped_on_a_box_of_nodes_takes_their_place_and_they_go_beside() {
    with_folder(3, |h, ids| {
        let paint = &mut h.state_mut().0;
        let node = paint.joined.links.add_node(Kind::Blend, [900, 900], 256);
        let groups = &mut paint.joined.links.groups;
        groups.clear();
        nodekit::group(groups, &[node].into());
        groups[0].collapsed = true;
        h.run_steps(3);
        let paint = &mut h.state_mut().0;
        let was = paint.box_board_rect(&paint.joined.links.groups[0], &|_| None).unwrap();
        let at = paint.box_rect(&paint.joined.links.groups[0]).unwrap().center();
        paint.take_hold(vec![ids[0] | CANVAS], false);
        paint.let_go_of_held(Some(at));
        h.run_steps(3);
        let paint = &h.state().0;
        assert!(paint.joined.links.groups[0].members.contains(&(ids[0] | CANVAS)));
        assert_eq!(paint.box_board_rect(&paint.joined.links.groups[0], &|_| None).unwrap().min, was.min, "the box stays");
        let node = paint.node_board_rect(paint.joined.links.node(node).unwrap());
        assert!(!node.intersects(paint.board_rect(ids[0]).unwrap()));
    });
}

/// A closed group with canvases in it, and the same group from the inside.
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_canvas_group() {
    for (name, inside) in [("paint_canvases_box", false), ("paint_canvases_inside", true)] {
        crate::test_support::shots::window(name, |gpu, rs| {
            let (mut paint, mut shared) = (Paint::new(gpu, rs), Shared::default());
            let ids = sample_book(&mut paint, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 }, 2);
            let links = &mut paint.joined.links;
            let note = links.add_node(Kind::Blend, [0, 620], 256);
            nodekit::group(&mut links.groups, &[ids[1] | CANVAS, ids[2] | CANVAS, note].into());
            links.groups[0].name = "Characters".into();
            links.groups[0].collapsed = true;
            let mut frames = 0;
            move |ui, gpu, rs| {
                drawn(&mut paint, ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
                frames += 1;
                if inside && frames == 3 {
                    let g = paint.joined.links.groups[0].clone();
                    paint.go_inside(&g);
                }
            }
        });
    }
}
