//! The engine's text files: `game.kgame`, scenes, resources, import settings and export presets. They all have this form:
//!
//! ```text
//! ; a comment
//! [node name="Hero" type="Node2D"]
//!
//! position = Vector2(1, 2)
//! ```
//!
//! What is not changed is written back exactly as it was, spaces and comments included, so git shows only real changes.

use std::fmt;
use std::ops::Range;

use crate::value::Value;

/// How the lines begin that git writes where two people changed the same thing.
pub(crate) const MERGE_MARKS: [&str; 4] = ["<<<<<<<", "|||||||", "=======", ">>>>>>>"];

/// A whole file. The first section holds what comes before the first `[...]` line.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub sections: Vec<Section>,
}

/// A `[...]` line and what is below it.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// `node` for `[node name="Hero"]`, or everything between the brackets when there are no fields.
    pub name: String,
    /// The line itself as it is in the file, with its end. Empty for what comes before the first one.
    line: String,
    fields: Vec<Setting>,
    body: String,
    settings: Vec<Setting>,
    style: Style,
}

/// Where a name and its value are, in the line or the body of a section.
#[derive(Clone, Debug, PartialEq)]
struct Setting {
    name: String,
    /// From the first letter of the name to the end of the value.
    all: Range<usize>,
    value: Range<usize>,
}

/// How new settings are written, so that they look like those the engine writes in this file.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Style {
    /// Scenes and resources have spaces around the `=`, and no empty line below the `[...]`.
    is_resource: bool,
    line_end: &'static str,
}

/// What is wrong in a file, and on which line.
#[derive(Clone, Debug, PartialEq)]
pub struct Damage {
    pub line: usize,
    pub what: &'static str,
}

impl fmt::Display for Damage {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.what)
    }
}

impl std::error::Error for Damage {}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.sections.iter().try_for_each(|section| write!(f, "{}{}", section.line, section.body))
    }
}

impl Text {
    /// Reads a file. A file with the marks of a merge in it, or that is cut off, is damaged: changing it would lose more.
    pub fn read(text: &str) -> Result<Text, Damage> {
        let first = text.lines().find(|line| line.starts_with('['));
        let is_resource = first.is_some_and(|line| line.starts_with("[gd_") || line.starts_with("[node") || line.starts_with("[ext_"));
        let style = Style { is_resource, line_end: if text.contains("\r\n") { "\r\n" } else { "\n" } };
        let mut sections = vec![Section::empty(style)];
        let mut body_from = 0;
        let mut at = 0;
        let damage = |at: usize, what| Damage { line: text[..at].matches('\n').count() + 1, what };
        while at < text.len() {
            let section = sections.last_mut().expect("there is always the first one");
            let end = line_end(text, at);
            let line = &text[at..end];
            let start = at + line.len() - line.trim_start().len();
            if line.trim().is_empty() || line.trim_start().starts_with(';') {
                at = end;
            } else if MERGE_MARKS.iter().any(|mark| line.starts_with(mark)) {
                return Err(damage(at, "git left the marks of a merge here"));
            } else if text[start..].starts_with('[') {
                let close = end_of_value(text, start, false).ok_or_else(|| damage(at, "a bracket or a quote is never closed"))?;
                let line_from = at;
                section.body = text[body_from..at].into();
                at = line_end(text, close);
                body_from = at;
                sections.push(Section::with_line(&text[line_from..at], style));
            } else {
                let equals = find_equals(text, start, end).ok_or_else(|| damage(at, "there is no name and value here"))?;
                let written = text[start..equals].trim_end();
                if written.is_empty() {
                    return Err(damage(at, "there is a value without a name here"));
                }
                let from = equals + 1;
                let value_end = end_of_value(text, from, true).ok_or_else(|| damage(at, "a bracket or a quote is never closed"))?;
                section.settings.push(Setting::new(text, start, written, from..value_end, body_from));
                at = line_end(text, value_end);
            }
        }
        sections.last_mut().expect("there is always the first one").body = text[body_from..].into();
        Ok(Text { sections })
    }

    /// The value at a path such as `application/config/name`: the section, then the name. For settings files, whose
    /// sections each have their own name.
    pub fn get(&self, path: &str) -> Option<Value> {
        let (section, name) = split(path);
        self.sections.iter().filter(|s| s.name == section).find_map(|s| s.get(name))
    }

    /// Changes the value at a path, and adds it when there is none.
    pub fn set(&mut self, path: &str, value: impl Into<Value>) {
        let (name, setting) = split(path);
        let value = value.into();
        let has = |s: &Section| s.name == name && s.get(setting).is_some();
        let place = self.sections.iter().position(has).or_else(|| self.sections.iter().position(|s| s.name == name));
        let at = place.unwrap_or_else(|| {
            let style = self.sections[0].style;
            self.end_with_empty_line();
            self.sections.push(Section::with_line(&format!("[{name}]{}", style.line_end), style));
            self.sections.len() - 1
        });
        let is_first = at == 0 && self.sections[0].settings.is_empty() && self.sections.len() > 1;
        self.sections[at].set(setting, value);
        if is_first {
            self.sections[0].end_with(1);
        }
    }

    /// Takes the value at a path out. Without one, nothing happens.
    pub fn remove(&mut self, path: &str) {
        let (section, name) = split(path);
        self.sections.iter_mut().filter(|s| s.name == section).for_each(|s| s.remove(name));
    }

    /// Makes sure that what is added next has an empty line above it.
    fn end_with_empty_line(&mut self) {
        let Some(last) = self.sections.last_mut() else { return };
        if !(last.line.is_empty() && last.body.is_empty()) {
            last.end_with(1);
        }
    }
}

impl Section {
    fn empty(style: Style) -> Section {
        Section { name: String::new(), line: String::new(), fields: vec![], body: String::new(), settings: vec![], style }
    }

    /// Reads a `[...]` line, which can go on over several.
    fn with_line(line: &str, style: Style) -> Section {
        let mut section = Section { line: line.into(), ..Section::empty(style) };
        section.read_line();
        section
    }

    /// The value of a setting below the `[...]` line.
    pub fn get(&self, name: &str) -> Option<Value> {
        value_of(&self.settings, &self.body, name)
    }

    /// The names and values below the `[...]` line, in their order.
    pub fn settings(&self) -> impl Iterator<Item = (&str, Value)> {
        self.settings.iter().map(|setting| (setting.name.as_str(), Value(self.body[setting.value.clone()].into())))
    }

    /// Changes a setting below the `[...]` line, and adds it after the last one when there is none.
    pub fn set(&mut self, name: &str, value: impl Into<Value>) {
        let value = value.into().0;
        if let Some(old) = self.settings.iter().find(|setting| setting.name == name) {
            self.body.replace_range(old.value.clone(), &value);
        } else {
            let Style { is_resource, line_end: end } = self.style;
            if !self.line.is_empty() && !self.line.ends_with('\n') {
                self.line += end;
            }
            let equals = if is_resource { " = " } else { "=" };
            let at = self.settings.last().map(|last| line_end(&self.body, last.all.end));
            let gap = match at {
                Some(at) if !self.body[..at].ends_with('\n') => end,
                None if !is_resource && !self.name.is_empty() => end,
                _ => "",
            };
            // What comes before the first section begins with a comment that says what the file is: that stays on top.
            let at = at.unwrap_or(if self.name.is_empty() { self.body.len() } else { 0 });
            self.body.insert_str(at, &format!("{gap}{}{equals}{value}{end}", written_name(name)));
        }
        self.read_body();
    }

    /// Takes a setting out. Without one, nothing happens.
    pub fn remove(&mut self, name: &str) {
        if let Some(old) = self.settings.iter().find(|setting| setting.name == name) {
            let from = self.body[..old.all.start].rfind('\n').map_or(0, |end| end + 1);
            self.body.replace_range(from..line_end(&self.body, old.all.end), "");
            self.read_body();
        }
    }

    /// Gives a setting another name and keeps its value and place. Tells whether it was there.
    pub fn rename(&mut self, name: &str, new: &str) -> bool {
        let Some(old) = self.settings.iter().find(|setting| setting.name == name) else { return false };
        let written = self.body[old.all.start..old.value.start].find('=').map_or(old.value.start, |equals| old.all.start + equals);
        let end = old.all.start + self.body[old.all.start..written].trim_end().len();
        self.body.replace_range(old.all.start..end, &written_name(new));
        self.read_body();
        true
    }

    /// The value of a field in the `[...]` line: `"Hero"` for `name`.
    pub fn field(&self, name: &str) -> Option<Value> {
        value_of(&self.fields, &self.line, name)
    }

    /// The text of a field in the `[...]` line, without its quotes.
    pub fn field_text(&self, name: &str) -> Option<String> {
        self.field(name)?.text()
    }

    /// The names and values in the `[...]` line, in their order.
    pub fn fields(&self) -> impl Iterator<Item = (&str, Value)> {
        self.fields.iter().map(|field| (field.name.as_str(), Value(self.line[field.value.clone()].into())))
    }

    /// Changes a field in the `[...]` line, and adds it at the end when there is none.
    pub fn set_field(&mut self, name: &str, value: impl Into<Value>) {
        let value = value.into().0;
        match self.fields.iter().find(|field| field.name == name) {
            Some(old) => self.line.replace_range(old.value.clone(), &value),
            None => {
                let close = self.line.rfind(']').unwrap_or(self.line.len());
                self.line.insert_str(close, &format!(" {name}={value}"));
            }
        }
        self.read_line();
    }

    /// Takes a field out of the `[...]` line. Without one, nothing happens.
    pub fn remove_field(&mut self, name: &str) {
        if let Some(old) = self.fields.iter().find(|field| field.name == name) {
            let from = self.line[..old.all.start].trim_end().len();
            self.line.replace_range(from..old.all.end, "");
            self.read_line();
        }
    }

    /// Gives every value of the section, in the `[...]` line and below it, to `change`.
    pub(crate) fn change_values(&mut self, change: impl Fn(&str) -> String) {
        for field in self.fields.iter().rev() {
            self.line.replace_range(field.value.clone(), &change(&self.line[field.value.clone()]));
        }
        for setting in self.settings.iter().rev() {
            self.body.replace_range(setting.value.clone(), &change(&self.body[setting.value.clone()]));
        }
        self.read_line();
        self.read_body();
    }

    /// Makes the section end with this many empty lines.
    pub(crate) fn end_with(&mut self, empty_lines: usize) {
        let text = if self.body.trim().is_empty() { &mut self.line } else { &mut self.body };
        text.truncate(text.trim_end().len());
        *text += &self.style.line_end.repeat(empty_lines + 1);
        if self.body.trim().is_empty() {
            self.body.clear();
        }
    }

    /// Finds the fields again after the line changed.
    fn read_line(&mut self) {
        let line = &self.line;
        let open = line.find('[').map_or(0, |at| at + 1);
        let close = line.rfind(']').unwrap_or(line.len());
        let mut at = open + line[open..close].find([' ', '\t']).unwrap_or(close - open);
        let mut fields = vec![];
        self.name = line[open..at].into();
        while let Some(equals) = find_equals(line, at, close) {
            let start = at + line[at..equals].len() - line[at..equals].trim_start().len();
            let end = end_of_field(line, equals + 1, close);
            fields.push(Setting::new(line, start, line[start..equals].trim_end(), equals + 1..end, 0));
            at = end;
        }
        if fields.is_empty() {
            self.name = line[open..close].trim().into();
        }
        self.fields = fields;
    }

    /// Finds the settings again after the body changed. It was whole before, and every change keeps it so.
    fn read_body(&mut self) {
        if let Ok(read) = Text::read(&self.body) {
            self.settings = read.sections.into_iter().next().map(|section| section.settings).unwrap_or_default();
        }
    }
}

impl Setting {
    /// Notes a name that starts at `start` and its value in `value`, counted from `from`.
    fn new(text: &str, start: usize, written: &str, value: Range<usize>, from: usize) -> Setting {
        let inside = &text[value.clone()];
        let value_start = value.start + inside.len() - inside.trim_start().len();
        let value_end = (value.start + inside.trim_end().len()).max(value_start);
        Setting {
            name: Value(written.into()).text().unwrap_or_else(|| written.into()),
            all: start - from..value_end - from,
            value: value_start - from..value_end - from,
        }
    }
}

/// `application/config/name` as the section `application` and the name `config/name`.
fn split(path: &str) -> (&str, &str) {
    path.split_once('/').unwrap_or(("", path))
}

fn value_of(all: &[Setting], text: &str, name: &str) -> Option<Value> {
    all.iter().find(|setting| setting.name == name).map(|setting| Value(text[setting.value.clone()].into()))
}

/// A name as the engine writes it: in quotes when it holds more than plain letters.
fn written_name(name: &str) -> String {
    let is_plain = |c: char| !matches!(c, '=' | '"' | ';' | '[' | ']' | '\\') && !c.is_control() && c > ' ' && c <= '~';
    if name.chars().all(is_plain) { name.into() } else { Value::from(name).0 }
}

/// Where the line that `at` is in ends, its line end included.
fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |end| at + end + 1)
}

/// The first `=` between two places that is not inside quotes.
fn find_equals(text: &str, from: usize, to: usize) -> Option<usize> {
    let mut scan = Scan::default();
    text.get(from..to)?.char_indices().find(|(_, c)| scan.next(*c) && *c == '=').map(|(at, _)| from + at)
}

/// Where a value that starts at `from` ends: at the end of the line, or of a later one when a bracket or quote is still
/// open. With `is_setting` false, it is a `[...]` line, which ends at its bracket. None when it never ends.
fn end_of_value(text: &str, from: usize, is_setting: bool) -> Option<usize> {
    let mut scan = Scan::default();
    for (at, c) in text[from..].char_indices() {
        let is_outside = scan.next(c) && scan.depth <= 0;
        if is_outside && is_setting && matches!(c, '\n' | ';') {
            return Some(from + at);
        }
        if is_outside && !is_setting && c == ']' {
            return Some(from + at + 1);
        }
    }
    (is_setting && !scan.in_quotes && scan.depth <= 0).then_some(text.len())
}

/// Where a field of a `[...]` line ends: at the next space that is not inside brackets or quotes.
fn end_of_field(text: &str, from: usize, to: usize) -> usize {
    let mut scan = Scan::default();
    let mut started = false;
    for (at, c) in text[from..to].char_indices() {
        let is_outside = scan.next(c) && scan.depth <= 0;
        if started && is_outside && c.is_whitespace() {
            return from + at;
        }
        started |= !c.is_whitespace();
    }
    to
}

/// Goes through a text letter by letter and knows whether it is inside quotes or brackets.
#[derive(Default)]
struct Scan {
    depth: i32,
    in_quotes: bool,
    is_escaped: bool,
}

impl Scan {
    /// Takes the next letter. True when it is outside quotes.
    fn next(&mut self, c: char) -> bool {
        if self.in_quotes {
            match c {
                _ if self.is_escaped => self.is_escaped = false,
                '\\' => self.is_escaped = true,
                '"' => self.in_quotes = false,
                _ => {}
            }
            return false;
        }
        match c {
            '"' => self.in_quotes = true,
            '(' | '[' | '{' => self.depth += 1,
            ')' | ']' | '}' => self.depth -= 1,
            _ => {}
        }
        true
    }
}
