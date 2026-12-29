//! Every colour Kiln draws is a role from `crates/look/src/colours.rs` (`docs/design.md`, Colours).
//! A written colour is allowed only with a `// not a role: <reason>` marker: at the end of its line,
//! or on the line above a `const` or `static` item (the item runs to the next line ending in `;`).

mod common;

use common::sources;

// Constructors that take colour numbers; a number literal as first argument is a written colour.
const MAKERS: [&str; 8] = [
    "Color32::from_rgb(",
    "Color32::from_rgba_unmultiplied(",
    "Color32::from_rgba_premultiplied(",
    "Color32::from_gray(",
    "Rgba::from_rgb(",
    "Rgba::from_rgba_unmultiplied(",
    "Rgba::from_rgba_premultiplied(",
    "Hsva::new(",
];
// Always a written colour, whatever the argument: black or white with transparency.
const ALWAYS: [&str; 2] = ["Color32::from_black_alpha(", "Color32::from_white_alpha("];
// egui's named colours; TRANSPARENT stays allowed (it means no colour).
const NAMED: [&str; 16] = [
    "WHITE",
    "BLACK",
    "GRAY",
    "LIGHT_GRAY",
    "DARK_GRAY",
    "RED",
    "GREEN",
    "BLUE",
    "YELLOW",
    "GOLD",
    "BROWN",
    "KHAKI",
    "ORANGE",
    "LIGHT_RED",
    "LIGHT_GREEN",
    "LIGHT_BLUE",
];

/// `code` is the line plus the next one, so a call that rustfmt broke after its `(` is still seen.
fn written_colour(code: &str) -> Option<String> {
    let first_line = code.lines().next().unwrap_or("");
    for maker in ALWAYS {
        if first_line.contains(maker) {
            return Some(maker.to_string());
        }
    }
    // A hex string literal; a hex read from data (from_hex(&text)) is not a written colour.
    for (at, _) in first_line.match_indices("Color32::from_hex(") {
        if code[at + "Color32::from_hex(".len()..].trim_start().starts_with('"') {
            return Some("Color32::from_hex(".to_string());
        }
    }
    for maker in MAKERS {
        for (at, _) in first_line.match_indices(maker) {
            // Computed colours (pixels, conversions) are data; only number literals are written colours.
            if code[at + maker.len()..].trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                return Some(maker.to_string());
            }
        }
    }
    for (at, _) in first_line.match_indices("Color32::") {
        let name: String = first_line[at + "Color32::".len()..].chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect();
        if NAMED.contains(&name.as_str()) {
            return Some(format!("Color32::{name}"));
        }
    }
    None
}

/// The lines with a written colour, and what is written there.
fn off_palette(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut off = Vec::new();
    let mut in_marked_item = false;
    for (number, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("// not a role:") {
            let next = lines.get(number + 1).map_or("", |l| l.trim_start());
            let item = next.trim_start_matches("pub ").trim_start_matches("pub(crate) ").trim_start_matches("pub(super) ");
            if item.starts_with("const ") || item.starts_with("static ") {
                in_marked_item = true;
            } else {
                off.push((number + 1, "a marker above something that is not a const or static".to_string()));
            }
            continue;
        }
        if in_marked_item {
            in_marked_item = !trimmed.ends_with(';');
            continue;
        }
        if line.contains("// not a role:") || trimmed.starts_with("//") {
            continue;
        }
        let code = match lines.get(number + 1) {
            Some(next) => format!("{line}\n{next}"),
            None => line.to_string(),
        };
        if let Some(found) = written_colour(&code) {
            off.push((number + 1, found));
        }
    }
    off
}

#[test]
fn every_colour_is_a_role() {
    let mut off = Vec::new();
    for (file, text) in sources().iter().filter(|(file, _)| !file.ends_with("look/src/colours.rs")) {
        off.extend(off_palette(text).into_iter().map(|(line, found)| format!("{}:{line}: {found}", file.display())));
    }
    assert!(
        off.is_empty(),
        "written colours, use a role of kiln_look::colours:
{}",
        off.join(
            "
"
        )
    );
}

/// Text sizes written as a number. Only a big preview of artwork (above 30) writes one.
fn written_sizes(text: &str) -> Vec<String> {
    let mut off = Vec::new();
    for opener in [".size(", "FontId::new(", "FontId::proportional(", "FontId::monospace("] {
        for (at, _) in text.match_indices(opener) {
            let rest = text[at + opener.len()..].trim_start();
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            let ends = rest[digits.len()..].trim_start().starts_with([',', ')']);
            if ends && digits.parse::<f32>().is_ok_and(|size| size <= 30.0) {
                off.push(format!("{opener}{digits}"));
            }
        }
    }
    off
}

#[test]
fn every_text_size_is_a_role() {
    let mut off = Vec::new();
    for (file, text) in sources() {
        off.extend(written_sizes(&text).into_iter().map(|found| format!("{}: {found}", file.display())));
    }
    assert!(
        off.is_empty(),
        "written text sizes, use kiln_look::sizes::text:
{}",
        off.join(
            "
"
        )
    );
    assert_eq!(written_sizes("FontId::proportional(12.0); text.size( 11.0 ); a.size(b); FontId::new(48.0, f)").len(), 2);
}

#[test]
fn the_guard_sees_written_colours() {
    for code in [
        "let c = Color32::from_rgb(1, 2, 3);",
        "let c = Color32::WHITE;",
        "let c = Color32::from_black_alpha(if hot { 9 } else { 3 });",
        "let c = Color32::from_hex(\"#ff0000\");",
        "let c = egui::Rgba::from_rgb(0.5, 0.2, 0.1);",
        "let c = egui::ecolor::Hsva::new(0.3, 0.5, 0.9, 1.0);",
    ] {
        assert_eq!(off_palette(code).len(), 1, "{code}");
    }
    // A call broken over two lines by rustfmt.
    assert_eq!(off_palette("let c = Color32::from_rgba_unmultiplied(\n    255, 1, 2, 3,\n);").len(), 1);
}

#[test]
fn the_guard_lets_computed_colours_and_markers_through() {
    assert!(off_palette("let c = Color32::TRANSPARENT;").is_empty());
    assert!(off_palette("let c = Color32::from_rgb(px[0], px[1], px[2]);").is_empty());
    assert!(off_palette("let c = Color32::from_rgb(1, 2, 3); // not a role: picture").is_empty());
    let marked = "// not a role: picture\nconst A: [Color32; 2] = [\n    Color32::from_rgb(1, 2, 3),\n    Color32::BLACK,\n];\nlet b = Color32::BLACK;";
    assert_eq!(off_palette(marked), vec![(6, "Color32::BLACK".to_string())]);
    // A marker covers only a const or static, never a function that happens to follow it.
    let stray = "// not a role: picture\nfn f() -> Color32 {\n    Color32::BLACK\n}";
    assert_eq!(off_palette(stray).len(), 2);
}
