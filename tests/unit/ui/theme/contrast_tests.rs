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

#[test]
fn button_text_stays_readable_when_hovered() {
    // QA-0052: labels on a button are TEXT, never ACCENT or DANGER, which fall under 4.5:1 on the button fill.
    assert!(ratio(TEXT, SURFACE_SELECTED) >= 4.5, "hovered {}", ratio(TEXT, SURFACE_SELECTED));
    assert!(ratio(ACCENT, SURFACE_RAISED) < 4.5 && ratio(DANGER, SURFACE_RAISED) < 4.5);
}
