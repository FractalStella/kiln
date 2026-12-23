use super::*;

fn frame(ctx: &egui::Context, events: Vec<egui::Event>, add: impl FnMut(&mut Ui)) {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 400.0));
    let _ = crate::theme::run_headless(ctx, egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, add);
}

fn click(at: Pos2) -> [Vec<egui::Event>; 3] {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    [vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)]]
}

#[test]
fn a_fold_opens_on_a_click_and_remembers_it() {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let (mut head, mut open) = (Rect::NOTHING, true);
    let mut draw = |ctx: &egui::Context, events: Vec<egui::Event>| {
        frame(ctx, events, |ui| {
            let out = Fold::new("Advanced").show(ui, |ui| ui.label("inside"));
            (head, open) = (out.header_response.rect, out.body_returned.is_some());
        });
        (head, open)
    };
    let (head, open) = draw(&ctx, vec![]);
    assert!(!open, "folded until asked");
    for events in click(head.center()) {
        draw(&ctx, events);
    }
    for _ in 0..30 {
        draw(&ctx, vec![]);
    }
    assert!(draw(&ctx, vec![]).1, "open after a click");
}

#[test]
fn a_button_elsewhere_can_unfold_it_and_it_folds_again() {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut open = false;
    let mut draw = |now: bool| {
        frame(&ctx, vec![], |ui| open = Fold::new("Rare").unfold(now).head(ui));
        open
    };
    assert!(!draw(false));
    assert!(draw(true));
    assert!(draw(false), "it stays open until it is folded");
}

#[test]
fn a_fold_inside_a_fold_is_a_quiet_row() {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut quiet = (true, false);
    frame(&ctx, vec![], |ui| {
        quiet.0 = Fold::new("Outer").quiet(ui);
        Fold::new("Outer").default_open(true).show(ui, |ui| quiet.1 = Fold::new("Inner").quiet(ui));
    });
    assert_eq!(quiet, (false, true));
}

#[test]
fn cards_lay_out_without_overlapping_text() {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 600.0));
    let mut open = true;
    let out = crate::theme::run_headless(&ctx, egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
        section_card(ui, "Graphics", "Quality presets", "sliders", |ui| {
            super::super::form_row(ui, "Sharpness", "How sharp", |ui| ui.label("high"));
            super::super::shown_value(ui, "forward_plus", true);
        });
        section_card_fold(ui, &mut open, "Look", "Colours", "light", |ui| ui.label("body"));
        item_card(ui, "plug", TEXT, true, true, |ui| ui.label("A plugin"));
        group(ui, |ui| ui.label("Grouped"));
    });
    assert!(crate::theme::text_overlaps(&out).is_empty(), "{:?}", crate::theme::text_overlaps(&out));
}
