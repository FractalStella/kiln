//! Rename several layers at once (QA-0301): a name pattern and find and replace over the picked layers, each shown
//! with its preview on a white, grey or black backdrop. A name typed in a row beats the pattern.
use super::super::{Dialog, Doc, Paint};
use super::PREVIEW;
use crate::theme::{kit, size};
use crate::ui::dialog::{self, Answer};
use eframe::egui;

/// What the previews stand on.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(in super::super) enum Backdrop {
    White,
    #[default]
    Grey,
    Black,
}

impl Backdrop {
    fn colour(self) -> egui::Color32 {
        egui::Color32::from_gray(match self {
            Backdrop::White => 255, // not a role: picture backdrop
            Backdrop::Grey => 128,
            Backdrop::Black => 0,
        })
    }
}

/// The window while it is open.
pub(in super::super) struct Form {
    doc: u32,
    /// Top first, as the list shows them: (uid, old name, the name typed by hand).
    rows: Vec<(u32, String, Option<String>)>,
    pattern: String,
    find: String,
    replace: String,
}

/// The name `old` gets. Find and replace works on the old name first; then in `pattern` (when there is one) `*` is
/// that name and a run of `#` is the number `n`, padded to the run's length. An empty result keeps the old name.
pub(in super::super) fn new_name(old: &str, n: usize, pattern: &str, find: &str, replace: &str) -> String {
    let base = if find.is_empty() { old.to_string() } else { old.replace(find, replace) };
    let mut out = String::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' => out.push_str(&base),
            '#' => {
                let mut wide = 1;
                while chars.next_if_eq(&'#').is_some() {
                    wide += 1;
                }
                out.push_str(&format!("{n:0wide$}"));
            }
            c => out.push(c),
        }
    }
    let out = if pattern.is_empty() { base } else { out };
    if out.trim().is_empty() { old.to_string() } else { out.trim().to_string() }
}

impl Paint {
    /// Opens the window for the layers `uids`, top first.
    pub(super) fn rename_many(&mut self, d: &Doc, uids: &[u32]) {
        let rows = uids.iter().filter_map(|&uid| d.stack.list.iter().find(|l| l.uid == uid).map(|l| (uid, l.name.clone(), None))).collect();
        let form = Form { doc: d.id, rows, pattern: String::new(), find: String::new(), replace: String::new() };
        self.dialog = Some(Dialog::RenameLayers(Box::new(form)));
    }

    /// Draws the window; the form again while it stays open.
    pub(in super::super) fn rename_many_window(
        &mut self,
        ctx: &egui::Context,
        mut form: Box<Form>,
        doc: Option<&mut Doc>,
    ) -> Option<Box<Form>> {
        let d = doc.filter(|d| d.id == form.doc)?;
        let title = format!("Rename {} layers", form.rows.len());
        let window = dialog::Dialog::new(title).id("paint_rename_layers").main("Rename").wide();
        let answer = window.show(ctx, |ui, _| self.rename_rows(ui, d, &mut form));
        if answer == Answer::Main {
            let count = form.rows.len();
            for (i, (uid, old, typed)) in form.rows.iter().enumerate() {
                // Numbered from the bottom of the list, where Layer 1 is.
                let name = match typed {
                    Some(t) if !t.trim().is_empty() => t.trim().to_string(),
                    _ => new_name(old, count - i, &form.pattern, &form.find, &form.replace),
                };
                if let Some(l) = d.stack.list.iter_mut().find(|l| l.uid == *uid) {
                    l.name = name;
                }
            }
            Self::mark_changed(d);
        }
        answer.waiting().then_some(form)
    }

    fn rename_rows(&mut self, ui: &mut egui::Ui, d: &Doc, form: &mut Form) {
        kit::form_row(ui, "Name", "", |ui| {
            ui.add(kit::TextEdit::singleline(&mut form.pattern).hint_text("Arm ##").desired_width(ui.available_width()))
                .on_hover_text("The new name for every layer: # is its number, * its old name. Empty keeps the names");
        });
        kit::form_row(ui, "Find", "", |ui| {
            ui.add(kit::TextEdit::singleline(&mut form.find).desired_width(ui.available_width()));
        });
        kit::form_row(ui, "Replace with", "", |ui| {
            ui.add(kit::TextEdit::singleline(&mut form.replace).desired_width(ui.available_width()));
        });
        kit::form_row(ui, "Preview on", "", |ui| {
            let choices = [
                (Backdrop::White, "White", "Previews on white"),
                (Backdrop::Grey, "Grey", "Previews on grey"),
                (Backdrop::Black, "Black", "Previews on black"),
            ];
            kit::segmented(ui, &mut self.layer_list.rename_backdrop, &choices);
        });
        ui.separator();
        let ctx = ui.ctx().clone();
        let count = form.rows.len();
        egui::ScrollArea::vertical().max_height(ctx.content_rect().height() * 0.4).show(ui, |ui| {
            for (i, (uid, old, typed)) in form.rows.iter_mut().enumerate() {
                let Some(k) = d.stack.list.iter().position(|l| l.uid == *uid) else { continue };
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(size::ROW_TALL, size::ROW_TALL), egui::Sense::hover());
                    let l = &d.stack.list[k];
                    if l.folder || l.correction.is_some() {
                        crate::theme::glyph(ui.painter(), l.kind().icon(), rect.center(), l.kind().colour());
                    } else {
                        ui.painter().rect_filled(rect, 2.0, self.layer_list.rename_backdrop.colour());
                        let pixels = if k == d.stack.active && !d.stack.editing_mask() { Some(&d.buf) } else { l.buf.as_ref() };
                        let version = pixels.map_or(0, |b| b.version);
                        if let Some(t) = self.layer_preview(&ctx, d, k, *uid, version) {
                            let fit = t.size_vec2() * (PREVIEW / t.size_vec2().max_elem().max(1.0));
                            let at = egui::Rect::from_center_size(rect.center(), fit);
                            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                            ui.painter().image(t.id(), at, uv, crate::theme::NO_TINT);
                        }
                    }
                    let mut name = typed.clone().unwrap_or_else(|| new_name(old, count - i, &form.pattern, &form.find, &form.replace));
                    let width = ui.available_width();
                    let field = ui.add(kit::TextEdit::singleline(&mut name).desired_width(width));
                    if field.on_hover_text(format!("Was: {old}")).changed() {
                        *typed = Some(name);
                    }
                });
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layer_panel/rename/tests.rs"]
mod tests;
