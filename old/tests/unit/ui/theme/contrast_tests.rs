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

const CHROME: [egui::Color32; 8] = [WINDOW_GAP, PANEL_HEADER, DOCK, BAR, HOVER, CONTROL, SELECTED, CONTROL_HOVER];

/// `top` at `alpha` over `under`.
fn over(top: egui::Color32, alpha: f32, under: egui::Color32) -> egui::Color32 {
    let mix = |a: u8, b: u8| (a as f32 * alpha + b as f32 * (1.0 - alpha)).round() as u8;
    egui::Color32::from_rgb(mix(top.r(), under.r()), mix(top.g(), under.g()), mix(top.b(), under.b()))
}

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
    assert!(ratio(TEXT_ON_ACCENT, DANGER_FILL) >= 4.5, "{}", ratio(TEXT_ON_ACCENT, DANGER_FILL));
    assert!(ratio(TEXT_ON_ACCENT, ACCENT_FILL) >= 4.5, "{}", ratio(TEXT_ON_ACCENT, ACCENT_FILL));
}

#[test]
fn surfaces_keep_their_order() {
    assert!(CHROME.windows(2).all(|w| luminance(w[0]) < luminance(w[1])));
}

#[test]
fn the_ember_reads_as_text_on_panels_and_as_an_icon_everywhere() {
    for back in [WINDOW_GAP, PANEL_HEADER, DOCK] {
        assert!(ratio(ACCENT, back) >= 4.5, "{back:?}: {}", ratio(ACCENT, back));
    }
    for back in CHROME {
        assert!(ratio(ACCENT, back) >= 3.0, "{back:?}: {}", ratio(ACCENT, back));
    }
}

#[test]
fn a_separator_is_quiet_not_an_outline() {
    assert!(ratio(SEPARATOR, DOCK) < 2.0, "{}", ratio(SEPARATOR, DOCK));
}

#[test]
fn the_edge_of_a_control_shows_on_every_panel_surface() {
    for back in [PANEL_HEADER, DOCK, BAR] {
        assert!(ratio(CONTROL_EDGE, back) >= 3.0, "{back:?}: {}", ratio(CONTROL_EDGE, back));
    }
    for lit in [TEXT_SECONDARY, SELECTED_EDGE] {
        assert!(ratio(lit, CONTROL_EDGE) >= 3.0, "hovered or chosen against rest, {lit:?}: {}", ratio(lit, CONTROL_EDGE));
    }
}

#[test]
fn state_and_group_colours_read_on_every_panel_surface() {
    let inks = [DANGER, WARNING, SUCCESS, INFO, GROUP_1, GROUP_2, GROUP_3, GROUP_4, GROUP_5, GROUP_6, GROUP_7, GROUP_8];
    for ink in inks {
        for back in [PANEL_HEADER, DOCK, BAR] {
            assert!(ratio(ink, back) >= 4.5, "{ink:?} on {back:?}: {}", ratio(ink, back));
        }
        for back in [CONTROL, SELECTED] {
            assert!(ratio(ink, back) >= 3.0, "icon {ink:?} on {back:?}: {}", ratio(ink, back));
        }
    }
}

#[test]
fn state_badges_are_visible_on_their_disc() {
    for kind in [StateKind::Empty, StateKind::Loading, StateKind::Error, StateKind::Offline, StateKind::Missing] {
        assert!(ratio(kind.ink(), BAR) >= 3.0, "{kind:?}: {}", ratio(kind.ink(), BAR));
    }
}

#[test]
fn the_selected_row_edge_and_text_pass() {
    for text in [TEXT, TEXT_SECONDARY, TEXT_MUTED] {
        assert!(ratio(text, SELECTED) >= 4.5, "{text:?}: {}", ratio(text, SELECTED));
    }
    assert!(ratio(SELECTED_EDGE, SELECTED) >= 3.0);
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
    // egui draws a disabled widget see-through, its fill and its label alike.
    let back = over(CONTROL, look::OFF_ALPHA, DOCK);
    for text in [TEXT, TEXT_SECONDARY] {
        let greyed = over(text, look::OFF_ALPHA, DOCK);
        assert!(ratio(greyed, back) >= 3.0, "{text:?}: {}", ratio(greyed, back));
    }
}

#[test]
fn nothing_is_darker_than_the_panel_it_sits_on() {
    for on_a_panel in [BACKGROUND, BAR, FIELD, CONTROL, HOVER, SELECTED, CONTROL_HOVER, SLIDER_FILL] {
        assert!(luminance(on_a_panel) >= luminance(DOCK), "{on_a_panel:?}");
    }
}

#[test]
fn selected_text_stands_out_in_a_field_and_stays_readable() {
    assert!(ratio(TEXT, TEXT_SELECTION) >= 4.5, "{}", ratio(TEXT, TEXT_SELECTION));
    assert!(ratio(TEXT_SELECTION, FIELD) >= 1.5, "{}", ratio(TEXT_SELECTION, FIELD));
}

#[test]
fn two_states_of_one_thing_differ_by_three_to_one_somewhere() {
    // A chosen row or tile against a hovered or resting one: the light edge.
    for back in [DOCK, BAR, HOVER, SELECTED] {
        assert!(ratio(SELECTED_EDGE, back) >= 3.0, "edge on {back:?}: {}", ratio(SELECTED_EDGE, back));
    }
    // A wrong value against a right one: the red outline on the field.
    assert!(ratio(DANGER, CONTROL) >= 3.0, "{}", ratio(DANGER, CONTROL));
    // The main button under the pointer against at rest: its outline.
    assert!(ratio(TEXT_ON_ACCENT, ACCENT_FILL) >= 3.0);
}
