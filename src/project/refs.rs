use crate::modules::{Level, notify};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::Mutex,
};

const TEXT_EXTENSIONS: &[&str] = &[
    "tscn",
    "tres",
    "gd",
    "kn",
    "ember",
    "cs",
    "cfg",
    "kgame",
    "json",
    "inkjson",
    "import",
    "gdshader",
    "gdshaderinc",
    "md",
    "txt",
    "csv",
];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    crate::util::files::files_into(dir, &crate::util::files::not_source, &|p| crate::util::files::has_ext(p, TEXT_EXTENSIONS), out)
}

/// Rewrites the path `old`. For a `folder` that is the path itself and all that is in it, but not what only begins with
/// the same name: `res://player.gd` stays when `res://player` moves.
pub fn replace_path_in_text(text: &str, old: &str, new: &str, folder: bool) -> String {
    let goes_on = |next: char| match folder {
        // Names may have any other character in them.
        true => !matches!(next, '/' | '"' | '\'' | '\\' | '\r' | '\n'),
        false => next.is_alphanumeric() || next == '_' || next == '-',
    };
    let mut out: String = String::with_capacity(text.len());
    let mut rest: &str = text;
    while let Some(at) = rest.find(old) {
        let end: usize = at + old.len();
        let boundary: bool = !rest[end..].chars().next().is_some_and(goes_on);
        out.push_str(&rest[..at]);
        out.push_str(if boundary { new } else { old });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Project files (outside `target`) that mention `target` by its res:// path.
pub fn users_of(project: &Path, target: &Path) -> Vec<PathBuf> {
    let Ok(rel) = target.strip_prefix(project) else { return vec![] };
    let res = format!("res://{}", rel.to_string_lossy().replace('\\', "/"));
    let folder = target.is_dir();
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    files
        .into_iter()
        .filter(|file| !file.starts_with(target) && !file.to_string_lossy().ends_with(".import"))
        .filter(|file| {
            let Ok(text) = std::fs::read_to_string(file) else { return false };
            if folder { text.contains(&format!("{res}/")) } else { replace_path_in_text(&text, &res, "\u{0}", false) != text }
        })
        .collect()
}

/// Updates every path to a file, or to a `folder` and what is in it. Returns how many files changed.
pub fn move_references(project: &Path, old_res: &str, new_res: &str, folder: bool) -> usize {
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    let mut changed: usize = 0;
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        if !text.contains(old_res) {
            continue;
        }
        let updated: String = replace_path_in_text(&text, old_res, new_res, folder);
        if updated != text && crate::util::files::save_file(&file, updated).is_ok() {
            changed += 1;
        }
    }
    changed
}

/// The files the engine may keep beside a file: how it was imported, and its id.
pub fn notes_of(file: &Path) -> [PathBuf; 2] {
    [".import", ".uid"].map(|suffix| PathBuf::from(format!("{}{suffix}", file.display())))
}

/// Moves the engine's notes beside a file along with it.
pub fn move_notes(from: &Path, to: &Path) {
    for (side, new) in notes_of(from).iter().zip(notes_of(to)) {
        if side.exists() {
            let _ = std::fs::rename(side, new);
        }
    }
}

/// What `follow_move` did.
#[derive(Debug, Default, PartialEq)]
pub struct Followed {
    /// How many files pointed at the old place.
    pub changed: usize,
    /// The GDScript made from an Ember file, which moved with it: its old and new place.
    pub generated: Option<(PathBuf, PathBuf)>,
}

/// A path in the game's files that is another one now.
struct Moved {
    project: PathBuf,
    old: String,
    new: String,
    folder: bool,
}

impl Moved {
    fn new(project: &Path, from: &Path, to: &Path) -> Self {
        use crate::gdscript::project::res_path;
        Moved { project: project.to_path_buf(), old: res_path(project, from), new: res_path(project, to), folder: to.is_dir() }
    }
    fn write(&self) -> usize {
        move_references(&self.project, &self.old, &self.new, self.folder)
    }
}

/// After a file or folder of a game was moved on the disk: its engine notes, the GDScript made from it, and every path
/// to it in the game's files.
pub fn follow_move(project: &Path, from: &Path, to: &Path) -> Followed {
    let generated = move_beside(from, to);
    let made = generated.iter().map(|(old, new)| Moved::new(project, old, new).write()).sum::<usize>();
    Followed { changed: Moved::new(project, from, to).write() + made, generated }
}

/// The same, with the paths in the game's files changed in the background: that reads every one of them. Answers with
/// the old and new place of the GDScript made from it, and says how many files changed once it knows.
pub fn follow_move_later(project: &Path, from: &Path, to: &Path) -> Option<(PathBuf, PathBuf)> {
    /// In the order they were made: a file can be renamed again before the first rename is through.
    static TODO: Mutex<VecDeque<Vec<Moved>>> = Mutex::new(VecDeque::new());
    let todo = || TODO.lock().unwrap_or_else(|e| e.into_inner());
    let generated = move_beside(from, to);
    let mut moves = vec![Moved::new(project, from, to)];
    moves.extend(generated.iter().map(|(old, new)| Moved::new(project, old, new)));
    todo().push_back(moves);
    crate::auto_export::in_background(move || {
        let Some(moves) = todo().pop_front() else { return };
        let changed: usize = moves.iter().map(Moved::write).sum();
        if changed > 0 {
            notify(Level::Success, crate::util::text::pl(format!("Updated {changed} file(s) that pointed at it")));
        }
    });
    generated
}

/// Moves what stands beside a moved file: the engine's notes, and the GDScript made from an Ember file.
fn move_beside(from: &Path, to: &Path) -> Option<(PathBuf, PathBuf)> {
    move_notes(from, to);
    if !to.extension().is_some_and(|e| e == "kn") {
        return None;
    }
    let (old_gd, new_gd) = (from.with_extension("gd"), to.with_extension("gd"));
    let made_from = |file: &Path| format!("# kiln-generated-from: {}", file.file_name().unwrap_or_default().to_string_lossy());
    let text = std::fs::read_to_string(&old_gd).ok().filter(|t| t.contains("# kiln-generated-from:"))?;
    if new_gd.exists() || std::fs::rename(&old_gd, &new_gd).is_err() {
        return None;
    }
    let _ = crate::util::files::save_file(&new_gd, text.replace(&made_from(from), &made_from(to)));
    move_notes(&old_gd, &new_gd);
    Some((old_gd, new_gd))
}

/// Renames `method="old"` only in connections whose target node holds `script_res`.
pub fn rename_method_for_script(project: &Path, script_res: &str, old: &str, new: &str) -> usize {
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    let mut changed: usize = 0;
    for file in files.into_iter().filter(|path| path.extension().is_some_and(|extension| extension == "tscn")) {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        if !text.contains(script_res) || !text.contains(&format!("method=\"{old}\"")) {
            continue;
        }
        let owners: Vec<String> =
            crate::lsp_engine::script_uses_in_scene("", &text, script_res).into_iter().map(|u| u.owner.written_path()).collect();
        let mut out: Vec<String> = vec![];
        let mut touched = false;
        for line in text.split('\n') {
            if line.starts_with("[connection ")
                && line.contains(&format!("method=\"{old}\""))
                && owners.iter().any(|o| line.contains(&format!(" to=\"{o}\"")))
            {
                out.push(line.replace(&format!("method=\"{old}\""), &format!("method=\"{new}\"")));
                touched = true;
            } else {
                out.push(line.to_string());
            }
        }
        if touched && crate::util::files::save_file(&file, out.join("\n")).is_ok() {
            changed += 1;
        }
    }
    changed
}

pub fn rename_method_in_scenes(project: &Path, old: &str, new: &str) -> usize {
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    let from: String = format!("method=\"{old}\"");
    let to: String = format!("method=\"{new}\"");
    let mut changed: usize = 0;
    for file in files.into_iter().filter(|path| path.extension().is_some_and(|extension| extension == "tscn" || extension == "tres")) {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        if text.contains(&from) && crate::util::files::save_file(&file, text.replace(&from, &to)).is_ok() {
            changed += 1;
        }
    }
    changed
}

/// True when the script source declares `old` as an exported variable.
pub fn exports_var(source: &str, name: &str) -> bool {
    let mut exported = false;
    for line in source.lines() {
        let t = line.trim();
        let declares = |rest: &str| {
            let rest = rest.trim_start();
            rest.strip_prefix(name).is_some_and(|after| after.starts_with([' ', ':', '=']) || after.is_empty())
        };
        if t.starts_with("@export") {
            if let Some(at) = t.find("var ") {
                if declares(&t[at + 4..]) {
                    return true;
                }
            }
            exported = true;
            continue;
        }
        if exported && t.strip_prefix("var ").is_some_and(declares) {
            return true;
        }
        exported = false;
    }
    false
}

/// Renames the saved value `old = ...` to `new = ...` on every scene node that uses one of `scripts` (res:// paths).
pub fn rename_property_in_scenes(project: &Path, scripts: &[String], old: &str, new: &str) -> usize {
    let mut files: Vec<PathBuf> = Vec::new();
    walk(project, &mut files);
    let mut changed = 0;
    for file in files.into_iter().filter(|p| p.extension().is_some_and(|x| x == "tscn")) {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let ids: Vec<String> = text
            .lines()
            .filter(|l| l.starts_with("[ext_resource") && scripts.iter().any(|s| l.contains(&format!("path=\"{s}\""))))
            .filter_map(|l| l.split("id=\"").nth(1).and_then(|r| r.split('"').next()).map(String::from))
            .collect();
        if ids.is_empty() {
            continue;
        }
        let blocks: Vec<&str> = text.split_inclusive('\n').collect();
        let mut out = String::with_capacity(text.len());
        let mut in_node = false;
        let mut uses = false;
        let mut block: Vec<String> = vec![];
        let flush = |block: &mut Vec<String>, uses: bool, out: &mut String| {
            for l in block.drain(..) {
                if uses && l.starts_with(&format!("{old} = ")) {
                    out.push_str(&l.replacen(&format!("{old} = "), &format!("{new} = "), 1));
                } else {
                    out.push_str(&l);
                }
            }
        };
        for line in blocks {
            if line.starts_with('[') {
                flush(&mut block, in_node && uses, &mut out);
                in_node = line.starts_with("[node ");
                uses = false;
            }
            if in_node && ids.iter().any(|id| line.trim() == format!("script = ExtResource(\"{id}\")")) {
                uses = true;
            }
            block.push(line.to_string());
        }
        flush(&mut block, in_node && uses, &mut out);
        if out != text && crate::util::files::save_file(&file, out).is_ok() {
            changed += 1;
        }
    }
    changed
}

pub fn ini_get(text: &str, section: &str, key: &str) -> Option<String> {
    crate::project::kgame::value(text, section, key)
}

pub fn ini_set(text: &str, section: &str, key: &str, value: &str) -> String {
    crate::project::kgame::set(text, &format!("{section}/{key}"), value)
}

#[cfg(test)]
#[path = "../../tests/unit/project/refs/tests.rs"]
mod tests;
