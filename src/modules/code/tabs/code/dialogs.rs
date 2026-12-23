//! The frame of Code's questions: `theme::dialog_window` with Cancel, then the main button at the right. The shared
//! dialog (`ui::dialog`, UI plan 2.5) takes its place when it is built.
use crate::theme;
use crate::ui::window;
use eframe::egui;

/// How a question was answered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Answer {
    Main,
    /// The button at the left, away from the other two: the choice that loses something.
    Other,
    Cancel,
}

/// The main button of a question.
#[derive(Clone, Copy)]
pub(super) enum Main<'a> {
    Do(&'a str),
    /// It destroys something: red instead of the filled button.
    Destroy(&'a str),
}

/// The last row of a question. Esc is Cancel, and Enter the main button while it is `on`: never one that destroys.
pub(super) fn foot(ui: &mut egui::Ui, main: Main, on: bool, other: &str) -> Option<Answer> {
    let mut answer = None;
    ui.add_space(theme::size::GAP_M);
    window::footer(ui, |ui| {
        if !other.is_empty() && theme::btn_any(ui, theme::danger(other)).clicked() {
            answer = Some(Answer::Other);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let go = match main {
                Main::Do(label) => theme::primary_button_if(ui, on, "", label),
                Main::Destroy(label) => theme::btn_if(ui, on, theme::danger(label)),
            };
            if go.clicked() {
                answer = Some(Answer::Main);
            }
            if theme::quiet_button(ui, "Cancel", "Esc").clicked() {
                answer = Some(Answer::Cancel);
            }
        });
    });
    if answer.is_none() && theme::esc_pressed(ui.ctx()) {
        answer = Some(Answer::Cancel);
    }
    if answer.is_none() && on && matches!(main, Main::Do(_)) && theme::enter_pressed(ui) {
        answer = Some(Answer::Main);
    }
    answer
}

/// Takes the keyboard from the editor when the question `name` opens, so nothing more is typed into the file. A question
/// with a field then gives it to that field (`theme::autofocus`).
pub(super) fn take_keyboard(ctx: &egui::Context, name: &str) {
    let id = egui::Id::unique(("code_question", name));
    let now = ctx.cumulative_pass_nr();
    let last = ctx.data_mut(|d| {
        let last = d.get_temp::<u64>(id);
        d.insert_temp(id, now);
        last
    });
    if last.is_none_or(|last| last + 1 < now) {
        ctx.memory_mut(|m| m.focused().into_iter().for_each(|had| m.surrender_focus(had)));
    }
}

/// A question in the middle of the window. `body` draws it and says whether the main button can be pressed; `room` is
/// the height kept for what it may show later (a window never grows).
pub(super) fn ask(
    ctx: &egui::Context,
    title: &str,
    main: Main,
    other: &str,
    room: f32,
    body: impl FnOnce(&mut egui::Ui) -> bool,
) -> Option<Answer> {
    take_keyboard(ctx, title);
    let shown = theme::dialog_window(title, theme::MODAL_W).room(room).show(ctx, |ui| {
        theme::dialog_look(ui);
        let on = body(ui);
        foot(ui, main, on, other)
    });
    shown.and_then(|s| s.inner).flatten()
}
