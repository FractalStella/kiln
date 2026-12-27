use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

#[test]
fn a_pressed_control_shows_no_tip_until_the_pointer_leaves() {
    let at = std::cell::Cell::new(egui::Pos2::ZERO);
    let mut h = Harness::builder().with_size(egui::vec2(300.0, 200.0)).with_step_dt(0.05).build_ui(|ui| {
        crate::theme::apply(ui.ctx());
        let resp = ui.add(crate::theme::kit::Button::new("Open"));
        at.set(resp.rect.center());
        crate::theme::steady_tip(resp, |ui| {
            ui.label("What it opens");
        });
    });
    h.run_steps(3);
    let over = at.get();
    h.hover_at(over);
    h.run_steps(30);
    assert!(h.query_by_label("What it opens").is_some(), "resting on it shows the tip");
    h.drag_at(over);
    h.step();
    // Not `drop_at`: it also takes the pointer away, and then the tip may come back.
    h.event(egui::Event::PointerButton {
        pos: over,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(30);
    assert!(h.query_by_label("What it opens").is_none(), "the press keeps the tip away");
    h.hover_at(over + egui::vec2(3.0, 0.0));
    h.run_steps(30);
    assert!(h.query_by_label("What it opens").is_none(), "moving inside the control keeps it away");
    h.hover_at(egui::pos2(280.0, 180.0));
    h.run_steps(3);
    h.hover_at(over);
    h.run_steps(30);
    assert!(h.query_by_label("What it opens").is_some(), "leaving and coming back shows it again");
}

#[test]
fn a_greyed_icon_says_what_it_does_and_why_it_is_off() {
    let at = std::cell::Cell::new(egui::Pos2::ZERO);
    let mut h = Harness::builder().with_size(egui::vec2(300.0, 200.0)).with_step_dt(0.05).build_ui(|ui| {
        crate::theme::apply(ui.ctx());
        let resp =
            crate::theme::icon_btn_if(ui, false, "left", "Back to the folder before").on_disabled_hover_text("Nothing to go back to");
        at.set(resp.rect.center());
    });
    h.run_steps(3);
    h.hover_at(at.get());
    h.run_steps(30);
    assert!(h.query_all_by_label("Nothing to go back to").next().is_some());
    // The button has this name itself, so the tip is the second one.
    assert_eq!(h.query_all_by_label("Back to the folder before").count(), 2);
}
