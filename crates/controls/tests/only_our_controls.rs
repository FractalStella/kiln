//! Controls come from this folder, never from egui, in every folder of Kiln: so what they do changes in one place.
use std::path::{Path, PathBuf};

/// egui's own controls. A file may name them only when they come from `kiln_controls`.
const NAMES: &[&str] = &[
    "Button",
    "Checkbox",
    "RadioButton",
    "Slider",
    "DragValue",
    "ComboBox",
    "Hyperlink",
    "Link",
    "TextEdit",
    "Window",
    "Modal",
    "CollapsingHeader",
];

/// The ways egui draws one from any `ui`, whatever it is called.
const CALLS: &[&str] = &[
    ".button(",
    ".small_button(",
    ".checkbox(",
    ".radio(",
    ".radio_value(",
    ".selectable_label(",
    ".selectable_value(",
    ".toggle_value(",
    ".text_edit_singleline(",
    ".text_edit_multiline(",
    ".menu_button(",
    ".hyperlink(",
    ".hyperlink_to(",
    ".color_edit_button_",
    ".collapsing(",
    ".on_hover_text(",
    ".on_disabled_hover_text(",
    "ui.link(",
];

/// The ways to make a place to click by hand.
const BY_HAND: &[&str] = &["allocate_exact_size(", "allocate_response(", ".interact("];

/// What is wrong in a file, with its line.
fn faults(code: &str) -> Vec<(usize, String)> {
    // Without the comments; the lines stay the same.
    let code: String = code.lines().map(|line| line.split("//").next().unwrap_or("").to_owned() + "\n").collect();
    let mut found = Vec::new();
    let mut fault = |at: usize, what: String| found.push((code[..at].matches('\n').count() + 1, what));
    let named = |list: &str| NAMES.iter().find(|name| list.split(|c: char| !c.is_alphanumeric()).any(|word| word == **name));
    for (at, _) in code.match_indices("egui::") {
        let rest = &code[at + "egui::".len()..];
        let imports =
            code[..at].rsplit(';').next().is_some_and(|before| before.trim_start().trim_start_matches("pub ").starts_with("use "));
        let what = if imports { rest.split(';').next() } else { rest.split(|c: char| !c.is_alphanumeric()).next() }.unwrap_or("");
        if let Some(name) = named(what) {
            fault(at, format!("egui's {name}"));
        } else if imports && what.trim() == "*" && NAMES.iter().any(|name| code.contains(&format!("{name}::"))) {
            fault(at, "everything of egui, and one of its controls".into());
        }
    }
    for call in CALLS {
        code.match_indices(call).for_each(|(at, _)| fault(at, call.to_string()));
    }
    // A place to click that is made by hand says its name through `by_hand`.
    for call in BY_HAND {
        for (at, _) in code.match_indices(call) {
            if code[at..].split(';').next().unwrap_or("").contains("click") {
                fault(at, "a control without a name: use `by_hand::area`".into());
            }
        }
    }
    found
}

fn files(folder: &Path, out: &mut Vec<PathBuf>) {
    for path in std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()) {
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn every_control_is_one_of_ours() {
    let mut all = Vec::new();
    for folder in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap().map(|entry| entry.unwrap().path()) {
        if !folder.ends_with("controls") && folder.join("src").is_dir() {
            files(&folder.join("src"), &mut all);
        }
    }
    assert!(all.len() > 50, "the search finds the files: {}", all.len());
    let wrong = |file: &PathBuf| {
        let found = faults(&std::fs::read_to_string(file).unwrap());
        found.into_iter().map(|(line, what)| format!("{}:{line}: {what}", file.display())).collect::<Vec<_>>()
    };
    let wrong: Vec<String> = all.iter().flat_map(wrong).collect();
    assert!(wrong.is_empty(), "take the control from kiln_controls:\n{}", wrong.join("\n"));
}

#[test]
fn the_search_finds_them() {
    for (code, count) in [
        ("if ui.checkbox(&mut on, \"Snap\").changed() {}", 1),
        ("ui.add(egui::Slider::new(&mut v, 0.0..=1.0));", 1),
        ("use egui::{\n    Align,\n    Button,\n};", 1),
        ("let (r, resp) = ui.allocate_exact_size(size, Sense::click());", 1),
        ("child.button(\"Save\"); cols[0].checkbox(&mut on, \"Snap\");", 2),
        ("use eframe::egui::{self, Button};", 1),
        ("use egui::*;\nui.add(Button::new(\"Save\"));", 1),
        ("ui.interact(\n    rect,\n    id,\n    Sense::click(),\n);", 1),
        ("let look = egui::Color32::RED;\nlet window = Window::new(\"A\");", 0),
        ("use kiln_controls::{Button, Slider};\nuse egui::Ui;", 0),
        ("Button::new(\"Save\").show(ui); // not ui.button(", 0),
        ("let area = by_hand::area(ui, size, Sense::click(), \"Key\");", 0),
        ("self.graph.link(a, b);", 0),
    ] {
        assert_eq!(faults(code).len(), count, "{code}");
    }
}
