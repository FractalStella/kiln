//! QA-0018: buttons and their borders must stand out from the panel they sit on (WCAG contrast ratios).
use super::*;

fn luminance(c: egui::Color32) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

fn ratio(a: egui::Color32, b: egui::Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn a_button_border_is_easy_to_see_on_the_panel() {
    assert!(ratio(BORDER, SURFACE) >= 3.0, "border {}", ratio(BORDER, SURFACE));
}

#[test]
fn the_main_button_is_easy_to_see_on_the_panel() {
    assert!(ratio(ACCENT_FILL, SURFACE) >= 3.0, "main button {}", ratio(ACCENT_FILL, SURFACE));
}

#[test]
fn button_text_is_readable_on_the_button() {
    assert!(ratio(TEXT, SURFACE_RAISED) >= 4.5 && ratio(TEXT, ACCENT_FILL) >= 4.0);
}

#[test]
fn surfaces_keep_their_order() {
    let order = [BACKGROUND, SURFACE_SUNKEN, SURFACE, SURFACE_RAISED, SURFACE_SELECTED];
    assert!(order.windows(2).all(|w| luminance(w[0]) < luminance(w[1])));
}
