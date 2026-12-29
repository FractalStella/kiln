//! WARNING and DANGER only mean a warning, an error, or something that destroys or records; never decoration
//! (`docs/design.md`, Kinds).
mod common;

use common::sources;

/// Words that show a line is about a state, a warning or something that destroys or records.
const STATE_WORDS: [&str; 11] = ["error", "warn", "fail", "fix", "delete", "destroy", "remove", "discard", "stop", "record", "conflict"];

/// A line without its comment; nothing for a `use`.
fn code_of(line: &str) -> &str {
    let code = line.split("//").next().unwrap_or("");
    if code.trim_start().starts_with("use ") { "" } else { code }
}

/// Whether `word` stands in `code` as a whole name.
fn names(code: &str, word: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    code.match_indices(word).any(|(i, _)| !code[..i].ends_with(part) && !code[i + word.len()..].starts_with(part))
}

/// A colour of the kinds: a group colour or one of the tables.
fn of_a_kind(code: &str) -> bool {
    (1..=8).any(|n| names(code, &format!("GROUP_{n}"))) || code.contains("Thing::") || code.contains("Track::")
}

/// Lines that use WARNING or DANGER to tell things apart: next to the colours of the kinds, as the colour of a panel, or
/// as what a `match` picks for something that is not a state. A real state says so with `// a state: <what>`.
fn decorations(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let code = code_of(line);
        // Log text ("WARNING: ...") is not a colour.
        if !(names(code, "WARNING") || names(code, "DANGER")) || code.contains("\"WARNING") || line.contains("// a state:") {
            continue;
        }
        let near = &lines[i.saturating_sub(2)..(i + 3).min(lines.len())];
        let small = code.replace("WARNING", "").to_lowercase();
        let state = STATE_WORDS.iter().any(|w| small.contains(w));
        let picks = code.split_once("=>").is_some_and(|(left, _)| left.contains("::") || left.contains('"') || left.trim() == "_");
        let among_kinds = near.iter().any(|l| of_a_kind(code_of(l)));
        if of_a_kind(code) || (!state && (among_kinds || picks || code.contains("colour:"))) {
            found.push((i + 1, code.trim().to_string()));
        }
    }
    found
}

#[test]
fn warning_and_danger_are_never_decoration() {
    let mut found = Vec::new();
    for (file, text) in sources().iter().filter(|(file, _)| !file.ends_with("colours.rs") && !file.ends_with("kinds.rs")) {
        found.extend(decorations(text).into_iter().map(|(line, code)| format!("{}:{line}: {code}", file.display())));
    }
    assert!(found.is_empty(), "use a kind (kiln_look::kinds) or a group colour:\n{}", found.join("\n"));
}

#[test]
fn the_guard_sees_a_state_colour_among_kinds() {
    for code in [
        "let c = [theme::GROUP_2, theme::DANGER];",
        "Family::Files => theme::WARNING,",
        "\"scale\" => crate::theme::WARNING,",
        "PanelTab { glyph: \"key\", name: \"Keys\", colour: theme::WARNING }",
    ] {
        assert_eq!(decorations(code).len(), 1, "{code}");
    }
    assert_eq!(decorations("A => theme::GROUP_1,\nB => theme::DANGER,").len(), 1);
    for code in [
        "Level::Error => theme::DANGER,",
        "ui.colored_label(theme::DANGER, &self.error);",
        "Tone::Rust => DANGER, // a state: what destroys",
        "line.contains(\"WARNING\")",
        "// Family::Files => theme::WARNING,",
    ] {
        assert!(decorations(code).is_empty(), "{code}");
    }
}
