use super::*;
#[test]
fn the_widgets_lay_out_without_overlapping_text() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let items = [
        Brick {
            title: "Low",
            tagline: "Old laptops and integrated graphics",
            icon: "chip",
            glaze: INFO,
            tip_title: "Low",
            tip_body: "Light on the card",
        },
        Brick { title: "Ultra", tagline: "Strong graphics cards", icon: "crown", glaze: ACCENT, tip_title: "", tip_body: "" },
    ];
    let mut on = true;
    let mut open = true;
    let mut v = "a".to_string();
    let out = crate::theme::run_headless(
        &ctx,
        egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 600.0))), ..Default::default() },
        |ui| {
            slab(ui, "Graphics", "Quality presets", "gauge", |ui| {
                bricks(ui, 220.0, &items, Some(0));
                heat_meter(ui, 3, 8, "Cost", "");
                ui.horizontal(|ui| {
                    chip(ui, "On", Tone::Moss);
                    chip(ui, "Needs restart", Tone::Gold);
                    value(ui, "forward_plus", true);
                });
                theme::note(ui, Tone::Gold, "The compatibility renderer ignores these settings.");
                field(ui, "Sharpness", "How sharp", |ui| toggle(ui, &mut on, "Use threads", "Faster"));
                pick(ui, &mut v, &[("a", "Balanced", ""), ("b", "Light", "")]);
            });
            slab_fold(ui, &mut open, "Look", "Colours", "paint3d", |ui| {
                ui.label("body");
            });
        },
    );
    assert!(theme::text_overlaps(&out).is_empty(), "{:?}", theme::text_overlaps(&out));
}
#[test]
fn the_custom_icons_do_not_panic() {
    let ctx = egui::Context::default();
    let _ = crate::theme::run_headless(&ctx, Default::default(), |ui| {
        let p = ui.painter().clone();
        for n in [
            "chip", "bolt", "flame", "crown", "phone", "globe", "pixels", "frame", "gauge", "book", "plug", "link", "layers2", "check",
            "grid",
        ] {
            icon(&p, n, pos2(10.0, 10.0), TEXT);
        }
    });
}
