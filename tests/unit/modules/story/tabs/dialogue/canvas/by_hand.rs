use super::*;
use egui::PointerButton;
use egui_kittest::Harness;
type H = Harness<'static, DialogueTab>;
fn at(h: &H, world: Pos2) -> Pos2 {
    let rect: Rect = h.ctx.data(|d| d.get_temp(egui::Id::unique("node_canvas_for_tests"))).unwrap();
    h.state().cv.view.on_screen(rect, world)
}
fn button(h: &mut H, p: Pos2, down: bool, modifiers: egui::Modifiers) {
    press(h, p, PointerButton::Primary, down, modifiers);
}
fn press(h: &mut H, p: Pos2, button: PointerButton, down: bool, modifiers: egui::Modifiers) {
    h.event(egui::Event::ModifiersChanged(modifiers));
    h.event(egui::Event::PointerMoved(p));
    h.event(egui::Event::PointerButton { pos: p, button, pressed: down, modifiers });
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
    let mut h: H = Harness::builder()
        .with_size(vec2(1200.0, 700.0))
        .with_step_dt(0.02)
        .with_context_setup(|c| crate::theme::apply(c))
        .build_ui_state(|ui, t: &mut DialogueTab| t.canvas(ui), t);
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
    drag(&mut h, pos2(400.0, 72.0), pos2(400.0, 132.0), Default::default());
    assert_eq!((node(&h, &a).y, node(&h, &b).y), (120.0, 120.0), "picked nodes move together");
    let from = out_of(node(&h, &a), 0);
    let to = pos2(node(&h, &b).x, node(&h, &b).y + HEAD * 0.5);
    let middle = from + (to - from) * 0.5;
    drag(&mut h, middle, middle + vec2(0.0, 190.0), Default::default());
    assert_eq!(node(&h, &a).bends["next"].len(), 1, "dragging a wire adds an anchor");
    assert!((node(&h, &a).bends["next"][0][1] - (middle.y + 190.0)).abs() < 3.0);
    assert_eq!(node(&h, &a).next, b);
}
fn out_of(n: &Node, port: usize) -> Pos2 {
    pos2(n.x, n.y) + out_at(n, port)
}
fn click(h: &mut H, world: Pos2, which: PointerButton) {
    let p = at(h, world);
    press(h, p, which, true, Default::default());
    press(h, p, which, false, Default::default());
}
#[test]
fn a_click_selects_a_node_and_a_double_click_edits_it_in_the_panel() {
    let (mut h, a, _) = setup();
    let header = pos2(400.0, 74.0);
    click(&mut h, header, PointerButton::Primary);
    assert_eq!((h.state().sel.as_str(), h.state().panels.want, h.state().type_main), (a.as_str(), None, false));
    click(&mut h, header, PointerButton::Primary);
    assert_eq!((h.state().panels.want, h.state().type_main), (Some(super::super::docks::PROPERTIES), true));
    assert_eq!(h.state().d.graphs[0].nodes.len(), 3, "nothing was added or removed");
}
#[test]
fn a_wire_dropped_on_the_canvas_adds_a_connected_node_and_a_number_picks_its_kind() {
    let (mut h, _, b) = setup();
    let from = out_of(node(&h, &b), 0);
    drag(&mut h, from, pos2(1000.0, 300.0), Default::default());
    h.event(egui::Event::Text("2".into()));
    h.run_steps(3);
    let next = node(&h, &b).next.clone();
    assert_eq!(node(&h, &next).ty, ADD_ORDER[1]);
    assert_eq!(h.state().sel, next);
}
#[test]
fn a_wire_dropped_just_outside_a_way_in_connects() {
    let (mut h, _, b) = setup();
    let mut far = Node::new(Ty::Line, 700.0, 300.0);
    far.text = "Far".into();
    let id = far.id.clone();
    h.state_mut().d.graphs[0].nodes.push(far);
    h.run_steps(2);
    let from = out_of(node(&h, &b), 0);
    drag(&mut h, from, pos2(696.0, 300.0 + HEAD * 0.5), Default::default());
    assert_eq!(node(&h, &b).next, id);
}
#[test]
fn a_right_click_on_a_way_out_unplugs_it() {
    let (mut h, a, _) = setup();
    let from = out_of(node(&h, &a), 0);
    click(&mut h, from, PointerButton::Secondary);
    assert_eq!(node(&h, &a).next, "");
}
#[test]
fn a_conversation_opens_at_full_size() {
    let (h, ..) = setup();
    assert_eq!(h.state().cv.view.scale(), 1.0, "body text is text::BODY on screen, details text::SMALL");
}
#[test]
fn a_large_conversation_opens_readable_at_its_start() {
    let (mut h, _, b) = setup();
    let t = h.state_mut();
    let gi = t.gi().unwrap();
    t.d.graphs[gi].nodes.iter_mut().find(|n| n.id == b).unwrap().x = 2400.0;
    t.cv.open_next = true;
    h.run_steps(3);
    assert_eq!(h.state().cv.view.scale(), 1.0);
    let area: Rect = h.ctx.data(|d| d.get_temp(egui::Id::unique("node_canvas_for_tests"))).unwrap();
    let start = h.state().d.graphs[gi].nodes.iter().find(|n| n.ty == Ty::Start).map(node_rect).unwrap();
    assert!(area.contains(at(&h, start.min)) && area.contains(at(&h, start.max)));
}
#[test]
fn the_marks_of_a_line_take_no_room_on_its_card() {
    let mut n = Node::new(Ty::Line, 0.0, 0.0);
    n.text = "Look out".into();
    let plain = node_h(&n);
    n.text = "[color=red][b]Look[/b] [shake]out[/shake][/color]".into();
    assert_eq!(node_h(&n), plain);
    assert_eq!(line_job(&n.text, 200.0).text, "Look out");
}
#[test]
fn the_node_being_played_stands_in_the_middle() {
    let (mut h, _, b) = setup();
    h.state_mut().follow_node(&b);
    h.run_steps(2);
    let area: Rect = h.ctx.data(|d| d.get_temp(egui::Id::unique("node_canvas_for_tests"))).unwrap();
    let node = at(&h, node_rect(node(&h, &b)).center());
    assert!((node - area.center()).length() < 1.0, "{node:?} is not the middle of {area:?}");
    assert_eq!(h.state().cv.view.scale(), 1.0, "the zoom stays");
}
#[test]
fn an_empty_story_offers_a_conversation_and_the_sample() {
    use egui_kittest::kittest::Queryable;
    let mut h: H = Harness::builder()
        .with_size(vec2(1200.0, 700.0))
        .with_context_setup(|c| crate::theme::apply(c))
        .build_ui_state(|ui, t: &mut DialogueTab| t.canvas(ui), DialogueTab::new());
    h.run_steps(4);
    h.get_by_label("Add the sample story").click();
    h.run_steps(2);
    assert!(h.state().sample_asked && h.state().prompt.is_none());
    h.get_by_label("New conversation").click();
    h.run_steps(2);
    assert!(h.state().prompt.is_some());
}
#[test]
fn unplug_takes_every_wire_of_a_node_and_no_other() {
    let mut g = Graph::new("g");
    let start = g.start.clone();
    let a = add_node(&mut g, Ty::Choice, Pos2::ZERO, Some((start.clone(), 0)));
    let b = add_node(&mut g, Ty::Line, Pos2::ZERO, Some((a.clone(), 1)));
    let c = add_node(&mut g, Ty::End, Pos2::ZERO, Some((b.clone(), 0)));
    unplug(&mut g, std::slice::from_ref(&a));
    assert!(g.node(&start).unwrap().next.is_empty());
    assert_eq!(g.node(&a).unwrap().targets().count(), 0);
    assert_eq!(g.node(&b).unwrap().next, c);
}
#[test]
fn a_note_is_never_connected() {
    let mut g = Graph::new("g");
    let start = g.start.clone();
    add_node(&mut g, Ty::Comment, Pos2::ZERO, Some((start.clone(), 0)));
    assert!(g.node(&start).unwrap().next.is_empty());
}
#[test]
fn a_card_grows_with_its_text_up_to_a_limit() {
    let mut n = Node::new(Ty::Line, 0.0, 0.0);
    let short = node_h(&n);
    n.text = "word ".repeat(20);
    let long = node_h(&n);
    n.text = "word ".repeat(400);
    assert!(short < long && long <= node_h(&n));
    assert_eq!(node_h(&n), HEAD + LINE_ROWS as f32 * LINE + FOOT);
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
    assert_eq!(child.y, line.y + node_h(line) + DOCK_GAP);
}
#[test]
fn a_line_drawn_from_a_line_keeps_the_speaker() {
    let (mut h, a, _) = setup();
    let id = add_node(&mut h.state_mut().d.graphs[0], Ty::Line, pos2(400.0, 400.0), Some((a, 0)));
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
#[test]
fn a_kind_from_the_bar_goes_after_the_selected_node_or_stands_alone() {
    let (mut h, _, b) = setup();
    let before = h.state().d.graphs[0].nodes.len();
    h.state_mut().sel = b.clone();
    h.run_steps(2);
    h.state_mut().add_after_selected(Some(1));
    h.run_steps(3);
    let next = node(&h, &b).next.clone();
    assert_eq!(node(&h, &next).ty, ADD_ORDER[1]);
    assert_eq!(h.state().sel, next);
    // Nothing selected: the node is added in the view, connected to nothing.
    h.state_mut().cv.view.add_kind(0, None, None);
    h.run_steps(3);
    assert_eq!(h.state().d.graphs[0].nodes.len(), before + 2);
}
#[test]
fn the_bar_zooms_about_the_middle() {
    let (mut h, ..) = setup();
    h.state_mut().cv.view.zoom_to(0.5);
    h.run_steps(2);
    assert!((h.state().cv.view.scale() - 0.5).abs() < 0.01);
    h.state_mut().cv.view.zoom_to(100.0);
    h.run_steps(2);
    assert!(h.state().cv.view.scale() <= 2.01, "never past the largest zoom");
}
