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
mod files;
mod format;
use format::*;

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
    /// Stays with the note for its whole life: the editor's caret and undo, and links opened by place, go by it.
    id: u64,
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

/// Whether two names are the same to Kiln: case does not count, in any alphabet.
fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// `text` with every link to `old` pointing at `new`; `None` when it has none.
fn retarget(text: &str, old: &str, new: &str) -> Option<String> {
    let mut out = text.to_string();
    for (at, name) in md::wiki_links(text).into_iter().rev() {
        if same_name(name, old) {
            out.replace_range(at, &format!("[[{new}]]"));
        }
    }
    (out != text).then_some(out)
}

pub fn links(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (_, n) in md::wiki_links(text) {
        if !out.iter().any(|x| same_name(x, n)) {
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
    /// The id the next new note gets; it only goes up, so an id is never used twice.
    next_id: u64,
    /// The note whose name is being typed, and what it was called before.
    renaming: Option<(u64, String)>,
    /// A folder chosen for an export that would replace files: asked about before writing.
    replace: Option<files::Asked>,
    /// An export being worked out in the background: it answers when it would replace files.
    exporting: Option<std::sync::mpsc::Receiver<files::Asked>>,
    index: Index,
    search: String,
    tag: Option<String>,
    view: u8,
    /// The editor's selection: the id of the note it was made in, then its two ends in characters.
    sel: (u64, usize, usize),
    /// The note whose editor still has to be given `sel`, after a format button changed its text.
    reselect: Option<u64>,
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

/// Each note's tags, links and lower-case words, read again only when a note changed.
#[derive(Default)]
struct Index {
    of: Vec<Note>,
    tags: Vec<Vec<String>>,
    links: Vec<Vec<String>>,
    words: Vec<(String, String)>,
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
        let caret = (self.sel.0 == self.doc.notes[at].id).then_some(self.sel.2);
        let t = &mut self.doc.notes[at].text;
        // Under the line the caret is in, else at the end of the note. A picture is a line of its own.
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
            next_id: 1,
            renaming: None,
            replace: None,
            exporting: None,
            index: Index::default(),
            search: String::new(),
            tag: None,
            view: 1,
            // No note yet: nothing has a caret.
            sel: (u64::MAX, 0, 0),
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
        self.doc.notes.iter().position(|n| same_name(&n.title, title))
    }
    /// Gives every note without an id of its own one.
    fn number(&mut self) {
        let mut next = self.doc.notes.iter().map(|n| n.id + 1).max().unwrap_or(1).max(self.next_id);
        let mut seen = std::collections::HashSet::new();
        for n in &mut self.doc.notes {
            if n.id == 0 || !seen.insert(n.id) {
                n.id = next;
                seen.insert(next);
                next += 1;
            }
        }
        self.next_id = next;
    }
    fn push_note(&mut self, note: Note) -> usize {
        self.doc.notes.push(Note { id: 0, ..note });
        self.number();
        self.doc.notes.len() - 1
    }
    fn open(&mut self, title: &str) {
        self.cur = match self.find(title) {
            Some(i) => i,
            None => {
                let folder = self.doc.notes.get(self.cur).map_or_else(String::new, |n| n.folder.clone());
                self.push_note(Note { title: title.trim().to_string(), folder, ..Note::default() })
            }
        };
    }
    /// Once a new name is finished, the links to the old one follow it.
    fn finish_rename(&mut self) {
        let Some((id, old)) = self.renaming.take() else { return };
        let Some(i) = self.doc.notes.iter().position(|n| n.id == id) else { return };
        let new = self.doc.notes[i].title.trim().to_string();
        let others = |name: &str| self.doc.notes.iter().enumerate().any(|(k, n)| k != i && same_name(&n.title, name));
        // Links to a name another note still has keep pointing there.
        if old.trim().is_empty() || new.is_empty() || same_name(&old, &new) || others(&old) {
            return;
        }
        if others(&new) {
            notify(Level::Warn, format!("Another note is already called “{new}”, so links to “{old}” were left as they are"));
            return;
        }
        for n in &mut self.doc.notes {
            if let Some(text) = retarget(&n.text, &old, &new) {
                n.text = text;
            }
        }
    }
    fn index(&mut self) -> &Index {
        if self.index.of != self.doc.notes {
            let notes = &self.doc.notes;
            self.index = Index {
                of: notes.clone(),
                tags: notes.iter().map(|n| tags(&n.text)).collect(),
                links: notes.iter().map(|n| links(&n.text)).collect(),
                words: notes.iter().map(|n| (n.title.to_lowercase(), n.text.to_lowercase())).collect(),
            };
        }
        &self.index
    }
    fn backlinks(&mut self, i: usize) -> Vec<usize> {
        let Some(t) = self.doc.notes.get(i).map(|n| n.title.clone()) else { return vec![] };
        let found = &self.index().links;
        (0..found.len()).filter(|k| *k != i && found[*k].iter().any(|l| same_name(l, &t))).collect()
    }
    fn shown(&mut self) -> Vec<usize> {
        let f = self.search.trim().to_lowercase();
        self.index();
        let index = &self.index;
        let mut v: Vec<usize> = (0..self.doc.notes.len())
            .filter(|i| {
                let (title, text) = &index.words[*i];
                (f.is_empty() || title.contains(&f) || text.contains(&f)) && self.tag.as_ref().is_none_or(|t| index.tags[*i].contains(t))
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
        if !name.is_empty() && !self.all_folders().iter().any(|f| same_name(f, name)) {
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
                crate::ui::files::pick_folder("notes_out", || {
                    crate::ui::files::Dialog::new().set_title("Folder to write the notes into, one .md each")
                });
            }
            "picture" => crate::ui::files::pick("notes_picture", || {
                let dialog = crate::ui::files::Dialog::new().set_title("Picture to put in the note");
                dialog.add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "heading" | "bold" | "italic" | "list" | "task" | "quote" | "code" | "table" | "link" | "wiki" | "tag" => {
                let Some(id) = self.doc.notes.get(self.cur).map(|n| n.id) else { return };
                let sel = if self.sel.0 == id { (self.sel.1, self.sel.2) } else { (0, 0) };
                // Read shows no source: a change to it comes with the source in sight, as an added picture does.
                if self.view == 2 {
                    self.view = 1;
                }
                let n = &mut self.doc.notes[self.cur];
                let (text, to) = if matches!(what, "heading" | "bold" | "italic" | "link") {
                    format_at(&n.text, sel, what)
                } else if matches!(what, "list" | "task" | "quote" | "code" | "table" | "wiki") {
                    block_at(&n.text, sel, what)
                } else {
                    let mut chars: Vec<char> = n.text.chars().collect();
                    let at = sel.0.min(chars.len());
                    chars.insert(at, '#');
                    (chars.into_iter().collect(), (at + 1, at + 1))
                };
                n.text = text;
                self.sel = (id, to.0, to.1);
                self.reselect = Some(id);
            }
            _ => {}
        }
    }
    /// The Markdown of the open note.
    fn edit_pane(&mut self, ui: &mut egui::Ui) {
        let cur = self.cur;
        page(ui, "notes_edit", |ui| {
            let note = self.doc.notes[cur].id;
            let id = egui::Id::unique(("notes_text", note));
            let jumped = self.jump.and_then(|k| md::headings(&self.doc.notes[cur].text).get(k).map(|h| h.end));
            if let Some(end) = jumped {
                self.sel = (note, end, end);
                self.reselect = Some(note);
            }
            if self.reselect.take() == Some(note) {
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
                // The whole page takes a click, not only the lines written so far.
                .min_size(egui::vec2(0.0, ui.min_size().y))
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
                self.sel = (note, a.min(b), a.max(b));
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
                theme::fact(ui, "folders", crate::util::text::pl(format!("{} folder(s)", self.all_folders().len())));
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
    /// The open notes as tabs. A tab that is closed stays in the Notes panel, and
    /// new notes are made there: the bar has no + of its own.
    fn note_tabs(&mut self, ui: &mut egui::Ui) {
        use crate::ui::open_items::{self, Item, Picture, Strip};
        let keys = open_items::by_name(self.doc.notes.iter().map(|n| n.title.as_str()));
        let cur = keys.get(self.cur).cloned();
        open_items::settle(&mut self.tabs, &keys, cur.as_ref());
        let notes = &self.doc.notes;
        let strip = Strip { id: "note_tabs", thing: "note", open: &mut self.tabs, cur };
        let out = strip.show(
            ui,
            |k| {
                let n = &notes[keys.iter().position(|o| o == k)?];
                Some(Item { name: n.title.clone(), tip: n.folder.clone(), unsaved: false, picture: Picture::Glyph("note") })
            },
            |_| (),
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
        let open = self.doc.notes.get(cur).map(|n| n.id);
        let had: Vec<u64> = self.doc.notes.iter().map(|n| n.id).collect();
        self.load_entries(e, cx);
        // A note that came back is shown; else the one that was open stays.
        let back = self.doc.notes.iter().position(|n| !had.contains(&n.id));
        self.cur = back
            .or_else(|| self.doc.notes.iter().position(|n| Some(n.id) == open))
            .unwrap_or(cur)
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
        self.cur = self.take_note(&title, "", text).0;
        true
    }
    fn id(&self) -> &'static str {
        actions::TAB
    }
    fn run(&mut self, action: &crate::ui::actions::Action, _cx: &mut TabCtx) {
        self.todo.push(action.id);
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let n = |t: &str, f: &str, x: &str| Note { title: t.into(), folder: f.into(), text: x.into(), ..Note::default() };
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
        self.number();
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
        if let Some(dir) = crate::ui::files::take("notes_out") {
            self.exporting = Some(files::export(dir, self.doc.notes.clone(), self.imgs.clone(), ui.ctx()));
        }
        match self.exporting.as_ref().map(|job| job.try_recv()) {
            Some(Ok(asked)) => (self.replace, self.exporting) = (Some(asked), None),
            // Written, with nothing to ask.
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => self.exporting = None,
            _ => {}
        }
        if let Some((dir, _, n)) = &self.replace {
            let question = crate::util::text::pl(format!("{n} file(s) in {} will be replaced by the notes.", dir.display()));
            match crate::ui::dialog::confirm(ui.ctx(), "Replace files?", question, "Replace") {
                crate::ui::dialog::Answer::Waiting => {}
                answer => {
                    let asked = self.replace.take().filter(|_| answer == crate::ui::dialog::Answer::Main);
                    if let Some((dir, out, _)) = asked {
                        files::write_later(dir, out);
                    }
                }
            }
        }
        self.number();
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
        if self.renaming.is_some() && !ui.memory(|m| m.has_focus(egui::Id::unique("notes_title"))) {
            self.finish_rename();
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
        for n in &mut self.doc.notes {
            n.folder = n.folder.replace('\\', "/");
        }
        self.number();
        self.seen = self.doc.clone();
        self.rev += 1;
        self.cur = 0;
        self.renaming = None;
        self.replace = None;
        self.exporting = None;
        self.sel = (u64::MAX, 0, 0);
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
