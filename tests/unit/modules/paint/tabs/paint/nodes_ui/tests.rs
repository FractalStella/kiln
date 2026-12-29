use super::*;

fn area(x: f32, y: f32, w: f32, h: f32) -> ERect {
    ERect::from_min_size(pos2(x, y), vec2(w, h))
}

#[test]
fn a_nodes_controls_keep_clear_of_what_lies_over_it() {
    let node = area(0.0, 0.0, 100.0, 200.0);
    assert_eq!(beside(node, area(100.0, 0.0, 50.0, 50.0)), node, "side by side");
    assert_eq!(beside(node, area(60.0, 150.0, 80.0, 80.0)), area(0.0, 0.0, 100.0, 150.0), "over a corner");
    assert!(!beside(node, area(-10.0, -10.0, 200.0, 300.0)).is_positive(), "all of it");
}
