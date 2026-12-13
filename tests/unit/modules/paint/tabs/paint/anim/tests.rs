use super::*;
const KINDS: [Kind; 9] =
    [Kind::None, Kind::Scroll, Kind::Water, Kind::Pulse, Kind::Flicker, Kind::Flipbook, Kind::Spin, Kind::Blink, Kind::Breathe];
#[test]
fn graph_has_output_node() {
    for k in KINDS {
        let a = QuickAnim { kind: k, ..Default::default() };
        match a.graph_json() {
            None => assert_eq!(k, Kind::None),
            Some(g) => assert!(g["nodes"].as_array().unwrap().iter().any(|n| n["id"] == "out")),
        }
    }
}
#[test]
fn flipbook_graph_keeps_its_grid() {
    let a = QuickAnim { kind: Kind::Flipbook, cols: 3, rows: 2, ..Default::default() };
    let g = a.graph_json().unwrap();
    assert_eq!((g["out"]["cols"].as_u64(), g["out"]["rows"].as_u64()), (Some(3), Some(2)));
}
