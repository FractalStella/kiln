//! How tall a bar or a row comes out in a window of a given width: one that wraps is taller.

pub(crate) fn height_at(width: f32, mut add: impl FnMut(&mut egui::Ui)) -> f32 {
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::theme::fonts(true));
    crate::theme::apply(&ctx);
    let mut high = 0.0;
    // The first frame only measures the text.
    for _ in 0..3 {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 700.0));
        let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let before = ui.available_height();
            add(ui);
            high = before - ui.available_height();
        });
    }
    high
}
