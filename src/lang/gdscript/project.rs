//! A Godot project seen from its scripts: res:// paths, and the classes and members its scripts define.

use super::ide::{self, ClassInfo, Db, Method};
use crate::lang::dot_ember;
use crate::ui::code::refactor::defines;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub fn res_path(project: &Path, p: &Path) -> String {
    format!("res://{}", p.strip_prefix(project).unwrap_or(p).to_string_lossy().replace('\\', "/"))
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension().is_some_and(|e| e == ext)
}

/// A GDScript file: Kiln helps with it itself instead of a language server.
pub fn is_script(path: &Path) -> bool {
    has_ext(path, "gd")
}

/// The scripts that Forge plays and stops in: Kiln has no debugger of its own for them.
pub fn is_forges(path: &Path) -> bool {
    is_script(path) || dot_ember::is_ember(path)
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

/// Where the engine sees these lines (counted from 0) of a script: its res:// path and the line counted from 1. A line that
/// does nothing in the game has no place, nor has one of a `.ember` file without the game it was compiled for.
pub fn engine_places(root: &Path, path: &Path, lines: &[u32], ember: Option<&dot_ember::Game>) -> Vec<Option<(String, i64)>> {
    let res = res_path(root, path);
    let at = |line: u32| (res.clone(), i64::from(line) + 1);
    if dot_ember::is_ember(path) {
        let stops = ember.map_or_else(|| vec![None; lines.len()], |game| game.stops(&res, lines));
        stops.into_iter().map(|line| line.map(at)).collect()
    } else if is_script(path) {
        lines.iter().map(|line| Some(at(*line))).collect()
    } else {
        vec![None; lines.len()]
    }
}

/// The other way round: the file and its line (from 0) for a place the engine names.
pub fn source_place(root: &Path, res: &str, line: i64) -> (PathBuf, u32) {
    (root.join(res.trim_start_matches("res://")), (line - 1).max(0) as u32)
}

/// Reads every script of the project into `db` and returns the global class names they define.
pub fn scan(root: &Path, db: &mut Db) -> Vec<String> {
    let mut classes: Vec<String> = vec![];
    let mut parents = HashMap::new();
    db.tool_classes.clear();
    db.script_members.clear();
    for p in crate::util::files::source_files(root, &["gd"]) {
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        db.learn_script(&res_path(root, &p), &text);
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
    let settings = crate::project::godot::settings_text(root);
    db.autoloads = crate::project::kgame::section(&settings, "autoload").into_iter().map(|(name, _)| name).collect::<HashSet<String>>();
    classes
}

/// A place in the project's scripts: file, line, column, and the text of the line.
pub type Found = (PathBuf, u32, u32, String);

fn rows(path: &Path, text: &str, word: &str, range: Option<(u32, u32)>) -> Vec<Found> {
    let lines: Vec<&str> = text.split('\n').collect();
    ide::references(text, word, range)
        .into_iter()
        .map(|(line, col, _)| (path.to_path_buf(), line, col, lines.get(line as usize).unwrap_or(&"").trim().to_string()))
        .collect()
}

/// Every use of a name: only in its function when it is a local of the function at `line`, otherwise in the whole project.
pub fn references(root: &Path, path: &Path, text: &str, word: &str, line: usize) -> Vec<Found> {
    if is_local(text, word, line) {
        return rows(path, text, word, ide::function_range(text, line as u32));
    }
    references_in_project(root, path, text, word)
}

pub fn references_in_project(root: &Path, path: &Path, text: &str, word: &str) -> Vec<Found> {
    let mut found = rows(path, text, word, None);
    for p in crate::util::files::source_files(root, &["gd"]) {
        if p != path
            && let Ok(other) = std::fs::read_to_string(&p)
        {
            found.extend(rows(&p, &other, word, None));
        }
    }
    found
}

pub fn is_local(text: &str, word: &str, line: usize) -> bool {
    let (script, _) = super::parse_lenient(text);
    ide::locals_at(&script, line as u32).iter().any(|x| x.name == word)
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
    crate::util::files::source_files(root, &["gd"])
        .into_iter()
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
