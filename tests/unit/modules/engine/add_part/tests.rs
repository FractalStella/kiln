use super::*;

fn t(c: &str, p: &str, i: bool) -> (String, String, bool) {
    (c.to_string(), p.to_string(), i)
}

#[test]
fn abstract_classes_under_node_start_open_so_node2d_and_control_show() {
    let tree = vec![
        t("Node", "", true),
        t("CanvasItem", "Node", false),
        t("Node2D", "CanvasItem", true),
        t("Control", "CanvasItem", true),
        t("Node3D", "Node", true),
        t("Viewport", "Node", false),
        t("SubViewport", "Viewport", true),
        t("Container", "Control", false),
    ];
    let open = first_open(&tree);
    assert!(open.contains("Node"));
    assert!(open.contains("CanvasItem"));
    assert!(open.contains("Viewport"));
    assert!(!open.contains("Node3D"));
    assert!(!open.contains("Container"), "only the first level opens");
}

#[test]
fn an_empty_tree_still_opens_node() {
    assert_eq!(first_open(&[]), ["Node".to_string()].into_iter().collect());
}
