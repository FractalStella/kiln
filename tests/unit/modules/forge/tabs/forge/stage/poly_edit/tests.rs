use super::*;

/// An engine with a path of three points in the hand, one pixel of the view for one of the scene.
fn path(bends: Value) -> Engine {
    let mut engine = make();
    let tree = json!({"n": "Main", "c": "Node2D", "p": ".", "k": [{"n": "Road", "c": "Path2D", "p": "Road", "k": []}]});
    engine.scene = Some(Scene { path: "res://main.tscn".into(), tree, dirty: false, can_undo: false, can_redo: false, is3d: false });
    engine.sel = "Road".into();
    engine.xf.x.poly.on = true;
    let points = json!([[0.0, 0.0], [100.0, 0.0], [200.0, 0.0]]);
    engine.poly_store(json!({"kind": "line", "pts": points, "bends": bends, "gt": [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]}));
    engine
}

fn straight() -> Value {
    json!([[0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]])
}

#[test]
fn a_click_on_a_line_splits_it_and_a_click_beside_it_adds_only_with_the_tool() {
    let mut engine = path(straight());
    assert!(engine.poly_click(50.0, 2.0, 1.0, false));
    assert_eq!(engine.xf.x.poly.points[1], (50.0, 0.0));
    assert_eq!(engine.xf.x.poly.bends.len(), 4);
    assert!(!engine.poly_click(50.0, 80.0, 1.0, false));
    engine.xf.x.poly.tool = PointTool::Add;
    assert!(engine.poly_click(250.0, 80.0, 1.0, false));
    assert_eq!(engine.xf.x.poly.points.last(), Some(&(250.0, 80.0)));
    assert_eq!(engine.xf.x.poly.bends.len(), engine.xf.x.poly.points.len());
}

#[test]
fn remove_takes_points_away_but_leaves_a_line() {
    let mut engine = path(straight());
    engine.xf.x.poly.tool = PointTool::Remove;
    assert!(engine.poly_click(100.0, 0.0, 1.0, false));
    assert_eq!(engine.xf.x.poly.points, [(0.0, 0.0), (200.0, 0.0)]);
    engine.poly_click(200.0, 0.0, 1.0, false);
    assert_eq!(engine.xf.x.poly.points.len(), LINE_LEAST);
}

#[test]
fn a_curve_keeps_its_shape_when_it_is_split() {
    let curve = [(0.0, 0.0), (0.0, 90.0), (100.0, 90.0), (100.0, 0.0)];
    let halves = split(curve, 0.5);
    let near = |a: Spot, b: Spot| (a.0 - b.0).hypot(a.1 - b.1) < 0.01;
    let first = [halves[0], halves[1], halves[2], halves[3]];
    assert!(near(split(first, 0.5)[3], split(curve, 0.25)[3]));
}

#[test]
fn the_other_curve_handle_follows_as_mirror_handles_says() {
    let mut engine = path(json!([[0.0, 0.0, 0.0, 0.0], [-10.0, 0.0, 10.0, 0.0], [0.0, 0.0, 0.0, 0.0]]));
    engine.bend_drag(1, true, (100.0, 30.0));
    assert_eq!(engine.xf.x.poly.bends[1], [0.0, -30.0, 0.0, 30.0]);
    engine.xf.x.pick.mirror_length = false;
    engine.bend_drag(1, true, (160.0, 0.0));
    assert_eq!(engine.xf.x.poly.bends[1], [-30.0, 0.0, 60.0, 0.0]);
    engine.xf.x.pick.mirror_angle = false;
    engine.bend_drag(1, true, (100.0, 20.0));
    assert_eq!(engine.xf.x.poly.bends[1], [-30.0, 0.0, 0.0, 20.0]);
}
