use crate::formats::md;
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme::{self, size},
};
use eframe::egui::{self, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub(crate) mod actions;
mod docks;

/// The widest the written page gets: a longer line is hard to read.
const PAGE_W: f32 = 820.0;
/// Narrower than this, the two halves of Both stand one over the other.
const SIDE_BY_SIDE: f32 = 560.0;
/// The empty table the table button writes.
const TABLE: &str = "| Column | Column |\n| --- | --- |\n|  |  |";
/// How much of a note a search result shows before the match, and in all (characters).
const SNIP_BEFORE: usize = 24;
const SNIP_LEN: usize = 70;

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
struct Note {
    title: String,
    folder: String,
    text: String,
    pinned: bool,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
struct Doc {
    notes: Vec<Note>,
    folders: Vec<String>,
}

pub fn links(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (_, n) in md::wiki_links(text) {
        if !out.iter().any(|x| x.eq_ignore_ascii_case(n)) {
            out.push(n.to_string());
        }
    }
    out
}
pub fn tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (_, t) in md::tag_marks(text) {
        let t = t.to_lowercase();
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// A note's words without their Markdown marks, on one line.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let mut l = line.trim();
        l = l.trim_start_matches(['#', '>']).trim_start();
        l = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")).or_else(|| l.strip_prefix("+ ")).unwrap_or(l);
        l = ["[ ] ", "[x] ", "[X] "].iter().find_map(|m| l.strip_prefix(m)).unwrap_or(l);
        let digits = l.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            l = l[digits..].strip_prefix(". ").unwrap_or(l);
        }
        // `[words](address)` and `![words](picture)` leave their words.
        let mut rest = l.replace("[[", "").replace("]]", "");
        while let Some(mid) = rest.find("](") {
            let Some(open) = rest[..mid].rfind('[') else { break };
            let Some(end) = rest[mid..].find(')') else { break };
            let start = if rest[..open].ends_with('!') { open - 1 } else { open };
            let words = rest[open + 1..mid].to_string();
            rest.replace_range(start..mid + end + 1, &words);
        }
        for (run, _) in md::spans(&rest) {
            out.push_str(&run);
        }
        out.push(' ');
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words around the first place `needle` (lower case) stands in a note, without marks and cut between words: the
/// line, and the bytes of the match in it.
fn snippet(text: &str, needle: &str) -> Option<(String, std::ops::Range<usize>)> {
    let words: Vec<char> = plain(text).chars().collect();
    // One lower-case character for each, so that the places in both lists agree.
    let low = |c: char| c.to_lowercase().next().unwrap_or(c);
    let small: Vec<char> = words.iter().map(|c| low(*c)).collect();
    let find: Vec<char> = needle.chars().map(low).collect();
    if find.is_empty() {
        return None;
    }
    let at = small.windows(find.len()).position(|w| w == find)?;
    let end = at + find.len();
    let mut from = at.saturating_sub(SNIP_BEFORE);
    if from > 0 {
        // On to the next word, or back to the match when it is inside a long one.
        from = (from - 1..at).find(|i| words[*i] == ' ').map_or(at, |i| i + 1);
    }
    let mut to = (from + SNIP_LEN).min(words.len()).max(end);
    if to < words.len() {
        to = (end..=to).rev().find(|i| words[*i] == ' ').unwrap_or(end);
    }
    let text_of = |r: std::ops::Range<usize>| words[r].iter().collect::<String>();
    let lead = if from > 0 { "\u{2026}" } else { "" };
    let tail = if to < words.len() { "\u{2026}" } else { "" };
    let before = format!("{lead}{}", text_of(from..at));
    let hit = text_of(at..end);
    let range = before.len()..before.len() + hit.len();
    Some((format!("{before}{hit}{}{tail}", text_of(end..to)), range))
}

/// The source as the editor shows it: a `[[name]]` link in the link colour, its brackets quieter.
fn source_job(text: &str, link: egui::Color32) -> egui::text::LayoutJob {
    let font = egui::FontId::monospace(theme::text::BODY);
    let ink = |color| egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    let mut from = 0;
    for (at, _) in md::wiki_links(text) {
        job.append(&text[from..at.start], 0.0, ink(theme::TEXT));
        job.append("[[", 0.0, ink(theme::TEXT_MUTED));
        job.append(&text[at.start + 2..at.end - 2], 0.0, ink(link));
        job.append("]]", 0.0, ink(theme::TEXT_MUTED));
        from = at.end;
    }
    job.append(&text[from..], 0.0, ink(theme::TEXT));
    job
}

/// What the H, B, I and URL buttons do to `text` with the characters `sel` selected (a caret when both ends are
/// equal): the new text and what to select in it.
fn format_at(text: &str, sel: (usize, usize), what: &str) -> (String, (usize, usize)) {
    let mut chars: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(chars.len()), sel.1.min(chars.len()));
    if what == "bold" || what == "italic" {
        // Around the selected words; with none, around a sample that is left selected.
        let mark = if what == "bold" { "**" } else { "*" };
        let words: String = if a == b { what.into() } else { chars[a..b].iter().collect() };
        let at = a + mark.len();
        let to = at + words.chars().count();
        chars.splice(a..b, format!("{mark}{words}{mark}").chars());
        return (chars.into_iter().collect(), (at, to));
    }
    if what == "link" {
        // Wraps the selected words and leaves the address selected, ready to be typed over.
        let label: String = if a == b { "text".into() } else { chars[a..b].iter().collect() };
        let at = a + label.chars().count() + 3;
        chars.splice(a..b, format!("[{label}](https://)").chars());
        return (chars.into_iter().collect(), (at, at + "https://".len()));
    }
    // Heading: the caret's line goes none, #, ##, ###, none, and never gets a second marker.
    let mut start = chars[..a].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    start += chars[start..].iter().take_while(|c| **c == ' ' || **c == '\t').count();
    let hashes = chars[start..].iter().take_while(|c| **c == '#').count();
    let (level, old) = if (1..=6).contains(&hashes) && chars.get(start + hashes) == Some(&' ') { (hashes, hashes + 1) } else { (0, 0) };
    let next = match level {
        0..=2 => level + 1,
        _ => 0,
    };
    let marker = if next == 0 { String::new() } else { format!("{} ", "#".repeat(next)) };
    let new = marker.len();
    chars.splice(start..start + old, marker.chars());
    let moved = |p: usize| if p < start { p } else { p.saturating_sub(start + old) + start + new };
    (chars.into_iter().collect(), (moved(a), moved(b)))
}
/// What the quote, code and table buttons do to `text` with the characters `sel` selected. They work on whole lines,
/// those the selection touches: the new text and what to select in it.
fn block_at(text: &str, sel: (usize, usize), what: &str) -> (String, (usize, usize)) {
    let chars: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(chars.len()), sel.1.min(chars.len()));
    let start = chars[..a].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    // A selection that ends with a line break does not take the next line.
    let last = if b > a && chars[b - 1] == '\n' { b - 1 } else { b };
    let end = chars[last..].iter().position(|c| *c == '\n').map_or(chars.len(), |i| last + i);
    let lines: String = chars[start..end].iter().collect();
    let long = |s: &str| s.chars().count();
    let (new, to) = match what {
        "quote" => {
            // All quoted already: the marks come off.
            let off = lines.split('\n').all(|l| l.starts_with('>'));
            let marked = |l: &str| match l.strip_prefix('>') {
                Some(rest) if off => rest.strip_prefix(' ').unwrap_or(rest).to_string(),
                Some(_) => l.to_string(),
                None => format!("> {l}"),
            };
            let new = lines.split('\n').map(marked).collect::<Vec<_>>().join("\n");
            let to = if a == b {
                let at = (a + long(&new)).saturating_sub(long(&lines)).max(start);
                (at, at)
            } else {
                (start, start + long(&new))
            };
            (new, to)
        }
        "code" => {
            let body = if lines.trim().is_empty() { "code" } else { lines.as_str() };
            let from = start + "```\n".len();
            (format!("```\n{body}\n```"), (from, from + long(body)))
        }
        _ => {
            // Under the line, with a gap, so that the table does not join its words.
            let before = if lines.trim().is_empty() { String::new() } else { format!("{lines}\n\n") };
            let from = start + long(&before) + "| ".len();
            (format!("{before}{TABLE}"), (from, from + "Column".len()))
        }
    };
    let head: String = chars[..start].iter().collect();
    let tail: String = chars[end..].iter().collect();
    (format!("{head}{new}{tail}"), to)
}
fn continue_list(text: &str, at: usize) -> Option<(String, usize)> {
    let chars: Vec<char> = text.chars().collect();
    if at == 0 || at > chars.len() || chars[at - 1] != '\n' {
        return None;
    }
    let start = chars[..at - 1].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    let line: String = chars[start..at - 1].iter().collect();
    let body = line.trim_start();
    let indent = &line[..line.len() - body.len()];
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    let (used, next) = if let Some(m) =
        ["- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "[ ] ", "[x] "].iter().find(|m| body.starts_with(**m) || body == m.trim_end())
    {
        (m.trim_end().len(), m.replace(['x', 'X'], " "))
    } else if let Some(m) = ["- ", "* ", "+ ", "> "].iter().find(|m| body.starts_with(**m) || body == m.trim_end()) {
        (1, m.to_string())
    } else if (1..9).contains(&digits) && body[digits..].starts_with('.') && body[digits + 1..].chars().next().is_none_or(|c| c == ' ') {
        (digits + 1, format!("{}. ", body[..digits].parse::<u32>().ok()? + 1))
    } else {
        return None;
    };
    let mut out: Vec<char> = chars.clone();
    if body.get(used..).is_none_or(|r| r.trim().is_empty()) {
        out.drain(start..at);
        return Some((out.into_iter().collect(), start));
    }
    let add: Vec<char> = format!("{indent}{next}").chars().collect();
    let n = add.len();
    out.splice(at..at, add);
    Some((out.into_iter().collect(), at + n))
}

#[derive(Clone, Copy)]
struct NoteDrag(usize);

pub struct Notes {
    /// The notes with a tab over the writing, in order, by `open_items::by_name`.
    tabs: Vec<(String, usize)>,
    imgs: HashMap<u32, std::sync::Arc<Vec<u8>>>,
    tex: HashMap<u32, egui::TextureHandle>,
    new_folder: Option<String>,
    doc: Doc,
    seen: Doc,
    rev: u64,
    cur: usize,
    search: String,
    tag: Option<String>,
    view: u8,
    /// The editor's selection: the note it was made in, then its two ends in characters.
    sel: (usize, usize, usize),
    /// The note whose editor still has to be given `sel`, after a format button changed its text.
    reselect: Option<usize>,
    todo: Vec<&'static str>,
    /// The folder the next new note goes into, from a folder's own menu.
    new_in: Option<String>,
    /// The open note's name is being given: while its panel is out of sight the field has a card of its own.
    naming: bool,
    /// The name field takes the keyboard at its next frame.
    focus_name: bool,
    /// The link that was clicked, to open once the frame is drawn.
    go: Option<String>,
    /// The heading of the open note (by its place among them) that the Outline was clicked on.
    jump: Option<usize>,
}

pub fn new() -> Box<dyn Tab> {
    Box::new(Notes::fresh())
}
impl Notes {
    fn all_folders(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .doc
            .folders
            .iter()
            .cloned()
            .chain(self.doc.notes.iter().map(|n| n.folder.trim().to_string()))
            .filter(|f| !f.is_empty())
            .collect();
        v.sort_by_key(|f| f.to_lowercase());
        v.dedup();
        v
    }
    fn add_picture(&mut self, bytes: Vec<u8>, name: &str) -> bool {
        let bytes = crate::imgfmt::web_bytes(bytes);
        if crate::imgfmt::load(&bytes).is_err() {
            notify(Level::Warn, format!("That picture could not be read: {name}"));
            return false;
        }
        if self.doc.notes.is_empty() {
            self.apply("new");
        }
        let id = self.imgs.keys().max().map_or(1, |k| k + 1);
        self.imgs.insert(id, std::sync::Arc::new(bytes));
        let at = self.cur.min(self.doc.notes.len() - 1);
        let t = &mut self.doc.notes[at].text;
        // Under the line the caret is in, else at the end of the note. A picture is a line of its own.
        let caret = (self.sel.0 == at).then_some(self.sel.2);
        let from = caret.and_then(|c| t.char_indices().nth(c)).map_or(t.len(), |(byte, _)| byte);
        let cut = t[from..].find('\n').map_or(t.len(), |i| from + i + 1);
        let lead = if cut > 0 && !t[..cut].ends_with('\n') { "\n" } else { "" };
        let line = format!("{lead}![{}](img:{id})\n", name.replace(['[', ']', '(', ')'], " "));
        t.insert_str(cut, &line);
        if self.view == 0 {
            self.view = 1;
        }
        true
    }
    fn take_file(&mut self, p: &std::path::Path) -> bool {
        let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        if !crate::imgfmt::is_ext(&ext) {
            return false;
        }
        let Ok(b) = std::fs::read(p) else {
            notify(Level::Warn, format!("That picture could not be read: {}", p.display()));
            return false;
        };
        let name = p.file_stem().map_or_else(|| "picture".to_string(), |n| n.to_string_lossy().to_string());
        self.add_picture(b, &name)
    }
    fn texture(
        ctx: &egui::Context,
        imgs: &HashMap<u32, std::sync::Arc<Vec<u8>>>,
        tex: &mut HashMap<u32, egui::TextureHandle>,
        src: &str,
    ) -> Option<egui::TextureHandle> {
        let id: u32 = src.strip_prefix("img:")?.parse().ok()?;
        if let Some(t) = tex.get(&id) {
            return Some(t.clone());
        }
        let i = crate::imgfmt::load(imgs.get(&id)?).ok()?;
        let max = ctx.input(|i| i.max_texture_side) as u32;
        let i = if i.width().max(i.height()) > max { i.thumbnail(max, max) } else { i };
        let i = i.to_rgba8();
        let (w, h) = i.dimensions();
        let t = crate::ui::texture::upload(ctx, format!("note-{id}"), [w as usize, h as usize], &i, egui::TextureOptions::LINEAR);
        tex.insert(id, t.clone());
        Some(t)
    }
    fn fresh() -> Notes {
        Notes {
            tabs: vec![],
            imgs: HashMap::new(),
            tex: HashMap::new(),
            new_folder: None,
            doc: Doc::default(),
            seen: Doc::default(),
            rev: 0,
            cur: 0,
            search: String::new(),
            tag: None,
            view: 1,
            // No note yet: nothing has a caret.
            sel: (usize::MAX, 0, 0),
            reselect: None,
            todo: vec![],
            new_in: None,
            naming: false,
            focus_name: false,
            go: None,
            jump: None,
        }
    }
    fn find(&self, title: &str) -> Option<usize> {
        self.doc.notes.iter().position(|n| n.title.trim().eq_ignore_ascii_case(title.trim()))
    }
    fn open(&mut self, title: &str) {
        self.cur = match self.find(title) {
            Some(i) => i,
            None => {
                let folder = self.doc.notes.get(self.cur).map_or_else(String::new, |n| n.folder.clone());
                self.doc.notes.push(Note { title: title.trim().to_string(), folder, ..Note::default() });
                self.doc.notes.len() - 1
            }
        };
    }
    fn backlinks(&self, i: usize) -> Vec<usize> {
        let Some(t) = self.doc.notes.get(i).map(|n| n.title.clone()) else { return vec![] };
        (0..self.doc.notes.len())
            .filter(|k| *k != i && links(&self.doc.notes[*k].text).iter().any(|l| l.eq_ignore_ascii_case(t.trim())))
            .collect()
    }
    fn shown(&self) -> Vec<usize> {
        let f = self.search.trim().to_lowercase();
        let mut v: Vec<usize> = (0..self.doc.notes.len())
            .filter(|i| {
                let n = &self.doc.notes[*i];
                (f.is_empty() || n.title.to_lowercase().contains(&f) || n.text.to_lowercase().contains(&f))
                    && self.tag.as_ref().is_none_or(|t| tags(&n.text).contains(t))
            })
            .collect();
        v.sort_by_key(|i| {
            let n = &self.doc.notes[*i];
            (!n.pinned, n.folder.to_lowercase(), n.title.to_lowercase())
        });
        v
    }
    /// Stops giving a name: another note is open now.
    fn end_naming(&mut self) {
        self.naming = false;
        self.focus_name = false;
    }
    fn add_folder(&mut self, name: &str) {
        let name = name.trim();
        if !name.is_empty() && !self.all_folders().iter().any(|f| f.eq_ignore_ascii_case(name)) {
            self.doc.folders.push(name.to_string());
        }
    }
    fn apply(&mut self, what: &str) {
        match what {
            "new" => {
                let mut k = 1;
                let name = loop {
                    let t = if k == 1 { "New note".to_string() } else { format!("New note {k}") };
                    if self.find(&t).is_none() {
                        break t;
                    }
                    k += 1;
                };
                let folder = self.new_in.take();
                self.open(&name);
                if let (Some(f), Some(n)) = (folder, self.doc.notes.get_mut(self.cur)) {
                    n.folder = f;
                }
                self.naming = true;
                self.focus_name = true;
            }
            "new_folder" => self.new_folder = Some(String::new()),
            "rename" => {
                self.naming = !self.doc.notes.is_empty();
                self.focus_name = self.naming;
            }
            "delete" => {
                if self.cur < self.doc.notes.len() {
                    notify(Level::Info, format!("Deleted “{}”. Ctrl+Z brings it back", self.doc.notes[self.cur].title));
                    self.doc.notes.remove(self.cur);
                    self.cur = self.cur.saturating_sub(1);
                    self.end_naming();
                }
            }
            "import" => {
                crate::ui::files::pick_folder("notes_dir", || crate::ui::files::Dialog::new().set_title("Folder of Markdown notes to add"))
            }
            "export" => {
                if self.doc.notes.is_empty() {
                    notify(Level::Info, "Write a note first");
                    return;
                }
                let notes = self.doc.notes.clone();
                crate::ui::files::save_into(
                    || crate::ui::files::Dialog::new().set_title("Folder to write the notes into, one .md each"),
                    move |dir| {
                        for n in &notes {
                            let name: String = n
                                .title
                                .chars()
                                .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' })
                                .collect();
                            let d = if n.folder.trim().is_empty() { dir.to_path_buf() } else { dir.join(n.folder.trim()) };
                            std::fs::create_dir_all(&d).map_err(|e| e.to_string()).map_err(anyhow::Error::msg)?;
                            std::fs::write(d.join(format!("{}.md", if name.trim().is_empty() { "note" } else { name.trim() })), &n.text)
                                .map_err(|e| e.to_string())
                                .map_err(anyhow::Error::msg)?;
                        }
                        Ok(crate::util::text::pl(format!("Wrote {} note(s) to {}", notes.len(), dir.display())))
                    },
                );
            }
            "picture" => crate::ui::files::pick("notes_picture", || {
                let dialog = crate::ui::files::Dialog::new().set_title("Picture to put in the note");
                dialog.add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "heading" | "bold" | "italic" | "list" | "task" | "quote" | "code" | "table" | "link" | "wiki" | "tag" => {
                let sel = if self.sel.0 == self.cur { (self.sel.1, self.sel.2) } else { (0, 0) };
                // Read shows no source: a change to it comes with the source in sight, as an added picture does.
                if self.view == 2 {
                    self.view = 1;
                }
                let Some(n) = self.doc.notes.get_mut(self.cur) else { return };
                let (text, to) = if matches!(what, "heading" | "bold" | "italic" | "link") {
                    format_at(&n.text, sel, what)
                } else if matches!(what, "quote" | "code" | "table") {
                    block_at(&n.text, sel, what)
                } else {
                    let snip = match what {
                        "list" => "- ",
                        "task" => "- [ ] ",
                        "wiki" => "[[Note name]]",
                        _ => "#",
                    };
                    let mut chars: Vec<char> = n.text.chars().collect();
                    let at = sel.0.min(chars.len());
                    chars.splice(at..at, snip.chars());
                    let to = at + snip.chars().count();
                    (chars.into_iter().collect(), (to, to))
                };
                n.text = text;
                self.sel = (self.cur, to.0, to.1);
                self.reselect = Some(self.cur);
            }
            _ => {}
        }
    }
    /// The Markdown of the open note.
    fn edit_pane(&mut self, ui: &mut egui::Ui) {
        let cur = self.cur;
        page(ui, "notes_edit", |ui| {
            let id = egui::Id::unique(("notes_text", cur));
            let jumped = self.jump.and_then(|k| md::headings(&self.doc.notes[cur].text).get(k).map(|h| h.end));
            if let Some(end) = jumped {
                self.sel = (cur, end, end);
                self.reselect = Some(cur);
            }
            if self.reselect.take() == Some(cur) {
                let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                let at = |i| egui::text::CCursor::new(egui::text::CharIndex(i));
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(at(self.sel.1), at(self.sel.2))));
                st.store(ui.ctx(), id);
                ui.memory_mut(|m| m.request_focus(id));
            }
            let link = ui.visuals().hyperlink_color;
            let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| {
                let mut job = source_job(text.as_str(), link);
                job.wrap.max_width = wrap;
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let out = crate::theme::kit::TextEdit::multiline(&mut self.doc.notes[cur].text)
                .id(id)
                .desired_width(f32::INFINITY)
                .desired_rows(26)
                .frame(egui::Frame::NONE)
                .font(egui::FontId::monospace(crate::theme::text::BODY))
                .hint_text("Markdown. [[Another note]] links, #tag tags")
                .layouter(&mut layouter)
                .show(ui);
            if let Some(end) = jumped {
                let caret = out.galley.pos_from_cursor(egui::text::CCursor::new(egui::text::CharIndex(end)));
                ui.scroll_to_rect(caret.translate(out.galley_pos.to_vec2()), Some(egui::Align::TOP));
            }
            if let Some(r) = &out.cursor_range {
                let (a, b) = (r.primary.index.0, r.secondary.index.0);
                self.sel = (cur, a.min(b), a.max(b));
            }
            if out.response.changed()
                && theme::enter_pressed(ui)
                && !ui.input(|i| i.modifiers.shift)
                && let Some(range) = out.cursor_range
                && let Some((text, to)) = continue_list(&self.doc.notes[cur].text, range.primary.index.0)
            {
                self.doc.notes[cur].text = text;
                let mut st = out.state;
                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(egui::text::CharIndex(to)))));
                st.store(ui.ctx(), out.response.id);
            }
        });
    }
    /// The finished note: task boxes can be ticked and links clicked.
    fn read_pane(&mut self, ui: &mut egui::Ui) {
        let cur = self.cur;
        page(ui, "notes_read", |ui| {
            let ctx = ui.ctx().clone();
            let (imgs, tex) = (&self.imgs, &mut self.tex);
            let clicked = crate::ui::markdown::show_rich(
                ui,
                &md::parse(&self.doc.notes[cur].text),
                &crate::ui::markdown::Look {
                    size: 14.0,
                    ink: theme::TEXT,
                    soft: theme::SEPARATOR,
                    accent: theme::TEXT_MUTED,
                    panel: theme::DOCK,
                },
                &mut |src| Notes::texture(&ctx, imgs, tex, src),
            );
            if let Some(nth) = clicked.task {
                self.doc.notes[cur].text = md::toggle_task(&self.doc.notes[cur].text, nth);
            }
            if clicked.link.is_some() {
                self.go = clicked.link;
            }
            if let Some(at) = self.jump.and_then(|k| clicked.headings.get(k)) {
                ui.scroll_to_rect(*at, Some(egui::Align::TOP));
            }
        });
    }
    fn status(&self, ui: &mut egui::Ui) {
        theme::status_bar(
            ui,
            "notes",
            |ui| {
                if let Some(n) = self.doc.notes.get(self.cur) {
                    theme::fact(ui, "words", crate::util::text::pl(format!("{} word(s)", n.text.split_whitespace().count())));
                }
            },
            |ui| {
                theme::fact(ui, "folders", format!("{} folders", self.all_folders().len()));
                theme::fact(ui, "notes", crate::util::text::pl(format!("{} note(s)", self.doc.notes.len())));
            },
        );
    }
    /// The format buttons at the left of the bar, the views at its right.
    fn bar(&mut self, ui: &mut egui::Ui) {
        theme::module_bar(
            ui,
            "notes",
            |ui| {
                let groups: [&[(&str, &crate::ui::actions::Action)]; 3] = [
                    &[("heading", &actions::HEADING), ("bold", &actions::BOLD), ("italic", &actions::ITALIC)],
                    &[("bullets", &actions::LIST), ("checkbox", &actions::TASK), ("quote", &actions::QUOTE), ("code", &actions::CODE)],
                    &[
                        ("link", &actions::LINK),
                        ("wikilink", &actions::WIKI),
                        ("image", &actions::PICTURE),
                        ("table", &actions::TABLE),
                        ("tag", &actions::TAG),
                    ],
                ];
                for (k, group) in groups.into_iter().enumerate() {
                    if k > 0 {
                        ui.separator();
                    }
                    for (glyph, action) in group {
                        if theme::icon_btn(ui, glyph, &actions::tip(action)).clicked() {
                            self.todo.push(action.id);
                        }
                    }
                }
            },
            |ui| {
                theme::segmented_icons(
                    ui,
                    &mut self.view,
                    &[
                        (0u8, "edit", "Write", "Only the Markdown"),
                        (1, "columns", "Both", "The Markdown and the finished note; one over the other where narrow"),
                        (2, "eye", "Read", "Only the finished note"),
                    ],
                );
            },
        );
    }
    /// The open notes as tabs. A tab that is closed stays in the Notes panel.
    fn note_tabs(&mut self, ui: &mut egui::Ui) {
        use crate::ui::open_items::{self, Item, Picture, Strip};
        let keys = open_items::by_name(self.doc.notes.iter().map(|n| n.title.as_str()));
        let cur = keys.get(self.cur).cloned();
        open_items::settle(&mut self.tabs, &keys, cur.as_ref());
        let notes = &self.doc.notes;
        let mut new = false;
        let strip = Strip { id: "note_tabs", thing: "note", open: &mut self.tabs, cur };
        let out = strip.show(
            ui,
            |k| {
                let n = &notes[keys.iter().position(|o| o == k)?];
                Some(Item { name: n.title.clone(), tip: n.folder.clone(), unsaved: false, picture: Picture::Glyph("note") })
            },
            |ui| new = theme::icon_btn(ui, "plus", "New note").clicked(),
        );
        if let Some(i) = out.show.or(out.rename.clone()).and_then(|k| keys.iter().position(|o| *o == k))
            && i != self.cur
        {
            self.cur = i;
            self.end_naming();
        }
        if out.rename.is_some() {
            self.todo.push(actions::RENAME.id);
        }
        if new {
            self.todo.push(actions::NEW.id);
        }
    }

    /// The open note, under the bar; with no note yet, how to make one.
    fn work(&mut self, ui: &mut egui::Ui) {
        let frame = egui::Frame::new().fill(theme::BACKGROUND);
        if self.doc.notes.is_empty() {
            egui::CentralPanel::default().frame(frame).show(ui, |ui| {
                let r = ui.max_rect();
                let buttons = ["New note", "Import a folder…"];
                match theme::empty_state(ui, r, "No notes yet", "Link notes with [[Note name]].", &buttons) {
                    Some(0) => self.todo.push(actions::NEW.id),
                    Some(_) => self.todo.push(actions::IMPORT.id),
                    None => {}
                }
            });
            return;
        }
        self.note_tabs(ui);
        self.bar(ui);
        egui::CentralPanel::default().frame(frame.inner_margin(egui::Margin::same(size::INSET as i8))).show(ui, |ui| match self.view {
            0 => self.edit_pane(ui),
            2 => self.read_pane(ui),
            _ if ui.available_width() >= SIDE_BY_SIDE => ui.columns(2, |c| {
                self.edit_pane(&mut c[0]);
                self.read_pane(&mut c[1]);
            }),
            _ => {
                let half = vec2(ui.available_width(), ((ui.available_height() - size::GAP_L) / 2.0).max(0.0));
                let down = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(half, down, |ui| self.edit_pane(ui));
                ui.separator();
                ui.allocate_ui_with_layout(half, down, |ui| self.read_pane(ui));
            }
        });
    }
    fn import_dir(&mut self, root: &std::path::Path) {
        fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>, depth: u8) {
            if depth > 6 {
                return;
            }
            if let Ok(rd) = std::fs::read_dir(d) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
                        continue;
                    }
                    if p.is_dir() {
                        walk(&p, out, depth + 1);
                    } else if p.extension().is_some_and(|x| x == "md" || x == "markdown" || x == "txt") {
                        out.push(p);
                    }
                }
            }
        }
        let mut files = vec![];
        walk(root, &mut files, 0);
        files.sort();
        let mut n = 0;
        for p in files {
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            let title = p.file_stem().map_or_else(String::new, |s| s.to_string_lossy().to_string());
            let folder = p.parent().and_then(|d| d.strip_prefix(root).ok()).map_or_else(String::new, |d| d.display().to_string());
            match self.find(&title) {
                Some(i) => self.doc.notes[i].text = text,
                None => self.doc.notes.push(Note { title, folder, text, pinned: false }),
            }
            n += 1;
        }
        notify(
            if n > 0 { Level::Success } else { Level::Warn },
            if n > 0 {
                crate::util::text::pl(format!("Added {n} note(s) from {}", root.display()))
            } else {
                "No .md or .txt files in that folder".to_string()
            },
        );
    }
}
impl Tab for Notes {
    /// Ctrl+N adds a note to the open file (`actions::NEW`).
    fn claims_new_key(&self) -> bool {
        true
    }
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let (cur, search, tag, view, rev) = (self.cur, self.search.clone(), self.tag.clone(), self.view, self.rev);
        let title = self.doc.notes.get(cur).map(|n| n.title.clone());
        let before = self.doc.notes.len();
        self.load_entries(e, cx);
        self.cur = if self.doc.notes.len() > before {
            (0..self.doc.notes.len()).find(|i| *i == cur).unwrap_or(0)
        } else {
            title.and_then(|t| self.doc.notes.iter().position(|n| n.title == t)).unwrap_or(cur)
        }
        .min(self.doc.notes.len().saturating_sub(1));
        self.search = search;
        self.tag = tag;
        self.view = view;
        self.rev = rev + 1;
        self.end_naming();
    }
    fn open_path_active(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        self.take_file(p) || self.open_path(p, cx)
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if p.is_dir() {
            self.import_dir(p);
            return true;
        }
        let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        if !matches!(ext.as_str(), "md" | "markdown" | "txt") {
            return false;
        }
        let Ok(text) = std::fs::read_to_string(p) else { return false };
        let title = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Note".into());
        match self.find(&title) {
            Some(i) => {
                self.doc.notes[i].text = text;
                self.cur = i;
            }
            None => {
                self.doc.notes.push(Note { title, folder: String::new(), text, pinned: false });
                self.cur = self.doc.notes.len() - 1;
            }
        }
        true
    }
    fn id(&self) -> &'static str {
        actions::TAB
    }
    fn run(&mut self, action: &crate::ui::actions::Action, _cx: &mut TabCtx) {
        self.todo.push(action.id);
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let n = |t: &str, f: &str, x: &str| Note { title: t.into(), folder: f.into(), text: x.into(), pinned: false };
        self.doc.notes = vec![
            n(
                "Mira",
                "Characters",
                "# Mira\nBartender at the Ember Room, 26. Warm with regulars, guarded with [[Theo]].\n\n- Wants: to buy the bar from [[Old Hal]]\n- Fears: being stuck in [[Port Lowell]] forever\n- Routes: friendship, romance (chapter 3)\n\n#main #romance",
            ),
            n(
                "Theo",
                "Characters",
                "# Theo\nNew in town. Rents the room above the bar. Knows more about [[Mira]]'s past than he lets on.\n\n#main",
            ),
            n("Old Hal", "Characters", "Owns the Ember Room. Selling up after the winter. #side"),
            n(
                "Port Lowell",
                "World",
                "# Port Lowell\nA fishing town gone quiet. The ferry runs twice a day; the last one leaves at 19:40.\n\n#setting",
            ),
            n(
                "Chapter 3 outline",
                "Story",
                "1. The storm closes the ferry\n2. [[Mira]] and [[Theo]] stuck at the bar\n3. Choice: stay or walk her home\n\n#outline",
            ),
        ];
        self.cur = 0;
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        docks::panel_rows(ui);
    }
    fn has_file_items(&self) -> bool {
        true
    }
    fn file_items(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let rows = [("plus", &actions::NEW, true), ("rename", &actions::RENAME, !self.doc.notes.is_empty())];
        for (icon, action, on) in rows {
            if crate::ui::menu::item_if(ui, on, icon, &crate::ui::keymap::menu_label(actions::TAB, action))
                .on_disabled_hover_text("Write a note first")
                .clicked()
            {
                self.todo.push(action.id);
                ui.close();
            }
        }
        ui.separator();
        if crate::ui::menu::item(ui, "import", "Import a folder…")
            .on_hover_text("Adds every .md / .txt file below a folder; sub-folders become folders here")
            .clicked()
        {
            self.todo.push(actions::IMPORT.id);
            ui.close();
        }
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        use crate::ui::export_card::{self, ExportCard, Format};
        let count = self.doc.notes.len();
        let card = ExportCard::new("notes", "Every note as a file").nothing_when(count == 0, "Write a note first");
        let pressed = card.show(ui, |ui, end| {
            let about = format!("{count} {}, a file each. Folders stay folders", if count == 1 { "note" } else { "notes" });
            export_card::formats(ui, &mut (), &[Format::new((), "Markdown files (.md)", &about)]);
            end.place("Into a folder you choose next");
            end.main("Export notes…");
        });
        if pressed {
            self.todo.push(actions::EXPORT.id);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(d) = crate::ui::files::take("notes_dir") {
            self.import_dir(&d);
        }
        if let Some(f) = crate::ui::files::take("notes_picture") {
            self.take_file(&f);
        }
        self.cur = self.cur.min(self.doc.notes.len().saturating_sub(1));
        self.status(ui);
        let area = ui.available_rect_before_wrap();
        let hidden = crate::ui::dock::adaptive::tab_hides(ui.ctx());
        docks::adopt_outline(ui.ctx());
        let plan = docks::HOST.show(ui, docks::default_tree, hidden, self);
        if self.naming && !self.doc.notes.is_empty() {
            let w = size::DOCK_MEDIUM.default;
            let at = pos2(area.right() - w - size::GAP_L, area.top() + size::GAP_L);
            let card = egui::Rect::from_min_size(at, vec2(w, size::ROW * 2.0));
            docks::HOST.keep_in_sight(ui.ctx(), &plan, docks::PROPERTIES, card, |ui| self.name_field(ui));
        }
        self.work(ui);
        self.jump = None;
        if let Some(t) = self.go.take() {
            self.open(&t);
            self.end_naming();
        }
        for t in std::mem::take(&mut self.todo) {
            self.apply(t);
            // Both ask for a name, so its field has to be in sight.
            if t == actions::RENAME.id || t == actions::NEW.id {
                docks::bring(ui.ctx(), docks::PROPERTIES);
            } else if t == actions::NEW_FOLDER.id {
                docks::bring(ui.ctx(), docks::NOTES);
            }
        }
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() {
            return vec![];
        }
        let mut v = vec![("notes.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        for (id, b) in &self.imgs {
            let tag = format!("](img:{id})");
            if self.doc.notes.iter().any(|n| n.text.contains(&tag)) {
                v.push((format!("img/{id}"), b.to_vec()));
            }
        }
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        self.doc = e.get("notes.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        self.seen = self.doc.clone();
        self.rev += 1;
        self.cur = 0;
        self.sel = (usize::MAX, 0, 0);
        self.end_naming();
        self.tex.clear();
        self.imgs =
            e.iter().filter_map(|(k, b)| Some((k.strip_prefix("img/")?.parse::<u32>().ok()?, std::sync::Arc::new(b.clone())))).collect();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Notes { rev, ..Notes::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
}

/// A scrolling page: no wider than reads well, and in the middle of the room it has.
fn page(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    let tall = ui.available_height();
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        let room = ui.available_width();
        let wide = room.min(PAGE_W);
        ui.horizontal_top(|ui| {
            ui.add_space((room - wide) / 2.0);
            egui::Frame::new().fill(theme::BAR).inner_margin(egui::Margin::same(size::GAP_L as i8)).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((wide - 2.0 * size::GAP_L).max(0.0));
                    ui.set_min_height((tall - 2.0 * size::GAP_L).max(0.0));
                    add(ui);
                });
            });
        });
    });
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/notes/tabs/notes/tests.rs"]
mod tests;
