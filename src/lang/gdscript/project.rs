//! A Godot project seen from its scripts: res:// paths, the classes and members its scripts define, the GDScript written from Ember files, and
//! how a line of an Ember file maps to that GDScript.

use super::ide::{self, ClassInfo, Db, Method};
use super::{Diag, Style, names};
use crate::lang::dot_ember;
use crate::ui::code::refactor::defines;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The line Kiln ends its generated GDScript with, so it never overwrites a script it did not make.
const GENERATED: &str = "# kiln-generated-from:";

pub fn res_path(project: &Path, p: &Path) -> String {
    format!("res://{}", p.strip_prefix(project).unwrap_or(p).to_string_lossy().replace('\\', "/"))
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension().is_some_and(|e| e == ext)
}

/// GDScript and Ember files: the scripts Godot runs.
pub fn is_script(path: &Path) -> bool {
    has_ext(path, "gd") || has_ext(path, "kn")
}

/// The scripts that Forge plays and stops in: Kiln has no debugger of its own for them.
pub fn is_forges(path: &Path) -> bool {
    is_script(path) || dot_ember::is_ember(path)
}

pub fn style_of(path: &Path, text: &str) -> Style {
    if has_ext(path, "kn") {
        super::detect(text)
    } else if has_ext(path, "cs") {
        Style::Cs
    } else {
        Style::Gd
    }
}

/// The GDScript file the engine runs for this script: the script itself, or the one written next to an Ember file.
pub fn runs_as(path: &Path) -> PathBuf {
    if has_ext(path, "kn") { path.with_extension("gd") } else { path.to_path_buf() }
}

pub fn is_generated(gd: &Path) -> bool {
    has_ext(gd, "gd") && gd.with_extension("kn").is_file() && std::fs::read_to_string(gd).is_ok_and(|t| t.contains(GENERATED))
}

/// The file a person edits for a script the engine names: the Ember file when the GDScript was written from it.
pub fn source_file(gd: &Path) -> PathBuf {
    if is_generated(gd) { gd.with_extension("kn") } else { gd.to_path_buf() }
}

/// The project's files with these extensions, as res:// paths.
pub fn project_files(root: &Path, exts: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = crate::util::files::source_files(root, exts).iter().map(|p| res_path(root, p)).collect();
    v.sort();
    v.truncate(5000);
    v
}

pub fn project_groups(root: &Path) -> Vec<String> {
    let mut found: std::collections::BTreeSet<String> = Default::default();
    for scene in project_files(root, &["tscn"]) {
        let text = std::fs::read_to_string(root.join(scene.trim_start_matches("res://"))).unwrap_or_default();
        let mut rest: &str = &text;
        while let Some(i) = rest.find("groups=[") {
            rest = &rest[i + 8..];
            let end = rest.find(']').unwrap_or(rest.len());
            for part in rest[..end].split('"').skip(1).step_by(2) {
                if !part.is_empty() {
                    found.insert(part.to_string());
                }
            }
        }
    }
    found.into_iter().collect()
}

/// Writes the GDScript of an Ember file next to it. Returns it with, for each of its lines, the Ember line it came from.
pub fn compile_to_disk(kn: &Path, text: &str) -> Result<(String, Vec<u32>), Diag> {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (gd, map) = super::compile(text, super::detect(text))?;
    let out = kn.with_extension("gd");
    let marker = format!("{GENERATED} {}", name(kn));
    let old = std::fs::read_to_string(&out).ok();
    if old.as_ref().is_some_and(|old| !old.is_empty() && !old.trim_end().ends_with(&marker)) {
        return Err(Diag::err(0, 0, format!("{} exists and was not made by Kiln: rename one of them", name(&out))));
    }
    let body = format!("{}\n{marker}\n", gd.trim_end());
    if old.as_deref() != Some(&body) {
        crate::util::files::save_file(&out, &body).map_err(|e| Diag::err(0, 0, format!("Could not write {}: {e}", name(&out))))?;
    }
    Ok((gd, map))
}

fn line_map(path: &Path, text: &str) -> Vec<u32> {
    if !has_ext(path, "kn") {
        return Vec::new();
    }
    super::compile(text, super::detect(text)).map(|made| made.1).unwrap_or_default()
}

/// Where the engine sees these lines (counted from 0) of a script: its res:// path and the line counted from 1. A line that
/// does nothing in the game has no place, nor has one of a `.ember` file without the game it was compiled for.
pub fn engine_places(root: &Path, path: &Path, text: &str, lines: &[u32], ember: Option<&dot_ember::Game>) -> Vec<Option<(String, i64)>> {
    let res = res_path(root, &runs_as(path));
    let at = |line: u32| (res.clone(), i64::from(line) + 1);
    if dot_ember::is_ember(path) {
        let stops = ember.map_or_else(|| vec![None; lines.len()], |game| game.stops(&res, lines));
        stops.into_iter().map(|line| line.map(at)).collect()
    } else if has_ext(path, "gd") {
        lines.iter().map(|line| Some(at(*line))).collect()
    } else if is_script(path) {
        let map = line_map(path, text);
        lines.iter().map(|line| map.iter().position(|from| from == line).map(|i| at(i as u32))).collect()
    } else {
        vec![None; lines.len()]
    }
}

/// The other way round: the file a person edits and its line (from 0) for a place the engine names. `text_of` reads a script.
pub fn source_place(root: &Path, res: &str, line: i64, text_of: impl Fn(&Path) -> Option<String>) -> (PathBuf, u32) {
    let gd = root.join(res.trim_start_matches("res://"));
    let at = (line - 1).max(0) as u32;
    let file = source_file(&gd);
    if file == gd {
        return (gd, at);
    }
    let map = line_map(&file, &text_of(&file).unwrap_or_default());
    (file, map.get(at as usize).copied().unwrap_or(at))
}

/// Reads every script of the project into `db` and returns the global class names they define.
pub fn scan(root: &Path, db: &mut Db) -> Vec<String> {
    let mut classes: Vec<String> = vec![];
    let mut parents = HashMap::new();
    let mut pascal: Vec<String> = vec![];
    db.tool_classes.clear();
    db.script_members.clear();
    for p in crate::util::files::source_files(root, &["gd"]) {
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        db.learn_script(&res_path(root, &p), &text);
        pascal.extend(names::scan_pascal_members(&text));
        let mut name = None;
        let mut base = String::new();
        for l in text.lines().take(12) {
            let l = l.trim();
            if let Some(n) = l.strip_prefix("class_name ") {
                name = Some(n.split_whitespace().next().unwrap_or("").trim_end_matches(',').to_string());
                if let Some((_, after)) = l.split_once(" extends ") {
                    base = after.trim().to_string();
                }
            } else if let Some(e) = l.strip_prefix("extends ") {
                base = e.trim().to_string();
            }
        }
        if let Some(n) = name.filter(|n| !n.is_empty()) {
            classes.push(n.clone());
            parents.insert(n, base);
        }
    }
    db.user_classes = parents;
    names::set_pascal_members(pascal);
    let settings = crate::project::godot::settings_text(root);
    db.autoloads = crate::project::kgame::section(&settings, "autoload").into_iter().map(|(name, _)| name).collect::<HashSet<String>>();
    names::set_globals(db.autoloads.iter().chain(&classes).cloned().collect());
    classes
}

/// A place in the project's scripts: file, line, column, and the text of the line.
pub type Found = (PathBuf, u32, u32, String);

fn rows(path: &Path, text: &str, word: &str, range: Option<(u32, u32)>) -> Vec<Found> {
    let lines: Vec<&str> = text.split('\n').collect();
    ide::references(text, style_of(path, text), word, range)
        .into_iter()
        .map(|(line, col, _)| (path.to_path_buf(), line, col, lines.get(line as usize).unwrap_or(&"").trim().to_string()))
        .collect()
}

/// Every use of a name: only in its function when it is a local of the function at `line`, otherwise in the whole project.
pub fn references(root: &Path, path: &Path, text: &str, word: &str, line: usize) -> Vec<Found> {
    if is_local(path, text, word, line) {
        return rows(path, text, word, ide::function_range(text, style_of(path, text), line as u32));
    }
    references_in_project(root, path, text, word)
}

pub fn references_in_project(root: &Path, path: &Path, text: &str, word: &str) -> Vec<Found> {
    let mut found = rows(path, text, word, None);
    for p in crate::util::files::source_files(root, &["gd", "kn"]) {
        if p != path
            && !is_generated(&p)
            && let Ok(other) = std::fs::read_to_string(&p)
        {
            found.extend(rows(&p, &other, word, None));
        }
    }
    found
}

pub fn is_local(path: &Path, text: &str, word: &str, line: usize) -> bool {
    let style = style_of(path, text);
    let (mut script, _) = super::parse_lenient(text, style);
    if style == Style::Cs {
        names::cs_to_gd(&mut script);
    }
    ide::locals_at(&script, line as u32)
        .iter()
        .any(|x| x.name == word || (style == Style::Cs && names::to_snake(&x.name) == names::to_snake(word)))
}

/// The first line of code inside the function with this name, in this script or else in another one of the project.
pub fn function_start(root: &Path, path: &Path, text: &str, name: &str) -> Option<(PathBuf, u32)> {
    let first_line = |text: &str| -> Option<u32> {
        let lines: Vec<&str> = text.split('\n').collect();
        let at = lines.iter().position(|l| defines(l, name))?;
        let inside = |l: &str| !l.trim().is_empty() && !l.trim_start().starts_with('#');
        lines.iter().enumerate().skip(at + 1).find(|(_, l)| inside(l)).map(|(i, _)| i as u32)
    };
    if let Some(line) = first_line(text) {
        return Some((path.to_path_buf(), line));
    }
    crate::util::files::source_files(root, &["gd", "kn"])
        .into_iter()
        .filter(|p| !is_generated(p))
        .find_map(|p| first_line(&std::fs::read_to_string(&p).ok()?).map(|line| (p, line)))
}

/// What the engine answered about a class, or nothing when it does not know it.
pub fn class_info(reply: &Value) -> Option<ClassInfo> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let texts = |v: &Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() };
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let parent = reply["parent"].as_str()?.to_string();
    Some(ClassInfo {
        parent,
        methods: list(&reply["methods"])
            .iter()
            .map(|m| Method {
                n: text(&m["n"]),
                args: texts(&m["a"]),
                r: text(&m["r"]),
                stat: m["s"].as_bool().unwrap_or(false),
                virt: m["v"].as_bool().unwrap_or(false),
            })
            .collect(),
        props: list(&reply["props"]).iter().map(|p| (text(&p["n"]), text(&p["t"]))).collect(),
        signals: list(&reply["signals"]).iter().map(|s| (text(&s["n"]), texts(&s["a"]))).collect(),
        consts: texts(&reply["consts"]),
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/project/tests.rs"]
mod tests;
