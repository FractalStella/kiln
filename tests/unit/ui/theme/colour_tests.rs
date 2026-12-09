//! Every colour Kiln draws is a role from src/ui/theme/colours.rs (docs/design.md, Colours).
//! A written colour is allowed only after a `// not a role: <reason>` marker: on the same line,
//! or on the line above an item (the item runs to the next line ending in `;`).

const MAKERS: [&str; 6] =
    ["from_rgb(", "from_rgba_unmultiplied(", "from_rgba_premultiplied(", "from_gray(", "from_black_alpha(", "from_white_alpha("];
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

fn written_colour(line: &str) -> Option<String> {
    for (at, _) in line.match_indices("Color32::") {
        let rest = &line[at + "Color32::".len()..];
        if let Some(maker) = MAKERS.iter().find(|m| rest.starts_with(**m)) {
            // Computed colours (pixels, conversions) are data; only number literals are written colours.
            if rest[maker.len()..].trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                return Some(format!("Color32::{maker}"));
            }
        }
        let name: String = rest.chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect();
        if NAMED.contains(&name.as_str()) {
            return Some(format!("Color32::{name}"));
        }
    }
    None
}

fn off_palette(text: &str) -> Vec<(usize, String)> {
    let mut off = Vec::new();
    let mut in_marked_item = false;
    for (number, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("// not a role:") {
            in_marked_item = true;
            continue;
        }
        if in_marked_item {
            in_marked_item = !line.trim_end().ends_with(';');
            continue;
        }
        if line.contains("// not a role:") {
            continue;
        }
        if let Some(found) = written_colour(line) {
            off.push((number + 1, found));
        }
    }
    off
}

#[test]
fn every_colour_is_a_role() {
    let mut files = Vec::new();
    super::type_scale_tests::walk(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut files);
    assert!(files.len() > 100);
    let mut off = Vec::new();
    for file in files.iter().filter(|f| !f.ends_with("ui/theme/colours.rs")) {
        for (line, found) in off_palette(&std::fs::read_to_string(file).unwrap()) {
            off.push(format!("{}:{line}: {found}", file.display()));
        }
    }
    assert!(off.is_empty(), "{} written colours, use a role from theme (docs/design.md, Colours):\n{}", off.len(), off.join("\n"));
}

#[test]
fn the_guard_sees_written_colours_and_respects_markers() {
    assert_eq!(off_palette("let c = Color32::from_rgb(1, 2, 3);").len(), 1);
    assert_eq!(off_palette("let c = Color32::WHITE;").len(), 1);
    assert!(off_palette("let c = Color32::TRANSPARENT;").is_empty());
    assert!(off_palette("let c = Color32::from_rgb(px[0], px[1], px[2]);").is_empty());
    assert!(off_palette("let c = Color32::from_rgb(1, 2, 3); // not a role: picture").is_empty());
    let marked = "// not a role: picture\nconst A: [Color32; 2] = [\n    Color32::from_rgb(1, 2, 3),\n    Color32::BLACK,\n];\nlet b = Color32::BLACK;";
    assert_eq!(off_palette(marked), vec![(6, "Color32::BLACK".to_string())]);
}
