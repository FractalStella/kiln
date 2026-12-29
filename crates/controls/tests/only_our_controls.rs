//! Controls come from this folder, never from egui, in every folder of Kiln: so what they do changes in one place.
use std::path::{Path, PathBuf};

/// egui's own controls, as they are written in code.
const NOT_OURS: &[&str] = &[
    "egui::Button::",
    "egui::Checkbox::",
    "egui::RadioButton::",
    "egui::Slider::",
    "egui::DragValue::",
    "egui::ComboBox::",
    "egui::Hyperlink::",
    "egui::Link::",
    "egui::TextEdit::",
    "egui::Window::",
    "egui::Modal::",
    "egui::CollapsingHeader::",
    "ui.button(",
    "ui.small_button(",
    "ui.checkbox(",
    "ui.radio(",
    "ui.radio_value(",
    "ui.selectable_label(",
    "ui.selectable_value(",
    "ui.toggle_value(",
    "ui.text_edit_singleline(",
    "ui.text_edit_multiline(",
    "ui.menu_button(",
    "ui.hyperlink(",
    "ui.hyperlink_to(",
    "ui.link(",
    "ui.color_edit_button_",
    "ui.collapsing(",
    ".on_hover_text(",
    ".on_disabled_hover_text(",
];

/// The names of those controls, which are ours when they come from `kiln_controls`.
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

/// What is wrong in a file, with its line.
fn faults(code: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (i, line) in code.lines().enumerate() {
        let line = line.split("//").next().unwrap_or("");
        found.extend(NOT_OURS.iter().filter(|control| line.contains(**control)).map(|control| (i + 1, control.to_string())));
    }
    for (at, _) in code.match_indices("use egui::") {
        let list = code[at..].split(';').next().unwrap_or("");
        for word in list.split(|c: char| !c.is_alphanumeric()).filter(|word| NAMES.contains(word)) {
            found.push((code[..at].lines().count() + 1, format!("use egui::{word}")));
        }
    }
    // A place to click that is made by hand says its name through `by_hand`.
    for (i, line) in code.lines().enumerate() {
        let by_hand = ["allocate_exact_size(", "allocate_response(", ".interact("].iter().any(|made| line.contains(made));
        if by_hand && line.contains("click") && !line.contains("by_hand") {
            found.push((i + 1, "a control without a name: use `by_hand::area`".into()));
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
        ("use kiln_controls::{Button, Slider};\nuse egui::Ui;", 0),
        ("Button::new(\"Save\").show(ui); // not ui.button(", 0),
        ("let area = by_hand::area(ui, size, Sense::click(), \"Key\");", 0),
        ("self.graph.link(a, b);", 0),
    ] {
        assert_eq!(faults(code).len(), count, "{code}");
    }
}
