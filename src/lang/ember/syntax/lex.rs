//! Lossless lexer: every byte of the source lands in exactly one token, so the tree
//! gives back the exact text. It never fails: bad input becomes `BAD_CHAR` or an
//! unterminated `STRING`, with an error the parser passes on.

use super::kind::{PUNCT, SyntaxKind, SyntaxKind::*};
use crate::lang::ember::Style;
use rowan::{TextRange, TextSize};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Token {
    pub kind: SyntaxKind,
    pub len: TextSize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LexError {
    pub range: TextRange,
    pub message: String,
}

pub fn lex(src: &str, style: Style) -> (Vec<Token>, Vec<LexError>) {
    let mut lexer = Lexer { src, at: 0, style, tokens: vec![], errors: vec![] };
    while lexer.at < src.len() {
        let start = lexer.at;
        let kind = lexer.next_kind();
        debug_assert!(lexer.at > start, "the lexer must always move forward");
        lexer.tokens.push(Token { kind, len: TextSize::from((lexer.at - start) as u32) });
    }
    (lexer.tokens, lexer.errors)
}

struct Lexer<'a> {
    src: &'a str,
    at: usize,
    style: Style,
    tokens: Vec<Token>,
    errors: Vec<LexError>,
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || (!c.is_ascii() && !c.is_whitespace())
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || (!c.is_ascii() && !c.is_whitespace())
}

impl Lexer<'_> {
    fn rest(&self) -> &str {
        &self.src[self.at..]
    }

    fn peek(&self, n: usize) -> Option<char> {
        self.rest().chars().nth(n)
    }

    fn bump_while(&mut self, keep: impl Fn(char) -> bool) {
        let len: usize = self.rest().chars().take_while(|&c| keep(c)).map(char::len_utf8).sum();
        self.at += len;
    }

    fn bump_char(&mut self) {
        self.at += self.rest().chars().next().map_or(0, char::len_utf8);
    }

    fn error(&mut self, start: usize, message: &str) {
        let range = TextRange::new(TextSize::from(start as u32), TextSize::from(self.at as u32));
        self.errors.push(LexError { range, message: message.into() });
    }

    fn next_kind(&mut self) -> SyntaxKind {
        let start = self.at;
        let rest = self.rest();
        let c = self.peek(0).unwrap_or('\0');
        if rest.starts_with("\r\n") {
            self.at += 2;
            return NEWLINE;
        }
        if c == '\n' || c == '\r' {
            self.at += 1;
            return NEWLINE;
        }
        if c == ' ' || c == '\t' {
            self.bump_while(|c| c == ' ' || c == '\t');
            return WHITESPACE;
        }
        if rest.starts_with("\\\r\n") || rest.starts_with("\\\n") {
            self.at += if rest.starts_with("\\\r\n") { 3 } else { 2 };
            return LINE_CONTINUATION;
        }
        if self.style == Style::Gd && c == '#' || self.style == Style::Cs && rest.starts_with("//") {
            self.bump_while(|c| c != '\n' && c != '\r');
            return COMMENT;
        }
        if self.style == Style::Cs && rest.starts_with("/*") {
            match rest[2..].find("*/") {
                Some(end) => self.at += 2 + end + 2,
                None => {
                    self.at = self.src.len();
                    self.error(start, "Unterminated comment");
                }
            }
            return COMMENT;
        }
        if let Some(prefix) = self.string_prefix(c) {
            return self.string(start, prefix);
        }
        if is_ident_start(c) {
            self.bump_while(is_ident_char);
            return IDENT;
        }
        if c.is_ascii_digit() || (c == '.' && self.peek(1).is_some_and(|d| d.is_ascii_digit())) {
            self.number();
            return NUMBER;
        }
        if self.style == Style::Gd && (c == '$' || c == '%' && self.peek(1).is_some_and(is_ident_start)) {
            self.node_path(start);
            return NODE_PATH;
        }
        for &(text, kind) in PUNCT {
            // GDScript has no ++ and --: `a--b` is `a - -b`.
            if self.style == Style::Gd && matches!(kind, PLUS2 | MINUS2) {
                continue;
            }
            if rest.starts_with(text) {
                self.at += text.len();
                return kind;
            }
        }
        self.bump_char();
        self.error(start, &format!("Unexpected character '{c}'"));
        BAD_CHAR
    }

    /// Length of the prefix before a quote that starts a string here, if one does.
    fn string_prefix(&self, c: char) -> Option<usize> {
        let quote = |c: Option<char>| matches!(c, Some('"' | '\''));
        if quote(Some(c)) {
            return Some(0);
        }
        let prefixes: &[char] = match self.style {
            Style::Gd => &['r', '&', '^'],
            Style::Cs => &['@', '$'],
        };
        if prefixes.contains(&c) && quote(self.peek(1)) {
            return Some(1);
        }
        // C# verbatim interpolated strings: `$@"..."` and `@$"..."`.
        if self.style == Style::Cs && matches!((c, self.peek(1)), ('$', Some('@')) | ('@', Some('$'))) && quote(self.peek(2)) {
            return Some(2);
        }
        None
    }

    fn string(&mut self, start: usize, prefix: usize) -> SyntaxKind {
        self.at += prefix;
        let quote = self.peek(0).unwrap_or('"');
        let triple: String = std::iter::repeat_n(quote, 3).collect();
        if self.rest().starts_with(&triple) {
            self.at += 3;
            match self.rest().find(&triple) {
                Some(end) => self.at += end + 3,
                None => {
                    self.at = self.src.len();
                    self.error(start, "Unterminated string");
                }
            }
            return STRING;
        }
        let verbatim = self.src[start..self.at].contains('@');
        self.at += 1;
        // GDScript strings may span lines; C# ones only when verbatim (`@"..."`).
        let may_span = self.style == Style::Gd || verbatim;
        loop {
            match self.peek(0) {
                None => break,
                Some(c) if c == quote => {
                    // In a verbatim C# string a doubled quote is an escaped quote.
                    if verbatim && self.peek(1) == Some(quote) {
                        self.at += 2;
                        continue;
                    }
                    self.at += 1;
                    return STRING;
                }
                Some('\\') if !verbatim => {
                    self.at += 1;
                    self.bump_char();
                }
                Some('\n' | '\r') if !may_span => break,
                Some(_) => self.bump_char(),
            }
        }
        self.error(start, "Unterminated string");
        STRING
    }

    fn number(&mut self) {
        let rest = self.rest();
        if rest.starts_with("0x") || rest.starts_with("0X") || rest.starts_with("0b") || rest.starts_with("0B") {
            self.at += 2;
            self.bump_while(|c| c.is_ascii_hexdigit() || c == '_');
            return;
        }
        let digits = |c: char| c.is_ascii_digit() || c == '_';
        self.bump_while(digits);
        if self.peek(0) == Some('.') {
            let next = self.peek(1);
            // `1.5`, `1.e5` and a bare `1.` are numbers; `1.abs()` and `1..` are not.
            let exponent = matches!(next, Some('e' | 'E')) && self.exponent_at(2);
            if next.is_some_and(|d| d.is_ascii_digit()) || exponent || !next.is_some_and(|d| is_ident_start(d) || d == '.') {
                self.at += 1;
                self.bump_while(digits);
            }
        }
        if matches!(self.peek(0), Some('e' | 'E')) && self.exponent_at(1) {
            self.at += 1;
            if matches!(self.peek(0), Some('+' | '-')) {
                self.at += 1;
            }
            self.bump_while(digits);
        }
        // C# suffixes stay in the token; the conversion to GDScript drops them.
        if self.style == Style::Cs
            && matches!(self.peek(0), Some('f' | 'F' | 'd' | 'D' | 'm' | 'M' | 'l' | 'L' | 'u' | 'U'))
            && !self.peek(1).is_some_and(is_ident_char)
        {
            self.at += 1;
        }
    }

    /// Whether an exponent's digits start `n` characters ahead (after an optional sign).
    fn exponent_at(&self, n: usize) -> bool {
        match self.peek(n) {
            Some('+' | '-') => self.peek(n + 1).is_some_and(|d| d.is_ascii_digit()),
            d => d.is_some_and(|d| d.is_ascii_digit()),
        }
    }

    fn node_path(&mut self, start: usize) {
        self.at += 1;
        if self.src[start..].starts_with("$%") {
            self.at += 1;
        }
        if let Some(q @ ('"' | '\'')) = self.peek(0) {
            self.at += 1;
            self.bump_while(|c| c != q && c != '\n');
            if self.peek(0) == Some(q) {
                self.at += 1;
            } else {
                self.error(start, "Unterminated node path");
            }
            return;
        }
        loop {
            match self.peek(0) {
                Some(c) if c.is_alphanumeric() || matches!(c, '_' | '/' | '%' | ':') => self.bump_char(),
                // No dot: `$A.b` is member `b` of node `$A`.
                _ => break,
            }
        }
    }
}
