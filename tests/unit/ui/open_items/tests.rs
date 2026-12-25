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

/// A module can draw its own picture and have a second tab open; without a click nothing is asked.
#[test]
fn a_strip_takes_what_is_the_modules_own() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0)));
    let drawn = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut open = vec![1, 2, 3];
    theme::run_headless(&ctx, egui::RawInput { screen_rect, ..Default::default() }, |ui| {
        let strip = Strip { id: "own", thing: "board", open: &mut open, cur: Some(1) };
        let item = |k: &i32| {
            let drawn = drawn.clone();
            let picture = Picture::Drawn(Box::new(move |_, _| drawn.set(drawn.get() + 1)));
            (*k != 2).then(|| Item { name: k.to_string(), tip: String::new(), unsaved: false, picture })
        };
        let out = strip.show_own(ui, item, Own { beside: Some(3), rows: &mut |_, _| {} }, |_| {});
        assert!(out.show.is_none() && out.twice.is_none() && out.rename.is_none());
    });
    assert!(drawn.get() >= 2, "both tabs that can be shown");
    assert_eq!(open, [1, 2, 3]);
}

/// Two tabs clicked quickly after each other: the second one shows.
#[test]
fn two_quick_clicks_show_the_tab_clicked_last() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    // Where each tab's picture was drawn.
    let places = std::rc::Rc::new(std::cell::RefCell::new([egui::Pos2::ZERO; 2]));
    let (mut open, mut cur, mut time) = (vec![0usize, 1], 0, 0.0);
    let mut frame = |events: Vec<egui::Event>| {
        time += 0.02;
        let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0)));
        theme::run_headless(&ctx, egui::RawInput { screen_rect, time: Some(time), events, ..Default::default() }, |ui| {
            let strip = Strip { id: "quick", thing: "note", open: &mut open, cur: Some(cur) };
            let item = |k: &usize| {
                let (k, places) = (*k, places.clone());
                let picture = Picture::Drawn(Box::new(move |_, r| places.borrow_mut()[k] = r.center()));
                Some(Item { name: format!("Note {k}"), tip: String::new(), unsaved: false, picture })
            };
            cur = strip.show(ui, item, |_| {}).show.unwrap_or(cur);
        });
        cur
    };
    frame(vec![]);
    let mut click = |tab: usize| {
        let pos = places.borrow()[tab];
        let (button, modifiers) = (egui::PointerButton::Primary, egui::Modifiers::NONE);
        frame(vec![egui::Event::PointerMoved(pos)]);
        frame(vec![egui::Event::PointerButton { pos, button, pressed: true, modifiers }]);
        frame(vec![egui::Event::PointerButton { pos, button, pressed: false, modifiers }])
    };
    assert_eq!(click(1), 1);
    assert_eq!(click(0), 0);
}
