//! Contrast of the chrome roles (WCAG ratios; docs/design.md, Redesign system).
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

const CHROME: [egui::Color32; 9] = [WINDOW_GAP, FIELD, BACKGROUND, PANEL_HEADER, DOCK, CONTROL, SEPARATOR, HOVER, SELECTED];

#[test]
fn every_text_role_passes_aa_on_every_chrome_surface() {
    for text in [TEXT, TEXT_SECONDARY, TEXT_MUTED] {
        for back in CHROME {
            assert!(ratio(text, back) >= 4.5, "{text:?} on {back:?}: {}", ratio(text, back));
        }
    }
}

#[test]
fn the_main_button_is_easy_to_see_on_the_panel() {
    assert!(ratio(ACCENT_FILL, DOCK) >= 3.0, "main button {}", ratio(ACCENT_FILL, DOCK));
}

#[test]
fn text_on_the_main_button_is_readable() {
    // Medium-weight label on the one filled button: 3.7:1 with the approved #f3ebe4 (docs/status/questions.md).
    assert!(ratio(TEXT, ACCENT_FILL) >= 3.7, "{}", ratio(TEXT, ACCENT_FILL));
}

#[test]
fn surfaces_keep_their_order() {
    assert!(CHROME.windows(2).all(|w| luminance(w[0]) < luminance(w[1])));
}

#[test]
fn the_ember_stands_out_on_every_surface() {
    for back in CHROME {
        assert!(ratio(ACCENT, back) >= 4.5, "{back:?}: {}", ratio(ACCENT, back));
    }
}

#[test]
fn a_separator_is_quiet_not_an_outline() {
    assert!(ratio(SEPARATOR, DOCK) < 1.5, "{}", ratio(SEPARATOR, DOCK));
}
