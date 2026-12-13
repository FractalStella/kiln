use super::*;
#[test]
fn graph_has_output_node() {
    let kinds = [Kind::None, Kind::Scroll, Kind::Water, Kind::Pulse, Kind::Flicker, Kind::Flipbook, Kind::Spin, Kind::Blink, Kind::Breathe];
    for k in kinds {
        let a = QuickAnim { kind: k, ..Default::default() };
        match a.graph_json() {
            None => assert_eq!(k, Kind::None),
            Some(g) => assert!(g["nodes"].as_array().unwrap().iter().any(|n| n["id"] == "out")),
        }
    }
}
