use super::*;
#[test]
fn every_preset_bakes_and_noise_tiles() {
    for (key, name) in PRESETS {
        let g = preset(key);
        let b = bake(&g, 32, &Default::default()).unwrap();
        assert_eq!(b.colour.len(), 32 * 32 * 4, "{name}");
    }
    let brick = bake(&preset("brick"), 64, &Default::default()).unwrap();
    assert!(brick.height.is_some() && brick.roughness.is_none());
    for k in 0..20 {
        let v = k as f32 / 20.0;
        assert!((tiled_noise(0.0, v, 5, 3, 1) - tiled_noise(1.0, v, 5, 3, 1)).abs() < 1e-5, "seam at {v}");
    }
}
#[test]
fn every_node_gives_finite_colour_when_wired_to_the_surface() {
    for d in DEFS.iter().filter(|d| !d.outputs.is_empty()) {
        for out in 0..d.outputs.len() {
            let mut g = preset("plain");
            let end = g.output_node(&BOOK).unwrap();
            let n = g.add(&BOOK, d.key, [0.0; 2]).unwrap();
            g.connect(&BOOK, Link { from: n, out, to: end, input: 0 }).unwrap();
            let b = bake(&g, 16, &Default::default()).unwrap();
            assert_eq!(b.colour.len(), 1024, "{}", d.key);
        }
    }
}
#[test]
fn baking_gives_the_material_textures_and_updates_them_in_place() {
    let mut shared = Shared::default();
    let mut m = Material::new(1, "wall", None);
    apply_to(&mut m, bake(&preset("brick"), 32, &Default::default()).unwrap(), 32, &mut shared);
    let (tex, normal) = (m.tex.unwrap(), m.normal_map().unwrap());
    let count = shared.textures.len();
    apply_to(&mut m, bake(&preset("brick"), 64, &Default::default()).unwrap(), 64, &mut shared);
    assert_eq!((m.tex, m.normal_map(), shared.textures.len()), (Some(tex), Some(normal), count));
    assert_eq!(shared.texture(tex).unwrap().w, 64);
    apply_to(&mut m, bake(&preset("plain"), 32, &Default::default()).unwrap(), 32, &mut shared);
    assert!(m.normal_map().is_none());
    assert!((m.roughness - 0.8).abs() < 1e-5);
}

#[test]
fn material_nodes_stacked_on_each_other_hide_what_is_under_them() {
    use crate::gfx::scene3d::{graph, nodeui};
    let mut made = graph::Graph::default();
    for (k, def) in BOOK.defs.iter().take(3).enumerate() {
        made.add(&BOOK, def.key, [40.0 + k as f32 * 24.0, 40.0 + k as f32 * 18.0]);
    }
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(900.0, 640.0))
        .with_context_setup(|c| crate::theme::apply(c))
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, state: &mut (graph::Graph, nodeui::View)| {
                nodeui::show(ui, &mut state.0, &BOOK, &mut state.1, &[]);
            },
            (made, Default::default()),
        );
    h.run_steps(4);
    let bad = crate::theme::text_overlaps(&crate::theme::uncovered(h.output(), 80.0, 30.0));
    assert!(bad.is_empty(), "text of a covered node shows through: {bad:?}");
}
