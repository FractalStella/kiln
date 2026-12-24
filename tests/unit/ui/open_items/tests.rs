use super::*;

#[test]
fn things_of_one_name_are_told_apart() {
    let keys = by_name(["Ink", "Pen", "Ink"].into_iter());
    assert_eq!(keys, [("Ink".to_string(), 0), ("Pen".to_string(), 0), ("Ink".to_string(), 1)]);
}

#[test]
fn what_shows_has_a_tab_and_a_renamed_one_keeps_its_place() {
    let mut open: Vec<&str> = vec![];
    settle(&mut open, &["a", "b", "c"], Some(&"b"));
    assert_eq!(open, ["b"]);
    settle(&mut open, &["a", "b", "c"], Some(&"a"));
    assert_eq!(open, ["b", "a"]);
    settle(&mut open, &["a", "new", "c"], Some(&"new"));
    assert_eq!(open, ["new", "a"], "b was renamed");
    settle(&mut open, &["a"], Some(&"a"));
    assert_eq!(open, ["a"]);
}

#[test]
fn closing_shows_the_neighbour_and_keeps_the_last() {
    let mut open = vec![1, 2, 3];
    assert_eq!(close(&mut open, &2, Some(&2)), Some(3));
    assert_eq!(close(&mut open, &1, Some(&3)), None, "another one shows");
    assert_eq!(open, [3]);
    assert_eq!(close(&mut open, &3, Some(&3)), None);
    assert_eq!(open, [3]);
}

#[test]
fn a_step_wraps_round() {
    assert_eq!(step(&[1, 2, 3], Some(&3), 1), Some(1));
    assert_eq!(step(&[1, 2, 3], Some(&1), -1), Some(3));
    assert_eq!(step(&[1], Some(&1), 1), None);
}

#[test]
fn file_tabs_draw_only_what_the_shell_offers() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let frame = |files: Option<Files>| {
        offer(&ctx, files);
        let mut used = 0.0;
        let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0)));
        theme::run_headless(&ctx, egui::RawInput { screen_rect, ..Default::default() }, |ui| {
            let before = ui.available_height();
            super::files(ui, "font");
            used = before - ui.available_height();
        });
        used
    };
    assert_eq!(frame(None), 0.0);
    let file = File { name: "a.kfont".into(), tip: String::new(), unsaved: true };
    assert!(frame(Some(Files { list: vec![file], ..Files::default() })) >= size::HEADER);
    assert_eq!(asked(&ctx), None);
}
