use super::*;
#[test]
fn locks_need_their_key_to_be_reachable_first() {
    let mut p = example();
    let (order, problems) = p.walk();
    assert_eq!(order.len(), 4);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(p.area(order[0]).unwrap().name, "Cell");
    assert_eq!(p.area(*order.last().unwrap()).unwrap().name, "Way out");
    for a in &mut p.areas {
        a.gives.clear();
    }
    let (order, problems) = p.walk();
    assert_eq!(order.len(), 3);
    assert!(problems.iter().any(|x| x.contains("iron key")) && problems.iter().any(|x| x.contains("No Exit")), "{problems:?}");
}
#[test]
fn doors_join_rooms_that_share_a_wall_and_cut_both_walls() {
    let p = example();
    let door = p.openings.iter().find(|o| !o.window).unwrap();
    let other = p.other_side(door).expect("shared wall");
    assert_ne!(other, door.area);
    assert_eq!(p.cuts(Vec2::new(4.0, 0.0), Vec2::new(4.0, 4.0)).len(), 1);
    let window = p.openings.iter().find(|o| o.window).unwrap();
    assert_eq!(p.other_side(window), None);
}
#[test]
fn shapes_edit_measure_and_export() {
    let mut p = Plan::default();
    let id = p.add_area(l_shape(Vec2::ZERO)).unwrap();
    assert!((surface(&p.area(id).unwrap().points) - 27.0).abs() < 1e-3);
    assert!(contains(&p.area(id).unwrap().points, Vec2::new(1.0, 5.0)) && !contains(&p.area(id).unwrap().points, Vec2::new(5.0, 5.0)));
    assert!(p.add_area(vec![[0.0, 0.0], [1.0, 0.0]]).is_none());
    p.add_opening(Vec2::new(4.5, 0.0), false, 0.3).unwrap();
    let before = p.opening_ends(&p.openings[0]).unwrap();
    p.add_corner(id, 0);
    assert_eq!(p.area(id).unwrap().points.len(), 7);
    let after = p.opening_ends(&p.openings[0]).unwrap();
    assert!(before.0.distance(after.0) < 0.4, "the door stays about where it was");
    let obj = p.obj();
    assert!(obj.contains("\nf ") && obj.matches("\nv ").count() % 3 == 0);
    assert!(p.svg().contains("<polygon"));
    let copy = p.duplicate(Pick::Area(id)).unwrap();
    p.remove(copy);
    p.remove(Pick::Area(id));
    assert!(p.areas.is_empty() && p.openings.is_empty());
}
#[test]
fn the_blockout_draws_in_3d() {
    let px = picture(&example(), [35.0, 48.0, 1.0], 240, 160);
    let lit = px.chunks(4).filter(|c| c[0] != 26 || c[1] != 21).count();
    assert!(lit > 3000, "{lit}");
}
#[test]
fn dragging_on_the_plan_draws_a_room() {
    use egui_kittest::Harness;
    let mut rooms = Rooms::fresh();
    rooms.pu.tool = Tool::Rect;
    let mut h = Harness::builder().with_size(vec2(900.0, 600.0)).with_step_dt(0.02).build_ui_state(
        |ui, r: &mut Rooms| {
            crate::theme::apply(ui.ctx());
            r.plan_canvas(ui)
        },
        rooms,
    );
    h.run_steps(3);
    let (a, b) = (pos2(200.0, 200.0), pos2(440.0, 344.0));
    h.hover_at(a);
    h.run_steps(1);
    h.drag_at(a);
    h.run_steps(1);
    h.hover_at(a.lerp(b, 0.5));
    h.run_steps(1);
    h.hover_at(b);
    h.run_steps(1);
    h.drop_at(b);
    h.run_steps(2);
    let plan = &h.state().doc.plan;
    assert_eq!(plan.areas.len(), 1);
    assert!((surface(&plan.areas[0].points) - 15.0).abs() < 0.01, "{:?}", plan.areas[0].points);
}
#[test]
fn the_example_plan_has_no_text_over_text() {
    use egui_kittest::Harness;
    let mut rooms = Rooms::fresh();
    rooms.doc.plan = example();
    let mut set = false;
    let mut h = Harness::builder().with_size(vec2(900.0, 600.0)).build_ui_state(
        move |ui, (r, used): &mut (Rooms, Vec<Rect>)| {
            // Kiln's fonts are there from the frame after they are set.
            if !std::mem::replace(&mut set, true) {
                crate::theme::apply(ui.ctx());
                return;
            }
            *used = r.paint_plan(ui.painter(), &|q| pos2(100.0 + q.x * 48.0, 100.0 + q.y * 48.0), 48.0).used;
        },
        (rooms, vec![]),
    );
    h.run_steps(3);
    let used = &h.state().1;
    // Four rooms, the table, the locked door and the wall sizes.
    assert!(used.len() > 10, "{}", used.len());
    for (i, a) in used.iter().enumerate() {
        for b in &used[i + 1..] {
            assert!(!a.intersects(*b), "{a:?} over {b:?}");
        }
    }
}
#[test]
fn a_wall_dragged_with_snap_off_stays_a_number() {
    use egui_kittest::Harness;
    let mut rooms = Rooms::fresh();
    let id = rooms.doc.plan.add_area(rect_points(Vec2::ZERO, Vec2::new(4.0, 3.0))).unwrap();
    rooms.pu.pick = Some(Pick::Area(id));
    rooms.pu.snap = 0.0;
    let mut set = false;
    let mut h = Harness::builder().with_size(vec2(900.0, 600.0)).with_step_dt(0.02).build_ui_state(
        move |ui, r: &mut Rooms| {
            if !std::mem::replace(&mut set, true) {
                crate::theme::apply(ui.ctx());
                return;
            }
            r.plan_canvas(ui)
        },
        rooms,
    );
    h.run_steps(3);
    // The middle of the top wall: zoom 48 and pan -2, -2.
    let a = pos2(192.0, 96.0);
    h.hover_at(a);
    h.run_steps(1);
    h.drag_at(a);
    h.run_steps(1);
    h.hover_at(a - vec2(0.0, 24.0));
    h.run_steps(1);
    h.hover_at(a - vec2(0.0, 48.0));
    h.run_steps(1);
    h.drop_at(a - vec2(0.0, 48.0));
    h.run_steps(2);
    let points = &h.state().doc.plan.areas[0].points;
    assert!(points.iter().all(|p| p[0].is_finite() && p[1].is_finite()), "{points:?}");
}
