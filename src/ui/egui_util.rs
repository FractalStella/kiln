// Small conversions from Kiln's plain types to egui's.
use eframe::egui::{self, Color32, Pos2};

pub fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    crate::util::geom::segment_distance([p.x, p.y], [a.x, a.y], [b.x, b.y])
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Fills the screen with the window that `ctx` draws, or puts it back.
pub fn toggle_fullscreen(ctx: &egui::Context) {
    let now = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!now));
}

/// A field for a value that is stored in another form than it is typed (a number, a list): while it has the keyboard it
/// keeps the words as they are typed. Returns them when they change.
pub fn typed_field(ui: &mut egui::Ui, id: egui::Id, current: String, width: f32, hint: &str, multi: bool) -> Option<String> {
    typed_field_response(ui, id, current, width, hint, multi).inner
}

/// `typed_field` with the field's own answer, for one that also has something to do when the typing ends.
pub fn typed_field_response(
    ui: &mut egui::Ui,
    id: egui::Id,
    current: String,
    width: f32,
    hint: &str,
    multi: bool,
) -> egui::InnerResponse<Option<String>> {
    let edit_id = id.with("edit");
    let focused = ui.memory(|m| m.has_focus(edit_id));
    let mut buffer: String = if focused { ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.clone()) } else { current };
    let widget = if multi {
        crate::theme::kit::TextEdit::multiline(&mut buffer).desired_rows(2).desired_width(f32::INFINITY)
    } else {
        crate::theme::kit::TextEdit::singleline(&mut buffer).desired_width(width).hint_text(hint)
    };
    let response = ui.add(widget.id(edit_id));
    if response.has_focus() || response.changed() {
        ui.data_mut(|d| d.insert_temp(id, buffer.clone()));
    }
    egui::InnerResponse::new(response.changed().then_some(buffer), response)
}

/// What was dropped on `target` in this frame, when it is a `T`. For a place that takes several kinds of things: egui's
/// `dnd_release_payload` throws away a payload of another kind, so the question for the next kind finds nothing.
pub fn dropped<T: std::any::Any + Send + Sync>(target: &egui::Response) -> Option<std::sync::Arc<T>> {
    egui::DragAndDrop::has_payload_of_type::<T>(&target.ctx).then(|| target.dnd_release_payload::<T>()).flatten()
}

#[cfg(test)]
#[path = "../../tests/unit/ui/egui_util/tests.rs"]
mod tests;
