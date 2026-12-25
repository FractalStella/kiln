//! Kiln's word list (UI plan 2.16): every label written in src/ uses British spelling, one word per thing and right plurals.

use std::path::Path;

/// (what not to write, what to write). Matched as whole words, whatever the case.
const WORDS: &[(&str, &str)] = &[
    ("color", "colour"),
    ("colors", "colours"),
    ("colored", "coloured"),
    ("coloring", "colouring"),
    ("recolor", "recolour"),
    ("gray", "grey"),
    ("grayscale", "greyscale"),
    ("center", "centre"),
    ("centered", "centred"),
    ("watercolor", "watercolour"),
    ("quantize", "quantise"),
    ("posterize", "posterise"),
    ("posterized", "posterised"),
    ("stylize", "stylise"),
    ("stylized", "stylised"),
    ("behavior", "behaviour"),
    ("favorite", "favourite"),
    ("favorites", "favourites"),
    ("neighbor", "neighbour"),
    ("minimize", "minimise"),
    ("minimized", "minimised"),
    ("maximize", "maximise"),
    ("maximized", "maximised"),
    ("normalize", "normalise"),
    ("synchronize", "synchronise"),
    ("stabilizer", "stabiliser"),
    ("analyzer", "analyser"),
    ("randomize", "shuffle"),
    ("reroll", "shuffle"),
    ("nothing picked", "nothing selected"),
];

/// Files whose words are someone else's: script and engine type names, file formats, licence texts.
const NOT_OURS: &[&str] = &[
    "src/lang/",
    "src/formats/export/fbx.rs",
    "src/ui/code/reference.rs",
    "/debug/dbg.rs",
    "/anim/anim_panel.rs",
    "/anim/dope_sheet.rs",
    "/inspect/list_edit.rs",
    "/inspect/projset.rs",
    "/projects/vcs.rs",
    "/shaders/highlight.rs",
];

/// Names that keep their own spelling.
const NAMES: &[&str] = &["Game Boy Color", "Cel / posterized", "Color(", "COLOR"];

/// The string literals of `code` that a person could read (words with a space, or starting with a capital), by line.
fn labels(code: &str) -> Vec<(usize, &str, &str)> {
    let literal = regex::Regex::new(r##"r#"([^"]*)"#|"((?:[^"\\\n]|\\.)*)""##).unwrap();
    let mut out = Vec::new();
    for (n, line) in code.lines().enumerate() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        for m in literal.captures_iter(line) {
            let text = m.get(1).or_else(|| m.get(2)).map_or("", |g| g.as_str());
            if text.trim().contains(' ') || text.starts_with(|c: char| c.is_uppercase()) {
                out.push((n + 1, line, text));
            }
        }
    }
    out
}

/// What is wrong with the words in `code`: (line, what).
fn wrong_words(code: &str) -> Vec<(usize, String)> {
    let list = WORDS.iter().map(|w| w.0).collect::<Vec<_>>().join("|");
    let word = regex::Regex::new(&format!(r"(?i)\b({list})\b")).unwrap();
    // "{n} layers" says "1 layers": write "{n} layer(s)" through util::text::pl.
    let plural = regex::Regex::new(
        r"\{[^{}]*\}( [a-z][a-z-]*)? (projects|backlinks|links|objects|layers|clips|rooms|steps|items|files|frames|bones|keys|cards|nodes|points|faces|changes|commits)\b",
    )
    .unwrap();
    // Identifiers, paths and code inside a string are not words to a reader.
    let code_like = |c: Option<char>| c.is_some_and(|c| "_.-/#([:=".contains(c));
    let mut off = Vec::new();
    for (n, line, text) in labels(code) {
        if NAMES.iter().any(|name| text.contains(name)) {
            continue;
        }
        for m in word.find_iter(text) {
            if !code_like(text[..m.start()].chars().next_back()) && !code_like(text[m.end()..].chars().next().filter(|c| *c != '.')) {
                let right = WORDS.iter().find(|w| w.0.eq_ignore_ascii_case(m.as_str())).map_or("", |w| w.1);
                off.push((n, format!("{:?}: write {right:?}", m.as_str())));
            }
        }
        if line.contains("format!(") && !line.contains("println!") && plural.is_match(text) {
            off.push((n, format!("{text:?}: write \"(s)\" and pass it through util::text::pl")));
        }
    }
    off
}

/// Forge says one name per thing, in Kiln's words rather than the engine's (UI plan 4.14).
const FORGE_WORDS: &[(&str, &str)] = &[
    ("Instantiate child scene", "Place a scene"),
    ("Copy Node Path", "Copy path"),
    ("Create new node", "Add a node"),
    ("Make local", "Unlink from the original"),
    ("Save branch", "Save as its own scene"),
    ("Save everything", "Save all"),
    ("C#-like", "C#-style"),
    ("Version control", "Changes"),
    ("Audio mixer", "Audio"),
    ("Library drawer", "Assets drawer"),
    ("Stage settings", "Scene view settings"),
    ("the Stage", "the scene view"),
    ("Known Godot", "Known engine"),
];

/// Where Forge may name Godot: importing, project versions, export and licences, navigation styles.
const GODOT_HELPS: &[&str] = &[
    "Import from Godot",
    "Godot game",
    "Godot 4",
    "newer Godot",
    "made with Godot",
    "Kiln runs Godot",
    "Godot's export template",
    "Godot .po",
    "Godot or Blender",
    "\"Godot\"",
    "Godot Engine v",
    "Godot moved its default pictures",
    "Application Support/Godot",
];

/// What Forge's labels say that they should not: (line, what).
fn wrong_forge_words(code: &str) -> Vec<(usize, String)> {
    let mut off = Vec::new();
    for (n, line, text) in labels(code) {
        for (wrong, right) in FORGE_WORDS {
            if text.contains(wrong) {
                off.push((n, format!("{wrong:?}: write {right:?}")));
            }
        }
        // A bare "Godot" is a folder or a mouse style, not a sentence.
        if text.contains("Godot") && text != "Godot" && !GODOT_HELPS.iter().any(|h| line.contains(h)) {
            off.push((n, format!("{text:?}: say \"the engine\"; Godot is named only for import, versions, export and licences")));
        }
    }
    off
}

#[test]
fn forge_uses_kilns_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![];
    crate::ui::theme::type_scale_tests::walk(&root.join("src/modules/forge"), &mut files);
    let mut off = Vec::new();
    for f in files {
        let name = f.strip_prefix(root).unwrap_or(&f).display().to_string().replace('\\', "/");
        for (line, what) in wrong_forge_words(&std::fs::read_to_string(&f).unwrap()) {
            off.push(format!("{name}:{line}: {what}"));
        }
    }
    assert!(off.is_empty(), "{} Forge labels break the word list:\n{}", off.len(), off.join("\n"));
}

#[test]
fn labels_use_kilns_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    crate::ui::theme::type_scale_tests::walk(&root.join("src"), &mut files);
    let mut off = Vec::new();
    for f in files {
        let name = f.strip_prefix(root).unwrap_or(&f).display().to_string().replace('\\', "/");
        // main.rs only prints to the console.
        if name == "src/main.rs" || NOT_OURS.iter().any(|p| name.contains(p)) {
            continue;
        }
        for (line, what) in wrong_words(&std::fs::read_to_string(&f).unwrap()) {
            off.push(format!("{name}:{line}: {what}"));
        }
    }
    assert!(off.is_empty(), "{} labels break the word list:\n{}", off.len(), off.join("\n"));
}

#[test]
fn the_word_list_sees_labels() {
    assert_eq!(wrong_words("ui.label(\"Pick a color\");").len(), 1);
    assert_eq!(wrong_words("format!(\"{n} layers\")").len(), 1);
    assert!(wrong_words("crate::pl(format!(\"{n} layer(s)\"))").is_empty());
    assert!(wrong_words("let k = v[\"color\"].as_str(); // Color").is_empty());
    assert!(wrong_words("cp(\"color\", \"Game Boy Color\")").is_empty());
}

#[test]
fn the_forge_list_sees_labels() {
    assert_eq!(wrong_forge_words("ui.button(\"Make local\");").len(), 1);
    assert_eq!(wrong_forge_words("notify(\"Checking with Godot\");").len(), 1);
    assert!(wrong_forge_words("theme::btn(ui, \"Import from Godot\")").is_empty());
}
