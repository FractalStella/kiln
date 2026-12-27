use super::*;

#[test]
fn every_kind_of_colour_takes_and_gives_the_same_colour() {
    fn round<C: Colour>(mut c: C, rgba: [u8; 4]) -> Option<[u8; 4]> {
        c.set(Some(rgba));
        c.rgba()
    }
    let see_through = [12, 200, 90, 128];
    assert_eq!(round([0u8; 4], see_through), Some(see_through));
    assert_eq!(round([0f32; 4], see_through), Some(see_through));
    let solid = [12, 200, 90, 255];
    assert_eq!(round([0u8; 3], see_through), Some(solid), "a colour without opacity drops it");
    assert_eq!(round([0f32; 3], solid), Some(solid));
    assert_eq!(round(Color32::BLACK, solid), Some(solid));
    assert_eq!(round(None::<[u8; 3]>, solid), Some(solid));
}

#[test]
fn only_an_optional_colour_can_be_none() {
    let mut cover = Some([1, 2, 3]);
    cover.set(None);
    assert_eq!(cover, None);
    let mut plain = [1u8, 2, 3];
    plain.set(None);
    assert_eq!(plain, [1, 2, 3]);
}

#[test]
fn the_hex_field_sets_a_colour_only_when_one_was_typed_or_entered() {
    let cur = [255, 122, 46];
    let solid = |rgb| Some(Hex { rgb, alpha: None });
    assert_eq!(hex_commit("#ff7a2e", cur, false, false), None, "a click away from an untouched field keeps transparent");
    assert_eq!(hex_commit("#ff7a2e", cur, true, false), solid(cur), "Enter sets it");
    assert_eq!(hex_commit("#000000", cur, false, false), solid([0, 0, 0]));
    assert_eq!(hex_commit("#000000", cur, true, true), None, "Esc cancels");
    assert_eq!(hex_commit("nope", cur, true, false), None);
}

#[test]
fn a_hex_sets_the_opacity_only_with_eight_digits() {
    assert_eq!(read_hex("ff7a2e").unwrap().alpha, None);
    assert_eq!(read_hex("#ff7a2e80").unwrap().alpha, Some(128));
}

#[test]
fn a_colour_changed_elsewhere_takes_the_place_of_a_focused_hex() {
    let typed = |text: &str, from| HexText { text: text.into(), from, pass: 7 };
    let (old, new) = ([255, 122, 46], [0, 0, 255]);
    assert!(typed("#ff7", old).holds(old, 8), "half typed");
    assert!(!typed("#ff7a2e", old).holds(new, 8), "the wheel moved meanwhile");
    assert!(typed("#0000ff", old).holds(new, 8), "the field itself set the new colour");
    assert!(!typed("#ff7a2e", old).holds(old, 20), "left behind by a closed card");
}

#[test]
fn picked_colours_come_before_the_basic_ones_once_each() {
    let ctx = egui::Context::default();
    assert_eq!(quick_colours(&ctx, CARD_SWATCHES), BASIC);
    remember(&ctx, [1, 2, 3]);
    remember(&ctx, BASIC[4]);
    remember(&ctx, [1, 2, 3]);
    let row = quick_colours(&ctx, CARD_SWATCHES);
    assert_eq!(row[..3], [[1, 2, 3], BASIC[4], BASIC[0]]);
    assert_eq!(row.len(), CARD_SWATCHES);
    assert_eq!(row.iter().filter(|c| **c == BASIC[4]).count(), 1);
}

#[test]
fn a_click_opens_the_card_and_a_click_outside_closes_it() {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut colour = [10u8, 20, 30];
    let mut at = Rect::NOTHING;
    let mut pass = |events: Vec<egui::Event>| {
        let screen = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0)));
        let _ = ctx.run_ui(egui::RawInput { screen_rect: screen, events, ..Default::default() }, |ui| {
            at = button(ui, &mut colour).rect;
        });
        (at.center(), egui::Popup::is_any_open(&ctx))
    };
    let click = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let (centre, open) = pass(vec![]);
    assert!(!open);
    pass(vec![egui::Event::PointerMoved(centre), click(centre, true)]);
    pass(vec![click(centre, false)]);
    assert!(pass(vec![]).1, "a click opens it");
    let away = egui::pos2(790.0, 590.0);
    pass(vec![egui::Event::PointerMoved(away), click(away, true)]);
    pass(vec![click(away, false)]);
    assert!(!pass(vec![]).1, "a click outside closes it");
    assert_eq!(colour, [10, 20, 30], "opening and closing it changes nothing");
}

#[test]
fn a_whole_hex_fits_the_narrowest_dock() {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut text = 0.0;
    let _ = ctx.run_ui(Default::default(), |ui| {
        let font = egui::FontId::monospace(theme::text::SMALL);
        text = ui.painter().layout_no_wrap("#5a8a2e".into(), font, theme::TEXT).size().x + HEX_MARGIN.x * 2.0;
    });
    /// The dock's margins and its scroll bar.
    const AROUND: f32 = 60.0;
    let width = size::DOCK_SIDE.min - AROUND;
    let (number, hex) = value_widths(width);
    assert!(hex >= text, "{hex} for {text}");
    assert!(number * 3.0 + hex + size::GAP_S * 3.0 <= width + 0.01);
}
