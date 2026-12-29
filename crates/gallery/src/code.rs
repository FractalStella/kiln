//! The page of the code editor: a few short files to type in, with pretended help, mistakes and suggestions.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use egui::{Id, Ui, vec2};
use kiln_base::diff::changes;
use kiln_code::colours::Theme;
use kiln_code::language;
use kiln_code::letters::{Place, word_at};
use kiln_code::marks::{Exact, Mistake, Name, Severity};
use kiln_code::suggest::{self, Is, Pick, Suggestion};
use kiln_code::text::{Edit, Text};
use kiln_code::tips::{Tip, TipKind};
use kiln_code::{Editor, Look, Marks, Seen};
use kiln_controls::choice::{self, Choice};
use kiln_controls::menu::{self, Item};
use kiln_controls::{Button, Number};
use kiln_look::Icon;
use kiln_look::colours::{GROUP_5, GROUP_6, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::kinds::Change;
use kiln_look::sizes::gap;
use kiln_work::history::{UndoKeys, undo_buttons};

/// The files, by name.
const FILES: [(&str, &str); 4] = [
    ("player.gd", include_str!("code/player.gd.txt")),
    ("Enemy.cs", include_str!("code/enemy.cs.txt")),
    ("levels.json", include_str!("code/levels.json.txt")),
    ("notes.md", include_str!("code/notes.md.txt")),
];

/// What the list suggests.
const WORDS: [(Is, &str, &str); 9] = [
    (Is::Function, "jump", "func jump(height: float) -> void"),
    (Is::Method, "move_and_slide", "Moves the body and slides along what it hits."),
    (Is::Property, "velocity", "var velocity: Vector2"),
    (Is::Variable, "speed", "var speed: float"),
    (Is::Signal, "died", "signal died"),
    (Is::Type, "Vector2", "Two numbers: a place or a direction."),
    (Is::Keyword, "return", ""),
    (Is::Keyword, "var", ""),
    (Is::Other, "mountains", ""),
];

/// One open file.
struct File {
    text: Text,
    editor: Editor,
    /// As it was at the last commit.
    first: String,
    exact: Exact,
}

pub struct CodePage {
    files: Vec<File>,
    open: usize,
    pub look: Look,
    read_only: bool,
    running: bool,
    notes: bool,
    suggesting: bool,
    chosen: usize,
}

impl Default for CodePage {
    fn default() -> Self {
        let file = |(name, words): &(&str, &str)| {
            let mut text = Text::new(words, language::of(Path::new(name)), Default::default());
            if *name == "player.gd" {
                let pins = text.pins_mut();
                (pins.breakpoints, pins.bookmarks) = (BTreeSet::from([9, 17]), BTreeSet::from([5]));
            }
            // One line differs from the last commit, and one is new.
            let first = words.replacen("speed := 220.0", "speed := 200.0", 1).replacen("signal died\n", "", 1);
            File { text, editor: Editor::default(), first, exact: Exact::default() }
        };
        CodePage {
            files: FILES.iter().map(file).collect(),
            open: 0,
            look: Look::default(),
            read_only: false,
            running: false,
            notes: false,
            suggesting: false,
            chosen: 0,
        }
    }
}

impl CodePage {
    /// The text of the file that is open.
    pub fn text(&mut self) -> &mut Text {
        &mut self.files[self.open].text
    }

    pub fn show(&mut self, ui: &mut Ui) {
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(gap::M as i8, 0)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let names = [0, 1, 2, 3].map(|n| Choice::new(n, FILES[n].0));
                choice::row(ui, &mut self.open, &names);
                let file = &mut self.files[self.open];
                let unkept = file.text.unkept().map(str::to_owned);
                if let Some(done) = undo_buttons(ui, file.text.past(), unkept.as_deref(), UndoKeys::default()) {
                    file.text.go_to(done);
                }
                choice::row(ui, &mut self.look.theme, &Theme::ALL.map(|theme| Choice::new(theme, theme.name())));
            });
            ui.horizontal_wrapped(|ui| {
                let look = &mut self.look;
                for (on, name) in [
                    (&mut look.line_numbers, "Line numbers"),
                    (&mut look.wrap, "Wrap"),
                    (&mut look.map, "Map"),
                    (&mut look.guides, "Guides"),
                    (&mut look.spaces, "Spaces"),
                    (&mut look.messages, "Messages"),
                    (&mut self.notes, "Notes"),
                    (&mut self.running, "Paused"),
                    (&mut self.read_only, "Read only"),
                ] {
                    Button::quiet(name).switches(on).show(ui);
                }
                Number::new(&mut look.size, "Size").range(8.0..=32.0).show(ui);
                if Button::quiet("Find").keys("Ctrl+F").show(ui).clicked() {
                    let file = &mut self.files[self.open];
                    file.editor.open_find(&file.text, false);
                }
                if Button::quiet("Go to line").keys("Ctrl+G").show(ui).clicked() {
                    self.files[self.open].editor.open_line();
                }
            });
        });
        ui.add_space(gap::S);
        self.editor(ui);
    }

    fn editor(&mut self, ui: &mut Ui) {
        let rows = self.suggestions();
        let file = &mut self.files[self.open];
        let id = Id::unique(("gallery_code", self.open));
        match suggest::keys(ui.ctx(), id, &mut self.chosen, rows.len()) {
            Some(Pick::Take(n)) => {
                take(&mut file.text, &rows[n]);
                self.suggesting = false;
            }
            Some(Pick::Close) => self.suggesting = false,
            None => {}
        }
        let changed = changed_lines(&file.first, &file.text);
        let (mistakes, names) = (mistakes(&file.text), names(&file.text));
        exact_colours(&mut file.exact, &file.text);
        let conditional = BTreeSet::from([17]);
        let note = |line: &usize| (*line, ("You, 3 days ago".to_owned(), TEXT_MUTED));
        let notes: BTreeMap<_, _> = [file.text.main().to.line].iter().filter(|_| self.notes).map(note).collect();
        let tips = [Tip::new(TipKind::Hint, "Ctrl+click opens a definition")];
        let marks = Marks {
            mistakes: &mistakes,
            changed: Some(&changed),
            running: self.running.then_some(12),
            conditional: Some(&conditional),
            notes: Some(&notes),
            exact: Some(&file.exact),
            names: &names,
            dictionary: None,
            tips: if file.text.language().is_code() { &tips } else { &[] },
        };
        file.editor.read_only = self.read_only;
        let Seen { response, edge, edge_line, definition, changed, caret, .. } =
            file.editor.show(ui, id, &mut file.text, &self.look, &marks);
        if let Some(at) = definition {
            go_to_name(&mut file.text, at);
        }
        menu::right_click(&response, |ui| {
            if Item::new("Comment").icon(Icon::Text).keys("Ctrl+/").show(ui).clicked() {
                file.text.toggle_comment();
            }
            if Item::new("Indent with tabs").show(ui).clicked() {
                file.text.convert_indent(true, self.look.habits.tab);
            }
            if Item::new("Indent with spaces").show(ui).clicked() {
                file.text.convert_indent(false, self.look.habits.tab);
            }
            if Item::new("Remove spaces at line ends").show(ui).clicked() {
                file.text.trim_lines();
            }
        });
        let line = ui.data_mut(|data| {
            let kept = data.get_temp_mut_or_default::<usize>(id.with("menu line"));
            if edge.secondary_clicked() {
                *kept = edge_line.unwrap_or_default();
            }
            *kept
        });
        menu::right_click(&edge, |ui| {
            if Item::new("Bookmark").show(ui).clicked() && !file.text.pins_mut().bookmarks.remove(&line) {
                file.text.pins_mut().bookmarks.insert(line);
            }
        });
        if changed {
            (self.suggesting, self.chosen) = (file.text.unkept() == Some("Typing"), 0);
        }
        if !response.has_focus() {
            return;
        }
        if let Some(n) = suggest::list(ui.ctx(), id.with("list"), caret.left_bottom() + vec2(0.0, gap::XS), &rows, self.chosen) {
            take(&mut file.text, &rows[n]);
            self.suggesting = false;
            file.editor.focus();
        }
        let at = file.text.main().to;
        let before: String = file.text.line(at.line).chars().take(at.column).collect();
        if before.rfind("jump(").is_some_and(|open| !before[open..].contains(')')) {
            suggest::call(ui.ctx(), id.with("call"), caret.left_top(), ("jump(", "height: float", ") -> void"));
        }
    }

    /// The words that begin with what stands before the caret.
    fn suggestions(&self) -> Vec<Suggestion> {
        let text = &self.files[self.open].text;
        let begun = begun(text);
        if !self.suggesting || begun.is_empty() || !text.language().is_code() {
            return vec![];
        }
        let fits = |(_, name, _): &&(Is, &str, &str)| name.starts_with(&begun) && *name != begun;
        let suggestion = |(is, name, detail): &(Is, &str, &str)| Suggestion { is: *is, name: (*name).into(), detail: (*detail).into() };
        WORDS.iter().filter(fits).map(suggestion).collect()
    }
}

/// The part of a name before the caret.
fn begun(text: &Text) -> String {
    let at = text.main().to;
    let from = word_at(text.line(at.line), at.column).map_or(at.column, |(from, _)| from);
    text.between(Place::new(at.line, from), at)
}

/// Writes the chosen word in place of what was begun.
fn take(text: &mut Text, one: &Suggestion) {
    let at = text.main().to;
    let name = if matches!(one.is, Is::Function | Is::Method) { format!("{}(", one.name) } else { one.name.clone() };
    let (word, _) = suggest::completed(&name, text.line(at.line).chars().nth(at.column));
    let long = begun(text).chars().count();
    let edit = |to: Place| Edit::new(Place::new(to.line, to.column.saturating_sub(long)), to, &*word);
    let edits = text.carets().iter().map(|caret| edit(caret.to)).collect();
    text.edit("Complete", edits);
    if word.ends_with(')') {
        text.go(kiln_code::moves::Move::Left, false);
    }
}

/// Goes to the line that declares the name at a place.
fn go_to_name(text: &mut Text, at: Place) {
    let Some((from, to)) = word_at(text.line(at.line), at.column) else { return };
    let name = text.between(Place::new(at.line, from), Place::new(at.line, to));
    if let Some(found) = names(text).into_iter().find(|one| one.name == name) {
        text.set_caret(kiln_code::text::Caret::at(Place::new(found.line, 0)));
    }
}

/// The lines that differ from the last commit.
fn changed_lines(first: &str, text: &Text) -> BTreeMap<usize, Change> {
    let (old, new): (Vec<&str>, Vec<&str>) = (first.split('\n').collect(), text.lines().iter().map(String::as_str).collect());
    let mut lines = BTreeMap::new();
    for change in changes(&old, &new) {
        if change.new.is_empty() {
            lines.insert(change.new.start, Change::Removed);
        }
        let kind = if change.old.is_empty() { Change::Added } else { Change::Changed };
        lines.extend(change.new.map(|line| (line, kind)));
    }
    lines
}

/// Pretended mistakes: on the word `heigth`, on `TODO`, and code after a `return` that does nothing.
fn mistakes(text: &Text) -> Vec<Mistake> {
    let mut found = vec![];
    for (line, words) in text.lines().iter().enumerate() {
        for (word, severity, message) in [
            ("heigth", Severity::Error, "There is no “heigth” here. Did you mean “height”?"),
            ("TODO", Severity::Warning, "Something is left to do"),
            ("var unused", Severity::Unused, "Nothing uses this"),
        ] {
            let Some(byte) = words.find(word) else { continue };
            let from = words[..byte].chars().count();
            let (from, to) = (Place::new(line, from), Place::new(line, from + word.chars().count()));
            found.push(Mistake { from, to, severity, message: message.into() });
        }
    }
    found
}

/// Functions and classes.
fn names(text: &Text) -> Vec<Name> {
    let mut names = vec![];
    for (line, words) in text.lines().iter().enumerate() {
        for (sign, colour) in [("func ", TEXT_SECONDARY), ("void ", TEXT_SECONDARY), ("class ", GROUP_6)] {
            if let Some((_, rest)) = words.split_once(sign) {
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                names.push(Name { line, name, colour });
                break;
            }
        }
    }
    names
}

/// The colour of `speed`, as a language server would know that it is a property.
fn exact_colours(exact: &mut Exact, text: &Text) {
    if exact.version == text.version() && !exact.lines.is_empty() {
        return;
    }
    exact.version = text.version();
    exact.lines.clear();
    for (line, words) in text.lines().iter().enumerate() {
        let column = |byte: usize| words[..byte].chars().count();
        let found: Vec<_> = words.match_indices("speed").map(|(byte, word)| (column(byte)..column(byte + word.len()), GROUP_5)).collect();
        if !found.is_empty() {
            exact.lines.insert(line, found);
        }
    }
}
