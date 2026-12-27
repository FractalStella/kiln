use super::*;
use crate::theme::Tone;
use eframe::egui::pos2;
#[test]
fn the_widgets_lay_out_without_overlapping_text() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut on = true;
    let mut v = "a".to_string();
    let out = crate::theme::run_headless(
        &ctx,
        egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 600.0))), ..Default::default() },
        |ui| {
            theme::kit::section_card(ui, "Graphics", "Quality presets", "gauge", |ui| {
                heat_meter(ui, 3, 8, "Cost", "");
                ui.horizontal(|ui| {
                    theme::kit::chip(ui, "On", Tone::Moss);
                    theme::kit::chip(ui, "Needs restart", Tone::Gold);
                });
                theme::note(ui, Tone::Gold, "The compatibility renderer ignores these settings.");
                theme::kit::form_row(ui, "Sharpness", "How sharp", |ui| toggle(ui, &mut on, "Use threads", "Faster"));
                theme::segmented_str(ui, &mut v, &[("a", "Balanced", ""), ("b", "Light", "")]);
            });
        },
    );
    assert!(theme::text_overlaps(&out).is_empty(), "{:?}", theme::text_overlaps(&out));
}
