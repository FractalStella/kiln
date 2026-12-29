//! What stands beside the pointer over a word: help of the language, and mistakes.
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Label, Ui};
use kiln_controls::button::mark;
use kiln_look::Icon;
use kiln_look::colours::{DANGER, TEXT, TEXT_MUTED, WARNING};
use kiln_look::sizes::text;

/// One part of a tooltip.
#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub kind: TipKind,
    /// Pieces of its words. One without a colour gets that of the kind.
    pub parts: Vec<(String, Option<Color32>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipKind {
    Code,
    Text,
    Error,
    Warning,
    /// Small, under the rest: which key opens the help.
    Hint,
}

impl Tip {
    pub fn new(kind: TipKind, words: impl Into<String>) -> Self {
        Tip { kind, parts: vec![(words.into(), None)] }
    }

    pub(crate) fn show(&self, ui: &mut Ui) {
        let sign = match self.kind {
            TipKind::Error => Some((Icon::Error, DANGER)),
            TipKind::Warning => Some((Icon::Warning, WARNING)),
            _ => None,
        };
        let (font, ink) = match self.kind {
            TipKind::Code => (FontId::monospace(text::BODY), TEXT),
            TipKind::Hint => (FontId::proportional(text::SMALL), TEXT_MUTED),
            _ => (FontId::proportional(text::BODY), TEXT),
        };
        ui.horizontal_top(|ui| {
            if let Some((icon, colour)) = sign {
                mark(ui, icon, colour);
            }
            let mut job = LayoutJob::default();
            for (words, colour) in &self.parts {
                job.append(words, 0.0, TextFormat::simple(font.clone(), colour.unwrap_or(ink)));
            }
            // A row does not wrap by itself.
            ui.add(Label::new(job).wrap());
        });
    }
}
