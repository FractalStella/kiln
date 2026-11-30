use super::*;
#[test]
fn scroll_moves_opposite_direction() {
    let a = QuickAnim { kind: Kind::Scroll, dir_x: 1, ..Default::default() };
    assert!((a.eval(4.0).off_x + 1.0).abs() < 1e-6);
    assert_eq!(a.eval(4.0).off_y, 0.0);
}
#[test]
fn flipbook_steps() {
    let a = QuickAnim { kind: Kind::Flipbook, fps: 8.0, ..Default::default() };
    assert_eq!(a.eval(0.5).frame, 4.0);
    assert_eq!(a.grid(), (4, 4));
}
#[test]
fn graph_has_output_node() {
    for (k, ..) in KINDS {
        let a = QuickAnim { kind: k, ..Default::default() };
        match a.graph_json() {
            None => assert_eq!(k, Kind::None),
            Some(g) => assert!(g["nodes"].as_array().unwrap().iter().any(|n| n["id"] == "out")),
        }
    }
}
#[test]
fn blink_stays_in_range() {
    let a = QuickAnim { kind: Kind::Blink, ..Default::default() };
    for i in 0..50 {
        let v = a.eval(i as f64 * 0.13).alpha;
        assert!((0.0..=1.0).contains(&v));
    }
}
