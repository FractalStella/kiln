//! Moving the carets with the keys. Up and down are with the view, as they depend on how lines are wrapped.
use crate::letters::{Place, after, before, in_word, indent, length};
use crate::text::{Caret, Text};

/// Where a key takes a caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    WordLeft,
    WordRight,
    /// The first letter of the line; from there, its very start.
    Home,
    /// The very start of the line.
    Start,
    End,
    /// The start of the text.
    Top,
    /// The end of the text.
    Bottom,
}

impl Text {
    /// Where a move from `at` leads.
    pub fn target(&self, at: Place, to: Move) -> Place {
        let line = self.line(at.line);
        match to {
            Move::Left if at.column == 0 && at.line > 0 => Place::new(at.line - 1, length(self.line(at.line - 1))),
            Move::Left => Place::new(at.line, before(line, at.column)),
            Move::Right if at.column >= length(line) && at.line + 1 < self.lines().len() => Place::new(at.line + 1, 0),
            Move::Right => Place::new(at.line, after(line, at.column)),
            Move::WordLeft if at.column == 0 => self.target(at, Move::Left),
            Move::WordRight if at.column >= length(line) => self.target(at, Move::Right),
            Move::WordLeft => {
                let signs: Vec<char> = line.chars().take(at.column).collect();
                Place::new(at.line, at.column - run(signs.into_iter().rev()))
            }
            Move::WordRight => Place::new(at.line, at.column + run(line.chars().skip(at.column))),
            Move::Home => {
                let first = length(indent(line));
                Place::new(at.line, if at.column == first { 0 } else { first })
            }
            Move::Start => Place::new(at.line, 0),
            Move::End => Place::new(at.line, length(line)),
            Move::Top => Place::default(),
            Move::Bottom => self.end(),
        }
    }

    /// Moves all carets. `extend` keeps what is selected and selects up to the new place.
    pub fn go(&mut self, to: Move, extend: bool) {
        let step = |caret: &Caret| {
            if extend {
                return Caret::over(caret.from, self.target(caret.to, to));
            }
            Caret::at(match to {
                Move::Left if !caret.is_empty() => caret.first(),
                Move::Right if !caret.is_empty() => caret.last(),
                _ => self.target(caret.to, to),
            })
        };
        let all = self.carets().iter().map(step).collect();
        self.set_carets(all, self.main_index());
    }

    /// Selects the whole text.
    pub fn select_all(&mut self) {
        self.set_caret(Caret::over(Place::default(), self.end()));
    }
}

/// How many signs a move by a word passes: spaces, and then a word or a run of other signs.
fn run(signs: impl Iterator<Item = char>) -> usize {
    let mut signs = signs.peekable();
    let mut passed = 0;
    while signs.next_if(|c| c.is_whitespace()).is_some() {
        passed += 1;
    }
    if let Some(first) = signs.next() {
        passed += 1;
        while signs.next_if(|c| !c.is_whitespace() && in_word(*c) == in_word(first)).is_some() {
            passed += 1;
        }
    }
    passed
}
