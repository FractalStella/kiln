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

/// In a strip with more tabs than fit, an opened document comes into sight, also when it was closed and opened again.
/// With two open side by side the strip stays where it was scrolled.
#[test]
fn an_opened_document_is_scrolled_into_sight_once() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut time = 0.0;
    let mut left_of = |names: &[&str], open: &[&str], wheel: f32| {
        let mut left = std::collections::HashMap::new();
        // Long enough for the scrolling to end.
        for frame in 0..40 {
            time += 0.05;
            let mut events = vec![egui::Event::PointerMoved(pos2(100.0, 10.0))];
            if frame == 0 && wheel != 0.0 {
                let (unit, phase) = (egui::MouseWheelUnit::Point, egui::TouchPhase::Move);
                events.push(egui::Event::MouseWheel {
                    unit,
                    delta: vec2(wheel, 0.0),
                    phase,
                    modifiers: egui::Modifiers::NONE,
                    source: egui::MouseWheelSource::Unknown,
                });
            }
            let screen_rect = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0)));
            theme::run_headless(&ctx, egui::RawInput { screen_rect, time: Some(time), events, ..Default::default() }, |ui| {
                strip(ui, |ui| {
                    scroll(ui, "tabs", |ui| {
                        for name in names {
                            let doc = Document { name, open: open.contains(name), ..Default::default() };
                            left.insert(name.to_string(), document(ui, &doc, |_, _| {}).tab.rect.left());
                        }
                    })
                });
            });
        }
        left
    };
    let all = ["first one", "second one", "third one", "fourth one", "fifth one", "last one"];
    let seen = |x: f32| (0.0..300.0).contains(&x);
    assert!(seen(left_of(&all, &["last one"], 0.0)["last one"]));
    assert!(seen(left_of(&all[..5], &["first one"], 0.0)["first one"]));
    assert!(seen(left_of(&all, &["last one"], 0.0)["last one"]), "opened again");
    let both = ["first one", "last one"];
    let before = left_of(&all, &both, 0.0)["first one"];
    let scrolled = left_of(&all, &both, -60.0)["first one"];
    assert!(scrolled < before, "the wheel scrolls it");
    assert_eq!(left_of(&all, &both, 0.0)["first one"], scrolled, "it stays where it is");
}
