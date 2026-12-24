use super::*;

#[test]
fn the_anchors_cover_the_sixteen_presets() {
    let mut all: Vec<i64> = ANCHOR_SPOTS.iter().flatten().chain(&ANCHOR_WIDE).map(|entry| entry.0).collect();
    all.sort();
    assert_eq!(all, (0..=15).collect::<Vec<i64>>());
}

#[test]
fn every_collider_shape_and_container_has_an_icon_of_its_own() {
    let shapes = MESH_SHAPES.iter().chain(&SOLID_SHAPES).chain(&FLAT_SHAPES).chain([&FLAT_POLYGON]).map(|row| row.0);
    let icons: Vec<&str> = shapes.chain(WRAPPERS.iter().map(|row| row.0)).chain(JOINS.iter().map(|row| row.0)).collect();
    let one_each: std::collections::BTreeSet<&str> = icons.iter().copied().collect();
    assert_eq!(one_each.len(), icons.len());
    let ctx = egui::Context::default();
    let mut missing = vec![];
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        missing = icons.iter().filter(|icon| !theme::has_glyph(ui.painter(), icon)).copied().collect();
    });
    out.textures_delta.clear();
    assert!(missing.is_empty(), "nothing draws {missing:?}");
}

#[test]
fn a_region_is_read_from_text() {
    assert_eq!(rect_of("Rect2(8, 16, 32, 24.5)"), Some(Rect::from_min_size(pos2(8.0, 16.0), vec2(32.0, 24.5))));
    assert_eq!(rect_of("Rect2(8, 16)"), None);
    assert_eq!(rect_of("Vector2(8, 16)"), None);
}
