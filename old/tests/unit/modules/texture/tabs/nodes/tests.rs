use super::*;
#[test]
fn paint_graph_message_decodes() {
    let q = serde_json::json!({"kind": "scroll", "speed": 1.0, "strength": 0.5, "dir_x": 1, "dir_y": 0, "cols": 4, "rows": 4, "fps": 8.0, "spin": 1});
    let m = serde_json::json!({"texture": 7, "graph": {"nodes": [], "quick": q}}).to_string();
    let (id, g) = parse_graph_msg(&m).unwrap();
    assert_eq!(id, 7);
    assert!(g.compile().is_some());
    assert!(parse_graph_msg("{}").is_none());
}

#[test]
#[cfg(feature = "m-engine")]
fn shader_nodes_stacked_on_each_other_hide_what_is_under_them() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let tab = NodesTab::new(&gpu, &rs);
    let mut graph = crate::modules::texture::tabs::nodes::Graph::new_empty();
    for (k, ty) in [Ty::Time, Ty::Wave, Ty::Const].into_iter().enumerate() {
        graph.add(ty, 40.0 + k as f32 * 22.0, 40.0 + k as f32 * 16.0);
    }
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(900.0, 640.0))
        .with_context_setup(|c| crate::theme::apply(c))
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, state: &mut (NodesTab, Graph)| {
                state.0.editor(ui, &mut state.1);
            },
            (tab, graph),
        );
    h.run_steps(4);
    let bad = crate::theme::text_overlaps(&crate::theme::uncovered(h.output(), 80.0, 30.0));
    assert!(bad.is_empty(), "text of a covered node shows through: {bad:?}");
}
