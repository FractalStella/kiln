//! Rename several layers at once (QA-0301): a name pattern and find and replace over the picked layers, each shown
//! with its preview on a white, grey or black backdrop. A name typed in a row beats the pattern.
use super::super::{Dialog, Doc, Paint};
use crate::theme::kit;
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

/// White, grey and black, in the order of `Backdrop`.
// not a role: picture
const GROUNDS: [egui::Color32; 3] = [egui::Color32::from_gray(255), egui::Color32::from_gray(128), egui::Color32::from_gray(0)];

/// The most of the window's height that the list of layers takes.
const LIST_PART: f32 = 0.4;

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
            ui.add(kit::TextEdit::singleline(&mut form.find).hint_text("Layer").desired_width(ui.available_width()));
        });
        kit::form_row(ui, "Replace with", "", |ui| {
            ui.add(kit::TextEdit::singleline(&mut form.replace).hint_text("Arm").desired_width(ui.available_width()));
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
        crate::theme::scroll_list(ui, "paint_rename_layers", ctx.content_rect().height() * LIST_PART, |ui| {
            for (i, (uid, old, typed)) in form.rows.iter_mut().enumerate() {
                let Some(k) = d.stack.list.iter().position(|l| l.uid == *uid) else { continue };
                ui.horizontal(|ui| {
                    let l = &d.stack.list[k];
                    let flat = l.folder || l.correction.is_some();
                    let pixels = if k == d.stack.active && !d.stack.editing_mask() { Some(&d.buf) } else { l.buf.as_ref() };
                    let version = pixels.map_or(0, |b| b.version);
                    let texture = if flat { None } else { self.layer_preview(&ctx, d, k, *uid, version) };
                    let ground = GROUNDS[self.layer_list.rename_backdrop as usize];
                    let shown = texture.as_ref().map(|t| (t.id(), t.size_vec2()));
                    let (rect, _) = crate::ui::tree_list::picture_on(ui, shown, Some(ground));
                    if flat {
                        crate::theme::glyph(ui.painter(), l.kind().icon(), rect.center(), l.kind().colour());
                    }
                    let mut name = typed.clone().unwrap_or_else(|| new_name(old, count - i, &form.pattern, &form.find, &form.replace));
                    let width = ui.available_width();
                    let field = ui.add(kit::TextEdit::singleline(&mut name).desired_width(width));
                    let field = field.on_hover_text(format!("Was: {old}"));
                    if field.changed() {
                        *typed = Some(name);
                    }
                    // A row left empty follows the pattern again.
                    if field.lost_focus() && typed.as_ref().is_some_and(|t| t.trim().is_empty()) {
                        *typed = None;
                    }
                });
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layer_panel/rename/tests.rs"]
mod tests;
