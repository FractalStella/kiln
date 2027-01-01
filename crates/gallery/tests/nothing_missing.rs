//! The gallery has every control, panel, bar, work area, and part of the code editor and of the window: one that was added to
//! `kiln_controls`, `kiln_panels`, `kiln_work`, `kiln_code`, `kiln_commands` or `kiln_saving` and not to the gallery fails here.
use std::fs;
use std::path::{Path, PathBuf};

/// What is not on the page, and why.
const NOT_SHOWN: &[(&str, &[&str])] = &[
    ("asks about the keyboard or moves it", &["keyboard::pressed", "keyboard::is_taken", "keyboard::select_from"]),
    ("asks about the keys of an action", &["hear::is_held", "buttons::give", "keys::is_recording", "keys::record"]),
    ("answers in place of the system, for tests", &["choose::answer_with"]),
    ("the search opened by typing", &["Search::with"]),
    ("what the code editor says about itself, on the page too", &["keyboard::types_in"]),
    (
        "a rule that other controls are made with",
        &["field::with_text_selection", "scroll::bars_beside", "tip::card", "window::still", "dialog::dim", "steady::draw_again"],
    ),
    ("an id, which nobody sees", &["Dialog::id", "Field::id", "Fold::id", "Menu::id", "Window::id"]),
    ("a door to egui's own", &["Field::with", "Window::order", "Window::frame"]),
    ("what the Tab key does by itself, on the page too", &["tab_key::are_hidden", "tab_key::hide"]),
    ("only a size", &["place::area", "window::fit_width", "Dialog::height", "Dialog::room", "Number::size", "Row::height", "Window::room"]),
    ("only a size", &["Window::fixed_size", "Window::min_width", "Window::min_height", "Window::max_width", "Window::max_height"]),
    ("only a size", &["Window::default_width", "Window::default_height"]),
    (
        "only a place",
        &["Dialog::at", "Window::anchor", "Window::pivot", "Window::constrain_to", "Window::default_pos", "Window::current_pos"],
    ),
    ("what the zoom buttons use", &["Canvas::zoom", "Canvas::zoom_to"]),
    (
        "what a module asks or tells a work area, in its own code",
        &[
            "Canvas::view_in",
            "BoardView::go_into",
            "BoardView::full_screen",
            "BoardView::show_full_screen",
            "BoardView::focus",
            "BoardView::focus_on",
            "BoardView::reveal",
            "BoardView::place_of",
            "picture::most",
        ],
    ),
    ("corrects what a pen sends, for the window", &["pointer::steady_hover"]),
    ("what a pen sends, for the window and for what draws with it", &["pen::absorb", "pen::events"]),
    ("how fast a drag is", &["Number::speed", "Vector::speed"]),
    ("the same as one that is there", &["Fold::icon_with", "Number::written"]),
    ("takes something away from a window", &["Window::collapsible", "Window::esc_closes", "Window::resizable", "Window::title_bar"]),
    (
        "what a module asks or tells its panels, in its own code",
        &["Panels::layout", "Panels::workspaces_changed", "Panels::in_sight", "Panels::place", "Panels::dragged", "Panels::keeps_tab"],
    ),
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

/// A public function of a control: how the test names it, and what the page holds when it uses it.
#[derive(Debug, PartialEq)]
struct Way {
    name: String,
    calls: Vec<String>,
}

/// The code without its comments; the lines stay the same.
fn without_comments(code: &str) -> String {
    code.lines().map(|line| line.split("//").next().unwrap_or("").to_owned() + "\n").collect()
}

/// The type an `impl` line is about.
fn type_of(line: &str) -> &str {
    let line = line.rsplit(" for ").next().unwrap_or(line);
    let line =
        if line.starts_with("impl<") { line.split_once("> ").map_or(line, |(_, rest)| rest) } else { line.trim_start_matches("impl ") };
    line.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("")
}

/// Every public function of a file: the type it belongs to ("" for none), its name, and its line up to the body.
fn functions(code: &str) -> Vec<(&str, &str, &str)> {
    let (mut of, mut at, mut found) = ("", 0, Vec::new());
    for line in code.split_inclusive('\n') {
        let from = at;
        at += line.len();
        if line.starts_with("impl") {
            of = type_of(line);
        } else if line.starts_with('}') {
            of = "";
        }
        if let Some(rest) = line.trim_start().strip_prefix("pub fn ") {
            let name = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
            found.push((of, name, code[from..].split('{').next().unwrap_or("")));
        }
    }
    found
}

/// All that a control can do: the functions that draw or that give something to show, and everything of a type with a
/// `show`, its options too.
fn ways(path: &Path, code: &str) -> Vec<Way> {
    let functions = functions(code);
    let shown: Vec<&str> = functions.iter().filter(|(of, name, _)| !of.is_empty() && name.starts_with("show")).map(|f| f.0).collect();
    let draws = |head: &str| head.contains("mut Ui") || head.contains("mut egui::Ui") || head.contains("ctx: &");
    let gives = |head: &str| head.split("->").nth(1).is_some_and(|out| shown.iter().any(|of| out.trim_start().starts_with(of)));
    let mut found = Vec::new();
    for (of, name, head) in &functions {
        if of.is_empty() && (draws(head) || gives(head)) {
            // `menu/find.rs` is called through `find` or through `menu`.
            // One that its crate gives out itself is called through the crate.
            let folder = path.parent().map(stem).filter(|folder| *folder != "src");
            let calls = [Some(stem(path)), folder].into_iter().flatten().map(|module| format!("{module}::{name}(")).collect();
            found.push(Way { name: format!("{}::{name}", stem(path)), calls });
        } else if shown.contains(of) {
            let call = if head.contains("self") { format!(".{name}(") } else { format!("{of}::{name}(") };
            found.push(Way { name: format!("{of}::{name}"), calls: vec![call] });
        }
    }
    found
}

/// Whether the page has this call; `Card::new(` is not in `FooCard::new(`.
fn has(page: &str, call: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    page.match_indices(call).any(|(at, _)| call.starts_with('.') || !page[..at].ends_with(word))
}

#[test]
fn the_ways_are_found() {
    let code = "pub fn link(ui: &mut Ui) {}\npub fn width(p: &Painter) {}\npub fn under(b: &Response) -> Tick<'_> {}\n\
                impl<'a> Tick<'a> {\n    pub fn new(on: bool) -> Self {}\n    pub fn bare(self) -> Self {}\n    pub fn show(\n        \
                self,\n        ui: &mut Ui,\n    ) {}\n}\nimpl Keys {\n    pub fn load() {}\n}\n";
    let found = ways(Path::new("list/row.rs"), code);
    let names: Vec<&str> = found.iter().map(|way| way.name.as_str()).collect();
    assert_eq!(names, ["row::link", "row::under", "Tick::new", "Tick::bare", "Tick::show"]);
    assert_eq!([&found[0].calls[..], &found[2].calls, &found[3].calls].concat(), ["row::link(", "list::link(", "Tick::new(", ".bare("]);
    let page = without_comments("// Tick::new(\nMyTick::new(); row.bare();");
    assert_eq!([has(&page, "Tick::new("), has(&page, ".bare(")], [false, true]);
}

/// The options are found by their name alone, so one that two controls have counts for both.
#[test]
fn the_gallery_has_every_control() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &PathBuf| without_comments(&fs::read_to_string(path).unwrap());
    let page: String = files(&here.join("src")).iter().map(read).collect();
    let mut all = Vec::new();
    for path in ["../controls/src", "../panels/src", "../work/src", "../code/src", "../commands/src", "../saving/src"]
        .iter()
        .flat_map(|folder| files(&here.join(folder)))
    {
        all.extend(ways(&path, &read(&path)));
    }
    assert!(all.len() > 150, "only {} found", all.len());
    let left_out = |way: &Way| NOT_SHOWN.iter().any(|(_, names)| names.contains(&way.name.as_str()));
    let missing: Vec<&str> =
        all.iter().filter(|way| !left_out(way) && !way.calls.iter().any(|call| has(&page, call))).map(|way| way.name.as_str()).collect();
    assert!(missing.is_empty(), "add these to crates/gallery/src, so they can be tried:\n{}", missing.join("\n"));
    let gone: Vec<&str> =
        NOT_SHOWN.iter().flat_map(|(_, names)| names.iter().copied()).filter(|name| !all.iter().any(|way| way.name == *name)).collect();
    assert!(gone.is_empty(), "these are gone, take them off NOT_SHOWN: {gone:?}");
}
