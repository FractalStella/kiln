//! Texts written together with their carets: `|` is a caret, and `[` where its selection began.
#![allow(dead_code)] // Each test file uses a part of it.
pub mod bench;

use kiln_code::language;
use kiln_code::letters::{Place, byte};
use kiln_code::text::{Caret, Text};
use std::path::Path;

/// Makes a text from words with `|` and `[` in them.
pub fn text(name: &str, written: &str) -> Text {
    let (mut words, mut all, mut from, mut at) = (String::new(), vec![], None, Place::default());
    for c in written.chars() {
        match c {
            '[' => from = Some(at),
            '|' => all.push(Caret::over(from.take().unwrap_or(at), at)),
            _ => {
                words.push(c);
                at = if c == '\n' { Place::new(at.line + 1, 0) } else { Place::new(at.line, at.column + 1) };
            }
        }
    }
    let mut text = Text::new(&words, language::of(Path::new(name)), Default::default());
    text.set_carets(all, 0);
    text
}

/// The text with its carets written into it.
pub fn shown(text: &Text) -> String {
    let mut marks: Vec<(Place, char)> = vec![];
    for caret in text.carets() {
        if !caret.is_empty() {
            marks.push((caret.from, '['));
        }
        marks.push((caret.to, '|'));
    }
    marks.sort_by_key(|(at, _)| *at);
    let mut lines = text.lines().to_vec();
    for (at, mark) in marks.into_iter().rev() {
        let byte = byte(&lines[at.line], at.column);
        lines[at.line].insert(byte, mark);
    }
    lines.join("\n")
}

pub fn carets(text: &Text) -> Vec<(Place, Place)> {
    text.carets().iter().map(|c| (c.from, c.to)).collect()
}

/// Numbers that look random and are the same at every run.
pub struct Rng(pub u64);
impl Rng {
    pub fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 8) as usize % end
    }
}
