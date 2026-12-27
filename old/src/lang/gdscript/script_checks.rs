//! Kiln's own checks on a game's scripts, on top of Godot's analyzer: names of actions, groups, animations and files that point at nothing.

use super::ide::{Db, lint_with};
use super::project::{project_files, project_groups};
use super::{Diag, lint_settings};
use std::path::Path;

/// Kiln's own full check of a script, for when the engine's analyzer cannot answer.
pub fn quick_check(project: Option<&Path>, path: &Path, text: &str, db: &Db, classes: &[String]) -> Vec<Diag> {
    let options = lint_settings::options_for(project, path);
    let mut found = lint_with(text, db, classes, &options);
    if let Some(project) = project {
        found.extend(kiln_extra_diags(project, path, text));
    }
    found
}

/// Input actions the project defines in game.kgame ([input] section).
pub fn project_actions(project: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).ok()?;
    Some(
        crate::project::kgame::parse(&text)
            .items
            .into_iter()
            .filter(|i| i.section == "input")
            .map(|i| i.name.trim_start_matches("input/").to_string())
            .collect(),
    )
}

const ACTION_CALLS: [&str; 11] = [
    "is_action_pressed(",
    "is_action_just_pressed(",
    "is_action_just_released(",
    "is_action_released(",
    "is_action(",
    "get_action_strength(",
    "get_action_raw_strength(",
    "get_axis(",
    "get_vector(",
    "action_press(",
    "action_release(",
];

/// Warnings for `Input.is_action_pressed("jump")` and friends when "jump" is not in the Input Map: Godot only complains while the game runs.
pub fn unknown_action_diags(text: &str, actions: &[String]) -> Vec<Diag> {
    let mut out = vec![];
    for (line_no, line) in text.lines().enumerate() {
        let code: &str = match line.find('#') {
            Some(at) if !line[..at].contains('"') => &line[..at],
            _ => line,
        };
        for call in ACTION_CALLS {
            let mut from = 0;
            while let Some(found) = code[from..].find(call) {
                let start = from + found;
                let open = start + call.len();
                from = open;
                if start > 0 && code[..start].chars().last().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let mut depth = 1;
                let mut end = code.len();
                for (i, c) in code[open..].char_indices() {
                    match c {
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                end = open + i;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                let args = &code[open..end];
                let mut rest = args;
                let mut offset = open;
                while let Some(q) = rest.find('"') {
                    let after = &rest[q + 1..];
                    let Some(close) = after.find('"') else { break };
                    let name = &after[..close];
                    let at = offset + q + 1;
                    if !name.is_empty()
                        && !name.starts_with("ui_")
                        && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == ' ' || c == '-')
                        && !actions.iter().any(|a| a == name)
                    {
                        let col = code[..at].chars().count() as u32;
                        out.push(Diag {
                            line: line_no as u32,
                            col,
                            end: col + name.chars().count() as u32,
                            msg: format!("There is no input action called \"{name}\". Add it in Game settings > Controls, or the game stops here with an error"),
                            warn: true,
                            code: None,
                            faded: false,
                        });
                    }
                    let used = q + 1 + close + 1;
                    rest = &rest[used..];
                    offset += used;
                }
            }
        }
    }
    out
}

/// Kiln's own checks on top of the analyzer: unknown input actions and node paths that point at nothing.
pub fn kiln_extra_diags(project: &Path, file: &Path, text: &str) -> Vec<Diag> {
    let mut out = vec![];
    if let Some(actions) = project_actions(project) {
        out.extend(unknown_action_diags(text, &actions));
    }
    out.extend(missing_file_diags(project, text));
    out.extend(unknown_group_diags(project, text));
    out.extend(unknown_animation_diags(project, text));
    out.extend(signal_argument_diags(text));
    if super::project::is_script(file)
        && let Ok(rel) = file.strip_prefix(project)
    {
        let res = format!("res://{}", rel.to_string_lossy().replace('\\', "/"));
        out.extend(crate::lsp_engine::missing_node_diags(project, &res, text));
        out.extend(crate::lsp_engine::missing_connection_diags(project, &res, text));
        out.extend(crate::lsp_engine::cyclic_preload_diags(project, &res, text));
    }
    out
}

const GROUP_CALLS: [&str; 6] =
    ["get_nodes_in_group(", "get_first_node_in_group(", "is_in_group(", "call_group(", "set_group(", "notify_group("];

fn group_candidates(text: &str) -> Vec<(u32, u32, String)> {
    let mut out = vec![];
    for (line_no, line) in text.lines().enumerate() {
        for call in GROUP_CALLS {
            let mut from = 0;
            while let Some(found) = line[from..].find(call) {
                let start = from + found;
                let open = start + call.len();
                from = open;
                if start > 0 && line[..start].chars().last().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let rest = line[open..].trim_start();
                let Some(after) = rest.strip_prefix('"') else { continue };
                let Some(close) = after.find('"') else { continue };
                let name = &after[..close];
                if name.is_empty() || name.contains(['%', '{']) {
                    continue;
                }
                let at = line.len() - after.len();
                let col = line[..at].chars().count() as u32;
                out.push((line_no as u32, col, name.to_string()));
            }
        }
    }
    out
}

fn group_used_in_scripts(project: &Path, name: &str) -> bool {
    let files = crate::util::files::source_files(project, &["gd", "cs"]);
    let wanted = format!("\"{name}\"");
    files.iter().any(|f| {
        std::fs::read_to_string(f).is_ok_and(|t| {
            t.lines().any(|l| l.contains(&wanted) && (l.contains("add_to_group") || l.contains("AddToGroup") || l.contains("groups")))
        })
    })
}

/// Warnings for `get_nodes_in_group("enemys")` when no scene or script puts a node in that group: it just returns nothing.
pub fn unknown_group_diags(project: &Path, text: &str) -> Vec<Diag> {
    let candidates = group_candidates(text);
    if candidates.is_empty() {
        return vec![];
    }
    let known: std::collections::HashSet<String> = project_groups(project).into_iter().collect();
    let mut checked: std::collections::HashMap<String, bool> = Default::default();
    let mut out = vec![];
    for (line, col, name) in candidates {
        let used = *checked.entry(name.clone()).or_insert_with(|| known.contains(&name) || group_used_in_scripts(project, &name));
        if !used {
            out.push(Diag {
                line,
                col,
                end: col + name.chars().count() as u32,
                msg: format!("No scene or script puts a node in the group \"{name}\", so this finds nothing. Check the spelling"),
                warn: true,
                code: None,
                faded: false,
            });
        }
    }
    out
}

const ANIMATION_CALLS: [&str; 3] = [".play(", ".play_backwards(", ".queue("];

fn animation_candidates(text: &str) -> Vec<(u32, u32, String)> {
    let mut out = vec![];
    for (line_no, line) in text.lines().enumerate() {
        for call in ANIMATION_CALLS {
            let mut from = 0;
            while let Some(found) = line[from..].find(call) {
                let open = from + found + call.len();
                from = open;
                let rest = line[open..].trim_start();
                let rest = rest.strip_prefix('&').unwrap_or(rest);
                let Some(after) = rest.strip_prefix('"') else { continue };
                let Some(close) = after.find('"') else { continue };
                let name = &after[..close];
                if name.is_empty() || name.contains(['%', '{']) {
                    continue;
                }
                let col = line[..line.len() - after.len()].chars().count() as u32;
                out.push((line_no as u32, col, name.to_string()));
            }
        }
    }
    out
}

fn animation_names_in_scenes(project: &Path) -> std::collections::HashSet<String> {
    let mut names: std::collections::HashSet<String> = ["RESET".to_string()].into();
    for scene in project_files(project, &["tscn", "tres"]) {
        let text = std::fs::read_to_string(project.join(scene.trim_start_matches("res://"))).unwrap_or_default();
        for line in text.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("resource_name = \"") {
                names.extend(v.split('"').next().map(String::from));
            }
            if let Some(at) = line.find("\"name\": &\"") {
                names.extend(line[at + 10..].split('"').next().map(String::from));
            }
            // Any resource by a name: in older scenes the id does not say that it is an animation.
            if line.contains("\": SubResource(\"") || line.contains("\": ExtResource(\"") {
                names.extend(
                    line.trim_start_matches('&')
                        .strip_prefix('"')
                        .and_then(|l| l.split('"').next())
                        .map(|n| n.rsplit('/').next().unwrap_or(n).to_string()),
                );
            }
        }
    }
    names
}

/// Whether a file that is not text may bring an animation with this name. A packed one cannot be read here, so it may.
fn may_bring_animation(file: &Path, name: &str) -> bool {
    use crate::util::files::has_ext;
    if has_ext(file, &["glb", "gltf"]) {
        // The import takes a "-loop" at the end of a name off.
        return crate::formats::import::gltf_rig::animation_names(file).iter().any(|found| found.starts_with(name));
    }
    if has_ext(file, &["res", "scn"]) {
        return std::fs::read(file)
            .is_ok_and(|bytes| bytes.starts_with(b"RSCC") || bytes.windows(name.len()).any(|part| part == name.as_bytes()));
    }
    true
}

/// Warnings for `anim.play("walk")` when no scene has an animation called "walk": it does nothing and only prints an error while running.
pub fn unknown_animation_diags(project: &Path, text: &str) -> Vec<Diag> {
    let candidates = animation_candidates(text);
    if candidates.is_empty() {
        return vec![];
    }
    let known = animation_names_in_scenes(project);
    let mut script_cache: Option<Vec<String>> = None;
    let mut binary_cache: Option<Vec<std::path::PathBuf>> = None;
    let mut out = vec![];
    for (line, col, name) in candidates {
        let base = name.rsplit('/').next().unwrap_or(&name).to_string();
        if known.contains(&name) || known.contains(&base) {
            continue;
        }
        let texts = script_cache.get_or_insert_with(|| {
            let files = crate::util::files::source_files(project, &["gd", "cs"]);
            files
                .iter()
                .filter_map(|f| std::fs::read_to_string(f).ok())
                .filter(|t| {
                    t.contains("add_animation")
                        || t.contains("AddAnimation")
                        || t.contains("add_animation_library")
                        || t.contains("Animation.new")
                        || t.contains("SpriteFrames")
                })
                .collect()
        });
        let wanted = format!("\"{base}\"");
        if texts.iter().any(|t| t.contains(&wanted)) {
            continue;
        }
        let binary = binary_cache
            .get_or_insert_with(|| crate::util::files::source_files(project, &["res", "scn", "glb", "gltf", "fbx", "blend", "dae"]));
        if binary.iter().any(|file| may_bring_animation(file, &base)) {
            continue;
        }
        out.push(Diag {
            line,
            col,
            end: col + name.chars().count() as u32,
            msg: format!("No scene has an animation called \"{name}\", so this plays nothing. Check the spelling"),
            warn: true,
            code: None,
            faded: false,
        });
    }
    out
}

fn top_level_args(args: &str) -> usize {
    let (mut depth, mut count, mut quote, mut any) = (0i32, 0usize, false, false);
    for c in args.chars() {
        match c {
            '"' => {
                quote = !quote;
                any = true;
            }
            _ if quote => {}
            '(' | '[' | '{' => {
                depth += 1;
                any = true;
            }
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => count += 1,
            c if !c.is_whitespace() => any = true,
            _ => {}
        }
    }
    if any { count + 1 } else { 0 }
}

/// Warnings for `emit_signal("hit", 1, 2)` when the script's own `signal hit(damage)` takes a different number of values.
pub fn signal_argument_diags(text: &str) -> Vec<Diag> {
    let mut declared: std::collections::HashMap<String, usize> = Default::default();
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("signal ") else { continue };
        let name = rest.split(['(', ' ', '\t']).next().unwrap_or("").trim();
        // One without brackets does not say what it takes: the engine then passes on whatever is sent.
        let Some(args) = rest.find('(').and_then(|o| rest.rfind(')').and_then(|c| rest.get(o + 1..c))) else { continue };
        if !name.is_empty() {
            declared.insert(name.to_string(), top_level_args(args));
        }
    }
    let mut out = vec![];
    if declared.is_empty() {
        return out;
    }
    for (line_no, line) in text.lines().enumerate() {
        let Some(found) = line.find("emit_signal(") else { continue };
        let open = found + "emit_signal(".len();
        let Some(close) = line.rfind(')').filter(|c| *c >= open) else { continue };
        let inner = &line[open..close];
        let rest = inner.trim_start();
        let Some(after) = rest.strip_prefix('"').or_else(|| rest.strip_prefix("&\"")) else { continue };
        let Some(end) = after.find('"') else { continue };
        let name = &after[..end];
        let Some(&want) = declared.get(name) else { continue };
        let tail = after[end + 1..].trim_start();
        let given = tail.strip_prefix(',').map_or(0, top_level_args);
        if given != want {
            let col = line[..open].chars().count() as u32;
            out.push(Diag {
                line: line_no as u32,
                col,
                end: col + inner.chars().count() as u32,
                msg: format!(
                    "The signal \"{name}\" takes {want} value(s) but this sends {given}. Receivers get the wrong values or an error"
                ),
                warn: true,
                code: None,
                faded: false,
            });
        }
    }
    out
}

/// Warnings for "res://…" strings in code whose file is not in the project (load, change_scene_to_file… fail only while running).
pub fn missing_file_diags(project: &Path, text: &str) -> Vec<Diag> {
    let mut out = vec![];
    for (line_no, line) in text.lines().enumerate() {
        let mut from = 0;
        while let Some(found) = line[from..].find("\"res://") {
            let start = from + found + 1;
            let Some(len) = line[start..].find('"') else { break };
            let path = &line[start..start + len];
            from = start + len + 1;
            let before = &line[..start - 1];
            if before.contains('#') && !before.contains('"') {
                break;
            }
            let dynamic = path.contains(['%', '{', '*', '<'])
                || path.ends_with('/')
                || line[start + len + 1..].trim_start().starts_with('+')
                || before.trim_end().ends_with('+');
            if dynamic || path.contains("::") {
                continue;
            }
            let disk = project.join(path.trim_start_matches("res://"));
            if !disk.exists() {
                let col = line[..start].chars().count() as u32;
                out.push(Diag {
                    line: line_no as u32,
                    col,
                    end: col + path.chars().count() as u32,
                    msg: format!("{path} is not in the project. Loading it stops the game with an error"),
                    warn: true,
                    code: None,
                    faded: false,
                });
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/lang/gdscript/script_checks/tests.rs"]
mod tests;
