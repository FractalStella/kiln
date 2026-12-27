use super::*;

#[test]
fn the_longest_number_has_every_digit_of_the_range() {
    assert_eq!(longest_number((0.0, 9.0), 0), "0");
    assert_eq!(longest_number((0.0, 100.0), 1), "000.0");
    assert_eq!(longest_number((-180.0, 180.0), 0), "-000");
    assert_eq!(longest_number((-1.0, 1.0), 2), "-0.00");
    // Not a range a number is typed in, only a guard.
    assert_eq!(longest_number((f64::NEG_INFINITY, f64::INFINITY), 0), "");
    assert_eq!(longest_number((0.0, 1e12), 0), "");
}

/// Draws a number in a frame with `events`, as a slow computer would get them.
fn number_frame(ctx: &Context, value: &mut f64, frame: usize, events: Vec<Event>) -> Rect {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))),
        time: Some(frame as f64 / 8.0),
        events,
        ..Default::default()
    };
    let mut place = Rect::NOTHING;
    let _ = ctx.run_ui(input, |ui| place = ui.add(DragValue::new(value).range(0.0..=9999.0)).rect);
    place
}

#[test]
fn a_number_typed_in_the_frame_of_the_click_arrives() {
    let ctx = Context::default();
    crate::theme::apply(&ctx);
    let mut value = 5.0;
    number_frame(&ctx, &mut value, 0, vec![]);
    let at = number_frame(&ctx, &mut value, 1, vec![]).center();
    let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let text = |text: &str| Event::Text(text.into());
    number_frame(&ctx, &mut value, 2, vec![Event::PointerMoved(at), button(true)]);
    number_frame(&ctx, &mut value, 3, vec![button(false), text("1"), text("9")]);
    number_frame(&ctx, &mut value, 4, vec![text("2")]);
    number_frame(&ctx, &mut value, 5, vec![text("0")]);
    assert_eq!(value, 1920.0);
}
