use std::path::{Path, PathBuf};

// Hand-drawn controls not yet named (`kit::hand_drawn` / `kit::name`), by file, as of 2026-12-21 (193 at the start). A file may only go
// down: name its controls, then lower or remove its line here.
const UNNAMED_ALLOWED: &[(&str, usize)] = &[
    ("src/modules/board/tabs/board/roadmap.rs", 1),
    ("src/modules/code/tabs/code/files.rs", 1),
    ("src/modules/forge/tabs/forge/core/welcome.rs", 1),
    ("src/modules/jams/tabs/jams.rs", 1),
    ("src/modules/paint/tabs/paint/colour_panel.rs", 1),
    ("src/modules/playtest/tabs/playtest.rs", 1),
    ("src/modules/rig/tabs/rig2d/assets.rs", 1),
];

fn files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    crate::ui::theme::type_scale_tests::walk(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut out);
    out.retain(|f| !f.ends_with("ui/theme/kit.rs") && !f.starts_with(kit_dir()));
    out
}

/// The kit's own parts: rows, fields, sections.
fn kit_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui/theme/kit")
}

fn rel(f: &Path) -> String {
    f.strip_prefix(env!("CARGO_MANIFEST_DIR")).unwrap_or(f).display().to_string().replace('\\', "/")
}

/// Raw egui controls in `code`: (line, what).
pub(super) fn raw_controls(code: &str) -> Vec<(usize, String)> {
    let types = regex::Regex::new(
        r"egui::(Button|Checkbox|RadioButton|Slider|DragValue|ComboBox|Hyperlink|Link)::|egui::TextEdit::(singleline|multiline)|menu::MenuButton::",
    )
    .unwrap();
    let calls = regex::Regex::new(
        r"\b(ui|ui\d+|\w+_ui|ui_\w+|child|row|cols?\[\d+\])\s*\.\s*(checkbox|radio|radio_value|selectable_label|selectable_value|toggle_value|small_button|button|text_edit_singleline|text_edit_multiline|menu_button|hyperlink|hyperlink_to|link|color_edit_button_\w+)\(",
    )
    .unwrap();
    let mut off = Vec::new();
    for (i, line) in code.lines().enumerate() {
        let code = line.split("//").next().unwrap_or("");
        for m in types.find_iter(code).chain(calls.find_iter(code)) {
            off.push((i + 1, m.as_str().to_string()));
        }
    }
    off
}

/// Lines with a hand-drawn click area (`Sense::click()`) that no `widget_info` or kit call names nearby.
pub(super) fn unnamed_hand_drawn(code: &str) -> Vec<usize> {
    let lines: Vec<&str> = code.lines().collect();
    (0..lines.len())
        .filter(|&i| {
            let code = lines[i].split("//").next().unwrap_or("");
            code.contains("Sense::click()")
                // A clickable label is named by its own text.
                && !lines[i.saturating_sub(2)..=i].iter().any(|l| l.contains("Label::new") || l.contains("kit::Button"))
                && !lines[i.saturating_sub(3)..(i + 9).min(lines.len())]
                    .iter()
                    .any(|l| l.contains("widget_info") || l.contains("kit::hand_drawn") || l.contains("kit::name("))
        })
        .map(|i| i + 1)
        .collect()
}

#[test]
fn every_control_comes_from_the_kit() {
    let mut off = Vec::new();
    for f in files() {
        for (line, what) in raw_controls(&std::fs::read_to_string(&f).unwrap()) {
            off.push(format!("{}:{line}: {what}", rel(&f)));
        }
    }
    assert!(off.is_empty(), "{} raw egui controls, use theme::kit (CLAUDE.md, Kiln's controls):\n{}", off.len(), off.join("\n"));
}

#[test]
fn hand_drawn_controls_are_named() {
    let mut wrong = Vec::new();
    for f in files() {
        let found = unnamed_hand_drawn(&std::fs::read_to_string(&f).unwrap());
        let name = rel(&f);
        let allowed = UNNAMED_ALLOWED.iter().find(|a| a.0 == name).map_or(0, |a| a.1);
        if found.len() > allowed {
            wrong.push(format!("{name}: {} unnamed (allowed {allowed}), lines {found:?}: use kit::hand_drawn or kit::name", found.len()));
        } else if found.len() < allowed {
            wrong.push(format!("{name}: now {} unnamed, lower its UNNAMED_ALLOWED line from {allowed}", found.len()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The lines of `.image(` calls tinted with the text colour: right for letters drawn as masks, wrong for a picture,
/// whose colours it shifts.
fn text_tinted_pictures(src: &str) -> Vec<usize> {
    src.match_indices("image(")
        .filter(|(at, call)| {
            let mut depth = 1;
            let args = src[at + call.len()..].split_inclusive(['(', ')']).take_while(|part| {
                let open = depth > 0;
                depth += if part.ends_with('(') { 1 } else { -1 };
                open
            });
            args.collect::<String>().contains("theme::TEXT")
        })
        .map(|(at, _)| src[..at].lines().count())
        .collect()
}

#[test]
fn pictures_keep_their_own_colours() {
    let letters = "modules/fonts/";
    let wrong: Vec<String> = files()
        .iter()
        .filter(|f| !rel(f).contains(letters))
        .flat_map(|f| text_tinted_pictures(&std::fs::read_to_string(f).unwrap()).into_iter().map(|line| format!("{}:{line}", rel(f))))
        .collect();
    assert!(wrong.is_empty(), "draw pictures with theme::NO_TINT:\n{}", wrong.join("\n"));
}

#[test]
fn the_guards_see_raw_controls() {
    assert_eq!(raw_controls("if ui.checkbox(&mut on, \"Snap\").changed() {}").len(), 1);
    assert_eq!(raw_controls("ui.add(egui::Slider::new(&mut v, 0.0..=1.0));").len(), 1);
    assert_eq!(raw_controls("let t = egui::TextEdit::singleline(&mut s);").len(), 1);
    assert!(raw_controls("crate::theme::kit::checkbox(ui, &mut on, \"Snap\");").is_empty());
    assert!(raw_controls("self.doc.link(a, b);").is_empty());
    assert_eq!(text_tinted_pictures("\np.image(id, at(0.0, 1.0), theme::TEXT);\n"), vec![2]);
    assert!(text_tinted_pictures("p.image(id, at, theme::NO_TINT); p.text(at, theme::TEXT);").is_empty());
    assert_eq!(unnamed_hand_drawn("let (r, resp) = ui.allocate_exact_size(s, egui::Sense::click());\nlet x = 1;"), vec![1]);
    assert!(unnamed_hand_drawn("let (r, resp) = ui.allocate_exact_size(s, egui::Sense::click());\nresp.widget_info(|| info);").is_empty());
}
