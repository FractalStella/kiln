//! The gallery has every control: one that was added to `kiln_controls` and not to the gallery fails here.
use std::fs;
use std::path::{Path, PathBuf};

/// What a control is made with, and why it is not a control itself.
const NOT_CONTROLS: &[(&str, &str)] = &[
    ("field::with_text_selection", "a colour around other controls"),
    ("keyboard::pressed", "asks about a key"),
    ("keyboard::is_taken", "asks about the keyboard"),
    ("keyboard::select_from", "moves the keyboard"),
    ("menu::area", "the room for menus"),
    ("scroll::bars_beside", "a setting for a list"),
    ("tip::card", "the inside of every tooltip"),
    ("window::fit_width", "a width"),
    ("window::still", "the size rule that dialogs and windows use"),
];

/// Every Rust file in a folder and the folders in it.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        } else if path.extension().is_some_and(|end| end == "rs") {
            found.push(path);
        }
    }
    found.sort();
    found
}

fn stem(path: &Path) -> &str {
    path.file_stem().and_then(|name| name.to_str()).unwrap_or_default()
}

/// The ways to make a control in a file, each with the names a page may call it by: the public functions that draw, and
/// the public functions that make a type with a public `show`.
fn makers(path: &Path, code: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    let mut of: Option<&str> = None;
    let types_shown = shown_types(code);
    for (at, line) in code
        .match_indices('\n')
        .map(|(at, _)| at + 1)
        .chain([0])
        .map(|at| (at, code[at..].lines().next().unwrap_or("")))
        .collect::<std::collections::BTreeMap<_, _>>()
    {
        if line.starts_with("impl") {
            of = type_of(line);
        } else if line.starts_with('}') {
            of = None;
        }
        let Some(rest) = line.trim_start().strip_prefix("pub fn ") else { continue };
        let name = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
        let head = code[at..].split('{').next().unwrap_or("");
        match of {
            Some(of) if types_shown.contains(&of) && !head.contains("self") => found.push(vec![format!("{of}::{name}")]),
            None if head.contains("&mut Ui") || head.contains("ctx: &Context") => {
                let folder = path.parent().map(stem).unwrap_or_default();
                found.push([stem(path), folder].map(|module| format!("{module}::{name}")).into());
            }
            _ => {}
        }
    }
    found
}

/// The type an `impl` line is about.
fn type_of(line: &str) -> Option<&str> {
    let line = line.split(" for ").last()?;
    let line = if line.starts_with("impl<") { line.split_once("> ")?.1 } else { line.trim_start_matches("impl ") };
    line.split(|c: char| !c.is_alphanumeric()).next()
}

/// The types with a public `show`.
fn shown_types(code: &str) -> Vec<&str> {
    let mut of = None;
    let mut found = Vec::new();
    for line in code.lines() {
        if line.starts_with("impl") {
            of = type_of(line);
        }
        if line.trim_start().starts_with("pub fn show") && line.contains("self") {
            found.extend(of);
        }
    }
    found
}

#[test]
fn makers_are_found() {
    let code = "pub fn link(ui: &mut Ui) {}\npub fn width(p: &Painter) {}\nimpl<'a> Tick<'a> {\n    pub fn new(on: bool) -> Self {}\n    \
                pub fn bare(self) -> Self {}\n    pub fn show(self, ui: &mut Ui) {}\n}\nimpl Keys {\n    pub fn load() {}\n}\n";
    assert_eq!(makers(Path::new("list/row.rs"), code), [vec!["row::link", "list::link"], vec!["Tick::new"]]);
}

#[test]
fn the_gallery_has_every_control() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let gallery: String = files(&here.join("src")).iter().map(|path| fs::read_to_string(path).unwrap()).collect();
    let has = |name: &String| gallery.contains(&format!("{name}("));
    let mut missing = Vec::new();
    let mut count = 0;
    for path in files(&here.join("../controls/src")) {
        for names in makers(&path, &fs::read_to_string(&path).unwrap()) {
            count += 1;
            let left_out = NOT_CONTROLS.iter().any(|(name, _)| names.iter().any(|n| n == name));
            let shown = names.iter().any(has);
            assert!(!(left_out && shown), "{} is in the gallery now: take it off NOT_CONTROLS", names[0]);
            if !left_out && !shown {
                missing.push(names[0].clone());
            }
        }
    }
    assert!(count > 50, "only {count} controls found");
    assert!(missing.is_empty(), "add these controls to crates/gallery/src, so they can be tried:\n{}", missing.join("\n"));
}
