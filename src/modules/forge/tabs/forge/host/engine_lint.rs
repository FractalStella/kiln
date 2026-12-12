use super::ide_ui::hash_of;
use super::*;
use crate::ember::{Style, engine_diag::diagnostics_from_engine, warnings};
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub(super) struct LintTarget {
    pub path: PathBuf,
    pub hash: u64,
    pub text: String,
    pub own_res: String,
    pub map: Option<Vec<u32>>,
    pub project: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
// Once the engine answered, its answer stays until the next one (no flicker through Kiln's quick check); a failed reply falls back to Kiln's own checker until the engine answers again.
pub(crate) enum EngineLintMode {
    #[default]
    Unknown,
    Works,
    Missing,
}

#[derive(Default)]
pub(crate) struct LintState {
    pub mode: EngineLintMode,
    pub settings_sent: bool,
    pub settings_stamp: Option<SystemTime>,
    pub settings_checked: Option<Instant>,
    pub project_signature: u64,
    pub world: u64,
    pub seen: std::collections::HashMap<String, super::lint_scope::Seen>,
}

fn kind_of_extension(path: &Path) -> FKind {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("gd") => FKind::Gd,
        Some("kn") => FKind::Kn,
        Some("cs") => FKind::Cs,
        _ => FKind::Plain,
    }
}

impl Engine {
    pub(super) fn engine_lint_ready(&self) -> bool {
        self.host.as_ref().is_some_and(|host| host.is_ready())
    }

    pub(super) fn engine_lint_trusted(&self) -> bool {
        self.engine_lint_ready() && self.xf.x.lint.mode == EngineLintMode::Works
    }

    pub(super) fn lint_status(&self) -> (&'static str, &'static str) {
        match (self.engine_lint_ready(), self.xf.x.lint.mode) {
            (true, EngineLintMode::Works) => {
                ("Checked by Godot", "These problems come from Godot's own script analyzer, the same one the Godot editor uses.")
            }
            (true, EngineLintMode::Unknown) => {
                ("Checking with Godot…", "Waiting for Godot's script analyzer. Kiln's own quick check is shown until it answers.")
            }
            _ => (
                "Quick check",
                "Godot's script analyzer is not available (the engine is starting, or this engine build is older). Kiln's own quick check is shown and can differ from Godot.",
            ),
        }
    }

    pub(super) fn request_engine_lint(&mut self, file_path: &Path, kind: FKind, text: &str, project: bool) -> bool {
        if !self.engine_lint_ready() || self.xf.x.lint.mode == EngineLintMode::Missing {
            return false;
        }
        let (source, own_res, map): (String, String, Option<Vec<u32>>) = match kind {
            FKind::Gd => (text.to_string(), self.res_of(file_path), None),
            FKind::Kn => {
                let style: Style = ember::detect(text);
                if style == Style::Gd {
                    (text.to_string(), self.res_of(&file_path.with_extension("gd")), None)
                } else {
                    match ember::compile(text, style) {
                        Ok((generated, map)) => (generated, self.res_of(&file_path.with_extension("gd")), Some(map)),
                        Err(_) => return false,
                    }
                }
            }
            FKind::Cs | FKind::Plain => return false,
        };
        let target: LintTarget = LintTarget {
            path: file_path.to_path_buf(),
            hash: hash_of(text),
            text: text.to_string(),
            own_res: own_res.clone(),
            map,
            project,
        };
        self.call("lint", json!([source, own_res]), Rk::Lint(target));
        true
    }

    pub(super) fn request_project_lint(&mut self, file_path: &Path, text: &str) -> bool {
        let kind: FKind = kind_of_extension(file_path);
        let sent: bool = self.request_engine_lint(file_path, kind, text, true);
        if sent {
            self.project_lint_pending += 1;
        }
        sent
    }

    pub(super) fn project_signature(&self, files: &[PathBuf]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher: std::collections::hash_map::DefaultHasher = std::collections::hash_map::DefaultHasher::new();
        for path in files {
            path.hash(&mut hasher);
            if let Some(file) = self.open_files.iter().find(|file| &file.path == path) {
                hash_of(&file.text).hash(&mut hasher);
            } else if let Ok(metadata) = std::fs::metadata(path) {
                metadata.len().hash(&mut hasher);
                metadata.modified().ok().hash(&mut hasher);
            }
        }
        self.xf.x.lint.settings_stamp.hash(&mut hasher);
        hasher.finish()
    }

    pub(super) fn apply_engine_lint(&mut self, target: LintTarget, reply: &Value) {
        let usable: bool = reply["ok"] == Value::Bool(true) && reply["diags"].is_array();
        self.xf.x.lint.mode = if usable { EngineLintMode::Works } else { EngineLintMode::Missing };
        let mut diagnostics: Vec<Diag> = if usable {
            diagnostics_from_engine(&reply["diags"], &target.text, &target.own_res, target.map.as_deref())
        } else {
            Vec::new()
        };
        let known = &self.project_classes;
        diagnostics.retain(|d| {
            let stale = (d.msg.contains("not declared") || d.msg.contains("Could not find") || d.msg.contains("Could not resolve"))
                && known.iter().any(|c| d.msg.contains(&format!("\"{c}\"")));
            !stale
        });
        if target.project {
            self.project_diags.retain(|(path, _)| path != &target.path);
            if let Some(project) = self.project() {
                for diagnostic in kiln_extra_diags(&project, &target.path, &target.text) {
                    self.project_diags.push((target.path.clone(), diagnostic));
                }
            }
            if usable {
                for diagnostic in diagnostics {
                    self.project_diags.push((target.path.clone(), diagnostic));
                }
            } else {
                let style: Style = if target.path.extension().is_some_and(|extension| extension == "kn") {
                    ember::detect(&target.text)
                } else {
                    Style::Gd
                };
                let options: ember::ide::LintOptions = super::lint_settings::options_for(self.project().as_deref(), &target.path);
                for diagnostic in ember::ide::lint_with(&target.text, style, &self.db, &self.project_classes, &options) {
                    self.project_diags.push((target.path.clone(), diagnostic));
                }
            }
            self.project_lint_pending = self.project_lint_pending.saturating_sub(1);
            if self.project_lint_pending == 0 && self.project_lint_notify {
                self.project_lint_notify = false;
                notify(Level::Info, format!("Checked: {} problems", self.project_diags.len()));
            }
        } else if usable {
            let project = self.project();
            if let Some(file) = self.open_files.iter_mut().find(|file| file.path == target.path) {
                if hash_of(&file.text) == target.hash {
                    let mut diagnostics = diagnostics;
                    if let Some(project) = &project {
                        diagnostics.extend(kiln_extra_diags(project, &file.path, &file.text));
                    }
                    file.diags = diagnostics;
                    file.check_msg = None;
                }
            }
        }
    }

    pub(super) fn sync_warning_settings(&mut self) {
        let Some(project) = self.project() else { return };
        if !self.engine_lint_ready() {
            let state: &mut LintState = &mut self.xf.x.lint;
            state.mode = EngineLintMode::Unknown;
            state.settings_sent = false;
            state.project_signature = 0;
            state.seen.clear();
            return;
        }
        if self.xf.x.lint.settings_checked.is_some_and(|checked| checked.elapsed() < Duration::from_millis(1000)) {
            return;
        }
        self.xf.x.lint.settings_checked = Some(Instant::now());
        let file: PathBuf = project.join(crate::project::godot::GAME_FILE);
        let modified: Option<SystemTime> = std::fs::metadata(&file).and_then(|metadata| metadata.modified()).ok();
        if self.xf.x.lint.settings_sent && self.xf.x.lint.settings_stamp == modified {
            return;
        }
        let text: String = std::fs::read_to_string(&file).unwrap_or_default();
        self.call("warning_settings", warnings::engine_settings(&text), Rk::Quiet);
        let state: &mut LintState = &mut self.xf.x.lint;
        state.settings_sent = true;
        state.settings_stamp = modified;
        state.project_signature = 0;
        state.seen.clear();
        for open in self.open_files.iter_mut() {
            open.lint_hash = 0;
        }
    }

    pub(super) fn ignore_warning(&mut self, path: PathBuf, line: u32, code: String) {
        self.run(Act::OpenFile(path.clone()));
        let Some(index) = self.open_files.iter().position(|file| file.path == path) else { return };
        let edited: String = ember::warning_ignore_edit::add_warning_ignore(&self.open_files[index].text, line as usize, &code);
        if edited != self.open_files[index].text {
            self.open_files[index].text = edited;
            self.open_files[index].lint_hash = 0;
            let mut file = self.open_files.remove(index);
            self.save_open_file(&mut file);
            self.open_files.insert(index, file);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/engine_lint/tests.rs"]
mod tests;

/// Input actions the project defines in project.kiln ([input] section).
pub(super) fn project_actions(project: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).ok()?;
    Some(
        super::pcfg::parse(&text)
            .items
            .into_iter()
            .filter(|i| i.section == "input")
            .map(|i| i.name.trim_start_matches("input/").to_string())
            .collect(),
    )
}

const ACTION_CALLS: [&str; 18] = [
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
    "IsActionPressed(",
    "IsActionJustPressed(",
    "IsActionJustReleased(",
    "GetActionStrength(",
    "GetAxis(",
    "GetVector(",
    "IsAction(",
];

/// Warnings for `Input.is_action_pressed("jump")` and friends when "jump" is not in the Input Map: Godot only complains while the game runs.
pub(crate) fn unknown_action_diags(text: &str, actions: &[String]) -> Vec<Diag> {
    let mut out = vec![];
    for (line_no, line) in text.lines().enumerate() {
        let code: &str = match line.find('#') {
            Some(at) if !line[..at].contains('"') => &line[..at],
            _ => line,
        };
        let code = code.split("//").next().unwrap_or(code);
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
                            msg: format!("There is no input action called \"{name}\". Add it in Project settings > Input, or the game stops here with an error"),
                            warn: true,
                            code: None,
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
pub(crate) fn kiln_extra_diags(project: &Path, file: &Path, text: &str) -> Vec<Diag> {
    let mut out = vec![];
    if let Some(actions) = project_actions(project) {
        out.extend(unknown_action_diags(text, &actions));
    }
    out.extend(missing_file_diags(project, text));
    out.extend(unknown_group_diags(project, text));
    out.extend(unknown_animation_diags(project, text));
    out.extend(signal_argument_diags(text));
    let runtime = if file.extension().is_some_and(|e| e == "kn") { file.with_extension("gd") } else { file.to_path_buf() };
    if file.extension().is_some_and(|e| e == "gd" || e == "kn")
        && let Ok(rel) = runtime.strip_prefix(project)
    {
        let res = format!("res://{}", rel.to_string_lossy().replace('\\', "/"));
        out.extend(crate::lsp_engine::missing_node_diags(project, &res, text));
        out.extend(crate::lsp_engine::missing_connection_diags(project, &res, text));
        out.extend(crate::lsp_engine::cyclic_preload_diags(project, &res, text));
    }
    out
}

const GROUP_CALLS: [&str; 10] = [
    "get_nodes_in_group(",
    "get_first_node_in_group(",
    "is_in_group(",
    "call_group(",
    "set_group(",
    "notify_group(",
    "GetNodesInGroup(",
    "GetFirstNodeInGroup(",
    "IsInGroup(",
    "CallGroup(",
];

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
    let mut files = vec![];
    super::hub::walk_files_pub(project, project, &mut files, &["gd", "kn", "cs"]);
    let wanted = format!("\"{name}\"");
    files.iter().any(|f| {
        std::fs::read_to_string(f).is_ok_and(|t| {
            t.lines().any(|l| l.contains(&wanted) && (l.contains("add_to_group") || l.contains("AddToGroup") || l.contains("groups")))
        })
    })
}

/// Warnings for `get_nodes_in_group("enemys")` when no scene or script puts a node in that group: it just returns nothing.
pub(crate) fn unknown_group_diags(project: &Path, text: &str) -> Vec<Diag> {
    let candidates = group_candidates(text);
    if candidates.is_empty() {
        return vec![];
    }
    let known: std::collections::HashSet<String> = super::scene_ops::project_groups(project).into_iter().collect();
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
            });
        }
    }
    out
}

const ANIMATION_CALLS: [&str; 6] = [".play(", ".play_backwards(", ".queue(", ".Play(", ".PlayBackwards(", ".Queue("];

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
    for scene in super::scene_ops::project_files(project, &["tscn", "tres"]) {
        let text = std::fs::read_to_string(project.join(scene.trim_start_matches("res://"))).unwrap_or_default();
        for line in text.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("resource_name = \"") {
                names.extend(v.split('"').next().map(String::from));
            }
            if let Some(at) = line.find("\"name\": &\"") {
                names.extend(line[at + 10..].split('"').next().map(String::from));
            }
            if line.ends_with("SubResource(\"Animation") || line.contains("\": SubResource(\"Animation") {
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

/// Warnings for `anim.play("walk")` when no scene has an animation called "walk": it does nothing and only prints an error while running.
pub(crate) fn unknown_animation_diags(project: &Path, text: &str) -> Vec<Diag> {
    let candidates = animation_candidates(text);
    if candidates.is_empty() {
        return vec![];
    }
    let known = animation_names_in_scenes(project);
    let mut script_cache: Option<Vec<String>> = None;
    let mut out = vec![];
    for (line, col, name) in candidates {
        let base = name.rsplit('/').next().unwrap_or(&name).to_string();
        if known.contains(&name) || known.contains(&base) {
            continue;
        }
        let texts = script_cache.get_or_insert_with(|| {
            let mut files = vec![];
            super::hub::walk_files_pub(project, project, &mut files, &["gd", "kn", "cs"]);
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
        out.push(Diag {
            line,
            col,
            end: col + name.chars().count() as u32,
            msg: format!("No scene has an animation called \"{name}\", so this plays nothing. Check the spelling"),
            warn: true,
            code: None,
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
pub(crate) fn signal_argument_diags(text: &str) -> Vec<Diag> {
    let mut declared: std::collections::HashMap<String, usize> = Default::default();
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix("signal ") else { continue };
        let name = rest.split(['(', ' ', '\t']).next().unwrap_or("").trim();
        let args = rest.find('(').and_then(|o| rest.rfind(')').map(|c| &rest[o + 1..c])).unwrap_or("");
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
            });
        }
    }
    out
}

/// Warnings for "res://…" strings in code whose file is not in the project (load, change_scene_to_file… fail only while running).
pub(crate) fn missing_file_diags(project: &Path, text: &str) -> Vec<Diag> {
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
                });
            }
        }
    }
    out
}
