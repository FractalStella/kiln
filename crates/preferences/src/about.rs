//! The page "About and licences": the version, and everything that Kiln is made with.
use egui::{Align, FontId, Label, Layout, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use flate2::read::GzDecoder;
use kiln_controls::message::empty_note;
use kiln_controls::{Field, by_hand, section, text as words};
use kiln_look::colours::{TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{ROW_TALL, gap, text};
use kiln_look::{Icon, State, states};
use serde::Deserialize;

/// The width of the list of parts.
const NAMES: f32 = 280.0;

/// What the program says about itself.
#[derive(Clone, Copy, Debug)]
pub struct About {
    pub name: &'static str,
    pub version: &'static str,
    /// The list of [`Part`]s as JSON, packed with gzip: the licences are long.
    pub parts: &'static [u8],
}

/// A crate, a font or a program that Kiln is made with.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Part {
    pub name: String,
    /// The short name of its licence.
    pub licence: String,
    /// Who made it, and the licence itself.
    pub text: String,
}

impl About {
    /// Unpacks the list.
    pub fn parts(&self) -> serde_json::Result<Vec<Part>> {
        serde_json::from_reader(GzDecoder::new(self.parts))
    }
}

impl Part {
    /// Whether a search finds it by its name or its licence. `typed` is in small letters.
    pub fn found(&self, typed: &str) -> bool {
        self.name.to_lowercase().contains(typed) || self.licence.to_lowercase().contains(typed)
    }
}

/// The page while it is open.
#[derive(Default)]
pub(crate) struct Shown {
    /// Unpacked when the page is first opened.
    all: Option<Vec<Part>>,
    typed: String,
    picked: usize,
}

impl Shown {
    pub fn show(&mut self, ui: &mut Ui, about: &About) {
        // The list is made with the program; a test checks that it can be read.
        let all = self.all.get_or_insert_with(|| about.parts().unwrap_or_default());
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} {}", about.name, about.version)).color(TEXT));
            ui.label(RichText::new("Tools for making games.").color(TEXT_SECONDARY));
        });
        section::heading(ui, "Made with");
        Field::search(&mut self.typed, "Find a part or a licence").width(NAMES.min(ui.available_width())).show(ui);
        ui.add_space(gap::S);
        let typed = self.typed.trim().to_lowercase();
        let hits: Vec<usize> = (0..all.len()).filter(|i| all[*i].found(&typed)).collect();
        let Some(first) = hits.first() else {
            return empty_note(ui, Icon::Search, "Nothing found", "Try another word.");
        };
        if !hits.contains(&self.picked) {
            self.picked = *first;
        }
        let height = ui.available_height() - gap::L;
        ui.horizontal_top(|ui| {
            let names = NAMES.min(ui.available_width() / 2.0);
            ui.allocate_ui_with_layout(vec2(names, height), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical().id_salt("parts").auto_shrink(false).show_rows(ui, ROW_TALL, hits.len(), |ui, rows| {
                    for i in &hits[rows] {
                        if row(ui, &all[*i], *i == self.picked) {
                            self.picked = *i;
                        }
                    }
                });
            });
            ui.separator();
            let part = &all[self.picked];
            ScrollArea::vertical().id_salt(("part", self.picked)).auto_shrink(false).max_height(height).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.add(Label::new(RichText::new(&part.name).size(text::HEADING).color(TEXT)).wrap());
                    ui.add(Label::new(RichText::new(&part.licence).color(TEXT_SECONDARY)).wrap());
                    ui.add_space(gap::M);
                    ui.add(Label::new(RichText::new(&part.text).color(TEXT_SECONDARY)).wrap());
                });
            });
        });
    }
}

/// The name of a part over its licence. True when it was clicked.
fn row(ui: &mut Ui, part: &Part, picked: bool) -> bool {
    let resp = by_hand::area_chosen(ui, vec2(ui.available_width(), ROW_TALL), Sense::click(), &part.name, picked);
    let (rect, state) = (resp.rect.shrink2(vec2(gap::M, 0.0)), State::of(&resp, picked));
    let p = ui.painter();
    states::row(p, resp.rect, state);
    let lines = [(&part.name, text::BODY, state.ink(), 0.3), (&part.licence, text::SMALL, TEXT_MUTED, 0.72)];
    for (line, size, ink, down) in lines {
        let line = words::one_line(p, line, FontId::proportional(size), ink, rect.width());
        p.galley(pos2(rect.left(), rect.top() + ROW_TALL * down - line.size().y / 2.0), line, ink);
    }
    states::focus_ring(ui, &resp);
    resp.clicked()
}
