use super::{Item, RefBoard};
use crate::theme::{self, size, text};
use crate::ui::dock::{self, PanelSpec, PanelTab, Parts};
use crate::ui::window::StillPanel as _;
use eframe::egui::{self, Align2, Color32, FontId, Sense, vec2};

const ITEMS_TAB: &[PanelTab<'static>] = &[PanelTab { glyph: "layers", name: "Items", colour: theme::GROUP_6 }];
const PALETTE_TAB: &[PanelTab<'static>] = &[PanelTab { glyph: "grid", name: "Palette", colour: theme::GROUP_2 }];
const SWATCH_COLUMNS: usize = 4;

pub(super) fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// The row name of an item: a picture's note or its number, a note's first line.
pub(super) fn item_name(it: &Item) -> String {
    let first = |s: &str| s.lines().next().unwrap_or("").trim().to_string();
    if it.w == 0 {
        let line = first(&it.text);
        return if line.is_empty() { "Note".into() } else { format!("Note: {line}") };
    }
    let line = first(&it.comment);
    if line.is_empty() { format!("Picture {}", it.id) } else { line }
}

/// The pixel size shown at the right of a row: a picture's visible size, "note" for a note.
pub(super) fn item_size(it: &Item) -> String {
    if it.w == 0 {
        return "note".into();
    }
    let (cw, ch) = ((it.crop[2] - it.crop[0]).max(0.0), (it.crop[3] - it.crop[1]).max(0.0));
    format!("{} \u{d7} {}", (it.w as f32 * cw).round(), (it.h as f32 * ch).round())
}

impl RefBoard {
    /// The right column: Items above, Palette below, both on the shared panel frame.
    pub(super) fn side_docks(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("ref_palette")
            .default_size(theme::size::CARD_H / 2.0)
            .size_range(size::HEADER * 3.0..=size::CARD_H)
            .resizable(true)
            .frame(theme::flush_dock())
            .show_still(ui, |ui| self.palette_dock(ui));
        self.items_dock(ui);
    }

    fn items_dock(&mut self, ui: &mut egui::Ui) {
        let spec = PanelSpec { id: "ref_items", tabs: ITEMS_TAB, active: 0, menu: false, fold: true, control_rows: 1, footer: true };
        let mut filter = std::mem::take(&mut self.filter);
        let mut picked: Option<u32> = None;
        let mut want: Option<&'static str> = None;
        let sel = self.sel;
        let needle = filter.trim().to_lowercase();
        let items = &self.doc.items;
        let mut search = |ui: &mut egui::Ui| {
            ui.add_sized(
                vec2(ui.available_width(), size::CONTROL),
                crate::theme::kit::TextEdit::singleline(&mut filter).hint_text("Search pictures and notes"),
            );
        };
        let mut footer = |ui: &mut egui::Ui| {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                if theme::icon_btn_tinted(ui, true, "plus", theme::SUCCESS, "Add pictures").clicked() {
                    want = Some("import");
                }
                if theme::icon_btn_tinted(ui, true, "text", theme::GROUP_2, "Add a note").clicked() {
                    want = Some("note");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_btn_tinted(ui, sel.is_some(), "delete", theme::DANGER, "Remove the selected item (Del)").clicked() {
                        want = Some("delete");
                    }
                });
            });
        };
        let parts = Parts { controls: Some(&mut search), footer: Some(&mut footer), ..Parts::default() };
        dock::show(ui, &spec, parts, |ui| {
            theme::fixed_panel(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for it in items.iter().filter(|i| needle.is_empty() || item_name(i).to_lowercase().contains(&needle)) {
                        if item_row(ui, it, sel == Some(it.id)) {
                            picked = Some(it.id);
                        }
                    }
                });
            });
        });
        self.filter = filter;
        if picked.is_some() {
            self.sel = picked;
        }
        if let Some(w) = want {
            self.todo.push(w);
        }
    }

    fn palette_dock(&mut self, ui: &mut egui::Ui) {
        let spec =
            PanelSpec { id: "ref_palette_dock", tabs: PALETTE_TAB, active: 0, menu: false, fold: true, control_rows: 0, footer: false };
        let picks: Vec<[u8; 3]> = self.doc.picks.iter().rev().copied().collect();
        dock::show(ui, &spec, Parts::default(), |ui| {
            theme::fixed_panel(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Picked colours \u{b7} hold I on the board").size(text::SMALL).color(theme::TEXT_MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(picks.len().to_string()).size(text::SMALL).color(theme::TEXT_MUTED));
                    });
                });
                ui.add_space(size::GAP_S);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let gap = size::GAP_M;
                    let w = ((ui.available_width() - gap * (SWATCH_COLUMNS - 1) as f32) / SWATCH_COLUMNS as f32).max(size::ROW);
                    for row in picks.chunks(SWATCH_COLUMNS) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for c in row {
                                swatch(ui, *c, w);
                            }
                        });
                        ui.add_space(size::GAP_S);
                    }
                });
            });
        });
    }

    /// The line under the board: what there is, what is selected, and the keys.
    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        let note = |ui: &mut egui::Ui, t: String| {
            ui.label(egui::RichText::new(t).size(text::SMALL).color(theme::TEXT_MUTED));
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_L;
            note(ui, format!("{} items", self.doc.items.len()));
            if let Some(it) = self.sel.and_then(|id| self.doc.items.iter().find(|i| i.id == id)) {
                let s = it.size();
                note(ui, format!("1 selected \u{b7} {} \u{d7} {} px", s.x.round(), s.y.round()));
            }
            note(ui, "Right-click: flip H \u{b7} turn R \u{b7} grey G \u{b7} lock \u{b7} front ] \u{b7} back [".into());
            note(ui, "I picks a colour \u{b7} Tab hides panels".into());
        });
    }
}

fn item_row(ui: &mut egui::Ui, it: &Item, selected: bool) -> bool {
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), size::ROW), Sense::click(), "Reference");
    if selected {
        let slot = theme::selected_row_slot(ui);
        theme::selected_row_paint(ui, slot, rect);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, size::SPLIT, theme::CONTROL);
    }
    let p = ui.painter();
    let icon = if it.w == 0 { "text" } else { "paint" };
    let tone = if it.w == 0 { theme::GROUP_2 } else { theme::GROUP_6 };
    theme::glyph(p, icon, egui::pos2(rect.left() + size::GAP_M + size::ICON / 2.0, rect.center().y), tone);
    let right = p.layout_no_wrap(item_size(it), FontId::proportional(text::SMALL), theme::TEXT_MUTED);
    let right_x = rect.right() - size::GAP_M - right.size().x;
    p.galley(egui::pos2(right_x, rect.center().y - right.size().y / 2.0), right, theme::TEXT_MUTED);
    let name_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + size::GAP_M * 2.0 + size::ICON, rect.top()),
        egui::pos2(right_x - size::GAP_M, rect.bottom()),
    );
    let col = if selected { theme::TEXT } else { theme::TEXT_SECONDARY };
    p.with_clip_rect(name_rect).text(
        egui::pos2(name_rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        item_name(it),
        FontId::proportional(text::PANEL),
        col,
    );
    resp.clicked()
}

fn swatch(ui: &mut egui::Ui, c: [u8; 3], w: f32) {
    let h = hex(c);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = size::GAP_S;
        let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(w, size::ROW_TALL), Sense::click(), "Colour");
        crate::wallpaper::solid(ui, r, crate::wallpaper::Solid::Swatches);
        ui.painter().rect_filled(r, size::SPLIT, Color32::from_rgb(c[0], c[1], c[2]));
        ui.painter().text(
            egui::pos2(r.center().x, r.bottom() + size::GAP_S + size::ICON / 2.0),
            Align2::CENTER_CENTER,
            h.trim_start_matches('#'),
            FontId::monospace(text::SMALL),
            theme::TEXT_MUTED,
        );
        ui.allocate_space(vec2(w, text::SMALL + size::GAP_S));
        if resp.on_hover_text(format!("{h}: click to copy")).clicked() {
            ui.ctx().copy_text(h);
        }
    });
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/refboard/tabs/refboard/docks/tests.rs"]
mod tests;
