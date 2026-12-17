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
    // The label on the one filled button passes AA (4.72:1 with #f3ebe4 on #b84000).
    assert!(ratio(TEXT, ACCENT_FILL) >= 4.5, "{}", ratio(TEXT, ACCENT_FILL));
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

#[test]
fn state_and_group_colours_read_on_every_panel_surface() {
    let inks = [DANGER, WARNING, SUCCESS, INFO, GROUP_1, GROUP_2, GROUP_3, GROUP_4, GROUP_5, GROUP_6, GROUP_7, GROUP_8];
    for ink in inks {
        for back in [DOCK, BACKGROUND, FIELD, PANEL_HEADER, CONTROL] {
            assert!(ratio(ink, back) >= 4.5, "{ink:?} on {back:?}: {}", ratio(ink, back));
        }
    }
}

#[test]
fn state_badges_are_visible_on_their_disc() {
    for kind in [StateKind::Empty, StateKind::Loading, StateKind::Error, StateKind::Offline, StateKind::Missing] {
        assert!(ratio(kind.ink(), FIELD) >= 3.0, "{kind:?}: {}", ratio(kind.ink(), FIELD));
    }
}

#[test]
fn the_selected_row_edge_and_text_pass() {
    for text in [TEXT, TEXT_SECONDARY, TEXT_MUTED] {
        assert!(ratio(text, SELECTED) >= 4.5, "{text:?}: {}", ratio(text, SELECTED));
    }
    assert!(ratio(TEXT_SECONDARY, SELECTED) >= 3.0);
}

#[test]
fn the_focus_ring_is_thick_and_visible_on_every_surface() {
    assert!(FOCUS_RING_WIDTH >= 2.0);
    for back in CHROME {
        assert!(ratio(TEXT, back) >= 3.0);
    }
    assert!(ratio(TEXT, ACCENT_FILL) >= 3.0);
}

#[test]
fn muted_text_passes_on_the_hover_and_selected_fills() {
    for back in [HOVER, SELECTED] {
        assert!(ratio(TEXT_MUTED, back) >= 4.5, "{back:?}: {}", ratio(TEXT_MUTED, back));
    }
}

#[test]
fn a_disabled_label_stays_readable_on_a_control() {
    // egui greys a disabled widget by tinting its colour towards the panel fill; the label colours of controls keep 3:1.
    for text in [TEXT, TEXT_SECONDARY] {
        let greyed = egui::ecolor::tint_color_towards(text, DOCK);
        assert!(ratio(greyed, CONTROL) >= 3.0, "{text:?}: {}", ratio(greyed, CONTROL));
    }
}
