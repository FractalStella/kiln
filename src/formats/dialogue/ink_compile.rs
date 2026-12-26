//! Compiles Ink source to Ink's own JSON, which Kiln's engine turns into the story a game plays (KilnInk).
use bladeink_compiler::{Compiler, CompilerError};

/// Where escaped characters wait while the compiler runs: private characters that no text uses.
const SHELTER: u32 = 0x10_FF00;

/// A letter outside ASCII is written as its number between these: the compiler refuses such letters in names.
const LETTER: (&str, &str) = ("Kq", "qK");

/// What is wrong with a source, and in which line of it.
#[derive(Debug)]
pub struct Mistake {
    pub line: Option<usize>,
    pub what: String,
}
impl std::fmt::Display for Mistake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(n) => write!(f, "Line {n}: {}", self.what),
            None => f.write_str(&self.what),
        }
    }
}

/// The compiled story.
pub fn compile(source: &str) -> Result<String, Mistake> {
    let (safe, moved) = chains_on_own_lines(&shelter(source));
    match Compiler::new().compile(&safe) {
        Ok(json) => Ok(restore(&json, true)),
        Err(e) => {
            let what = restore(e.message(), false);
            let (CompilerError::InvalidSource { line, .. } | CompilerError::UnsupportedFeature { line, .. }) = &e;
            // `moved` holds the lines that were added, in the order of the compiled text.
            let line = line.map(|n| n - moved.partition_point(|added| *added <= n));
            Err(Mistake { line: line.or_else(|| line_with(source, &what)), what })
        }
    }
}

/// Some mistakes come without a line, but quote the part they are about.
fn line_with(source: &str, what: &str) -> Option<usize> {
    let part = what.split('\'').nth(1).filter(|p| !p.is_empty())?;
    source.lines().position(|l| l.contains(part)).map(|i| i + 1)
}

/// In Ink a backslash before any character means that character. The compiler only knows some of them (not \" in a text
/// value, nor \* or \:), so all are put away as characters that mean nothing to it. Comments stay as they are.
fn shelter(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut it = source.chars().peekable();
    let (mut line, mut block) = (false, false);
    while let Some(c) = it.next() {
        let next = it.peek().copied();
        match (c, next) {
            ('\n', _) => line = false,
            ('*', Some('/')) if block => {
                block = false;
                out.push(c);
                out.extend(it.next());
                continue;
            }
            _ if line || block => {}
            ('/', Some('/')) => line = true,
            ('/', Some('*')) => {
                block = true;
                out.push(c);
                out.extend(it.next());
                continue;
            }
            // Such a letter means itself with or without a backslash.
            ('\\', Some(n)) if !n.is_ascii() => continue,
            ('\\', Some(n)) if n.is_ascii() && !n.is_ascii_control() => {
                out.extend(char::from_u32(SHELTER + n as u32));
                it.next();
                continue;
            }
            _ => {}
        }
        if c.is_alphabetic() && !c.is_ascii() {
            out.push_str(&format!("{}{:x}{}", LETTER.0, c as u32, LETTER.1));
        } else {
            out.push(c);
        }
    }
    out
}

/// The compiler reads a tunnel, a tunnel return or several diverts in a row wrong when text or a choice stands before them on the
/// line, and right on a line of their own: they are moved there. Also gives the numbers of the lines that this added.
fn chains_on_own_lines(source: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(source.len());
    let mut added = Vec::new();
    let mut number = 0;
    // How many braces are open: between them a line can be a branch, `- else: ...`.
    let mut open = 0_usize;
    for line in source.split_inclusive('\n') {
        number += 1;
        let branches = open > 0;
        open = without_comment(line).chars().fold(open, |open, c| match c {
            '{' => open + 1,
            '}' => open.saturating_sub(1),
            _ => open,
        });
        let Some((before, chain)) = chain_after_text(line) else {
            out.push_str(line);
            continue;
        };
        let before = before.trim_end();
        let (markers, text) = split_markers(before);
        if markers.split(['(', '{']).next().is_some_and(|marks| marks.contains(['*', '+'])) {
            // A choice without text is the one taken when no other is left, which is written with an arrow.
            out.push_str(before);
            out.push_str(if text.is_empty() { " ->" } else { "" });
        } else if text.is_empty() || (branches && markers.contains('-') && text.ends_with(':')) {
            out.push_str(before);
        } else {
            // What follows stays on the line of the text. A tag would take the glue as part of itself.
            let tags = before.find('#').unwrap_or(before.len());
            out.push_str(&format!("{} <>{}", before[..tags].trim_end(), &before[tags..]));
        }
        out.push('\n');
        number += 1;
        added.push(number);
        out.push_str(chain);
    }
    (out, added)
}

fn without_comment(line: &str) -> &str {
    &line[..["//", "/*"].iter().filter_map(|mark| line.find(mark)).min().unwrap_or(line.len())]
}

/// A line's text and the chain of diverts after it, when it has both.
fn chain_after_text(line: &str) -> Option<(&str, &str)> {
    let code = without_comment(line);
    let mut depth = 0_usize;
    let mut arrows = Vec::new();
    for (at, c) in code.char_indices() {
        match c {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth = depth.saturating_sub(1),
            '-' if depth == 0 && code[at..].starts_with("->") => arrows.push(at),
            _ => {}
        }
    }
    let (first, _) = arrows.first().zip(arrows.get(1))?;
    let (before, chain) = line.split_at(*first);
    (!before.trim().is_empty()).then_some((before, chain))
}

/// The markers at the start of a line (choice or gather, name, conditions), and the text after them.
fn split_markers(line: &str) -> (&str, &str) {
    let mut text = line.trim_start().trim_start_matches(|c: char| matches!(c, '*' | '+' | '-') || c.is_whitespace());
    let marks = &line[..line.len() - text.len()];
    if !marks.trim().is_empty() {
        // After a gather, braces hold text to print, not a condition.
        let choice = marks.contains(['*', '+']);
        while let Some(end) = match text.chars().next() {
            Some('(') => text.find(')'),
            Some('{') if choice => text.find('}'),
            _ => None,
        } {
            text = text[end + 1..].trim_start();
        }
    }
    (&line[..line.len() - text.len()], text)
}

fn restore_letters(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(LETTER.0) {
        out.push_str(before);
        let letter = after.split_once(LETTER.1).and_then(|(n, left)| Some((char::from_u32(u32::from_str_radix(n, 16).ok()?)?, left)));
        match letter {
            Some((c, left)) => {
                out.push(c);
                rest = left;
            }
            None => {
                out.push_str(LETTER.0);
                rest = after;
            }
        }
    }
    out + rest
}

fn restore(text: &str, json: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in restore_letters(text).chars() {
        match (c as u32).checked_sub(SHELTER).filter(|n| *n < 0x80).and_then(char::from_u32) {
            Some(own) => {
                if json && matches!(own, '"' | '\\') {
                    out.push('\\');
                }
                out.push(own);
            }
            None => out.push(c),
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/dialogue/ink_compile/tests.rs"]
mod tests;
