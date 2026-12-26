//! What every debugger of Kiln shows while a program is paused: its calls, and a line that works out an expression.

use crate::ui::theme::{self, kit};
use eframe::egui::{RichText, TextStyle, Ui};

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

/// The line to type an expression in. True when Enter asks for its value.
pub fn evaluate(ui: &mut Ui, expression: &mut String, width: f32) -> bool {
    let field = kit::TextEdit::singleline(expression)
        .hint_text("Evaluate an expression here, like health * 2")
        .desired_width(width)
        .font(TextStyle::Monospace);
    ui.add(field).lost_focus() && theme::enter_pressed(ui)
}
