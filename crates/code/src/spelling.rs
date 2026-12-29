//! Words in comments and texts that the dictionary does not know. Names in the code are left alone.
use std::ops::Range;

use kiln_base::spelling::Dictionary;

use crate::language::Language;
use crate::read::{Kind, Token};

/// The columns of the words of a line that are not in the dictionary. In Markdown everything but the code is prose.
pub fn unknown_words(line: &str, tokens: &[Token], language: &Language, dictionary: &Dictionary) -> Vec<Range<usize>> {
    let signs: Vec<char> = line.chars().collect();
    let mut found = vec![];
    let is_read = |kind: Kind| if language.markdown { kind != Kind::Text } else { matches!(kind, Kind::Comment | Kind::Text) };
    for token in tokens.iter().filter(|token| is_read(token.kind)) {
        let mut at = token.from;
        while at < token.to {
            let start = at;
            while at < token.to && (signs[at].is_alphanumeric() || matches!(signs[at], '_' | '\'')) {
                at += 1;
            }
            // Quotes around a word are not a part of it.
            let from = start + signs[start..at].iter().take_while(|c| **c == '\'').count();
            let to = at - signs[from..at].iter().rev().take_while(|c| **c == '\'').count();
            if is_prose(&signs, from..to) && !dictionary.knows(&signs[from..to].iter().collect::<String>()) {
                found.push(from..to);
            }
            at = at.max(start + 1);
        }
    }
    found
}

/// Whether these letters are a word that someone wrote for people: no name of code, no part of a path or a code such as
/// `\n` or `%s`.
fn is_prose(signs: &[char], word: Range<usize>) -> bool {
    let letters = &signs[word.clone()];
    let before = word.start.checked_sub(1).map(|at| signs[at]);
    let after = signs.get(word.end).copied();
    // A full stop ends a sentence, unless more follows it at once.
    let in_name = after == Some('.') && signs.get(word.end + 1).is_some_and(|c| c.is_alphanumeric());
    letters.len() >= 3
        && letters.iter().all(|c| c.is_alphabetic() || *c == '\'')
        && !letters.iter().skip(1).any(|c| c.is_uppercase())
        && !before.is_some_and(|c| "./%$@:\\`".contains(c))
        && !after.is_some_and(|c| "(/:".contains(c))
        && !in_name
}
