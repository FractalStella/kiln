// Tips are in crates/controls/src/tip.rs. What is left, `Tip` with its blocks and code, goes with the code editor.
//! The one tooltip: when it opens and what it looks like. Text-only tips stay egui's `on_hover_text`.
use crate::theme::{self, TEXT, TEXT_SECONDARY, size};
use eframe::egui::{
    self, Color32, FontId, RichText, Sense,
    text::{LayoutJob, TextFormat},
    vec2,
};

/// What the code editor shows over a word.
#[derive(Clone, Debug, PartialEq)]
pub enum Tip {
    /// The marks that `code` reads.
    Plain(String),
    /// Written by the language's own help, each piece in the colour the code has.
    Blocks(Vec<Block>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    /// Pieces of the text; one without a colour gets that of the kind.
    pub parts: Vec<(String, Option<Color32>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BlockKind {
    Code,
    Text,
    Error,
    Warning,
    Hint,
}

impl Tip {
    pub fn mistake(message: String, warn: bool) -> Tip {
        let kind = if warn { BlockKind::Warning } else { BlockKind::Error };
        Tip::Blocks(vec![Block { kind, parts: vec![(message, None)] }])
    }

    pub fn show(&self, ui: &mut egui::Ui) {
        match self {
            Tip::Plain(text) => code(ui, text),
            Tip::Blocks(blocks) => {
                for block in blocks {
                    block.show(ui);
                }
            }
        }
    }
}

impl Block {
    fn show(&self, ui: &mut egui::Ui) {
        let (mark, ink) = match self.kind {
            BlockKind::Error => (Some(("error", theme::DANGER)), TEXT),
            BlockKind::Warning => (Some(("warning", theme::WARNING)), TEXT),
            BlockKind::Hint => (None, theme::TEXT_MUTED),
            BlockKind::Code | BlockKind::Text => (None, TEXT),
        };
        let font = match self.kind {
            BlockKind::Code => FontId::monospace(theme::text::BODY),
            BlockKind::Hint => FontId::proportional(theme::text::SMALL),
            _ => FontId::proportional(theme::text::BODY),
        };
        let mut job = LayoutJob::default();
        for (text, colour) in &self.parts {
            job.append(text, 0.0, TextFormat { font_id: font.clone(), color: colour.unwrap_or(ink), ..Default::default() });
        }
        ui.horizontal_top(|ui| {
            if let Some((icon, colour)) = mark {
                theme::icon_mark(ui, icon, colour);
            }
            job.wrap.max_width = ui.available_width();
            ui.label(job);
        });
    }
}

/// A plain tip. A first part, then lines after "\n\u{1}\n" (summary, hint); a leading "\u{2}" means the first part is prose, not code.
pub fn code(ui: &mut egui::Ui, text: &str) {
    let mut parts = text.split("\n\u{1}\n");
    let first = parts.next().unwrap_or("");
    if let Some(prose) = first.strip_prefix('\u{2}') {
        ui.label(egui::RichText::new(prose).size(crate::theme::text::BODY));
    } else {
        ui.label(egui::RichText::new(first).monospace().size(crate::theme::text::BODY));
    }
    for (i, extra) in parts.enumerate() {
        ui.label(egui::RichText::new(extra).size(if i == 0 { 12.0 } else { 11.0 }).color(if i == 0 {
            crate::theme::TEXT
        } else {
            crate::theme::TEXT_MUTED
        }));
    }
}
