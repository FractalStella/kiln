//! Ember's lossless syntax tree (rowan) for both styles. Design and order of work:
//! docs/architecture.md "Ember redo". Replaces `lex.rs` and `parse.rs` step by step.

pub mod kind;
pub mod lex;
pub mod parser;

pub use kind::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};
pub use parser::{Parse, SyntaxError};

use crate::lang::ember::Style;
use parser::Parser;

/// Reads a whole file into the tree. The grammars are not written yet (task 12 b, c):
/// for now every token sits directly under the root, which is enough for the
/// lexer and the tree builder to be checked against real files.
pub fn parse(src: &str, style: Style) -> Parse {
    let mut p = Parser::new(src, style);
    p.start_root(SyntaxKind::SCRIPT);
    while !p.at_end() {
        p.bump();
    }
    p.finish_parse()
}

#[cfg(test)]
#[path = "../../../../tests/unit/lang/ember/syntax/tests.rs"]
mod tests;
