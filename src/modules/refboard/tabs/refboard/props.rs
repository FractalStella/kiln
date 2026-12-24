//! The Properties panel: the picked item's place, look, colours, file, origin and tags.
use super::docks::{hex, item_name, kind};
use super::{Item, RefBoard};
use crate::theme::{self, kit, size, text};
use eframe::egui::{self, Sense, vec2};

const UNPICKED: &str = "Pick a picture, note or drawing on the board";
const LOCKED: &str = "Unlock it first";
const PICTURES_ONLY: &str = "Only pictures have this";
/// How many colours stand for a picture, and how many the board's palette keeps.
const COLOURS: usize = 8;
pub(super) const PICKS: usize = 16;

/// Adds `colours` to the palette, newest last, keeping the `PICKS` newest.
pub(super) fn keep_colours(picks: &mut Vec<[u8; 3]>, colours: &[[u8; 3]]) {
    for c in colours {
        picks.retain(|x| x != c);
        picks.push(*c);
    }
    let over = picks.len().saturating_sub(PICKS);
    picks.drain(..over);
}

/// "2.8 MB".
pub(super) fn bytes(n: usize) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{:.0} KB", n as f32 / 1024.0),
        _ => format!("{:.1} MB", n as f32 / 1_048_576.0),
    }
}

/// A number that edits one side of a pair.
fn number(ui: &mut egui::Ui, v: &mut f32, width: f32) -> bool {
    let field = theme::drag_value(v).speed(1.0).max_decimals(0);
    ui.add_sized(vec2(width, size::CONTROL), field).changed()
}

/// Where the item is and how big. A locked one is only shown.
fn transform(ui: &mut egui::Ui, it: &mut Item) {
    theme::enabled_group(ui, !it.locked, LOCKED, |ui| {
        kit::prop_row(ui, "Position", "The item's top left corner on the board", |ui| {
            let w = ((ui.available_width() - size::GAP_S) / 2.0).max(size::ROW);
            number(ui, &mut it.x, w);
            number(ui, &mut it.y, w);
        });
        kit::prop_row(ui, "Size", "Width and height on the board. The proportions are kept", |ui| {
            let w = ((ui.available_width() - size::GAP_S) / 2.0).max(size::ROW);
            let now = it.size();
            let (mut wide, mut high) = (now.x, now.y);
            if number(ui, &mut wide, w) {
                it.resize(wide, false);
            }
            if number(ui, &mut high, w) {
                it.resize(high, true);
            }
        });
        kit::prop_row(ui, "Rotation", "", |ui| {
            let field = theme::drag_value(&mut it.angle).speed(1.0).max_decimals(1).suffix("\u{b0}").range(-360.0..=360.0);
            ui.add(field);
        });
    });
    kit::prop_row(ui, "Lock", "Keeps it from being moved or resized", |ui| {
        kit::checkbox(ui, &mut it.locked, "Locked");
    });
}

/// Opacity, and for a picture greyscale, contrast and mirroring.
fn look(ui: &mut egui::Ui, it: &mut Item) {
    let faded = it.is_picture() || it.is_drawing();
    theme::enabled_group(ui, faded, "Only pictures and drawings have this", |ui| {
        kit::prop_row(ui, "Opacity", "", |ui| ui.add(theme::slider(&mut it.opacity, 0.1..=1.0).percent()));
    });
    theme::enabled_group(ui, it.is_picture(), PICTURES_ONLY, |ui| {
        kit::prop_row(ui, "Black and white", "To judge light and dark", |ui| kit::checkbox(ui, &mut it.grey, "On"));
        kit::prop_row(ui, "Contrast", "", |ui| ui.add(theme::slider(&mut it.contrast, -100.0..=100.0).integer()));
        kit::prop_row(ui, "Flip", "", |ui| {
            if theme::icon_btn(ui, "mirror", "Flip left to right").clicked() {
                it.mirror(false);
            }
            if theme::icon_btn(ui, "mirror_h", "Flip top to bottom").clicked() {
                it.mirror(true);
            }
        });
    });
}

impl RefBoard {
    pub(super) fn properties_dock(&mut self, ui: &mut egui::Ui) {
        let Some(k) = self.sel.and_then(|id| self.doc.items.iter().position(|i| i.id == id)) else {
            theme::empty_note(ui, "select", "Nothing picked", UNPICKED);
            return;
        };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let it = &mut self.doc.items[k];
            ui.horizontal(|ui| {
                let own = if it.is_picture() { format!("{} \u{d7} {}", it.w, it.h) } else { String::new() };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(own).size(text::SMALL).color(theme::TEXT_MUTED));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(item_name(it)).strong()).truncate());
                        ui.label(egui::RichText::new(kind(it)).color(theme::TEXT_MUTED));
                    });
                });
            });
            // Each item remembers nothing of its own: the folds are the panel's.
            kit::Fold::new("Transform").default_open(true).show(ui, |ui| transform(ui, it));
            kit::Fold::new("Look").default_open(true).show(ui, |ui| look(ui, it));
            let (id, picture) = (it.id, it.is_picture());
            if picture {
                kit::Fold::new("Colours in the picture").default_open(true).show(ui, |ui| self.colours(ui, id));
                kit::Fold::new("File").show(ui, |ui| {
                    let size = self.pics.get(&id).map_or(0, |p| p.png.len());
                    kit::prop_row(ui, "Kind", "As the board keeps it", |ui| kit::shown_value(ui, &format!("PNG, {}", bytes(size)), false));
                });
                let it = &self.doc.items[k];
                kit::Fold::new("From").show(ui, |ui| {
                    let from = if it.source.is_empty() { "Not known" } else { &it.source };
                    ui.add(egui::Label::new(egui::RichText::new(from).color(theme::TEXT_SECONDARY)).wrap());
                });
            }
            let it = &mut self.doc.items[k];
            kit::Fold::new("Tags").show(ui, |ui| {
                let field = kit::TextEdit::singleline(&mut it.tags).hint_text("night, lighting").desired_width(f32::INFINITY);
                ui.add(field).on_hover_text("The search above the list finds them");
            });
        });
    }

    /// The picture's main colours: a click copies one, the button keeps them all in the palette.
    fn colours(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(pic) = self.pics.get_mut(&id) else { return };
        let colours = pic.colours.get_or_insert_with(|| {
            let mut found = crate::util::color::main_colours(&pic.rgba, COLOURS);
            // Dark to light, so that alike colours stand together.
            found.sort_by_key(|c| (c.iter().map(|v| *v as u32).sum::<u32>(), *c));
            found.dedup();
            found
        });
        let w = (ui.available_width() / COLOURS as f32).max(1.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for c in colours.iter() {
                let h = hex(*c);
                let (r, resp) = kit::hand_drawn(ui, vec2(w, size::ROW), Sense::click(), "Colour");
                crate::ui::colour::swatch(ui.painter(), r, Some(crate::ui::colour::opaque(*c)));
                if resp.on_hover_text(format!("{h}: click to copy")).clicked() {
                    ui.ctx().copy_text(h);
                }
            }
        });
        if theme::btn(ui, "Add to the palette").on_hover_text("Keeps these colours in the Palette panel, saved with the board").clicked() {
            keep_colours(&mut self.doc.picks, colours);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/refboard/tabs/refboard/props/tests.rs"]
mod tests;
