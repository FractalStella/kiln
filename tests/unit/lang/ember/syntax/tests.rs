use super::kind::SyntaxKind::{self, *};
use super::lex::lex;
use super::parse;
use crate::lang::ember::Style;

fn kinds(src: &str, style: Style) -> Vec<(SyntaxKind, String)> {
    let (tokens, _) = lex(src, style);
    let mut offset = 0usize;
    let mut out = vec![];
    for token in tokens {
        let len = usize::from(token.len);
        if token.kind != WHITESPACE {
            out.push((token.kind, src[offset..offset + len].to_string()));
        }
        offset += len;
    }
    out
}

fn texts(src: &str, style: Style) -> Vec<String> {
    kinds(src, style).into_iter().map(|(_, text)| text).collect()
}

#[test]
fn every_byte_lands_in_a_token_and_the_tree_gives_the_text_back() {
    let samples = [
        (
            Style::Gd,
            "extends Node\n\n# hi\nfunc _ready() -> void:\n\tprint(\"a\\\"b\", $A/B, %C, &\"n\", ^\"p\")\n\tvar x := 1.5e3 \\\n\t\t+ 2\r\n",
        ),
        (
            Style::Cs,
            "using Godot;\n/* block\n comment */\npublic partial class A : Node {\n  // c\n  float x = 1f; string s = $\"v {x}\" + @\"a\"\"b\";\n}\n",
        ),
        (Style::Gd, "\"unterminated\n€ é ✓\x01"),
        (Style::Cs, "/* never closed"),
    ];
    for (style, src) in samples {
        let (tokens, _) = lex(src, style);
        let total: u32 = tokens.iter().map(|t| u32::from(t.len)).sum();
        assert_eq!(total as usize, src.len(), "{src:?}");
        assert_eq!(parse(src, style).syntax().to_string(), src);
    }
}

#[test]
fn gd_style_tokens() {
    let got = kinds("a $B/c.d %E -- x # note", Style::Gd);
    let want = [
        (IDENT, "a"),
        (NODE_PATH, "$B/c"),
        (DOT, "."),
        (IDENT, "d"),
        (NODE_PATH, "%E"),
        (MINUS, "-"),
        (MINUS, "-"),
        (IDENT, "x"),
        (COMMENT, "# note"),
    ];
    assert_eq!(got, want.map(|(k, t)| (k, t.to_string())));
}

#[test]
fn cs_style_tokens() {
    let got = kinds("i++; x // note\n1.5f $\"a{b}\"", Style::Cs);
    let want = [
        (IDENT, "i"),
        (PLUS2, "++"),
        (SEMICOLON, ";"),
        (IDENT, "x"),
        (COMMENT, "// note"),
        (NEWLINE, "\n"),
        (NUMBER, "1.5f"),
        (STRING, "$\"a{b}\""),
    ];
    assert_eq!(got, want.map(|(k, t)| (k, t.to_string())));
}

#[test]
fn numbers_stop_before_a_method_call() {
    assert_eq!(texts("1.abs() 2. 3.e2 0x1F 1_000", Style::Gd), ["1", ".", "abs", "(", ")", "2.", "3.e2", "0x1F", "1_000"]);
}

#[test]
fn bad_input_is_kept_and_reported() {
    let parse = parse("x = ?? \x01\n\"open", Style::Gd);
    let messages: Vec<_> = parse.errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(messages, ["Unexpected character '\u{1}'", "Unterminated string"]);
}
