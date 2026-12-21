//! Every kind of token and node in Ember's lossless syntax tree, for both styles.
//! Keywords are `IDENT` tokens: which words are keywords depends on the style and
//! often on the place (`get`, `set`, `signal`), so the parser decides by text.

/// Declares `SyntaxKind` and `ALL` (every kind in order) from one list, so a raw
/// `u16` turns back into a kind by index, without `unsafe`.
macro_rules! kinds {
    ($($(#[$doc:meta])* $name:ident,)*) => {
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        #[repr(u16)]
        pub enum SyntaxKind {
            $($(#[$doc])* $name,)*
        }
        pub const ALL: &[SyntaxKind] = &[$(SyntaxKind::$name,)*];
    };
}

kinds! {
    // Trivia: kept in the tree, skipped by the parser.
    WHITESPACE,
    COMMENT,
    /// `\` followed by a line break: the statement goes on on the next line.
    LINE_CONTINUATION,
    /// A line break. Significant in GD-style (ends a statement), trivia in C#-style.
    NEWLINE,

    // Tokens with text.
    IDENT,
    NUMBER,
    /// Any string literal, prefixes and quotes included: `"a"`, `'''a'''`, `r"a"`, `&"a"`, `^"a"`, `@"a"`, `$"a {x}"`.
    STRING,
    /// GD-style node shorthand: `$Path/To`, `$"Path"`, `%Unique`.
    NODE_PATH,
    /// A character no token starts with.
    BAD_CHAR,

    // Punctuation.
    L_PAREN,
    R_PAREN,
    L_BRACK,
    R_BRACK,
    L_BRACE,
    R_BRACE,
    DOT,
    DOT3,
    COMMA,
    COLON,
    SEMICOLON,
    AT,
    QUESTION,
    QUESTION2,
    ARROW,
    FAT_ARROW,
    EQ,
    COLON_EQ,
    EQ2,
    NEQ,
    LT,
    GT,
    LTEQ,
    GTEQ,
    PLUS,
    MINUS,
    STAR,
    STAR2,
    SLASH,
    PERCENT,
    AMP,
    AMP2,
    PIPE,
    PIPE2,
    CARET,
    TILDE,
    BANG,
    SHL,
    SHR,
    PLUS2,
    MINUS2,
    PLUS_EQ,
    MINUS_EQ,
    STAR_EQ,
    STAR2_EQ,
    SLASH_EQ,
    PERCENT_EQ,
    AMP_EQ,
    PIPE_EQ,
    CARET_EQ,
    SHL_EQ,
    SHR_EQ,

    /// Past the last token. Only the parser sees it; never in the tree.
    EOF,

    // Nodes.
    /// A whole file.
    SCRIPT,
    /// Text the parser could not place; its tokens are kept inside.
    ERROR,

}

use SyntaxKind::*;

impl SyntaxKind {
    pub fn is_trivia(self) -> bool {
        matches!(self, WHITESPACE | COMMENT | LINE_CONTINUATION)
    }
}

/// Punctuation by text, longest first so the lexer takes the longest match.
pub const PUNCT: &[(&str, SyntaxKind)] = &[
    ("**=", STAR2_EQ),
    ("<<=", SHL_EQ),
    (">>=", SHR_EQ),
    ("...", DOT3),
    ("**", STAR2),
    ("<<", SHL),
    (">>", SHR),
    ("==", EQ2),
    ("!=", NEQ),
    ("<=", LTEQ),
    (">=", GTEQ),
    ("&&", AMP2),
    ("||", PIPE2),
    ("->", ARROW),
    ("=>", FAT_ARROW),
    ("+=", PLUS_EQ),
    ("-=", MINUS_EQ),
    ("*=", STAR_EQ),
    ("/=", SLASH_EQ),
    ("%=", PERCENT_EQ),
    ("&=", AMP_EQ),
    ("|=", PIPE_EQ),
    ("^=", CARET_EQ),
    (":=", COLON_EQ),
    ("++", PLUS2),
    ("--", MINUS2),
    ("??", QUESTION2),
    ("(", L_PAREN),
    (")", R_PAREN),
    ("[", L_BRACK),
    ("]", R_BRACK),
    ("{", L_BRACE),
    ("}", R_BRACE),
    (".", DOT),
    (",", COMMA),
    (":", COLON),
    (";", SEMICOLON),
    ("@", AT),
    ("?", QUESTION),
    ("=", EQ),
    ("<", LT),
    (">", GT),
    ("+", PLUS),
    ("-", MINUS),
    ("*", STAR),
    ("/", SLASH),
    ("%", PERCENT),
    ("&", AMP),
    ("|", PIPE),
    ("^", CARET),
    ("~", TILDE),
    ("!", BANG),
];

impl From<SyntaxKind> for rowan::SyntaxKind {
    fn from(kind: SyntaxKind) -> Self {
        Self(kind as u16)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Ember {}

impl rowan::Language for Ember {
    type Kind = SyntaxKind;
    fn kind_from_raw(raw: rowan::SyntaxKind) -> SyntaxKind {
        ALL[raw.0 as usize]
    }
    fn kind_to_raw(kind: SyntaxKind) -> rowan::SyntaxKind {
        kind.into()
    }
}

pub type SyntaxNode = rowan::SyntaxNode<Ember>;
pub type SyntaxToken = rowan::SyntaxToken<Ember>;
pub type SyntaxElement = rowan::SyntaxElement<Ember>;
