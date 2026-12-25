//! Notes as files: adding Markdown files as notes, and writing every note out as one.
use super::{Note, Notes, same_name};
use crate::modules::{Level, notify, working};
use crate::util::text::pl;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

/// How deep below the chosen folder notes are looked for.
const DEPTH: u8 = 6;

/// A file to write, below the chosen folder.
pub(super) type Out = (PathBuf, Vec<u8>);

/// An export that would replace files: where to, what, and how many.
pub(super) type Asked = (PathBuf, Vec<Out>, usize);

/// What Kiln says it is busy with during an export.
const EXPORTING: &str = "Exporting notes";

/// What became of one added file.
pub(super) enum Took {
    Added,
    /// The same note is here already.
    Same,
    /// The name was taken by other words, so it has a number.
    Numbered,
}

/// The plain parts of a note's folder: nothing that could lead out of the folder written into.
fn parts(folder: &str) -> Vec<String> {
    folder
        .split(['/', '\\'])
        .map(|p| p.replace(|c: char| c.is_control() || "<>:\"|?*".contains(c), "_"))
        .map(|p| p.trim().trim_end_matches('.').to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// A note's title as a file name.
fn file_name(title: &str) -> String {
    let name: String = title.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect();
    if name.trim().is_empty() { "note".into() } else { name.trim().to_string() }
}

/// Every file an export writes: a `.md` for each note, each with a name of its own, and the pictures they show.
pub(super) fn plan(notes: &[Note], imgs: &HashMap<u32, Arc<Vec<u8>>>) -> Vec<Out> {
    let mut out: Vec<Out> = vec![];
    let mut used: HashSet<String> = HashSet::new();
    let mut pictures: HashSet<u32> = HashSet::new();
    for n in notes {
        let folder = parts(&n.folder);
        let dir: PathBuf = folder.iter().collect();
        let base = file_name(&n.title);
        let mut k = 1;
        let path = loop {
            let name = if k == 1 { format!("{base}.md") } else { format!("{base} {k}.md") };
            let path = dir.join(name);
            // Windows takes names that differ only in case for one file.
            if used.insert(path.to_string_lossy().to_lowercase()) {
                break path;
            }
            k += 1;
        };
        let mut text = n.text.clone();
        for (id, bytes) in imgs {
            let tag = format!("](img:{id})");
            if !text.contains(&tag) {
                continue;
            }
            let ext = image::guess_format(bytes).ok().and_then(|f| f.extensions_str().first().copied()).unwrap_or("png");
            text = text.replace(&tag, &format!("]({}img/{id}.{ext})", "../".repeat(folder.len())));
            if pictures.insert(*id) {
                out.push((Path::new("img").join(format!("{id}.{ext}")), bytes.to_vec()));
            }
        }
        out.push((path, text.into_bytes()));
    }
    out
}

/// How many files under `dir` an export would change.
pub(super) fn would_replace(dir: &Path, files: &[Out]) -> usize {
    files.iter().filter(|(p, b)| std::fs::read(dir.join(p)).is_ok_and(|old| old != *b)).count()
}

/// Exports in the background. Answers, and writes nothing, when files there would be replaced.
pub(super) fn export(dir: PathBuf, notes: Vec<Note>, imgs: HashMap<u32, Arc<Vec<u8>>>, ctx: &eframe::egui::Context) -> Receiver<Asked> {
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let working = working(EXPORTING);
        let out = plan(&notes, &imgs);
        match would_replace(&dir, &out) {
            0 => write(&dir, &out),
            // Nobody listens any more when another project was opened: then nothing is written.
            n => drop(tx.send((dir, out, n))),
        }
        drop(working);
        ctx.request_repaint();
    });
    rx
}

pub(super) fn write_later(dir: PathBuf, files: Vec<Out>) {
    std::thread::spawn(move || {
        let _working = working(EXPORTING);
        write(&dir, &files);
    });
}

fn write(dir: &Path, files: &[Out]) {
    for (path, bytes) in files {
        if let Err(e) = crate::util::files::save_file(dir.join(path), bytes) {
            notify(Level::Error, format!("Could not write {}: {e}", dir.join(path).display()));
            return;
        }
    }
    let notes = files.iter().filter(|(p, _)| p.extension().is_some_and(|x| x == "md")).count();
    notify(Level::Success, pl(format!("Wrote {notes} note(s) to {}", dir.display())));
}

fn walk(d: &Path, out: &mut Vec<PathBuf>, unread: &mut Vec<PathBuf>, depth: u8) {
    let Ok(rd) = std::fs::read_dir(d) else {
        unread.push(d.to_path_buf());
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
            continue;
        }
        if p.is_dir() {
            if depth < DEPTH {
                walk(&p, out, unread, depth + 1);
            } else {
                unread.push(p);
            }
        } else if p.extension().is_some_and(|x| x == "md" || x == "markdown" || x == "txt") {
            out.push(p);
        }
    }
}

impl Notes {
    /// Adds a note from a file. A note is never written over: other words under a taken name get a number.
    pub(super) fn take_note(&mut self, title: &str, folder: &str, text: String) -> (usize, Took) {
        let mut name = title.to_string();
        let mut k = 1;
        loop {
            let there = self.doc.notes.iter().position(|n| n.folder.trim() == folder && same_name(&n.title, &name));
            match there {
                None => break,
                Some(i) if self.doc.notes[i].text == text => return (i, Took::Same),
                Some(_) => {}
            }
            k += 1;
            name = format!("{title} {k}");
        }
        let note = Note { title: name, folder: folder.to_string(), text, ..Note::default() };
        (self.push_note(note), if k == 1 { Took::Added } else { Took::Numbered })
    }

    pub(super) fn import_dir(&mut self, root: &Path) {
        let (mut files, mut skipped) = (vec![], vec![]);
        walk(root, &mut files, &mut skipped, 0);
        files.sort();
        let (mut added, mut numbered, mut same) = (0, 0, 0);
        for p in files {
            let Ok(text) = std::fs::read_to_string(&p) else {
                skipped.push(p);
                continue;
            };
            let title = p.file_stem().map_or_else(String::new, |s| s.to_string_lossy().to_string());
            // Folders are written with "/" on every system.
            let folder = p
                .parent()
                .and_then(|d| d.strip_prefix(root).ok())
                .map_or_else(String::new, |d| d.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
            match self.take_note(&title, &folder, text).1 {
                Took::Added => added += 1,
                Took::Numbered => numbered += 1,
                Took::Same => same += 1,
            }
        }
        if added + numbered + same + skipped.len() == 0 {
            notify(Level::Warn, "No .md or .txt files in that folder");
            return;
        }
        let mut words = pl(format!("Added {} note(s) from {}", added + numbered, root.display()));
        if numbered > 0 {
            words.push_str(&format!(". {numbered} got a number, as the name was taken"));
        }
        if same > 0 {
            words.push_str(&format!(". {same} already here"));
        }
        if !skipped.is_empty() {
            let names: Vec<String> = skipped.iter().map(|p| p.strip_prefix(root).unwrap_or(p).display().to_string()).collect();
            words.push_str(&format!(". Could not read: {}", names.join(", ")));
        }
        notify(if skipped.is_empty() { Level::Success } else { Level::Warn }, words);
    }
}
