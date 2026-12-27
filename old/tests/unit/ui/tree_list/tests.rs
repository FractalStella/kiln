use super::*;

#[test]
fn a_row_picture_keeps_its_square_with_or_without_a_texture() {
    let ctx = egui::Context::default();
    let mut sizes = Vec::new();
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        sizes.push(picture(ui, None).0.size());
        sizes.push(picture(ui, Some((egui::TextureId::default(), vec2(200.0, 20.0)))).0.size());
    });
    assert!(sizes.iter().all(|s| *s == vec2(PICTURE, PICTURE)), "{sizes:?}");
}
