//! Paint's status bar: facts about the canvas along the bottom. Nothing in `crates/` shows them yet.
use super::*;

impl Paint {
    /// The bottom bar: size, colour format, the pixel under the pointer and the current layer; messages after them.
    /// `here` is the colour seen under the pointer (`Doc::seen`), with its place.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui, doc: Option<&Doc>, here: Option<((i32, i32), [u8; 4])>) {
        use crate::theme::fact;
        // An old message never sits in the bar, but the one asking for a pinned brush's keys stays until they come.
        if self.brushes.pin_recording.is_none() && !crate::theme::message_fresh(ui, "paint", &self.status) {
            self.status.clear();
        }
        let note = self.status == self.status_note;
        // The status text is taken for the frame, so the right side can change `self`.
        let status = std::mem::take(&mut self.status);
        let lays = self.lays_colour();
        let bare = self.board.bare;
        let scribbling = doc.and_then(|d| self.scribbles.shows_in(d.id));
        crate::theme::status_bar(
            ui,
            "paint",
            |ui| {
                if let Some(d) = doc {
                    fact(ui, "size", format!("{} × {} px", d.buf.w, d.buf.h));
                    // Every Paint canvas is 8-bit RGBA in sRGB until Paint gains other formats (docs/modules/Paint.md).
                    let format = match &d.stack.colours {
                        Some(s) => crate::util::text::pl(format!("Indexed · {} colour(s)", s.colours.len())),
                        None => "RGBA 8-bit · sRGB".into(),
                    };
                    fact(ui, "format", format);
                    if let Some(l) = d.stack.list.get(d.stack.active) {
                        fact(ui, "layer", format!("Layer: {}", l.name));
                    }
                }
                if let Some(wait) = scribbling {
                    ui.ctx().request_repaint_after(wait);
                }
                if scribbling == Some(Duration::ZERO) {
                    crate::theme::hint(ui, "Working out the flat colours…");
                } else if status.is_empty() && doc.is_some() && lays && !bare {
                    crate::theme::hint(ui, "Right button paints with the second colour");
                }
                if !status.is_empty() {
                    let ink = if note { crate::theme::TEXT_SECONDARY } else { crate::theme::WARNING };
                    crate::theme::message(ui, &status, ink);
                }
            },
            |ui| {
                if doc.is_none() {
                    return;
                }
                // The colour you see (every layer and its opacity), not just the current layer's pixel.
                let (at, colour) = match here {
                    Some(((x, y), p)) => {
                        let alpha = if p[3] < 255 { format!(" a{}", p[3]) } else { String::new() };
                        (format!("x {x} y {y}"), format!("{}{alpha}", ops::rgb2hex([p[0], p[1], p[2]])))
                    }
                    None => ("x – y –".into(), String::new()),
                };
                fact(ui, "at", at);
                fact(ui, "colour", colour);
                // Last, so it stands left of the two facts and its two widths move neither.
                self.timelapse_status(ui);
            },
        );
        // The click on the right may have left a message of its own.
        if self.status.is_empty() {
            self.status = status;
        }
    }
}
