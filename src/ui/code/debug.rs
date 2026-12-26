//! What every debugger of Kiln shows while a program is paused: its calls, and a line that works out an expression.

use crate::ui::theme::{self, kit};
use eframe::egui::{Align, Layout, RichText, TextStyle, Ui, vec2};

/// The calls that led to the paused line, the newest first, each with its number; `shown` is the one whose variables are
/// listed. Gives the one that was clicked.
pub fn calls(ui: &mut Ui, calls: impl IntoIterator<Item = (usize, String)>, shown: usize) -> Option<usize> {
    let mut picked = None;
    for (call, name) in calls {
        if kit::selectable_label(ui, call == shown, RichText::new(name).monospace().size(theme::text::BODY)).clicked() {
            picked = Some(call);
        }
    }
    picked
}

/// The line to type an expression in, as wide as there is room. True when its value is asked for.
pub fn evaluate(ui: &mut Ui, expression: &mut String) -> bool {
    let size = vec2(ui.available_width(), theme::size::CONTROL);
    let line = ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        let asked = !expression.trim().is_empty();
        let pressed = theme::btn_if(ui, asked, "Evaluate").on_disabled_hover_text("Type an expression first").clicked();
        let field = kit::TextEdit::singleline(expression)
            .hint_text("An expression, like health * 2")
            .desired_width(ui.available_width())
            .font(TextStyle::Monospace);
        pressed || ui.add(field).lost_focus() && theme::enter_pressed(ui)
    });
    line.inner && !expression.trim().is_empty()
}
