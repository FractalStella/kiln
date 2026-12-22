//! What the menus and keys do to a script: find its uses, rewrite it, stop in it, mark lines.

use super::super::{Bottom, Code, Row};
use crate::ember::project::{self, Found};
use crate::ember::{self, Style};
use crate::lang::debug::Breakpoint;
use crate::modules::scripting::{NodeDrop, node_drop_text};
use crate::modules::{Level, notify};
use crate::ui::code::refactor::{calls, defines, extract_function};
use crate::ui::code::text::{convert_indent, ide_word, line_col, line_range, splice, trim_lines};
use eframe::egui;
use std::path::Path;

/// A line of a list of places: does it belong there, given the name?
type Keep = fn(&str, &str) -> bool;

fn class_hint(path: &Path) -> String {
    ember::names::to_pascal(&path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default())
}

pub(super) fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

impl Code {
    /// The name at the caret of the open file.
    pub(super) fn name_here(&self) -> Option<String> {
        self.current().map(|d| ide_word(&d.text, d.cursor)).filter(|w| !w.is_empty())
    }

    fn show_places(&mut self, title: String, found: Vec<Found>) {
        self.found_title = title;
        self.found = found
            .into_iter()
            .map(|(file, line, col, text)| Row { file, line: line as usize, col: col as usize, text, warn: false })
            .collect();
        self.bottom = Bottom::Found;
    }

    pub(in super::super) fn script_references(&mut self) {
        let (Some(name), Some(root), Some(d)) = (self.name_here(), self.root.clone(), self.current()) else { return };
        let (line, _) = line_col(&d.text, d.cursor);
        let found = project::references(&root, &d.path, &d.text, &name, line);
        self.show_places(format!("Uses of {name}"), found);
    }

    fn script_places(&mut self, title: &str, keep: Keep) {
        let (Some(name), Some(root), Some(d)) = (self.name_here(), self.root.clone(), self.current()) else { return };
        let mut found = project::references_in_project(&root, &d.path, &d.text, &name);
        found.retain(|row| keep(&row.3, &name));
        self.show_places(format!("{title} {name}"), found);
    }

    pub(in super::super) fn script_callers(&mut self) {
        self.script_places("Calls to", calls);
    }

    pub(in super::super) fn script_implementations(&mut self) {
        self.script_places("Where it is written:", defines);
    }

    pub(in super::super) fn script_format(&mut self) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        match ember::format(&d.text, project::style_of(&d.path, &d.text), &class_hint(&d.path)) {
            Ok(text) => d.text = text,
            Err(e) => self.say(format!("This cannot be formatted: line {}: {}", e.line + 1, e.msg)),
        }
    }

    /// The name of the other style this script can be rewritten in.
    pub(super) fn other_style(&self) -> &'static str {
        let Some(d) = self.current() else { return "" };
        match (d.path.extension().is_some_and(|e| e == "kn"), project::style_of(&d.path, &d.text)) {
            (true, Style::Cs) => "Rewrite as GDScript-like",
            (true, _) => "Rewrite as C#-like",
            _ => "Rewrite as Ember C#-like",
        }
    }

    /// Rewrites an Ember file in its other style, or makes an Ember file from a GDScript one.
    pub(super) fn rewrite_script(&mut self) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let path = d.path.clone();
        match ember::convert(&d.text, project::style_of(&path, &d.text), &class_hint(&path)) {
            Err(e) => self.say(format!("This cannot be rewritten: line {}: {}", e.line + 1, e.msg)),
            Ok(text) if path.extension().is_some_and(|e| e == "kn") => d.text = text,
            Ok(text) => match self.make_ember_file(&path, &text) {
                Ok(message) => self.say(message),
                Err(e) => self.say(format!("This cannot be rewritten: {e:#}")),
            },
        }
    }

    /// Replaces a GDScript file with an Ember one that Kiln writes the GDScript from. The original stays next to it as a .bak file.
    fn make_ember_file(&mut self, original: &Path, text: &str) -> anyhow::Result<String> {
        let ember_file = original.with_extension("kn");
        let backup = original.with_file_name(format!("{}.bak", name_of(original)));
        for file in [&ember_file, &backup] {
            anyhow::ensure!(!file.exists(), "{} exists already", name_of(file));
        }
        self.save(self.cur)?;
        crate::util::files::save_file(&ember_file, text)?;
        std::fs::rename(original, &backup)?;
        if let Err(e) = project::compile_to_disk(&ember_file, text) {
            std::fs::rename(&backup, original)?;
            std::fs::remove_file(&ember_file)?;
            anyhow::bail!("line {}: {}", e.line + 1, e.msg);
        }
        self.close(self.cur);
        self.open_file(&ember_file, None);
        self.classes_changed();
        self.refresh_tree();
        let (made, was, kept) = (name_of(&ember_file), name_of(original), name_of(&backup));
        Ok(format!("Made {made}. Kiln now writes {was} from it, and your original is kept as {kept}"))
    }

    pub(super) fn show_written_gdscript(&mut self) {
        let Some(gd) = self.current().map(|d| project::runs_as(&d.path)) else { return };
        if !self.open_file(&gd, None) {
            self.say("Save the file first: its GDScript is written then");
        }
    }

    /// The selected text of the open file, as a range of characters.
    pub(super) fn selection(&self, ctx: &egui::Context) -> Option<(usize, usize)> {
        let d = self.current()?;
        let range = egui::text_edit::TextEditState::load(ctx, d.id())?.cursor.char_range()?;
        let (a, b) = (range.primary.index.0, range.secondary.index.0);
        let (from, to) = (a.min(b), a.max(b).min(d.text.chars().count()));
        (from < to).then_some((from, to))
    }

    pub(super) fn extract_selection(&mut self, from: usize, to: usize) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let mut n = 1;
        while d.text.contains(&format!("func extracted_{n}(")) {
            n += 1;
        }
        match extract_function(&d.text, from, to, &format!("extracted_{n}")) {
            Ok(text) => {
                d.text = text;
                self.say(format!("Made extracted_{n}(). Rename it with F2"));
            }
            Err(why) => self.say(format!("{why:#}")),
        }
    }

    /// Puts a breakpoint on the first line of the function named at the caret.
    pub(super) fn stop_when_it_starts(&mut self) {
        let (Some(name), Some(root), Some(d)) = (self.name_here(), self.root.clone(), self.current()) else { return };
        let Some((file, line)) = project::function_start(&root, &d.path, &d.text, &name) else {
            self.say(format!("No function called {name} was found in the game's scripts"));
            return;
        };
        let place = format!("{}:{}", name_of(&file), line + 1);
        let list = self.dbg.bps.entry(file).or_default();
        if !list.iter().any(|b| b.line == line) {
            list.push(Breakpoint::at(line));
            list.sort_by_key(|b| b.line);
        }
        self.say(format!("The game stops when {name}() starts ({place})"));
    }

    /// Writes the code that reaches a node dropped on Code: at the caret, or as a variable line while Ctrl is held.
    pub(in super::super) fn drop_node(&mut self, node: &NodeDrop) {
        let declare = crate::ui::files::ctx().is_some_and(|c| c.input(|i| i.modifiers.command));
        let Some(d) = self.docs.get_mut(self.cur).filter(|d| project::is_script(&d.path) || d.path.extension().is_some_and(|e| e == "cs"))
        else {
            notify(Level::Warn, format!("Open a script in Code first, then drop {} again", node.name));
            return;
        };
        if project::is_generated(&d.path) {
            let source = name_of(&d.path.with_extension("kn"));
            notify(Level::Warn, format!("Kiln writes this file from {source}: open that one and drop {} there", node.name));
            return;
        }
        let mut text = node_drop_text(node, &d.path, declare);
        let mut at = d.cursor.min(d.text.chars().count());
        if declare {
            at = line_range(&d.text, line_col(&d.text, at).0).0;
            text.push('\n');
        }
        splice(&mut d.text, at, at, &text);
        let end = at + text.chars().count();
        d.cursor = end;
        d.select = Some((end, end));
    }

    pub(in super::super) fn toggle_bookmark(&mut self) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let (line, _) = line_col(&d.text, d.cursor);
        if !d.marks.remove(&line) {
            d.marks.insert(line);
        }
    }

    pub(in super::super) fn go_bookmark(&mut self, forward: bool) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let (line, _) = line_col(&d.text, d.cursor);
        let next = if forward {
            d.marks.range(line + 1..).next().or_else(|| d.marks.iter().next())
        } else {
            d.marks.range(..line).next_back().or_else(|| d.marks.iter().next_back())
        };
        if let Some(line) = next.copied() {
            d.goto = Some((line, 0));
        }
    }

    pub(in super::super) fn indent_with(&mut self, tabs: bool) {
        let width = self.prefs.tab_size as usize;
        if let Some(d) = self.docs.get_mut(self.cur) {
            d.text = convert_indent(&d.text, tabs, width);
        }
    }

    pub(in super::super) fn trim_line_ends(&mut self) {
        if let Some(d) = self.docs.get_mut(self.cur) {
            d.text = trim_lines(&d.text);
        }
    }

    /// Godot's manual on the web, at the class named at the caret.
    pub(super) fn open_online_reference(&self) {
        let class = self.name_here().filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase()));
        let page = class.map_or("index.html".into(), |c| format!("classes/class_{}.html", c.to_lowercase()));
        if let Err(e) = crate::open_target::open_target(&format!("https://docs.godotengine.org/en/stable/{page}")) {
            crate::modules::notify(crate::modules::Level::Error, format!("The browser could not be opened: {e}"));
        }
    }
}
