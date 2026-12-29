//! What a module knows about a text and the editor shows: mistakes, changed lines, names, the exact colours.
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use egui::Color32;
use kiln_base::spelling::Dictionary;
use kiln_look::colours::{DANGER, WARNING};
use kiln_look::kinds::Change;

use crate::letters::Place;
use crate::text::Text;
use crate::tips::Tip;

/// How bad a mistake is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Code that does nothing: it is only drawn weaker.
    Unused,
    Warning,
    Error,
}

/// Something that is wrong in the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Mistake {
    pub from: Place,
    pub to: Place,
    pub severity: Severity,
    pub message: String,
}

impl Mistake {
    pub(crate) fn colour(&self) -> Color32 {
        if self.severity == Severity::Error { DANGER } else { WARNING }
    }
    pub(crate) fn covers(&self, at: Place) -> bool {
        at >= self.from && at < self.to.max(Place::new(self.from.line, self.from.column + 1))
    }
    /// The columns of a line that it is about.
    pub(crate) fn columns(&self, line: usize) -> Option<Range<usize>> {
        let from = if self.from.line == line { self.from.column } else { 0 };
        let to = if self.to.line == line { self.to.column } else { usize::MAX };
        (self.from.line <= line && line <= self.to.line).then_some(from..to.max(from + 1))
    }
}

/// A function or a class, for the small map and the band at the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub line: usize,
    pub name: String,
    pub colour: Color32,
}

/// Colours that a language server gave for one version of the text. For another version they would be on other words, so
/// they are not used then.
#[derive(Clone, Debug, Default)]
pub struct Exact {
    pub version: u64,
    /// By line, from left to right.
    pub lines: BTreeMap<usize, Vec<(Range<usize>, Color32)>>,
}

/// All of it. Everything can be left out.
#[derive(Clone, Copy, Default)]
pub struct Marks<'a> {
    pub mistakes: &'a [Mistake],
    /// What each line became since the last commit; a removed one is marked on the line below it.
    pub changed: Option<&'a BTreeMap<usize, Change>>,
    /// Where the game stands still.
    pub running: Option<usize>,
    /// Breakpoints that only stop at times.
    pub conditional: Option<&'a BTreeSet<usize>>,
    /// Words beside a line, such as who wrote it.
    pub notes: Option<&'a BTreeMap<usize, (String, Color32)>>,
    pub exact: Option<&'a Exact>,
    /// From top to bottom.
    pub names: &'a [Name],
    /// Checks the spelling of comments and texts.
    pub dictionary: Option<&'a Dictionary>,
    /// What to tell about the word under the pointer.
    pub tips: &'a [Tip],
}

impl Marks<'_> {
    pub(crate) fn exact(&self, text: &Text, line: usize) -> &[(Range<usize>, Color32)] {
        let exact = self.exact.filter(|exact| exact.version == text.version());
        exact.and_then(|exact| exact.lines.get(&line)).map_or(&[], Vec::as_slice)
    }
    /// The mistakes on a line, without unused code.
    pub(crate) fn on(&self, line: usize) -> impl Iterator<Item = &Mistake> {
        self.mistakes.iter().filter(move |m| m.severity > Severity::Unused && m.from.line == line)
    }
    pub(crate) fn unused(&self, line: usize) -> Vec<Range<usize>> {
        let unused = self.mistakes.iter().filter(|m| m.severity == Severity::Unused);
        unused.filter_map(|m| m.columns(line)).collect()
    }
}

/// The innermost function or class that goes on at a line, and begins above it.
pub fn name_over<'a>(names: &'a [Name], text: &Text, line: usize, tab: usize) -> Option<&'a Name> {
    let around = |name: &&Name| name.line < line && text.block_end(name.line, tab).is_some_and(|end| end >= line);
    names.iter().filter(around).max_by_key(|name| name.line)
}
