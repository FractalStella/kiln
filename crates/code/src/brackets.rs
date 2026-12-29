//! The bracket that belongs to the one at the caret. Those in texts and comments do not count.
use crate::letters::Place;
use crate::read::Kind;
use crate::text::Text;

fn other(c: char) -> Option<(char, bool)> {
    Some(match c {
        '(' => (')', true),
        '[' => (']', true),
        '{' => ('}', true),
        ')' => ('(', false),
        ']' => ('[', false),
        '}' => ('{', false),
        _ => return None,
    })
}

impl Text {
    /// The brackets of a line that are code, with their columns.
    pub(crate) fn brackets(&self, line: usize) -> Vec<(usize, char)> {
        let signs: Vec<char> = self.line(line).chars().collect();
        let tokens = self.tokens(line).into_iter().filter(|token| token.kind == Kind::Sign);
        tokens.flat_map(|token| token.from..token.to).map(|at| (at, signs[at])).filter(|(_, c)| other(*c).is_some()).collect()
    }

    /// The bracket after or before a place, and the one that belongs to it.
    pub fn pair_at(&self, at: Place) -> Option<(Place, Place)> {
        let here = self.brackets(at.line);
        [Some(at.column), at.column.checked_sub(1)].into_iter().flatten().find_map(|column| {
            let (_, own) = here.iter().find(|(place, _)| *place == column)?;
            let from = Place::new(at.line, column);
            Some((from, self.partner(from, *own)?))
        })
    }

    fn partner(&self, from: Place, own: char) -> Option<Place> {
        let (wanted, forward) = other(own)?;
        let mut open = 0;
        let mut line = from.line;
        loop {
            let mut found = self.brackets(line);
            if line == from.line {
                found.retain(|(at, _)| if forward { *at >= from.column } else { *at <= from.column });
            }
            if !forward {
                found.reverse();
            }
            for (at, c) in found {
                open += i32::from(c == own) - i32::from(c == wanted);
                if open == 0 {
                    return Some(Place::new(line, at));
                }
            }
            line = if forward { line + 1 } else { line.checked_sub(1)? };
            if line >= self.lines().len() {
                return None;
            }
        }
    }
}
