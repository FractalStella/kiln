use super::*;
use crate::ember::{engine_answers as answers, script_checks, warnings};
use crate::modules::scripting;
use crate::ui::code::text::hash_of;
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub(super) struct LintTarget {
    pub path: PathBuf,
    pub text: String,
    pub own_res: String,
    pub map: Option<Vec<u32>>,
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

impl Engine {
    pub(super) fn engine_lint_ready(&self) -> bool {
        self.host.as_ref().is_some_and(|host| host.is_ready())
    }

    pub(super) fn lint_status(&self) -> (&'static str, &'static str) {
        match (self.engine_lint_ready(), self.xf.x.lint.mode) {
            (true, EngineLintMode::Works) => {
                ("Checked by Godot", "These problems come from Godot's own script analyser, the same one the Godot editor uses.")
            }
            (true, EngineLintMode::Unknown) => {
                ("Checking with Godot…", "Waiting for Godot's script analyser. Kiln's own quick check is shown until it answers.")
            }
            _ => (
                "Quick check",
                "Godot's script analyser is not available (the engine is starting, or this engine build is older). Kiln's own quick check is shown and can differ from Godot.",
            ),
        }
    }

    /// Asks the engine's analyzer about one script. False when it cannot answer.
    pub(super) fn request_project_lint(&mut self, file_path: &Path, text: &str) -> bool {
        if !self.engine_lint_ready() || self.xf.x.lint.mode == EngineLintMode::Missing {
            return false;
        }
        let Some((source, own_res, map)) = self.project().and_then(|root| answers::lint_source(&root, file_path, text)) else {
            return false;
        };
        let target = LintTarget { path: file_path.to_path_buf(), text: text.to_string(), own_res: own_res.clone(), map };
        self.call("lint", json!([source, own_res]), Rk::Lint(target));
        self.project_lint_pending += 1;
        true
    }

    pub(super) fn project_signature(&self, files: &[PathBuf]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher: std::collections::hash_map::DefaultHasher = std::collections::hash_map::DefaultHasher::new();
        for path in files {
            path.hash(&mut hasher);
            if let Some(text) = scripting::unsaved_text(path) {
                hash_of(&text).hash(&mut hasher);
            } else if let Ok(metadata) = std::fs::metadata(path) {
                metadata.len().hash(&mut hasher);
                metadata.modified().ok().hash(&mut hasher);
            }
        }
        self.xf.x.lint.settings_stamp.hash(&mut hasher);
        hasher.finish()
    }

    pub(super) fn apply_engine_lint(&mut self, target: LintTarget, reply: &Value) {
        let LintTarget { path, text, own_res, map } = target;
        let found = answers::problems(reply, &text, &own_res, map.as_deref(), &self.project_classes);
        self.xf.x.lint.mode = if found.is_some() { EngineLintMode::Works } else { EngineLintMode::Missing };
        let root = self.project();
        let found = match (found, &root) {
            (Some(mut found), Some(root)) => {
                found.extend(script_checks::kiln_extra_diags(root, &path, &text));
                found
            }
            (Some(found), None) => found,
            (None, root) => script_checks::quick_check(root.as_deref(), &path, &text, &self.db, &self.project_classes),
        };
        self.project_diags.retain(|(p, _)| *p != path);
        self.project_diags.extend(found.into_iter().map(|d| (path.clone(), d)));
        self.project_lint_pending = self.project_lint_pending.saturating_sub(1);
        if self.project_lint_pending == 0 && self.project_lint_notify {
            self.project_lint_notify = false;
            notify(Level::Info, crate::util::text::pl(format!("Checked: {} problem(s)", self.project_diags.len())));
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
    }

    pub(super) fn ignore_warning(&mut self, path: PathBuf, line: u32, code: String) {
        let Some(text) = scripting::text_of(&path) else { return };
        let edited = ember::warning_ignore_edit::add_warning_ignore(&text, line as usize, &code);
        if edited == text {
            return;
        }
        match self.change_script(&path, edited) {
            Ok(()) => self.open_text(&path, Some((line as usize, 0))),
            Err(why) => notify(Level::Error, format!("{why:#}")),
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/engine_lint/tests.rs"]
mod tests;
