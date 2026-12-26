use super::*;

/// The fields X and Y side by side, as the inspector draws them.
struct Fields {
    ctx: egui::Context,
    at: [f64; 2],
}

impl Fields {
    fn frame(&mut self, events: Vec<egui::Event>) {
        let input =
            egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 100.0))), events, ..Default::default() };
        let at = &mut self.at;
        crate::theme::run_headless(&self.ctx, input, |ui| {
            ui.horizontal(|ui| {
                for (i, value) in at.iter_mut().enumerate() {
                    spin(ui, egui::Id::unique(("field", i)), value, None, 0.0, 3, "", None, 80.0);
                }
            });
        });
    }

    fn key(&mut self, key: egui::Key) {
        self.key_with(key, egui::Modifiers::NONE);
    }

    fn key_with(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
    }
}

#[test]
fn tab_goes_from_one_number_to_the_next_ready_to_type() {
    let mut fields = Fields { ctx: egui::Context::default(), at: [1.0, 2.0] };
    fields.frame(vec![]);
    fields.key(egui::Key::Tab);
    fields.frame(vec![egui::Event::Text("460".into())]);
    fields.key(egui::Key::Tab);
    fields.frame(vec![egui::Event::Text("180".into())]);
    fields.key(egui::Key::Enter);
    assert_eq!(fields.at, [460.0, 180.0]);
}

#[test]
fn shift_tab_goes_back_and_keeps_what_was_typed() {
    let mut fields = Fields { ctx: egui::Context::default(), at: [1.0, 2.0] };
    fields.frame(vec![]);
    fields.key(egui::Key::Tab);
    fields.key(egui::Key::Tab);
    fields.frame(vec![egui::Event::Text("180".into())]);
    fields.key_with(egui::Key::Tab, egui::Modifiers::SHIFT);
    fields.frame(vec![egui::Event::Text("460".into())]);
    fields.key(egui::Key::Enter);
    assert_eq!(fields.at, [460.0, 180.0]);
}

#[test]
fn typing_is_not_given_to_another_value() {
    let ctx = egui::Context::default();
    let id = egui::Id::unique("field");
    let frame = |value: &str, events: Vec<egui::Event>| {
        let input = egui::RawInput { events, ..Default::default() };
        let mut given = None;
        crate::theme::run_headless(&ctx, input, |ui| given = text_field(ui, id, value, false));
        given
    };
    frame("smile", vec![]);
    ctx.memory_mut(|m| m.request_focus(id));
    frame("smile", vec![]);
    frame("smile", vec![egui::Event::Text("x".into())]);
    ctx.memory_mut(|m| m.surrender_focus(id));
    assert_eq!(frame("angry", vec![]), None);
    assert_eq!(frame("angry", vec![]), None);
}

/// One frame with a button that takes the keyboard when it is clicked, as a row of the scene tree does, above a field.
fn button_over_field(ctx: &egui::Context, events: Vec<egui::Event>) -> (Option<String>, egui::Pos2) {
    let input =
        egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 100.0))), events, ..Default::default() };
    let mut out = (None, egui::Pos2::ZERO);
    crate::theme::run_headless(ctx, input, |ui| {
        let row = ui.add(crate::theme::kit::Button::new("Another node"));
        if row.clicked() {
            row.request_focus();
        }
        out = (text_field(ui, egui::Id::unique("field"), "Button", false), row.rect.center());
    });
    out
}

fn type_over(ctx: &egui::Context, text: &str) {
    button_over_field(ctx, vec![]);
    ctx.memory_mut(|m| m.request_focus(egui::Id::unique("field")));
    button_over_field(ctx, vec![]);
    let typed = button_over_field(ctx, vec![egui::Event::Text(text.into())]).0;
    assert_eq!(typed, None, "given only when the typing ends");
}

#[test]
fn a_click_that_takes_the_keyboard_does_not_lose_the_typed_text() {
    let ctx = egui::Context::default();
    type_over(&ctx, "s");
    let at = button_over_field(&ctx, vec![]).1;
    let mut given = vec![];
    for pressed in [true, false] {
        let press = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        given.extend(button_over_field(&ctx, vec![egui::Event::PointerMoved(at), press]).0);
    }
    given.extend(button_over_field(&ctx, vec![]).0);
    assert_eq!(given.len(), 1);
    assert!(given[0].contains('s') && given[0].contains("Button"));
}

#[test]
fn saving_ends_the_typing_first() {
    let ctx = egui::Context::default();
    assert!(!finish_typing(&ctx), "nothing is being typed");
    type_over(&ctx, "s");
    assert!(finish_typing(&ctx));
    assert!(button_over_field(&ctx, vec![]).0.is_some());
    button_over_field(&ctx, vec![]);
    assert!(!finish_typing(&ctx), "handed over");
}
