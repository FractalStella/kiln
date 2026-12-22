//! Checks and compiles every script of the game, for Play, the Problems list and the games page.

use super::*;
use crate::ember::{Style, ide as eide, lint_settings, project};
use crate::modules::scripting;
use crate::ui::code::text::hash_of;

// Godot processes that check scripts side by side.
const CHECKS_AT_ONCE: usize = 8;

pub(super) fn check_script_files(bin: &Path, root: &Path, files: &[PathBuf]) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    for batch in files.chunks(CHECKS_AT_ONCE) {
        let outputs: Vec<String> = std::thread::scope(|scope| {
            let jobs: Vec<_> = batch
                .iter()
                .map(|file| {
                    scope.spawn(move || {
                        let rel = format!("res://{}", file.strip_prefix(root).unwrap_or(file).to_string_lossy().replace('\\', "/"));
                        crate::quiet_command::quiet_command(bin)
                            .args(["--headless", "--path"])
                            .arg(root)
                            .args(["--check-only", "--script", &rel])
                            .output()
                            .map(|out| String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
                            .unwrap_or_default()
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
        });
        for text in outputs {
            let mut keep = false;
            for l in text.lines() {
                if l.starts_with("SCRIPT ERROR")
                    && ["Expected", "Unexpected", "Unterminated", "Mixed use of tabs", "ndent", "Missing", "Unknown character", "Invalid"]
                        .iter()
                        .any(|k| l.contains(k))
                    && !l.contains("not declared")
                {
                    keep = true;
                    lines.push(l.to_string());
                } else if keep && l.trim_start().starts_with("at:") {
                    lines.push(l.to_string());
                    keep = false;
                } else {
                    keep = false;
                }
            }
        }
    }
    lines
}

impl Engine {
    pub(super) fn res_of(&self, p: &Path) -> String {
        self.project().map(|r| project::res_path(&r, p)).unwrap_or_default()
    }

    pub(super) fn scripts_to_check(&self) -> Vec<PathBuf> {
        let Some(root) = self.project() else { return vec![] };
        let since: std::time::SystemTime = self.xf.x.scripts_checked;
        let mut files = crate::util::files::source_files(&root, &["gd"]);
        files.retain(|p| std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t > since));
        if self.engine_lint_ready() {
            files.retain(|p| {
                let text = std::fs::read_to_string(p).unwrap_or_default();
                let checked = self.xf.x.lint.seen.get(&self.res_of(p)).is_some_and(|s| s.stamp == hash_of(&text));
                let has_error = self.project_diags.iter().any(|(path, d)| path == p && !d.warn);
                !checked || has_error
            });
        }
        files
    }

    pub(super) fn report_script_errors(&mut self, lines: Vec<String>) {
        if let Some(h) = &self.host {
            if let Ok(mut log) = h.log.lock() {
                for line in &lines {
                    host::stamp(line);
                    log.push(line.clone());
                }
            }
        }
        notify(Level::Error, lines.first().cloned().unwrap_or_else(|| "A script has an error".into()));
        self.bottom = Bottom::Output;
        self.show_bottom = true;
    }

    pub(super) fn compile_all(&mut self) -> bool {
        let Some(root) = self.project() else { return true };
        let mut ok = true;
        let files = crate::util::files::source_files(&root, &["kn"]);
        for p in files {
            let text = scripting::text_of(&p).unwrap_or_default();
            if let Err(d) = project::compile_to_disk(&p, &text) {
                notify(
                    Level::Error,
                    format!("{}:{}: {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), d.line + 1, d.msg),
                );
                ok = false;
            }
        }
        ok
    }

    // A running game (and the engine checker) only knows global classes from .godot/global_script_class_cache.cfg, which only the Godot editor or --import rewrites, so Kiln keeps it in sync itself.
    pub(super) fn scan_project_classes(&mut self) {
        let Some(root) = self.project() else { return };
        self.project_classes = project::scan(&root, &mut self.db);
        if class_cache::sync(&root) {
            self.xf.x.game.classes_changed = true;
        }
    }

    pub(super) fn lint_project(&mut self) -> bool {
        self.lint_project_forced(false)
    }

    pub(super) fn lint_project_forced(&mut self, force: bool) -> bool {
        let Some(root) = self.project() else {
            self.project_diags.clear();
            self.project_lint_pending = 0;
            return false;
        };
        let mut files: Vec<PathBuf> = vec![];
        crate::util::files::files_into(
            &root,
            &|n| crate::util::files::not_source(n) || n == "addons",
            &|p| crate::util::files::has_ext(p, &["gd", "kn"]),
            &mut files,
        );
        files.retain(|p| !project::is_generated(p));
        let engine_ready: bool = self.engine_lint_ready();
        let signature: u64 = self.project_signature(&files);
        if engine_ready && !force && signature == self.xf.x.lint.project_signature {
            return false;
        }
        self.project_lint_pending = 0;
        if !engine_ready {
            self.project_diags.clear();
        } else {
            self.project_diags.retain(|(path, _)| files.contains(path));
        }
        let texts: Vec<String> = files.iter().map(|p| scripting::text_of(p).unwrap_or_default()).collect();
        let world: u64 = hash_of(&format!(
            "{:?} {}",
            self.xf.x.lint.settings_stamp,
            std::fs::read_to_string(root.join(crate::project::godot::GAME_FILE)).unwrap_or_default()
        ));
        let scripts: Vec<lint_scope::Script> =
            files.iter().zip(&texts).map(|(p, text)| lint_scope::Script { res: self.res_of(p), stamp: hash_of(text), text }).collect();
        let again = !engine_ready || force || self.xf.x.lint.world != world;
        let before = if again { Default::default() } else { std::mem::take(&mut self.xf.x.lint.seen) };
        let (wanted, seen) = lint_scope::to_check(&scripts, &before);
        drop(scripts);
        if engine_ready {
            self.xf.x.lint.world = world;
            self.xf.x.lint.seen = seen;
        } else {
            self.xf.x.lint.seen.clear();
        }
        for (index, (p, text)) in files.into_iter().zip(texts).enumerate() {
            if !wanted.contains(&index) {
                continue;
            }
            if engine_ready && self.request_project_lint(&p, &text) {
                continue;
            }
            self.project_diags.retain(|(path, _)| path != &p);
            let style: Style = project::style_of(&p, &text);
            let options = lint_settings::options_for(Some(&root), &p);
            for d in eide::lint_with(&text, style, &self.db, &self.project_classes, &options) {
                self.project_diags.push((p.clone(), d));
            }
        }
        if engine_ready {
            self.xf.x.lint.project_signature = signature;
        }
        self.project_lint_pending > 0
    }

    pub(super) fn fix_errors_first(&mut self) {
        let lines: Vec<String> =
            self.visible_log().into_iter().rev().filter(|m| m.starts_with("SCRIPT ERROR") || m.starts_with("ERROR")).take(40).collect();
        let count: usize = lines.len().clamp(1, 99);
        let first: String = lines.first().cloned().unwrap_or_else(|| "A script could not be compiled. See Problems and Output.".into());
        self.dlg = Some(Dlg::FixErrors { count, first });
    }
}
