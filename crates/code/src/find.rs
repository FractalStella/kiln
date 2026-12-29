//! Finding and replacing. The bar on screen is in `bar.rs`.
use regex::{Regex, RegexBuilder};

use crate::letters::{Place, edge, end_of};
use crate::text::{Caret, Edit, Text};

/// What is searched, and what comes in its place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub text: String,
    pub with: String,
    /// Upper and lower case are not the same.
    pub case: bool,
    /// Only whole words.
    pub word: bool,
    /// `text` is a pattern, and `with` can hold `$1`.
    pub pattern: bool,
}

impl Query {
    /// The line that `:12` asks for, counted from 0.
    pub fn line(&self) -> Option<usize> {
        self.text.strip_prefix(':')?.trim().parse::<usize>().ok().map(|line| line.saturating_sub(1))
    }
    /// Whether the user is asking for a line.
    pub fn is_line(&self) -> bool {
        self.text.starts_with(':')
    }
    fn regex(&self) -> Result<Regex, regex::Error> {
        let core = if self.pattern { self.text.clone() } else { regex::escape(&self.text) };
        let core = if self.word { format!(r"\b(?:{core})\b") } else { core };
        RegexBuilder::new(&core).case_insensitive(!self.case).multi_line(true).build()
    }
}

/// A search and what it found, kept until the text or the search changes.
#[derive(Debug, Default)]
pub struct Finder {
    pub query: Query,
    known: Option<(u64, Query)>,
    hits: Vec<(Place, Place)>,
    regex: Option<Regex>,
}

impl Finder {
    /// All matches from top to bottom. A match of nothing (`x*`) is left out.
    pub fn hits(&mut self, text: &Text) -> &[(Place, Place)] {
        self.update(text);
        &self.hits
    }
    /// Whether the pattern cannot be read.
    pub fn is_bad(&mut self, text: &Text) -> bool {
        self.update(text);
        self.regex.is_none() && !self.query.text.is_empty()
    }

    fn update(&mut self, text: &Text) {
        if self.known.as_ref().is_some_and(|(version, query)| *version == text.version() && *query == self.query) {
            return;
        }
        self.known = Some((text.version(), self.query.clone()));
        self.regex = if self.query.text.is_empty() { None } else { self.query.regex().ok() };
        self.hits.clear();
        if let Some(regex) = self.regex.as_ref().filter(|_| !self.query.is_line()) {
            let whole = text.lines().join("\n");
            let mut places = Places { whole: &whole, byte: 0, at: Place::default() };
            let found = regex.find_iter(&whole).map(|found| (places.to(found.start()), places.to(found.end())));
            self.hits.extend(found.filter(|hit| is_whole(text, *hit)));
        }
    }

    /// Selects the next match after the caret, or the one before it. After the last comes the first.
    pub fn step(&mut self, text: &mut Text, back: bool) -> bool {
        let main = text.main();
        let hits = self.hits(text);
        let hit = if back {
            hits.iter().rev().find(|hit| hit.0 < main.first()).or(hits.last())
        } else {
            let is_hit = hits.contains(&(main.first(), main.last()));
            hits.iter().find(|hit| hit.0 >= if is_hit { main.last() } else { main.first() }).or(hits.first())
        };
        let Some((from, to)) = hit.copied() else { return false };
        text.set_caret(Caret::over(from, to));
        true
    }

    /// Replaces the match at the caret, or the next one, and selects the one after it.
    pub fn replace(&mut self, text: &mut Text) -> bool {
        let first = text.main().first();
        let hits = self.hits(text);
        let Some(n) = hits.iter().position(|hit| hit.0 >= first).or(if hits.is_empty() { None } else { Some(0) }) else { return false };
        let Some(edit) = self.edits(text).into_iter().nth(n) else { return false };
        let from = edit.from;
        let after = end_of(from, &edit.new);
        text.edit_to("Replace", vec![edit], vec![Caret::at(after)]);
        self.step(text, false);
        true
    }

    /// Replaces every match as one step, and gives how many there were.
    pub fn replace_all(&mut self, text: &mut Text) -> usize {
        let edits = self.edits(text);
        let count = edits.len();
        text.edit("Replace all", edits);
        count
    }

    /// Every match with what takes its place.
    fn edits(&mut self, text: &Text) -> Vec<Edit> {
        self.update(text);
        let Some(regex) = self.regex.as_ref().filter(|_| !self.query.is_line()) else { return vec![] };
        let whole = text.lines().join("\n");
        let mut places = Places { whole: &whole, byte: 0, at: Place::default() };
        let edit = |found: regex::Captures| {
            let whole = found.get_match();
            let hit = (places.to(whole.start()), places.to(whole.end()));
            let mut with = String::new();
            if self.query.pattern {
                found.expand(&self.query.with, &mut with);
            } else {
                with.push_str(&self.query.with);
            }
            is_whole(text, hit).then(|| Edit::new(hit.0, hit.1, with))
        };
        regex.captures_iter(&whole).filter_map(edit).collect()
    }
}

/// Whether a match is something, and made of whole letters: the `e` of an `é` that is written as two signs is none.
fn is_whole(text: &Text, (from, to): (Place, Place)) -> bool {
    let at_edge = |at: Place| edge(text.line(at.line), at.column) == at.column;
    from != to && at_edge(from) && at_edge(to)
}

/// Turns bytes of a text into places, from the first to the last. Counting each from the start would take minutes in a
/// large file.
struct Places<'a> {
    whole: &'a str,
    byte: usize,
    at: Place,
}

impl Places<'_> {
    fn to(&mut self, byte: usize) -> Place {
        let passed = &self.whole[self.byte..byte];
        self.byte = byte;
        self.at = end_of(self.at, passed);
        self.at
    }
}
