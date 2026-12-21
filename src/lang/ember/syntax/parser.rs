//! The parser core both styles' grammars are written on. It walks the significant
//! tokens and builds the rowan tree as it goes; trivia (spaces, comments, and line
//! breaks in C#-style) is added to the tree by itself, just before the next token,
//! so grammars never deal with it and the tree still holds every byte.

use super::kind::{SyntaxKind, SyntaxKind::*, SyntaxNode};
use super::lex::{Token, lex};
use crate::lang::ember::Style;
use rowan::{Checkpoint, GreenNode, GreenNodeBuilder, TextRange, TextSize};

/// GDScript counts a tab as this many columns when it compares indentation.
const TAB_WIDTH: u32 = 4;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SyntaxError {
    pub range: TextRange,
    pub message: String,
}

/// A parsed file: the lossless tree and every problem found while reading it.
#[derive(Clone, Debug)]
pub struct Parse {
    pub green: GreenNode,
    pub errors: Vec<SyntaxError>,
}

impl Parse {
    pub fn syntax(&self) -> SyntaxNode {
        SyntaxNode::new_root(self.green.clone())
    }
}

/// A token the grammar sees.
#[derive(Clone, Copy, Debug)]
struct Significant {
    kind: SyntaxKind,
    /// Index into the raw tokens.
    raw: usize,
    /// The line's indentation in columns when this token starts its line (GD-style blocks).
    indent: Option<u32>,
}

pub struct Parser<'t> {
    src: &'t str,
    pub style: Style,
    raw: Vec<Token>,
    offsets: Vec<TextSize>,
    tokens: Vec<Significant>,
    at: usize,
    /// The first raw token not yet in the tree.
    raw_at: usize,
    builder: GreenNodeBuilder<'static>,
    errors: Vec<SyntaxError>,
    /// Guards against a grammar loop that peeks without ever moving.
    stuck: u32,
}

/// Peeking this often without moving means a grammar bug, not a long file.
const STUCK_LIMIT: u32 = 10_000;

impl<'t> Parser<'t> {
    pub fn new(src: &'t str, style: Style) -> Self {
        let (raw, lex_errors) = lex(src, style);
        let mut offsets = Vec::with_capacity(raw.len());
        let mut offset = TextSize::from(0);
        for token in &raw {
            offsets.push(offset);
            offset += token.len;
        }
        let tokens = significant(src, style, &raw, &offsets);
        let errors = lex_errors.into_iter().map(|e| SyntaxError { range: e.range, message: e.message }).collect();
        Parser { src, style, raw, offsets, tokens, at: 0, raw_at: 0, builder: GreenNodeBuilder::new(), errors, stuck: 0 }
    }

    /// Kind of the significant token `n` ahead, `EOF` past the end.
    pub fn nth(&mut self, n: usize) -> SyntaxKind {
        self.stuck += 1;
        assert!(self.stuck < STUCK_LIMIT, "Ember parser stuck at token {}", self.at);
        self.tokens.get(self.at + n).map_or(EOF, |t| t.kind)
    }

    pub fn current(&mut self) -> SyntaxKind {
        self.nth(0)
    }

    pub fn at(&mut self, kind: SyntaxKind) -> bool {
        self.current() == kind
    }

    pub fn at_end(&mut self) -> bool {
        self.at(EOF)
    }

    /// Text of the significant token `n` ahead, empty past the end.
    pub fn nth_text(&self, n: usize) -> &'t str {
        self.tokens.get(self.at + n).map_or("", |t| {
            let start = usize::from(self.offsets[t.raw]);
            &self.src[start..start + usize::from(self.raw[t.raw].len)]
        })
    }

    /// Whether the current token is this word (keywords are `IDENT`s).
    pub fn at_word(&mut self, word: &str) -> bool {
        self.at(IDENT) && self.nth_text(0) == word
    }

    /// Indentation of the current token's line when it is the first token on it.
    pub fn line_indent(&self) -> Option<u32> {
        self.tokens.get(self.at).and_then(|t| t.indent)
    }

    /// Range of the current token, or an empty range at the end of the file.
    pub fn current_range(&self) -> TextRange {
        match self.tokens.get(self.at) {
            Some(t) => TextRange::at(self.offsets[t.raw], self.raw[t.raw].len),
            None => TextRange::empty(TextSize::from(self.src.len() as u32)),
        }
    }

    pub fn bump(&mut self) {
        let Some(token) = self.tokens.get(self.at).copied() else {
            return;
        };
        self.add_raw_until(token.raw);
        self.add_raw(token.raw);
        self.at += 1;
        self.stuck = 0;
    }

    pub fn eat(&mut self, kind: SyntaxKind) -> bool {
        let found = self.at(kind);
        if found {
            self.bump();
        }
        found
    }

    pub fn eat_word(&mut self, word: &str) -> bool {
        let found = self.at_word(word);
        if found {
            self.bump();
        }
        found
    }

    /// Eats `kind` or reports it missing, without moving.
    pub fn expect(&mut self, kind: SyntaxKind, what: &str) -> bool {
        let found = self.eat(kind);
        if !found {
            self.error(format!("Expected {what}"));
        }
        found
    }

    pub fn error(&mut self, message: impl Into<String>) {
        let range = self.current_range();
        self.errors.push(SyntaxError { range, message: message.into() });
    }

    /// Reports `message` and wraps the current token in an `ERROR` node, so the parser moves on.
    pub fn error_and_bump(&mut self, message: impl Into<String>) {
        self.error(message);
        if !self.at_end() {
            self.start(ERROR);
            self.bump();
            self.finish();
        }
    }

    /// Opens the file's root node; call once, first.
    pub fn start_root(&mut self, kind: SyntaxKind) {
        self.builder.start_node(kind.into());
    }

    /// Opens a node. Trivia before it stays outside, with the node's parent.
    pub fn start(&mut self, kind: SyntaxKind) {
        self.add_trivia_before_current();
        self.builder.start_node(kind.into());
    }

    pub fn finish(&mut self) {
        self.builder.finish_node();
    }

    /// A place a node can be opened at later, once the grammar knows what it is
    /// (`a` turns out to start `a + b`).
    pub fn checkpoint(&mut self) -> Checkpoint {
        self.add_trivia_before_current();
        self.builder.checkpoint()
    }

    pub fn start_at(&mut self, checkpoint: Checkpoint, kind: SyntaxKind) {
        self.builder.start_node_at(checkpoint, kind.into());
    }

    /// Ends the file: anything the grammar left goes into an `ERROR` node, the rest of the trivia into the root.
    pub fn finish_parse(mut self) -> Parse {
        if !self.at_end() {
            self.error("Unexpected text");
            self.start(ERROR);
            while !self.at_end() {
                self.bump();
            }
            self.finish();
        }
        self.add_raw_until(self.raw.len());
        self.builder.finish_node();
        Parse { green: self.builder.finish(), errors: self.errors }
    }

    fn add_trivia_before_current(&mut self) {
        let until = self.tokens.get(self.at).map_or(self.raw.len(), |t| t.raw);
        self.add_raw_until(until);
    }

    fn add_raw_until(&mut self, end: usize) {
        while self.raw_at < end {
            self.add_raw(self.raw_at);
        }
    }

    fn add_raw(&mut self, index: usize) {
        let start = usize::from(self.offsets[index]);
        let token = self.raw[index];
        self.builder.token(token.kind.into(), &self.src[start..start + usize::from(token.len)]);
        self.raw_at = index + 1;
    }
}

/// The tokens the grammar sees: no trivia, and line breaks only in GD-style, where
/// they end statements. Each token knows its line's indentation when it starts the line.
fn significant(src: &str, style: Style, raw: &[Token], offsets: &[TextSize]) -> Vec<Significant> {
    let mut out = Vec::with_capacity(raw.len());
    let mut line_start = true;
    let mut indent = 0u32;
    for (index, token) in raw.iter().enumerate() {
        match token.kind {
            NEWLINE => {
                line_start = true;
                indent = 0;
                if style == Style::Gd {
                    out.push(Significant { kind: NEWLINE, raw: index, indent: None });
                }
            }
            WHITESPACE => {
                if line_start {
                    let start = usize::from(offsets[index]);
                    let text = &src[start..start + usize::from(token.len)];
                    indent += text.chars().map(|c| if c == '\t' { TAB_WIDTH } else { 1 }).sum::<u32>();
                }
            }
            // The next line goes on this statement: its first token does not start a line.
            LINE_CONTINUATION => line_start = false,
            COMMENT => {}
            kind => {
                out.push(Significant { kind, raw: index, indent: line_start.then_some(indent) });
                line_start = false;
            }
        }
    }
    out
}
