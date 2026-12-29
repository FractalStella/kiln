use super::*;

#[test]
fn file_tabs_draw_only_what_the_shell_offers() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let frame = |files: Option<Files>| {
        offer(&ctx, files);
        let mut used = 0.0;
        let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0)));
        theme::run_headless(&ctx, egui::RawInput { screen_rect, ..Default::default() }, |ui| {
            let before = ui.available_height();
            super::files(ui, "font");
            used = before - ui.available_height();
        });
        used
    };
    assert_eq!(frame(None), 0.0);
    let file = File { name: "a.kfont".into(), tip: String::new(), unsaved: true };
    assert!(frame(Some(Files { list: vec![file], ..Files::default() })) >= size::HEADER);
    assert_eq!(asked(&ctx), None);
}
