//! Places in a text, and whole letters: an accent and its letter are one, and so is an emoji made of several signs.
use unicode_segmentation::UnicodeSegmentation;

/// A place between two letters. Lines and columns count from 0, and a column counts signs (`char`), as language servers
/// and egui do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub line: usize,
    pub column: usize,
}

impl Place {
    pub const fn new(line: usize, column: usize) -> Self {
        Place { line, column }
    }
}

/// How many signs a line has.
pub fn length(line: &str) -> usize {
    if line.is_ascii() { line.len() } else { line.chars().count() }
}

/// The byte where a column begins; past the end it is the end.
pub fn byte(line: &str, column: usize) -> usize {
    if line.is_ascii() {
        return column.min(line.len());
    }
    line.char_indices().nth(column).map_or(line.len(), |(at, _)| at)
}

/// The part of a line between two columns.
pub fn part(line: &str, from: usize, to: usize) -> &str {
    &line[byte(line, from)..byte(line, to)]
}

/// Where the text ends that begins at `at`.
pub(crate) fn end_of(at: Place, words: &str) -> Place {
    match words.rsplit_once('\n') {
        None => Place::new(at.line, at.column + length(words)),
        Some((before, last)) => Place::new(at.line + before.matches('\n').count() + 1, length(last)),
    }
}

/// Whether a sign belongs to a name.
pub fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The columns where the letters of a line begin, and its end.
fn edges(line: &str) -> impl Iterator<Item = usize> {
    let ends = line.graphemes(true).scan(0, |at, letter| {
        *at += length(letter);
        Some(*at)
    });
    std::iter::once(0).chain(ends)
}

/// The column after the letter at `column`.
pub fn after(line: &str, column: usize) -> usize {
    if line.is_ascii() {
        return (column + 1).min(line.len());
    }
    edges(line).find(|edge| *edge > column).unwrap_or(length(line))
}

/// The column where the letter before `column` begins.
pub fn before(line: &str, column: usize) -> usize {
    if line.is_ascii() {
        return column.saturating_sub(1);
    }
    edges(line).take_while(|edge| *edge < column).last().unwrap_or(0)
}

/// The nearest column at or before `column` where a letter begins, so that no caret stands inside one.
pub fn edge(line: &str, column: usize) -> usize {
    if line.is_ascii() {
        return column.min(line.len());
    }
    edges(line).take_while(|edge| *edge <= column).last().unwrap_or(0)
}

/// The columns of the word at `column`, or of the one that ends there. None when there is none.
pub fn word_at(line: &str, column: usize) -> Option<(usize, usize)> {
    let signs: Vec<char> = line.chars().collect();
    let at = column.min(signs.len());
    let from = at - signs[..at].iter().rev().take_while(|c| in_word(**c)).count();
    let to = at + signs[at..].iter().take_while(|c| in_word(**c)).count();
    (to > from).then_some((from, to))
}

/// The spaces and tabs that a line begins with.
pub fn indent(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}
