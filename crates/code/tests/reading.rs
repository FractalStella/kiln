//! The colours of each language, line by line.
mod common;

use kiln_code::language::{self, PLAIN};
use kiln_code::read::Kind::{self, *};
use kiln_code::text::Text as Edited;
use std::path::Path;

/// What a part of a text is: the first token that is written so.
#[track_caller]
fn kind(name: &str, words: &str, part: &str) -> Kind {
    let text = Edited::new(words, language::of(Path::new(name)), Default::default());
    for line in 0..text.lines().len() {
        let signs: Vec<char> = text.line(line).chars().collect();
        let found = text.tokens(line).into_iter().find(|t| signs[t.from..t.to].iter().collect::<String>() == part);
        if let Some(token) = found {
            return token.kind;
        }
    }
    panic!("no token {part:?} in {words:?}")
}

#[test]
fn every_language_colours_its_own_words() {
    for (name, words, part, expected) in [
        ("a.gd", "extends Node2D", "extends", Keyword),
        ("a.gd", "extends Node2D", "Node2D", Type),
        ("a.gd", "@export var x", "@export", Mark),
        ("a.gd", "$Player/Gun.go()", "$Player/Gun", Mark),
        ("a.gd", "a = 1 # note", "# note", Comment),
        ("a.gd", "\"\"\"one\ntwo\"\"\"", "two\"\"\"", Text),
        ("a.ember", "public void Jump()", "void", Type),
        ("a.ember", "public void Jump()", "public", Keyword),
        ("a.cs", "foreach (var a in b)", "foreach", Keyword),
        ("a.gdshader", "uniform vec3 x;", "vec3", Type),
        ("a.rs", "let x = foo(1.5);", "foo", Call),
        ("a.rs", "let x = foo(1.5);", "1.5", Number),
        ("a.rs", "/* a\nb */ let", "b */", Comment),
        ("a.py", "def a():", "def", Keyword),
        ("a.ts", "`a\nb` + c", "b`", Text),
        ("a.go", "func a()", "func", Keyword),
        ("a.c", "#include <a>", "#include", Mark),
        ("a.java", "class A1", "class", Keyword),
        ("a.zig", "defer a", "defer", Keyword),
        ("a.sql", "SELECT a -- b", "SELECT", Keyword),
        ("a.sql", "SELECT a -- b", "-- b", Comment),
        ("a.sh", "echo $HOME", "$HOME", Mark),
        ("Makefile", "a: # b", "# b", Comment),
        ("a.json", "{\"a\": \"b\"}", "\"a\"", Type),
        ("a.json", "{\"a\": \"b\"}", "\"b\"", Text),
        ("a.yml", "my-name: true", "my-name", Type),
        ("a.yml", "my-name: true", "true", Keyword),
        ("a.toml", "[one]\ntwo = 3", "[one]", Keyword),
        ("a.toml", "[one]\ntwo = 3", "two", Type),
        ("a.html", "<div class=\"a\">don't</div>", "div", Keyword),
        ("a.html", "<div class=\"a\">don't</div>", "class", Call),
        ("a.html", "<div class=\"a\">don't</div>", "\"a\"", Text),
        ("a.html", "<!-- a\nb -->", "b -->", Comment),
        ("a.css", "color: red; /* a */", "color", Type),
        ("a.md", "# Title", "# Title", Keyword),
        ("a.md", "see `this` one", "`this`", Text),
        ("a.md", "```\ncode\n```\nwords", "code", Text),
        ("a.md", "```\ncode\n```\nwords", "words", Plain),
        ("Dockerfile", "FROM a", "FROM", Keyword),
        (".gitignore", "# a", "# a", Comment),
        ("a.txt", "for a \"b\"", "for a \"b\"", Plain),
    ] {
        assert_eq!(kind(name, words, part), expected, "{part:?} in {name}");
    }
    assert_eq!(*language::of(Path::new("a.unknown")), PLAIN);
}

#[test]
fn quotes_and_comments_do_not_run_on_where_they_should_not() {
    assert_eq!(kind("a.rs", "\"a\nlet b", "let"), Keyword, "a text without its end stops with its line");
    assert_eq!(kind("a.rs", r#""a\"b" let"#, r#""a\"b""#), Text);
    assert_eq!(kind("a.rs", "\"/*\" let", "let"), Keyword);
    assert_eq!(kind("a.rs", "// /*\nlet", "let"), Keyword);
    assert_eq!(kind("a.c", "/*/ int */ return", "return"), Keyword);
}

#[test]
fn the_tokens_cover_every_line_whole() {
    let mut rng = common::Rng(5);
    let pieces = [
        "\"", "'", "`", "/*", "*/", "//", "#", "<", ">", "é", "漢", "a", "1", " ", "\t", "\\", "$", "@", "{", ")", "\n", ":", "-", "[",
        "```", "=",
    ];
    for name in ["a.gd", "a.ember", "a.rs", "a.js", "a.html", "a.md", "a.toml", "a.yml", "a.sh", "a.css", "a.txt"] {
        for _ in 0..60 {
            let words: String = (0..40).map(|_| pieces[rng.below(pieces.len())]).collect();
            let text = Edited::new(&words, language::of(Path::new(name)), Default::default());
            for line in 0..text.lines().len() {
                let mut at = 0;
                for token in text.tokens(line) {
                    assert!(token.from == at && token.to > at, "{name}: {words:?}");
                    at = token.to;
                }
                assert_eq!(at, text.line(line).chars().count(), "{name}: {words:?}");
            }
        }
    }
}

#[test]
fn a_language_that_may_not_have_tabs_gets_spaces() {
    let tabs = |name: &str| language::of(Path::new(name)).tabs;
    assert!(["a.gd", "Makefile", "a.go", "a.sh", "a.toml", "a.xml", "a.md", "a.sql", "a.txt"].into_iter().all(tabs));
    assert!(!tabs("a.yaml") && !tabs("a.py") && !tabs("a.rs"));
}
