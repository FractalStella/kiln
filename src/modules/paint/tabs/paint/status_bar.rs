//! Paint's status bar and palette: facts about the canvas along the bottom; the palette's swatches in the Colour dock
//! and, with its Add, menu and presets, in the Palettes panel.
use super::*;
use crate::ui::colour::{Press, Swatches};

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
        let inside = !self.board.inside.is_empty();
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
                } else if status.is_empty() && inside {
                    crate::theme::hint(ui, "Right-click adds a node. A pin shows a setting on the group's box");
                } else if status.is_empty() && doc.is_some() && lays {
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

    /// The Palettes panel: add and the palette's menu, the palette, then the ready-made ones.
    pub(super) fn palettes_panel(&mut self, ui: &mut egui::Ui, mut doc: Option<&mut Doc>) {
        docks::dock_form(ui, |ui| {
            ui.horizontal(|ui| self.palette_tools(ui, doc.as_deref_mut()));
            self.palette_rows(ui, doc.as_deref_mut());
            crate::theme::section(ui, "Presets");
            ui.horizontal_wrapped(|ui| {
                for (name, cols) in ops::palette_presets() {
                    if crate::theme::btn(ui, name).on_hover_text("Replace the palette with this one").clicked() {
                        self.replace_palette(doc.as_deref_mut(), cols.iter().filter_map(|h| ops::hex2rgb(h)).collect());
                    }
                }
            });
        });
    }

    /// Add the brush colour to the palette, and the palette's menu: at the top of the Palettes panel.
    fn palette_tools(&mut self, ui: &mut egui::Ui, mut doc: Option<&mut Doc>) {
        if crate::theme::enabled_group(ui, !self.col.clear[0], "A transparent colour cannot go in the palette", |ui| {
            crate::theme::icon_btn(ui, "plus", "Add the brush colour to the palette")
        })
        .inner
        .clicked()
        {
            self.add_to_palette(doc.as_deref_mut());
        }
        self.palette_more(ui, doc);
    }

    /// The palette under the row of values: an indexed canvas's own row, then the swatches, sized so whole swatches fill
    /// each row.
    pub(super) fn palette_rows(&mut self, ui: &mut egui::Ui, mut doc: Option<&mut Doc>) {
        ui.add_space(colour_panel::PALETTE_GAP);
        let s = colour_panel::palette_swatch_size(ui.available_width());
        if let Some(d) = doc.as_deref_mut() {
            self.indexed_row(ui, d);
        }
        self.palette_swatches(ui, s, doc);
    }

    fn palette_swatches(&mut self, ui: &mut egui::Ui, size: f32, mut doc: Option<&mut Doc>) {
        let pal = self.palette_shown(doc.as_deref());
        let indexed = doc.as_ref().is_some_and(|d| d.stack.colours.is_some());
        if !ui.input(|i| i.pointer.any_down()) {
            self.col.dragged = None;
        }
        if pal.is_empty() {
            ui.label(egui::RichText::new("Empty palette. Add colours in the Palettes tab").color(crate::theme::TEXT_MUTED));
        } else {
            // The slot the brush paints with.
            let current = Some(self.col.c1).filter(|_| indexed && !self.col.clear[0]);
            let more = if indexed { "Ctrl+click = give it the brush colour" } else { "" };
            match Swatches::new(&pal, size).picked(current).second().removable().editable().more(more).show(ui) {
                Some(Press::Pick(c)) => {
                    let change = indexed && !self.col.clear[0] && ui.input(|i| i.modifiers.command);
                    match pal.iter().position(|x| *x == c).filter(|_| change) {
                        Some(k) => self.change_colour(doc.as_deref_mut(), k, self.col.c1, false),
                        None => self.set_color(1, c),
                    }
                }
                Some(Press::Second(c)) => self.set_color(2, c),
                Some(Press::Remove(i)) => self.remove_colour(doc.as_deref_mut(), i),
                Some(Press::Move(i, to)) => self.move_colour(doc.as_deref_mut(), i, to),
                Some(Press::Change(i, c)) => {
                    let more = self.col.dragged == Some(i);
                    self.change_colour(doc.as_deref_mut(), i, c, more);
                    self.col.dragged = Some(i);
                }
                None => {}
            }
        }
        if let Some(p) = crate::ui::files::take("paint_pal") {
            match std::fs::read_to_string(&p) {
                Ok(t) => {
                    let v = parse_palette(&t);
                    if v.is_empty() {
                        self.status = "No colours found".into();
                    } else {
                        self.replace_palette(doc, v);
                    }
                }
                Err(e) => self.status = format!("Palette: {e}"),
            }
        }
    }

    fn palette_more(&mut self, ui: &mut egui::Ui, mut doc: Option<&mut Doc>) {
        crate::ui::menu::more(ui, "Palette", |ui| {
            // An indexed canvas's palette changes are steps of its own history.
            let indexed = doc.as_ref().is_some_and(|d| d.stack.colours.is_some());
            if let Some(n) = self.col.palette_before.as_ref().map(Vec::len).filter(|_| !indexed)
                && crate::ui::menu::item(ui, "undo", "Undo the last palette change")
                    .on_hover_text(crate::util::text::pl(format!("Back to {n} colour(s) (again to redo)")))
                    .clicked()
                && let Some(before) = self.col.palette_before.take()
            {
                self.col.palette_before = Some(std::mem::replace(&mut self.col.palette, before));
                ui.close();
            }
            ui.separator();
            if crate::ui::menu::item(ui, "import", "Import palette…").clicked() {
                crate::ui::files::pick("paint_pal", || {
                    crate::ui::files::Dialog::new().add_filter("Palette", &["hex", "gpl", "txt", "pal"])
                });
                ui.close();
            }
            if crate::ui::menu::item(ui, "export", "Export palette…").clicked() {
                let t: String = self.palette_shown(doc.as_deref()).iter().map(|c| format!("{}\n", &ops::rgb2hex(*c)[1..])).collect();
                crate::ui::files::save_bytes(|| crate::ui::files::Dialog::new().set_file_name("palette.hex"), t.into_bytes());
                ui.close();
            }
            if crate::ui::menu::item(ui, "clear", "Clear palette").clicked() {
                self.replace_palette(doc.as_deref_mut(), vec![]);
                ui.close();
            }
            if let Some(d) = doc.as_deref_mut() {
                ui.separator();
                self.index_menu(ui, d);
            }
            ui.separator();
            if crate::theme::enabled_group(ui, doc.is_some(), "Open a canvas first", |ui| {
                crate::ui::menu::item(ui, "paint", "Extract palette…").on_hover_text("A palette of the colours the canvas uses most")
            })
            .inner
            .clicked()
            {
                self.dialog = Some(Dialog::Extract);
                ui.close();
            }
        });
    }
}
