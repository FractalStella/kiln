use super::{Code, Row, docks, panels, tree};
use crate::lang::dot_ember;
use crate::ui::code::text::hash_of;
use crate::ui::dialog::{self, Answer, Dialog};
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers, RichText};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[allow(unused_imports)]
pub use crate::ui::code::find::{FindBar, Query, find_all, pattern, replace_all};

const MOST_ROWS: usize = 2000;
/// In the empty field for the name of a file.
const FILE_EXAMPLE: &str = "e.g. player_jump.gd";
const NEW_FILE_EXAMPLE: &str = "e.g. player_jump.gd or enemies/bat.gd";
const NAME_RULE: &str = "A name cannot be empty or hold a slash";
const PLACE_RULE: &str = "Type a name, with folders before it if you like: enemies/bat.gd";

#[derive(Default)]
pub struct FolderSearch {
    pub q: Query,
    /// The search field takes the keyboard at the next frame.
    pub focus: bool,
    pub rows: Vec<Row>,
    /// The search that found the rows: the fields can say something else by now.
    pub found: Query,
    /// The rows a replace leaves alone.
    pub skipped: HashSet<usize>,
    /// The text each row was found in: a file that changed since then is not replaced by line number.
    pub texts: HashMap<PathBuf, u64>,
    pub note: String,
    job: Option<SearchJob>,
}

/// A search of every file running in the background.
struct SearchJob {
    result: std::sync::mpsc::Receiver<(Vec<Row>, HashMap<PathBuf, u64>)>,
    stop: Arc<AtomicBool>,
    done: Arc<AtomicUsize>,
    total: usize,
    /// Files of Kiln's modules, which are left out.
    left_out: usize,
}

impl Drop for SearchJob {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl FolderSearch {
    /// What a replace does to the rows: their own search, with the text to put there now.
    fn replacement(&self) -> Query {
        Query { with: self.q.with.clone(), ..self.found.clone() }
    }
}

/// A text file as it is on disk; none for other files and very big ones.
fn read_text(file: &Path) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    if bytes.len() > 4_000_000 || bytes.iter().take(2048).any(|b| *b == 0) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// How a found line is drawn: without its indent, and not longer than a row can show.
fn shown(line: &str) -> String {
    line.trim().chars().take(200).collect()
}

fn counted(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// The lines of `text` with a match. Each row has its whole line.
pub fn search_text(file: &Path, text: &str, q: &Query) -> Vec<Row> {
    let Ok(re) = pattern(q) else { return vec![] };
    if q.text.is_empty() {
        return vec![];
    }
    let row = |(i, line): (usize, &str)| {
        let m = re.find(line)?;
        Some(Row { file: file.to_path_buf(), line: i, col: line[..m.start()].chars().count(), text: line.to_string(), warn: false })
    };
    text.lines().enumerate().filter_map(row).collect()
}

/// `text` with the matches in these lines replaced, and how many there were.
pub fn replace_in_lines(text: &str, lines: &HashSet<usize>, q: &Query) -> (String, usize) {
    let mut count = 0;
    let out: Vec<String> = text
        .split('\n')
        .enumerate()
        .map(|(i, line)| {
            if !lines.contains(&i) {
                return line.to_string();
            }
            // The search does not see the \r of a Windows line ending, and it stays.
            let (line, end) = line.strip_suffix('\r').map_or((line, ""), |line| (line, "\r"));
            let (new, n) = replace_all(line, q);
            count += n;
            new + end
        })
        .collect();
    (out.join("\n"), count)
}

pub fn template_for(root: &Path, file: &Path) -> String {
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "cs" => {
            let mut ns: Vec<String> = vec![crate::csharp::identifier(
                &root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "App".into()),
            )];
            if let Some(dir) = file.parent().and_then(|p| p.strip_prefix(root).ok()) {
                ns.extend(dir.components().map(|c| crate::csharp::identifier(&c.as_os_str().to_string_lossy())));
            }
            let name = crate::csharp::identifier(&stem);
            let kind = if name.len() > 1 && name.starts_with('I') && name.chars().nth(1).is_some_and(|c| c.is_uppercase()) {
                "interface"
            } else {
                "class"
            };
            format!("namespace {};\n\npublic {kind} {name}\n{{\n}}\n", ns.join("."))
        }
        "gd" => "extends Node\n".into(),
        dot_ember::EXT => dot_ember::template(&stem, "Node", 0),
        _ => String::new(),
    }
}

pub fn valid_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && n != "." && n != ".." && !n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
}

/// A name that may stand in folders, which are made with it: `enemies/bat.gd`.
fn valid_place(name: &str) -> bool {
    name.trim().split('/').all(valid_name)
}

#[derive(Clone, Debug, PartialEq)]
pub enum FileAsk {
    NewFile(PathBuf, String),
    NewFolder(PathBuf, String),
    Rename(PathBuf, String),
    Delete(PathBuf),
}

impl Code {
    pub(super) fn search_keys(&mut self, ctx: &egui::Context) {
        let kc = |m: Modifiers, k: Key| super::take_key(ctx, m, k);
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::F) {
            self.find_everywhere();
        }
        if kc(Modifiers::COMMAND, Key::H) || kc(Modifiers::COMMAND, Key::R) {
            let q = self.find.as_ref().map(|f| f.q.clone()).unwrap_or_default();
            self.find = Some(FindBar { q, replacing: true, line_mode: false, focus: true });
        }
        // With the bar open, F3 goes to the next match.
        if self.find.is_none() && (kc(Modifiers::NONE, Key::F3) || kc(Modifiers::SHIFT, Key::F3)) {
            self.find = Some(FindBar { q: Query::default(), replacing: false, line_mode: false, focus: true });
        }
    }

    /// Opens the Search panel on every file, with what is typed in the file's own find bar.
    pub(super) fn find_everywhere(&mut self) {
        if let Some(bar) = self.find.as_ref().filter(|bar| !bar.q.text.is_empty() && !bar.line_mode) {
            self.folder.q = bar.q.clone();
        }
        self.folder.focus = true;
        self.show_panel(docks::SEARCH);
    }

    pub(super) fn find_bar(&mut self, ui: &mut egui::Ui) {
        if self.find.is_none() {
            return;
        }
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let mut t = crate::ui::code::find::Target { text: &mut d.text, cursor: &mut d.cursor, goto: &mut d.goto, select: &mut d.select };
        let mut everywhere = false;
        let find = &mut self.find;
        let message = ui
            .horizontal_top(|ui| {
                ui.add_space(theme::size::INSET);
                let message = ui.vertical(|ui| crate::ui::code::find::bar_ui(ui, find, &mut t, egui::Id::unique("code_find_bar"))).inner;
                everywhere = theme::quiet_button(ui, "Find in every file", "Ctrl+Shift+F").clicked();
                message
            })
            .inner;
        self.output.extend(message);
        if everywhere {
            self.find_everywhere();
        }
    }

    /// The text of an open tab, saved or not, else the file.
    pub(super) fn text_now(&self, file: &Path) -> Option<String> {
        self.docs.iter().find(|d| d.path == file).map(|d| d.text.clone()).or_else(|| read_text(file))
    }

    pub(super) fn find_in_folder(&mut self) {
        self.folder.rows.clear();
        self.folder.skipped.clear();
        self.folder.texts.clear();
        self.folder.found = self.folder.q.clone();
        // One list of results at a time.
        self.found_title.clear();
        self.found.clear();
        // Not the files of Kiln's modules: a word replaced in one could make it unreadable.
        let (kiln, files): (Vec<PathBuf>, Vec<PathBuf>) = self.all_files().into_iter().partition(|f| crate::suite::is_project(f));
        // An open tab is searched as it stands, saved or not.
        let open: HashMap<PathBuf, String> = self.docs.iter().map(|d| (d.path.clone(), d.text.clone())).collect();
        let q = self.folder.q.clone();
        let (tx, result) = std::sync::mpsc::channel();
        let (stop, done) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        self.folder.job = Some(SearchJob { result, stop: stop.clone(), done: done.clone(), total: files.len(), left_out: kiln.len() });
        std::thread::spawn(move || {
            let (mut rows, mut texts) = (Vec::new(), HashMap::new());
            for file in files {
                if stop.load(Ordering::Relaxed) || rows.len() >= MOST_ROWS {
                    break;
                }
                done.fetch_add(1, Ordering::Relaxed);
                let Some(text) = open.get(&file).cloned().or_else(|| read_text(&file)) else { continue };
                let found = search_text(&file, &text, &q);
                if !found.is_empty() {
                    texts.insert(file, hash_of(&text));
                }
                rows.extend(found);
            }
            rows.truncate(MOST_ROWS);
            let _ = tx.send((rows, texts));
        });
        // Tests look at the rows at once.
        if cfg!(test) {
            self.take_found(true);
        }
    }

    fn take_found(&mut self, wait: bool) {
        let Some(job) = &self.folder.job else { return };
        let found = if wait { job.result.recv().ok() } else { job.result.try_recv().ok() };
        let Some((rows, texts)) = found else { return };
        let left_out = job.left_out;
        self.folder.job = None;
        self.folder.note = match rows.len() {
            MOST_ROWS => crate::util::text::pl(format!("The first {MOST_ROWS} line(s): narrow the search to see the others")),
            n => counted(n, "line"),
        };
        if left_out > 0 {
            self.folder.note += &format!(". {} left out", counted(left_out, "Kiln project file"));
        }
        (self.folder.rows, self.folder.texts) = (rows, texts);
    }

    pub(super) fn pump_search(&mut self, ctx: &egui::Context) {
        if self.folder.job.is_some() {
            self.take_found(false);
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    pub(super) fn replace_in_folder(&mut self) {
        let mut files: BTreeMap<PathBuf, HashSet<usize>> = BTreeMap::new();
        for (_, row) in self.folder.rows.iter().enumerate().filter(|(i, _)| !self.folder.skipped.contains(i)) {
            files.entry(row.file.clone()).or_default().insert(row.line);
        }
        let q = self.folder.replacement();
        let (mut changed, mut stale, mut failed) = (0, 0, 0);
        let mut written = vec![];
        for (file, lines) in files {
            let text = self.text_now(&file).filter(|text| self.folder.texts.get(&file) == Some(&hash_of(text)));
            let Some(text) = text else {
                stale += 1;
                continue;
            };
            let (new, n) = replace_in_lines(&text, &lines, &q);
            match self.change_file(&file, new) {
                Ok(file) => written.push(file),
                Err(e) => {
                    self.output.push(format!("{} was not changed: {e:#}", file.display()));
                    failed += 1;
                    continue;
                }
            }
            changed += n;
        }
        self.changed_together(written);
        let mut note =
            format!("Changed {}", if changed == 1 { "1 match".into() } else { crate::util::text::pl(format!("{changed} match(es)")) });
        if stale > 0 {
            note += &format!(". {} left alone, changed since the search: find again", counted(stale, "file"));
        }
        if failed > 0 {
            note += &format!(". {} could not be written, see Output", counted(failed, "file"));
        }
        self.folder.note = note;
        self.folder.rows.clear();
        self.folder.skipped.clear();
    }

    pub(super) fn folder_search_ui(&mut self, ui: &mut egui::Ui) {
        let mut go = false;
        let mut replace = false;
        ui.horizontal(|ui| {
            let r = ui.add(crate::theme::kit::TextEdit::search(&mut self.folder.q.text, "Find in every file").desired_width(260.0));
            if std::mem::take(&mut self.folder.focus) {
                crate::theme::kit::focus_all(ui.ctx(), r.id);
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                go = true;
            }
            crate::theme::kit::toggle_value(ui, &mut self.folder.q.case, "Aa").on_hover_text("Match case");
            crate::theme::kit::toggle_value(ui, &mut self.folder.q.word, "W").on_hover_text("Whole word");
            crate::theme::kit::toggle_value(ui, &mut self.folder.q.regex, ".*").on_hover_text("Regular expression");
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.folder.q.with).desired_width(200.0).hint_text("Replace with"));
            if crate::theme::btn(ui, "Find").clicked() {
                go = true;
            }
            // Replace works on the rows in view: not while the places of a language search stand there instead.
            let ticked = if self.found_title.is_empty() { self.folder.rows.len() - self.folder.skipped.len() } else { 0 };
            let label = match (ticked, self.folder.q.with.is_empty()) {
                (0, _) => "Replace".to_string(),
                (n, true) => format!("Delete the matches in {}", counted(n, "line")),
                (n, false) => format!("Replace in {}", counted(n, "line")),
            };
            let why = if self.found_title.is_empty() {
                "Find something first, and leave a line ticked"
            } else {
                "Press Find first: these places come from another search"
            };
            if ui.add_enabled(ticked > 0, crate::theme::kit::Button::new(label)).on_disabled_hover_text(why).clicked() {
                replace = true;
            }
        });
        if !self.folder.note.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.folder.note).color(theme::TEXT_MUTED)).wrap());
        }
        if go {
            if let Err(e) = pattern(&self.folder.q) {
                self.folder.note = format!("{e:#}").lines().last().unwrap_or("bad pattern").to_string();
            } else {
                self.find_in_folder();
            }
        }
        if let Some(job) = &self.folder.job {
            let words = crate::util::text::pl(format!("Searching: {} of {} file(s)", job.done.load(Ordering::Relaxed), job.total));
            let mut stop = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new(words).color(theme::TEXT_MUTED));
                stop = theme::quiet_button(ui, "Stop", "Stop searching").clicked();
            });
            if stop {
                self.folder.job = None;
                self.folder.note = "Stopped".into();
            }
        }
        if replace {
            self.replace_in_folder();
        }
        if !self.found_title.is_empty() {
            self.found_ui(ui);
            return;
        }
        let root = self.root.clone().unwrap_or_default();
        let mut jump: Option<(PathBuf, usize, usize)> = None;
        egui::ScrollArea::vertical().id_salt("code_folder_search").auto_shrink([false, false]).show(ui, |ui| {
            let replacing = !self.folder.q.with.is_empty();
            let q = self.folder.replacement();
            for (i, r) in self.folder.rows.iter().enumerate() {
                let label = format!("{}:{}  {}", tree::relative(&root, &r.file), r.line + 1, shown(&r.text));
                let mut ticked = !self.folder.skipped.contains(&i);
                let line = ui.horizontal(|ui| {
                    let tick = crate::theme::kit::checkbox(ui, &mut ticked, "").on_hover_ui(|ui| {
                        ui.label(format!("Change this line too. It becomes:\n{}", shown(&replace_all(&r.text, &q).0)));
                    });
                    crate::theme::named(tick, "Change this line too");
                    ui.vertical(|ui| {
                        let found = ui.add(
                            egui::Label::new(RichText::new(label).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY))
                                .sense(egui::Sense::click())
                                .truncate(),
                        );
                        if replacing {
                            // The line keeps its place when it is not ticked or out of view, so the rows never jump.
                            let next = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(1.0, crate::theme::text::BODY * 2.0));
                            let after = match ticked && ui.is_rect_visible(next) {
                                true => format!("becomes  {}", shown(&replace_all(&r.text, &q).0)),
                                false => " ".into(),
                            };
                            ui.add(
                                egui::Label::new(RichText::new(after).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED)).truncate(),
                            );
                        }
                        found
                    })
                    .inner
                });
                if ticked {
                    self.folder.skipped.remove(&i);
                } else {
                    self.folder.skipped.insert(i);
                }
                if line.inner.clicked() {
                    jump = Some((r.file.clone(), r.line, r.col));
                }
            }
        });
        if let Some((f, l, c)) = jump {
            self.open_file(&f, Some((l, c)));
        }
    }

    /// The places a language search found, in the same panel: its title, a way back to the text search, and the rows.
    fn found_ui(&mut self, ui: &mut egui::Ui) {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.found_title).size(crate::theme::text::BODY).color(theme::TEXT));
            close = theme::icon_btn(ui, "clear", "Clear these results").clicked();
        });
        if self.found.is_empty() {
            panels::hint(ui, "Nothing found");
        }
        let root = self.root.clone().unwrap_or_default();
        let jump = egui::ScrollArea::vertical()
            .id_salt("code_found")
            .auto_shrink([false, false])
            .show(ui, |ui| panels::place_rows(ui, &root, &self.found, |_| theme::TEXT_SECONDARY))
            .inner;
        self.go_to(jump);
        if close {
            self.found_title.clear();
            self.found.clear();
        }
    }

    pub(super) fn tree_action(&mut self, ctx: &egui::Context, path: &Path, dir: bool, id: &str) {
        let folder = if dir { path.to_path_buf() } else { path.parent().map(Path::to_path_buf).unwrap_or_default() };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.file_ask = match id {
            "new_file" => Some(FileAsk::NewFile(folder, String::new())),
            "new_folder" => Some(FileAsk::NewFolder(folder, String::new())),
            "rename" => Some(FileAsk::Rename(path.to_path_buf(), name)),
            "delete" => Some(FileAsk::Delete(path.to_path_buf())),
            "copy_path" => {
                ctx.copy_text(path.display().to_string());
                None
            }
            "reveal" => {
                let _ = crate::open_target::open_target(&folder.display().to_string());
                None
            }
            "terminal_here" => {
                self.term_dir = Some(folder);
                self.show_panel(docks::TERMINAL);
                None
            }
            _ => None,
        };
    }

    pub(super) fn file_window(&mut self, ctx: &egui::Context) {
        let Some(mut ask) = self.file_ask.clone() else { return };
        let ask_name = |title: &str, name: &mut String, example: &str, verb: &str, valid: fn(&str) -> bool, rule: &str| {
            Dialog::new(title).main(verb).show(ctx, |ui, buttons| {
                ui.add(crate::theme::kit::TextEdit::singleline(name).hint_text(example).desired_width(f32::INFINITY));
                buttons.off_when(!valid(name), rule);
            })
        };
        let answer = match &mut ask {
            FileAsk::NewFile(_, name) => ask_name("New file", name, NEW_FILE_EXAMPLE, "Create", valid_place, PLACE_RULE),
            FileAsk::NewFolder(_, name) => ask_name("New folder", name, "e.g. enemies", "Create", valid_place, PLACE_RULE),
            FileAsk::Rename(_, name) => ask_name("Rename", name, FILE_EXAMPLE, "Rename", valid_name, NAME_RULE),
            FileAsk::Delete(p) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let unsaved = self.docs.iter().filter(|d| d.dirty() && d.path.starts_with(p.as_path())).count();
                let mut question = "It is deleted from this computer for good.".to_string();
                if unsaved > 0 {
                    question += &format!(" {} with unsaved text: the text stays open in its tab.", counted(unsaved, "file"));
                }
                dialog::confirm(ctx, &format!("Delete {name}?"), question, "Delete")
            }
        };
        let mut close = answer == Answer::Cancel;
        if answer == Answer::Main {
            let result: anyhow::Result<()> = match &ask {
                FileAsk::NewFile(dir, name) => {
                    let p = dir.join(name.trim());
                    if p.exists() {
                        Err(anyhow::anyhow!("That name is taken"))
                    } else {
                        let root = self.root.clone().unwrap_or_default();
                        p.parent()
                            .map_or(Ok(()), std::fs::create_dir_all)
                            .and_then(|()| std::fs::write(&p, template_for(&root, &p)))
                            .map(|_| {
                                if self.open_file(&p, None) {
                                    // The typing goes on in the new file, under what it starts with.
                                    let doc = &mut self.docs[self.cur];
                                    let end = doc.text.chars().count();
                                    doc.select = Some((end, end));
                                }
                            })
                            .map_err(anyhow::Error::from)
                    }
                }
                FileAsk::NewFolder(dir, name) => std::fs::create_dir_all(dir.join(name.trim())).map_err(anyhow::Error::from),
                FileAsk::Rename(p, name) => {
                    let to = p.with_file_name(name.trim());
                    // On Windows a name that only changes case is the file itself, not a taken name.
                    let same_file = cfg!(windows) && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name.trim()));
                    if to.exists() && !same_file {
                        Err(anyhow::anyhow!("That name is taken"))
                    } else {
                        std::fs::rename(p, &to).map(|_| self.renamed_on_disk(p, &to)).map_err(anyhow::Error::from)
                    }
                }
                FileAsk::Delete(p) => {
                    let gone = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
                    gone.map(|_| self.deleted_on_disk(p)).map_err(anyhow::Error::from)
                }
            };
            match result {
                Ok(()) => close = true,
                Err(e) => self.say(format!("{e:#}")),
            }
            self.cur = self.cur.min(self.docs.len().saturating_sub(1));
            self.refresh_tree();
        }
        self.file_ask = if close { None } else { Some(ask) };
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/search/tests.rs"]
mod tests;
