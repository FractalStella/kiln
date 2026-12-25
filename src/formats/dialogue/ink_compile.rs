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
    match Compiler::new().compile(&shelter(source)) {
        Ok(json) => Ok(restore(&json, true)),
        Err(e) => {
            let what = restore(e.message(), false);
            let (CompilerError::InvalidSource { line, .. } | CompilerError::UnsupportedFeature { line, .. }) = &e;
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
