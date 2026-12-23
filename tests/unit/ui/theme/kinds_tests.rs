//! One colour per kind of thing (src/ui/theme/kinds.rs), and no warning or danger colour used as decoration.
use super::*;

/// Words that show a line is about a state, a warning or something that destroys or records.
const STATE_WORDS: [&str; 11] = ["error", "warn", "fail", "fix", "delete", "destroy", "remove", "discard", "stop", "record", "conflict"];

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
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    super::type_scale_tests::walk(&root.join("src"), &mut files);
    assert!(files.len() > 100);
    let mut found = Vec::new();
    for file in files.iter().filter(|f| !f.ends_with("ui/theme/colours.rs") && !f.ends_with("ui/theme/kinds.rs")) {
        for (line, code) in decorations(&std::fs::read_to_string(file).unwrap()) {
            found.push(format!("{}:{line}: {code}", file.display()));
        }
    }
    assert!(found.is_empty(), "use theme::Thing, theme::Track or a group colour (docs/design.md, Kinds):\n{}", found.join("\n"));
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

#[test]
fn a_file_has_the_colour_of_its_kind() {
    for (ext, thing) in [
        ("png", Thing::Picture),
        ("psd", Thing::Picture),
        ("glb", Thing::Model),
        ("ogg", Thing::Sound),
        ("mp4", Thing::Film),
        ("gdshader", Thing::Effect),
        ("tscn", Thing::Scene),
        ("gd", Thing::Script),
        ("md", Thing::Text),
        ("nothing", Thing::Other),
    ] {
        assert_eq!(Thing::of_ext(ext), thing, "{ext}");
    }
}

#[test]
fn coloured_kinds_differ_and_never_look_current() {
    use Thing::*;
    let coloured = [Picture, Model, Material, Light, Sound, Zone, Effect, Film];
    for (i, a) in coloured.iter().enumerate() {
        assert_ne!(a.colour(), ACCENT, "{a:?}");
        assert!(coloured[i + 1..].iter().all(|b| a.colour() != b.colour()), "{a:?} shares its colour");
    }
    for quiet in [Scene, Script, Text, Data, Folder, Other] {
        assert_eq!(quiet.colour(), TOOL, "{quiet:?}");
    }
}

#[test]
fn a_change_reads_gits_letters() {
    assert_eq!(Change::of('A'), Change::Added);
    assert_eq!(Change::of('M'), Change::Changed);
    assert_eq!(Change::of('D'), Change::Removed);
    assert_eq!(Change::of('R'), Change::Renamed);
    assert_eq!(Change::of('!'), Change::Conflict);
}
