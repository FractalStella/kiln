//! The colours of code: three themes that the user picks from in Settings, and how a line is coloured.
use std::ops::Range;
use std::sync::Arc;

use egui::text::{LayoutJob, LayoutSection, TextFormat, TextWrapping};
use egui::{Color32, FontId, Galley, Ui};
use kiln_look::colours::{DECORATION, GROUP_2, GROUP_3, GROUP_4, GROUP_6, GROUP_7, TEXT, TEXT_MUTED, TEXT_SECONDARY};

use crate::read::{Kind, Token};

/// The themes, as Settings lists them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Kiln,
    Calm,
    HighContrast,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Kiln, Theme::Calm, Theme::HighContrast];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Kiln => "Kiln",
            Theme::Calm => "Calm",
            Theme::HighContrast => "High contrast",
        }
    }

    /// The colour of a kind of word.
    pub fn colour(self, kind: Kind) -> Color32 {
        let [keyword, ty, text, number, comment, call, mark] = match self {
            Theme::Kiln => [GROUP_2, GROUP_6, GROUP_4, GROUP_3, TEXT_MUTED, TEXT, GROUP_7],
            Theme::Calm => CALM,
            Theme::HighContrast => HIGH_CONTRAST,
        };
        match kind {
            Kind::Keyword => keyword,
            Kind::Type => ty,
            Kind::Text => text,
            Kind::Number => number,
            Kind::Comment => comment,
            Kind::Call => call,
            Kind::Mark => mark,
            Kind::Plain => TEXT,
            Kind::Sign => TEXT_SECONDARY,
        }
    }

    /// The colour of a word by the name that language servers have for its kind; None leaves it as it is.
    pub fn of_server(self, kind: &str) -> Option<Color32> {
        Some(match kind {
            "class" | "struct" | "enum" | "interface" | "type" | "typeParameter" | "delegate" | "recordClass" | "recordStruct"
            | "state" => self.colour(Kind::Type),
            "method" | "function" | "extensionMethod" | "macro" => self.colour(Kind::Call),
            "enumMember" | "constant" | "staticField" | "number" | "unit" => self.colour(Kind::Number),
            "parameter" | "property" | "field" | "event" => TEXT_SECONDARY,
            "namespace" => TEXT_MUTED,
            "keyword" | "controlKeyword" => self.colour(Kind::Keyword),
            "string" | "nodePath" => self.colour(Kind::Text),
            "comment" => self.colour(Kind::Comment),
            "decorator" | "attribute" | "gameWord" | "tag" => self.colour(Kind::Mark),
            _ => return None,
        })
    }
}

// not a role: code theme
const CALM: [Color32; 7] = [
    Color32::from_rgb(200, 160, 220),
    Color32::from_rgb(130, 190, 200),
    Color32::from_rgb(170, 200, 150),
    Color32::from_rgb(210, 190, 150),
    Color32::from_rgb(110, 115, 120),
    Color32::from_rgb(210, 210, 200),
    Color32::from_rgb(160, 170, 220),
];
// not a role: code theme
const HIGH_CONTRAST: [Color32; 7] = [
    Color32::from_rgb(255, 170, 60),
    Color32::from_rgb(90, 200, 255),
    Color32::from_rgb(140, 240, 110),
    Color32::from_rgb(255, 220, 90),
    Color32::from_rgb(170, 160, 150),
    Color32::from_rgb(255, 255, 255),
    Color32::from_rgb(230, 140, 255),
];

/// The colours of brackets, by how many are open around them.
const PAIRS: [Color32; 3] = [DECORATION, GROUP_7, GROUP_6];
/// Weaker than docs/design.md allows for text (4.5:1), so that unused code steps back and keeps its colours: the owner's
/// choice.
const UNUSED: f32 = 0.6;

/// What gives a line its colours.
pub(crate) struct Paints<'a> {
    pub words: &'a str,
    pub tokens: &'a [Token],
    /// How many brackets are open where the line begins.
    pub depth: u32,
    pub theme: Theme,
    /// Columns whose colour a language server knows better.
    pub exact: &'a [(Range<usize>, Color32)],
    /// Columns of code that does nothing.
    pub unused: &'a [Range<usize>],
    /// Whether brackets get the colour of their depth.
    pub pairs: bool,
}

impl Paints<'_> {
    /// The colour of each letter.
    fn colours(&self) -> Vec<Color32> {
        let signs: Vec<char> = self.words.chars().collect();
        let mut colours = vec![TEXT; signs.len()];
        for token in self.tokens {
            colours[token.from..token.to].fill(self.theme.colour(token.kind));
        }
        let inside =
            |columns: &Range<usize>| columns.start.min(signs.len())..columns.end.min(signs.len()).max(columns.start.min(signs.len()));
        for (columns, colour) in self.exact {
            colours[inside(columns)].fill(*colour);
        }
        let mut depth = self.depth as usize;
        for token in self.tokens.iter().filter(|token| self.pairs && token.kind == Kind::Sign) {
            for at in token.from..token.to {
                match signs[at] {
                    '(' | '[' | '{' => {
                        colours[at] = PAIRS[depth % PAIRS.len()];
                        depth += 1;
                    }
                    ')' | ']' | '}' => {
                        depth = depth.saturating_sub(1);
                        colours[at] = PAIRS[depth % PAIRS.len()];
                    }
                    _ => {}
                }
            }
        }
        for columns in self.unused {
            for colour in &mut colours[inside(columns)] {
                *colour = colour.gamma_multiply(UNUSED);
            }
        }
        colours
    }

    /// Lays the line out; it goes on in a new row after `wrap` points.
    pub fn lay_out(&self, ui: &Ui, font: &FontId, height: f32, wrap: f32) -> Arc<Galley> {
        let mut sections: Vec<LayoutSection> = vec![];
        for ((at, c), colour) in self.words.char_indices().zip(self.colours()) {
            let end = at + c.len_utf8();
            match sections.last_mut() {
                Some(last) if last.format.color == colour => last.byte_range.end = end.into(),
                _ => {
                    let format = TextFormat { font_id: font.clone(), color: colour, line_height: Some(height), ..Default::default() };
                    sections.push(LayoutSection {
                        leading_space: 0.0,
                        wrap_indent: Default::default(),
                        byte_range: at.into()..end.into(),
                        format,
                    });
                }
            }
        }
        if sections.is_empty() {
            let format = TextFormat { font_id: font.clone(), line_height: Some(height), ..Default::default() };
            sections.push(LayoutSection { leading_space: 0.0, wrap_indent: Default::default(), byte_range: 0.into()..0.into(), format });
        }
        let wrap = TextWrapping { max_width: wrap, ..Default::default() };
        let job = LayoutJob { text: self.words.to_owned(), sections, wrap, break_on_newline: false, ..Default::default() };
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    }
}
