use super::*;
use egui_kittest::Harness;
type H = Harness<'static, DialogueTab>;
fn at(h: &H, world: Pos2) -> Pos2 {
    let rect: Rect = h.ctx.data(|d| d.get_temp(egui::Id::unique("story_canvas_for_tests"))).unwrap();
    let cv = &h.state().cv;
    rect.min + cv.pan + world.to_vec2() * cv.zoom
}
fn button(h: &mut H, p: Pos2, down: bool, modifiers: egui::Modifiers) {
    h.event(egui::Event::ModifiersChanged(modifiers));
    h.event(egui::Event::PointerMoved(p));
    h.event(egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: down, modifiers });
    h.run_steps(2);
}
fn drag(h: &mut H, from: Pos2, to: Pos2, modifiers: egui::Modifiers) {
    let (a, b) = (at(h, from), at(h, to));
    button(h, a, true, modifiers);
    for k in 1..=4 {
        h.event(egui::Event::PointerMoved(a + (b - a) * (k as f32 / 4.0)));
        h.run_steps(1);
    }
    button(h, b, false, modifiers);
    h.event(egui::Event::ModifiersChanged(Default::default()));
    h.run_steps(2);
}
fn setup() -> (H, String, String) {
    let mut t = DialogueTab::new();
    let mut g = Graph::new("g");
    let mut a = Node::new(Ty::Line, 320.0, 60.0);
    a.text = "Hello".into();
    a.speaker = "mira".into();
    let mut b = Node::new(Ty::Line, 700.0, 60.0);
    b.text = "Bye".into();
    let (ai, bi) = (a.id.clone(), b.id.clone());
    a.next = bi.clone();
    g.nodes.push(a);
    g.nodes.push(b);
    t.gid = g.id.clone();
    t.d.graphs.push(g);
    t.cv.fit_next = false;
    t.cv.pan = vec2(10.0, 40.0);
    let mut h: H =
        Harness::builder().with_size(vec2(1200.0, 700.0)).with_step_dt(0.02).with_context_setup(|c| crate::theme::apply(c)).build_ui_state(
            |ui, t: &mut DialogueTab| {
                let mut images = std::mem::take(&mut t.images);
                t.canvas(ui, &mut images);
                t.images = images;
            },
            t,
        );
    h.run_steps(4);
    (h, ai, bi)
}
fn node<'a>(h: &'a H, id: &str) -> &'a Node {
    h.state().d.graphs[0].node(id).unwrap()
}
#[test]
fn box_select_group_move_and_anchor_a_wire() {
    let (mut h, a, b) = setup();
    drag(&mut h, pos2(300.0, 20.0), pos2(960.0, 320.0), egui::Modifiers::SHIFT);
    assert_eq!(h.state().picked_ids().len(), 2, "the box picks both lines");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::G);
    h.run_steps(3);
    assert_eq!(h.state().d.graphs[0].groups[0].members.len(), 2);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    drag(&mut h, pos2(330.0, 72.0), pos2(330.0, 132.0), Default::default());
    assert_eq!((node(&h, &a).y, node(&h, &b).y), (120.0, 120.0), "picked nodes move together");
    let from = port_pos(node(&h, &a), 0);
    let to = in_pos(node(&h, &b));
    let middle = from + (to - from) * 0.5;
    drag(&mut h, middle, middle + vec2(0.0, 190.0), Default::default());
    assert_eq!(node(&h, &a).bends["next"].len(), 1, "dragging a wire adds an anchor");
    assert!((node(&h, &a).bends["next"][0][1] - (middle.y + 190.0)).abs() < 3.0);
    assert_eq!(node(&h, &a).next, b);
}
#[test]
fn clicking_a_node_opens_its_settings_on_it_and_a_note_is_typed_in_place() {
    let (mut h, a, _) = setup();
    let p = at(&h, pos2(380.0, 60.0 + HDR / 2.0));
    button(&mut h, p, true, Default::default());
    button(&mut h, p, false, Default::default());
    h.run_steps(3);
    assert_eq!(h.state().cv.card.as_deref(), Some(a.as_str()));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!((h.state().cv.card.clone(), h.state().d.graphs[0].nodes.len()), (None, 3));
}
#[test]
fn choices_added_under_a_line_hang_off_it() {
    let (mut h, _, b) = setup();
    h.state_mut().add_child(&b, Ty::Choice);
    h.run_steps(3);
    let g = &h.state().d.graphs[0];
    let child = g.nodes.iter().find(|n| n.ty == Ty::Choice).unwrap();
    let line = g.node(&b).unwrap();
    assert_eq!((child.parent.as_str(), child.x, line.next.as_str()), (b.as_str(), line.x, child.id.as_str()));
    assert!(child.y > line.y + 100.0);
}
#[test]
fn a_line_drawn_from_a_line_keeps_the_speaker() {
    let (mut h, a, _) = setup();
    let id = h.state_mut().add_node_at(Ty::Line, pos2(400.0, 400.0), Some((a.clone(), 0))).unwrap();
    assert_eq!(node(&h, &id).speaker, "mira");
}

#[test]
fn nodes_dragged_on_top_of_each_other_hide_what_is_under_them() {
    let (mut h, a, b) = setup();
    let spot = {
        let first = node(&h, &a);
        (first.x + 24.0, first.y + 18.0)
    };
    let graph = &mut h.state_mut().d.graphs[0];
    let second = graph.node_mut(&b).unwrap();
    (second.x, second.y) = spot;
    h.run_steps(4);
    let bad = crate::theme::text_overlaps(&crate::theme::uncovered(h.output(), 80.0, 30.0));
    assert!(bad.is_empty(), "text of a covered node shows through: {bad:?}");
}
#[test]
fn the_sample_and_tidy_leave_no_node_on_another() {
    let mut d = Dialogue::default();
    make_sample(&mut d, &mut |_, _| 1);
    let clear = |g: &Graph| {
        let r: Vec<Rect> = g.nodes.iter().map(|n| Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(n)))).collect();
        for i in 0..r.len() {
            for j in i + 1..r.len() {
                assert!(!r[i].expand(4.0).intersects(r[j].expand(4.0)), "{}: {:?} is on {:?}", g.name, g.nodes[i].ty, g.nodes[j].ty);
            }
        }
    };
    for g in &mut d.graphs {
        clear(g);
        auto_layout(g, &|n| (node_w(n.ty), node_h(n)));
        clear(g);
    }
}
