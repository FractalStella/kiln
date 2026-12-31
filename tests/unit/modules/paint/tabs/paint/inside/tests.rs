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
        assert_eq!((paint.view.zoom, paint.view.pan), was);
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
        h.state_mut().0.canvases.cur = None;
        assert!(!h.state_mut().0.is_inside(true));
        assert!(h.state().0.board.inside.is_empty());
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
            // A form of a correction and a single setting, when there is one.
            let forms = links.nodes.iter().filter(|n| n.adjust.is_some()).map(|n| Shown { node: n.id, set: None }).take(1);
            let single = links.nodes.iter().filter(|n| n.id != file && !n.kind.spec().sets.is_empty());
            let single = single.map(|n| Shown { node: n.id, set: Some(0) }).take(1);
            let shown = forms.chain(single).collect();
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
