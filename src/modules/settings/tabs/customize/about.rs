//! Settings' "About and licences" page: Kiln's version, and everything it is built with. build/credits.rs makes the list.
use crate::theme::{self, kit, look};
use eframe::egui::{self, FontId, RichText, vec2};
use serde::Deserialize;

const NAMES_W: f32 = 280.0;
/// The room the wordmark takes, before the version.
const WORDMARK: egui::Vec2 = vec2(104.0, 44.0);
const ROW_H: f32 = theme::size::ROW_TALL;

/// A program, crate, font or picture set in Kiln.
#[derive(Deserialize)]
struct Component {
    name: String,
    /// The licence's short name; empty where the text says it.
    licence: String,
    text: String,
}

#[derive(Default)]
pub(super) struct About {
    /// Read when the page is first opened.
    all: Vec<Component>,
    search: String,
    picked: usize,
}

fn read() -> anyhow::Result<Vec<Component>> {
    let packed = &include_bytes!(concat!(env!("OUT_DIR"), "/third_party.json.gz"))[..];
    Ok(serde_json::from_reader(flate2::read::GzDecoder::new(packed))?)
}

impl About {
    pub(super) fn ui(&mut self, ui: &mut egui::Ui) {
        if self.all.is_empty() {
            self.all = read().unwrap_or_default();
        }
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(WORDMARK, egui::Sense::hover());
            crate::hearth::wordmark(ui.painter(), mark.left_center());
            ui.label(RichText::new(format!("v{}", crate::update::VERSION)).color(theme::TEXT_MUTED));
            ui.label(RichText::new("Tools for making games.").color(theme::TEXT_SECONDARY));
        });
        theme::section(ui, "Made with");
        ui.add(kit::TextEdit::search(&mut self.search, "Find a component or a licence").desired_width(NAMES_W));
        ui.add_space(theme::SPACE_S);
        let needle = self.search.trim().to_lowercase();
        let hits: Vec<usize> = (0..self.all.len()).filter(|i| found(&self.all[*i], &needle)).collect();
        if hits.is_empty() {
            theme::empty_note(ui, "search", "Nothing found", "Try another word.");
            return;
        }
        if !hits.contains(&self.picked) {
            self.picked = hits[0];
        }
        let height = ui.available_height() - theme::SPACE_L;
        ui.horizontal_top(|ui| {
            let names = NAMES_W.min(ui.available_width() / 2.0);
            ui.allocate_ui_with_layout(vec2(names, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::vertical().id_salt("components").auto_shrink(false).show_rows(ui, ROW_H, hits.len(), |ui, rows| {
                    for &i in &hits[rows] {
                        if row(ui, &self.all[i], i == self.picked).clicked() {
                            self.picked = i;
                        }
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical().id_salt(("component", self.picked)).auto_shrink(false).max_height(height).show(ui, |ui| {
                let c = &self.all[self.picked];
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(&c.name).size(theme::text::HEADING)).wrap());
                    if !c.licence.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&c.licence).color(theme::TEXT_SECONDARY)).wrap());
                    }
                    ui.add_space(theme::SPACE_M);
                    ui.add(egui::Label::new(RichText::new(&c.text).color(theme::TEXT_SECONDARY)).wrap());
                });
            });
        });
    }
}

fn found(c: &Component, needle: &str) -> bool {
    c.name.to_lowercase().contains(needle) || c.licence.to_lowercase().contains(needle)
}

/// A component's name over its licence.
fn row(ui: &mut egui::Ui, c: &Component, picked: bool) -> egui::Response {
    let (rect, resp) = kit::hand_drawn_selected(ui, vec2(ui.available_width(), ROW_H), egui::Sense::click(), &c.name, picked);
    let state = look::State::of(&resp, picked);
    let p = ui.painter();
    look::row(p, rect, state);
    let left = rect.left() + theme::SPACE_M;
    let room = rect.right() - theme::SPACE_M - left;
    let line = |y: f32, text: &str, size: f32, ink: egui::Color32| {
        let font = FontId::proportional(size);
        let shown = theme::elide(p, text, &font, room, false);
        p.text(egui::pos2(left, y), egui::Align2::LEFT_CENTER, shown, font, ink);
    };
    if c.licence.is_empty() {
        line(rect.center().y, &c.name, theme::text::BODY, state.ink());
    } else {
        line(rect.top() + ROW_H * 0.3, &c.name, theme::text::BODY, state.ink());
        line(rect.top() + ROW_H * 0.72, &c.licence, theme::text::SMALL, theme::TEXT_MUTED);
    }
    theme::focus_ring(ui, &resp);
    resp
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/settings/tabs/customize/about/tests.rs"]
mod tests;
