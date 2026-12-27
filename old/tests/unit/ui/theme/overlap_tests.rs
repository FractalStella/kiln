use super::*;
fn frame(f: impl Fn(&Painter)) -> egui::FullOutput {
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))), ..Default::default() };
    let _ = crate::theme::run_headless(&ctx, input.clone(), |ui| {
        f(ui.painter());
    });
    crate::theme::run_headless(&ctx, input, |ui| {
        f(ui.painter());
    })
}
#[test]
fn the_detector_sees_overflowing_text_and_the_elider_prevents_it() {
    let long = "a_really_long_scene_file_name_that_cannot_fit_in_one_tile.tscn";
    let font = FontId::proportional(11.5);
    let bad = frame(|p| {
        p.text(pos2(10.0, 10.0), egui::Align2::LEFT_TOP, long, font.clone(), Color32::WHITE);
        p.text(pos2(70.0, 10.0), egui::Align2::LEFT_TOP, "neighbour.tscn", font.clone(), Color32::WHITE);
    });
    assert!(!text_overlaps(&bad).is_empty(), "the detector missed an obvious overlap");
    let good = frame(|p| {
        text_fit(p, pos2(10.0, 10.0), egui::Align2::LEFT_TOP, long, font.clone(), Color32::WHITE, 50.0, true);
        p.text(pos2(70.0, 10.0), egui::Align2::LEFT_TOP, "neighbour.tscn", font.clone(), Color32::WHITE);
    });
    assert!(text_overlaps(&good).is_empty(), "elided text still overlaps: {:?}", text_overlaps(&good));
}
#[test]
fn elide_keeps_the_extension_in_the_middle_and_fits() {
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))), ..Default::default() };
    let font = FontId::proportional(12.0);
    let _ = crate::theme::run_headless(&ctx, input.clone(), |_| {});
    let _ = crate::theme::run_headless(&ctx, input, |ui| {
        let p = ui.painter();
        let long = "painting_with_a_long_name.tscn";
        let s = elide(p, long, &font, 80.0, true);
        assert!(s.ends_with(".tscn") && s.contains('…') && s.len() < long.len(), "{s}");
        assert!(p.layout_no_wrap(s, font.clone(), Color32::WHITE).size().x <= 80.5);
        assert_eq!(elide(p, "short", &font, 200.0, true), "short");
        assert_eq!(elide(p, "", &font, 10.0, false), "");
        assert_eq!(elide(p, long, &font, 1.0, false), "");
    });
}

#[test]
fn a_note_plate_stays_inside_its_room_and_wraps_long_text() {
    let room = Rect::from_min_size(pos2(20.0, 20.0), vec2(160.0, 120.0));
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))), ..Default::default() };
    let mut plates = vec![];
    let _ = crate::theme::run_headless(&ctx, input, |ui| {
        let p = ui.painter();
        plates.push(note_plate(p, room, room.center(), "lock", "Setup  ·  rest pose  ·  timeline locked  ·  Tab = Animate", ACCENT));
        plates.push(note_plate(p, room, pos2(room.left(), room.center().y), "lock", "Setup", ACCENT));
    });
    for plate in plates {
        assert!(plate.left() >= room.left() - 0.5 && plate.right() <= room.right() + 0.5, "plate {plate:?} leaves {room:?}");
    }
}

#[test]
fn a_floating_panel_covers_the_text_under_it_unless_it_lets_it_through() {
    let font = FontId::proportional(11.5);
    let seen = |fill: Color32| {
        let out = frame(|p| {
            p.text(pos2(20.0, 20.0), egui::Align2::LEFT_TOP, "A card of the board", font.clone(), Color32::WHITE);
            let r = Rect::from_min_size(pos2(10.0, 10.0), vec2(300.0, 150.0));
            p.add(Shape::Vec(vec![card_shadow().as_shape(r, 4.0).into(), Shape::rect_filled(r, 4.0, fill)]));
            p.text(pos2(22.0, 20.0), egui::Align2::LEFT_TOP, "The panel's title", font.clone(), Color32::WHITE);
        });
        text_overlaps(&uncovered(&out, 200.0, 100.0)).len()
    };
    assert_eq!(seen(DOCK), 0, "an opaque panel hides the card");
    assert_eq!(seen(DOCK.gamma_multiply(0.5)), 1, "the card shows through");
}
