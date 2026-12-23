use super::*;

#[test]
fn a_long_name_does_not_widen_a_document_tab_past_its_limit() {
    assert_eq!(document_width(900.0, false, true), document_width(NAME_MAX, false, true));
}

#[test]
fn the_unsaved_dot_and_the_close_button_have_their_own_room() {
    let plain = document_width(40.0, false, false);
    assert_eq!(document_width(40.0, true, false), plain + size::GAP_S + DOT);
    assert_eq!(document_width(40.0, false, true), plain + size::GAP_S + size::ICON);
}

#[test]
fn the_open_tab_takes_the_colour_of_what_it_opens_and_is_lighter_than_its_strip() {
    assert_eq!(Joins::Panel.colour(), theme::DOCK);
    assert_eq!(Joins::Document.colour(), theme::BAR);
    let light = |c: Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    assert!(light(Joins::Panel.colour()) > light(theme::PANEL_HEADER));
    assert!(light(Joins::Document.colour()) > light(theme::PANEL_HEADER));
}
