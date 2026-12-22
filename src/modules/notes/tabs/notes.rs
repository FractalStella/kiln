use crate::formats::md;
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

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
    let mut rest = text;
    while let Some(a) = rest.find("[[") {
        let Some(b) = rest[a + 2..].find("]]") else { break };
        let n = rest[a + 2..a + 2 + b].trim();
        if !n.is_empty() && !n.contains('\n') && !out.iter().any(|x| x.eq_ignore_ascii_case(n)) {
            out.push(n.to_string());
        }
        rest = &rest[a + 2 + b + 2..];
    }
    out
}
pub fn tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in text.split(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | ';' | '(' | ')')) {
        if let Some(t) = w.strip_prefix('#') {
            let t = t.to_lowercase();
            if !t.is_empty()
                && t.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
                && !t.chars().all(|c| c.is_ascii_digit())
                && !out.contains(&t)
            {
                out.push(t);
            }
        }
    }
    out
}

/// What the H and URL buttons do to `text` with the characters `sel` selected (a caret when both ends are
/// equal): the new text and what to select in it.
fn format_at(text: &str, sel: (usize, usize), what: &str) -> (String, (usize, usize)) {
    let mut chars: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(chars.len()), sel.1.min(chars.len()));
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

fn tag_colour(t: &str) -> egui::Color32 {
    const C: [egui::Color32; 6] = [theme::GROUP_2, theme::GROUP_7, theme::GROUP_4, theme::DANGER, theme::GROUP_6, theme::GROUP_1];
    C[t.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % C.len()]
}

#[derive(Clone, Copy)]
struct NoteDrag(usize);

pub struct Notes {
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
}
const NOTES_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "text", name: "Notes", colour: theme::GROUP_2 }];
const DETAILS_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "layers", name: "Details", colour: theme::GROUP_5 }];

fn spec(id: &'static str, tabs: &'static [crate::ui::dock::PanelTab<'static>]) -> crate::ui::dock::PanelSpec<'static> {
    crate::ui::dock::PanelSpec { id, tabs, active: 0, menu: false, fold: false, control_rows: 0, footer: false }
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
            self.run("new");
        }
        let id = self.imgs.keys().max().map_or(1, |k| k + 1);
        self.imgs.insert(id, std::sync::Arc::new(bytes));
        let at = self.cur.min(self.doc.notes.len() - 1);
        let t = &mut self.doc.notes[at].text;
        if !t.is_empty() && !t.ends_with('\n') {
            t.push('\n');
        }
        t.push_str(&format!("![{}](img:{id})\n", name.replace(['[', ']', '(', ')'], " ")));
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
        let Ok(b) = std::fs::read(p) else { return false };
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
            sel: (0, 0, 0),
            reselect: None,
            todo: vec![],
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
    fn row(&mut self, ui: &mut egui::Ui, i: usize, f: &str) {
        let Some(n) = self.doc.notes.get(i) else { return };
        let title = if n.title.trim().is_empty() { "Untitled" } else { n.title.as_str() };
        let r = ui
            .horizontal(|ui| {
                let (g, _) = ui.allocate_exact_size(vec2(18.0, 24.0), egui::Sense::hover());
                theme::glyph(ui.painter(), "text", g.center(), theme::TEXT_MUTED);
                ui.add(
                    crate::theme::kit::Button::selectable(i == self.cur, title)
                        .right_text("")
                        .min_size(vec2(ui.available_width(), 24.0))
                        .sense(egui::Sense::click_and_drag()),
                )
            })
            .inner;
        r.dnd_set_drag_payload(NoteDrag(i));
        if r.clicked() || r.secondary_clicked() {
            self.cur = i;
        }
        crate::ui::menu::right_click(&r, |ui| {
            let folders = self.all_folders();
            let n = &mut self.doc.notes[i];
            if crate::ui::menu::item(ui, "pivot", if n.pinned { "Unpin" } else { "Pin to the top" }).clicked() {
                n.pinned = !n.pinned;
                ui.close();
            }
            if !folders.is_empty() {
                crate::ui::menu::sub(ui, "folder", "Move to folder", |ui| {
                    if crate::ui::menu::item(ui, "close", "No folder").clicked() {
                        n.folder.clear();
                        ui.close();
                    }
                    for f in &folders {
                        if crate::ui::menu::item(ui, "", &f).clicked() {
                            n.folder = f.clone();
                            ui.close();
                        }
                    }
                });
            }
            if crate::ui::menu::item(ui, "delete", "Delete note").clicked() {
                self.cur = i;
                self.todo.push("delete");
                ui.close();
            }
        });
        let n = &self.doc.notes[i];
        if !f.is_empty() {
            if let Some(at) = n.text.to_lowercase().find(f) {
                let mut at = at.min(n.text.len());
                while !n.text.is_char_boundary(at) {
                    at -= 1;
                }
                let a = n.text[..at].char_indices().rev().nth(24).map_or(0, |x| x.0);
                let snip: String = n.text[a..].chars().take(70).collect();
                ui.label(egui::RichText::new(snip.replace('\n', " ")).small().color(theme::TEXT_MUTED));
            }
        }
    }
    fn run(&mut self, what: &str) {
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
                self.open(&name);
            }
            "delete" => {
                if self.cur < self.doc.notes.len() {
                    notify(Level::Info, format!("Deleted “{}”. Ctrl+Z brings it back", self.doc.notes[self.cur].title));
                    self.doc.notes.remove(self.cur);
                    self.cur = self.cur.saturating_sub(1);
                }
            }
            "import" => crate::ui::files::pick_folder("notes_dir", || {
                crate::ui::files::Dialog::new().set_title("Folder of Markdown notes to add (an Obsidian vault works)")
            }),
            "export" => {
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
                        Ok(format!("Wrote {} notes to {}", notes.len(), dir.display()))
                    },
                );
            }
            "heading" | "bold" | "italic" | "list" | "task" | "link" | "wiki" | "tag" => {
                let sel = if self.sel.0 == self.cur { (self.sel.1, self.sel.2) } else { (0, 0) };
                let n = &mut self.doc.notes[self.cur];
                let (text, to) = if matches!(what, "heading" | "link") {
                    format_at(&n.text, sel, what)
                } else {
                    let snip = match what {
                        "bold" => "**bold**",
                        "italic" => "*italic*",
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
            if n > 0 { format!("Added {n} notes from {}", root.display()) } else { "No .md or .txt files in that folder".to_string() },
        );
    }
}
impl Tab for Notes {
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
        "notes"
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
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        {
            let (delete, rename) = theme::list_keys(ui.ctx());
            if delete && !self.doc.notes.is_empty() {
                self.todo.push("delete");
            }
            if rename {
                theme::focus_field(ui.ctx(), "notes_title");
            }
        }
        if let Some(d) = crate::ui::files::take("notes_dir") {
            self.import_dir(&d);
        }
        self.cur = self.cur.min(self.doc.notes.len().saturating_sub(1));
        let mut go: Option<String> = None;
        let has = !self.doc.notes.is_empty();
        let roomy = ui.available_width() >= 900.0;
        let details_id = egui::Id::unique("notes_details");
        let mut details: bool = ui.data(|d| d.get_temp(details_id)).unwrap_or(roomy);
        theme::top_bar(
            ui,
            "notes",
            |ui| {
                if has {
                    for (v, id, tip) in [
                        (0u8, "text", "Write: only the Markdown"),
                        (1, "layers", "Split: Markdown beside the finished note"),
                        (2, "eye", "Read: only the finished note; links are bold"),
                    ] {
                        if theme::icon_text_button(ui, id, "", self.view == v, tip).clicked() {
                            self.view = v;
                        }
                    }
                    crate::forge_ui::toggle(
                        ui,
                        &mut details,
                        "Details",
                        "Folder, links and tags beside the note. Off gives the note more room",
                    );
                }
            },
            |ui| {
                if theme::primary_button(ui, "plus", "New note", "A new empty note").clicked() {
                    self.todo.push("new");
                }
                crate::ui::menu::more(ui, "Notebook", |ui| {
                    if crate::ui::menu::item(ui, "import", "Import a folder…")
                        .on_hover_text(
                            "Adds every .md / .txt file below a folder (an Obsidian vault works); sub-folders become folders here",
                        )
                        .clicked()
                    {
                        self.todo.push("import");
                        ui.close();
                    }
                    if crate::ui::menu::item_if(ui, has, "export", "Export as files…")
                        .on_disabled_hover_text("Write a note first")
                        .on_hover_text("Writes every note as its own .md file")
                        .clicked()
                    {
                        self.todo.push("export");
                        ui.close();
                    }
                    ui.separator();
                    if crate::ui::menu::item_if(ui, has, "delete", "Delete this note")
                        .on_disabled_hover_text("Write a note first")
                        .clicked()
                    {
                        self.todo.push("delete");
                        ui.close();
                    }
                });
            },
        );
        egui::Panel::bottom(egui::Id::unique("notes_status")).frame(theme::dock_bar()).show(ui, |ui| {
            let muted = |t: String| egui::RichText::new(t).small().color(theme::TEXT_MUTED);
            ui.horizontal(|ui| {
                ui.label(muted(format!("{} notes · {} folders", self.doc.notes.len(), self.all_folders().len())));
                if has {
                    let n = &self.doc.notes[self.cur];
                    ui.label(muted(format!("{} words in this note", n.text.split_whitespace().count())));
                    let (out, back) = (links(&n.text).len(), self.backlinks(self.cur).len());
                    ui.label(muted(format!("{out} links, {back} backlinks")));
                    let folder = if n.folder.trim().is_empty() { "No folder".to_string() } else { n.folder.trim().to_string() };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(muted(format!("{folder} / notes")));
                    });
                }
            });
        });
        crate::ui::dock::movable::host(
            ui,
            "notes_left",
            "notes_left",
            crate::ui::dock::Edge::Left,
            crate::theme::size::DOCK_MEDIUM,
            |ui| {
                crate::ui::dock::show(ui, &spec("notes_left", NOTES_TAB), Default::default(), |ui| {
                    egui::Panel::bottom(egui::Id::unique("notes_left_footer")).frame(theme::flush_dock()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if theme::btn_icon(ui, "plus", theme::SUCCESS, "").on_hover_text("A new note").clicked() {
                                self.todo.push("new");
                            }
                            if theme::btn_icon(ui, "folder", theme::TEXT_SECONDARY, "")
                                .on_hover_text("A folder to group notes. Drag notes onto it")
                                .clicked()
                            {
                                self.new_folder = Some(String::new());
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let del = ui.add_enabled(has, |ui: &mut egui::Ui| theme::btn_icon(ui, "delete", theme::DANGER, ""));
                                if del.on_hover_text("Delete this note").clicked() {
                                    self.todo.push("delete");
                                }
                            });
                        });
                    });
                    theme::fixed_panel(ui, |ui| {
                        ui.add(
                            crate::theme::kit::TextEdit::singleline(&mut self.search)
                                .hint_text("Search notes")
                                .desired_width(f32::INFINITY),
                        );
                        let mut all: BTreeMap<String, usize> = BTreeMap::new();
                        for n in &self.doc.notes {
                            for t in tags(&n.text) {
                                *all.entry(t).or_default() += 1;
                            }
                        }
                        if !all.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for (t, n) in &all {
                                    let on = self.tag.as_ref() == Some(t);
                                    if ui
                                        .add(crate::theme::kit::Button::selectable(
                                            on,
                                            egui::RichText::new(format!("#{t}  {n}")).small().color(tag_colour(t)),
                                        ))
                                        .clicked()
                                    {
                                        self.tag = if on { None } else { Some(t.clone()) };
                                    }
                                }
                            });
                        }
                        if let Some(mut name) = self.new_folder.take() {
                            let e = ui.add(
                                crate::theme::kit::TextEdit::singleline(&mut name)
                                    .id(egui::Id::unique("notes_new_folder"))
                                    .hint_text("Folder name, then Enter")
                                    .desired_width(f32::INFINITY),
                            );
                            let enter = e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if enter {
                                let name = name.trim().to_string();
                                if !name.is_empty() && !self.all_folders().iter().any(|f| f.eq_ignore_ascii_case(&name)) {
                                    self.doc.folders.push(name);
                                }
                            } else if !e.lost_focus() {
                                if !e.has_focus() {
                                    e.request_focus();
                                }
                                self.new_folder = Some(name);
                            }
                        }
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            let shown = self.shown();
                            let f = self.search.trim().to_lowercase();
                            let filtering = !f.is_empty() || self.tag.is_some();
                            if self.doc.notes.is_empty() && self.doc.folders.is_empty() {
                                crate::forge_ui::empty(ui, "plus", "No notes yet", "");
                            }
                            let mut moved: Option<(usize, String)> = None;
                            let mut gone: Option<String> = None;
                            let pinned: Vec<usize> = shown.iter().copied().filter(|i| self.doc.notes[*i].pinned).collect();
                            if !pinned.is_empty() {
                                ui.label(egui::RichText::new("Pinned").small().color(theme::TEXT_MUTED));
                                for i in &pinned {
                                    self.row(ui, *i, &f);
                                }
                                ui.add_space(5.0);
                            }
                            for folder in self.all_folders() {
                                let inside: Vec<usize> = shown
                                    .iter()
                                    .copied()
                                    .filter(|i| !self.doc.notes[*i].pinned && self.doc.notes[*i].folder.trim() == folder)
                                    .collect();
                                if inside.is_empty() && filtering {
                                    continue;
                                }
                                let head = egui::CollapsingHeader::new(
                                    egui::RichText::new(format!("{folder}  {}", inside.len())).color(theme::TEXT_SECONDARY),
                                )
                                .id_salt(("notes_folder", &folder))
                                .default_open(true)
                                .show(ui, |ui| {
                                    for i in &inside {
                                        self.row(ui, *i, &f);
                                    }
                                    if inside.is_empty() {
                                        ui.label(egui::RichText::new("Drag notes here").small().color(theme::TEXT_MUTED));
                                    }
                                });
                                let r = head.header_response;
                                if r.dnd_hover_payload::<NoteDrag>().is_some() {
                                    ui.painter().rect_stroke(r.rect, 4.0, egui::Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Outside);
                                }
                                if let Some(d) = r.dnd_release_payload::<NoteDrag>() {
                                    moved = Some((d.0, folder.clone()));
                                }
                                crate::ui::menu::right_click(&r, |ui| {
                                    if crate::ui::menu::item(ui, "plus", "New note in this folder").clicked() {
                                        self.todo.push("new");
                                        if let Some(i) = inside.first() {
                                            self.cur = *i;
                                        }
                                        ui.close();
                                    }
                                    if crate::ui::menu::item(ui, "delete", "Remove folder (notes are kept)").clicked() {
                                        gone = Some(folder.clone());
                                        ui.close();
                                    }
                                });
                            }
                            let loose: Vec<usize> = shown
                                .iter()
                                .copied()
                                .filter(|i| !self.doc.notes[*i].pinned && self.doc.notes[*i].folder.trim().is_empty())
                                .collect();
                            let in_folder = egui::DragAndDrop::payload::<NoteDrag>(ui.ctx())
                                .is_some_and(|d| self.doc.notes.get(d.0).is_some_and(|n| !n.folder.trim().is_empty()));
                            // A heading only where loose notes would read as part of what is above; never on its own.
                            if in_folder || !loose.is_empty() && (!pinned.is_empty() || !self.all_folders().is_empty()) {
                                let name = if in_folder { "Move out of folders" } else { "Notes" };
                                let r = ui.add(
                                    egui::Label::new(egui::RichText::new(name).small().color(theme::TEXT_MUTED))
                                        .sense(egui::Sense::hover()),
                                );
                                if r.dnd_hover_payload::<NoteDrag>().is_some() {
                                    ui.painter().rect_stroke(
                                        r.rect.expand(3.0),
                                        4.0,
                                        egui::Stroke::new(1.5, theme::ACCENT),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                                if let Some(d) = r.dnd_release_payload::<NoteDrag>() {
                                    moved = Some((d.0, String::new()));
                                }
                            }
                            for i in &loose {
                                self.row(ui, *i, &f);
                            }
                            if let Some((i, to)) = moved
                                && let Some(n) = self.doc.notes.get_mut(i)
                            {
                                n.folder = to;
                            }
                            if let Some(g) = gone {
                                self.doc.folders.retain(|x| *x != g);
                                for n in &mut self.doc.notes {
                                    if n.folder.trim() == g {
                                        n.folder.clear();
                                    }
                                }
                            }
                        });
                    })
                })
            },
        );
        if self.doc.notes.is_empty() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| {
                let r = ui.max_rect();
                match theme::empty_state(ui, r, "No notes yet", "Link notes with [[Note name]].", &["Import a folder…"]) {
                    Some(_) => self.todo.push("import"),
                    None => {}
                }
            });
        } else {
            let (out, back) = (links(&self.doc.notes[self.cur].text), self.backlinks(self.cur));
            let my_tags = tags(&self.doc.notes[self.cur].text);
            let widest = (ui.available_width() - 360.0).clamp(170.0, 360.0);
            if details {
                crate::ui::dock::movable::host(
                    ui,
                    "notes_right",
                    "notes_right",
                    crate::ui::dock::Edge::Right,
                    crate::theme::size::DockSize { max: widest, ..crate::theme::size::DOCK_NARROW },
                    |ui| {
                        crate::ui::dock::show(ui, &spec("notes_right", DETAILS_TAB), Default::default(), |ui| {
                            theme::fixed_panel(ui, |ui| {
                                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                                    let head = |ui: &mut egui::Ui, t: &str, n: usize| {
                                        ui.add_space(crate::theme::size::GAP_M);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(t)
                                                    .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                                                    .color(theme::TEXT),
                                            );
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.label(egui::RichText::new(n.to_string()).small().color(theme::TEXT_MUTED));
                                            });
                                        });
                                    };
                                    let n = &mut self.doc.notes[self.cur];
                                    theme::section(ui, "Properties");
                                    ui.label(egui::RichText::new("Folder").color(theme::TEXT_SECONDARY));
                                    ui.add(
                                        crate::theme::kit::TextEdit::singleline(&mut n.folder)
                                            .hint_text("None")
                                            .desired_width(f32::INFINITY),
                                    );
                                    crate::forge_ui::toggle(ui, &mut n.pinned, "Pinned to the top", "");
                                    head(ui, "Links out", out.len());
                                    if out.is_empty() {
                                        ui.label(
                                            egui::RichText::new("Write [[Another note]] to link to it.").small().color(theme::TEXT_MUTED),
                                        );
                                    }
                                    for l in &out {
                                        let exists = self.find(l).is_some();
                                        if crate::theme::kit::link(
                                            ui,
                                            egui::RichText::new(l).color(if exists { theme::ACCENT } else { theme::TEXT_SECONDARY }),
                                        )
                                        .on_hover_text(if exists { "Open" } else { "Not written yet: click to create it" })
                                        .clicked()
                                        {
                                            go = Some(l.clone());
                                        }
                                    }
                                    head(ui, "Mentioned in", back.len());
                                    if back.is_empty() {
                                        ui.label(egui::RichText::new("No other note links here yet.").small().color(theme::TEXT_MUTED));
                                    }
                                    for i in &back {
                                        let t = self.doc.notes[*i].title.clone();
                                        if crate::theme::kit::link(ui, &t).clicked() {
                                            go = Some(t);
                                        }
                                    }
                                    if !my_tags.is_empty() {
                                        head(ui, "Tags in this note", my_tags.len());
                                        ui.horizontal_wrapped(|ui| {
                                            for t in &my_tags {
                                                if crate::theme::kit::link(ui, format!("#{t}")).clicked() {
                                                    self.tag = Some(t.clone());
                                                }
                                            }
                                        });
                                    }
                                });
                            })
                        })
                    },
                );
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::symmetric(16, 10)))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (label, action, tip) in [
                            ("H", "heading", "Heading level (1, 2, 3, none)"),
                            ("B", "bold", "Bold"),
                            ("I", "italic", "Italic"),
                            ("List", "list", "Bulleted list"),
                            ("Task", "task", "Checkbox"),
                            ("URL", "link", "A web link"),
                            ("[[ ]]", "wiki", "Link to another note"),
                            ("#", "tag", "Tag"),
                        ] {
                            if theme::btn(ui, label).on_hover_text(tip).clicked() {
                                self.todo.push(action);
                            }
                        }
                    });
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut self.doc.notes[self.cur].title)
                            .id(egui::Id::unique("notes_title"))
                            .hint_text("Title")
                            .desired_width(f32::INFINITY)
                            .frame(egui::Frame::NONE)
                            .font(egui::FontId::new(crate::theme::text::TITLE, theme::semibold())),
                    );
                    let (folder, words) = {
                        let n = &self.doc.notes[self.cur];
                        (n.folder.trim().to_string(), n.text.split_whitespace().count())
                    };
                    ui.horizontal(|ui| {
                        let (g, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                        theme::glyph(ui.painter(), "folder", g.center(), theme::TEXT_MUTED);
                        let folder = if folder.is_empty() { "No folder".to_string() } else { folder };
                        ui.label(egui::RichText::new(folder).small().color(theme::TEXT_MUTED));
                        ui.label(egui::RichText::new(format!("{words} words")).small().color(theme::TEXT_MUTED));
                    });
                    ui.separator();
                    let cur = self.cur;
                    let edit = |ui: &mut egui::Ui, s: &mut Self| {
                        egui::ScrollArea::vertical().id_salt("notes_edit").auto_shrink([false, false]).show(ui, |ui| {
                            let id = egui::Id::unique(("notes_text", cur));
                            if s.reselect.take() == Some(cur) {
                                let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                                let at = |i| egui::text::CCursor::new(egui::text::CharIndex(i));
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(at(s.sel.1), at(s.sel.2))));
                                st.store(ui.ctx(), id);
                                ui.memory_mut(|m| m.request_focus(id));
                            }
                            let out = crate::theme::kit::TextEdit::multiline(&mut s.doc.notes[cur].text)
                                .id(id)
                                .desired_width(f32::INFINITY)
                                .desired_rows(26)
                                .frame(egui::Frame::NONE)
                                .font(egui::FontId::monospace(crate::theme::text::BODY))
                                .hint_text("Markdown. [[Another note]] links, #tag tags")
                                .show(ui);
                            if let Some(r) = &out.cursor_range {
                                let (a, b) = (r.primary.index.0, r.secondary.index.0);
                                s.sel = (cur, a.min(b), a.max(b));
                            }
                            if out.response.changed()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift)
                                && let Some(range) = out.cursor_range
                                && let Some((text, to)) = continue_list(&s.doc.notes[cur].text, range.primary.index.0)
                            {
                                s.doc.notes[cur].text = text;
                                let mut st = out.state;
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(
                                    egui::text::CharIndex(to),
                                ))));
                                st.store(ui.ctx(), out.response.id);
                            }
                        });
                    };
                    let read = |ui: &mut egui::Ui, s: &mut Self| {
                        egui::ScrollArea::vertical().id_salt("notes_read").auto_shrink([false, false]).show(ui, |ui| {
                            ui.set_max_width(ui.available_width());
                            let t = s.doc.notes[cur].text.replace("[[", "**").replace("]]", "**");
                            let ctx = ui.ctx().clone();
                            let (imgs, tex) = (&s.imgs, &mut s.tex);
                            if let Some(nth) = crate::ui::markdown::show_rich(
                                ui,
                                &md::parse(&t),
                                &crate::ui::markdown::Look {
                                    size: 14.0,
                                    ink: theme::TEXT,
                                    soft: theme::SEPARATOR,
                                    accent: theme::ACCENT,
                                    panel: theme::DOCK,
                                },
                                &mut |src| Notes::texture(&ctx, imgs, tex, src),
                            ) {
                                s.doc.notes[cur].text = md::toggle_task(&s.doc.notes[cur].text, nth);
                            }
                        });
                    };
                    let view = if self.view == 1 && ui.available_width() < 560.0 { 0 } else { self.view };
                    match view {
                        0 => edit(ui, self),
                        2 => read(ui, self),
                        _ => {
                            ui.columns(2, |c| {
                                edit(&mut c[0], self);
                                read(&mut c[1], self);
                            });
                        }
                    }
                });
        }
        ui.data_mut(|d| d.insert_temp(details_id, details));
        if let Some(t) = go {
            self.open(&t);
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn help(&self) -> &'static str {
        "Notes are Markdown. [[Another note]] links to a note; clicking a link that has no note yet creates it\n\"Mentioned in\" lists the notes that link to the open one\n#word anywhere in a note is a tag; click a tag at the top of the list to see only its notes\nSearch looks through every note's title and text\nFolder groups notes in the list; Pinned keeps one at the top\nImport a folder adds its .md files (an Obsidian vault works); Export writes one .md per note"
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
    fn commands(&self) -> Vec<(String, String)> {
        [("New note", "new"), ("Import a folder of notes", "import"), ("Export notes as files", "export")]
            .iter()
            .map(|(l, i)| (l.to_string(), i.to_string()))
            .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["new", "import", "export"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/notes/tabs/notes/tests.rs"]
mod tests;
