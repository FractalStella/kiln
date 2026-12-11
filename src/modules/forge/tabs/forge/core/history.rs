use super::*;
use std::time::Instant;

pub(crate) enum Step {
    Text { path: PathBuf, before: String, after: String },
    Moved { name: String, from_dir: String, to_dir: String },
    MovedMany(Vec<(String, String, String)>),
    Renamed { from: PathBuf, to: PathBuf },
    Created { path: PathBuf, held: Option<PathBuf> },
    Deleted { path: PathBuf, held: PathBuf },
}

pub(crate) struct Done {
    pub step: Step,
    pub label: String,
    pub at: Instant,
}

#[derive(Default)]
pub(crate) struct Hist {
    pub done: Vec<Done>,
    pub undone: Vec<Done>,
    pub marks: Vec<Instant>,
    pub redo_marks: Vec<Instant>,
    pub quiet: bool,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub(crate) enum Pick {
    Scene,
    Other,
    Nothing,
}

impl Hist {
    pub fn push(&mut self, step: Step, label: String) -> bool {
        if self.quiet {
            return false;
        }
        self.undone.clear();
        self.redo_marks.clear();
        self.done.push(Done { step, label, at: Instant::now() });
        if self.done.len() > 200 {
            self.done.remove(0);
        }
        true
    }

    pub fn sync_scene(&mut self, undo_n: usize, redo_n: usize) {
        while self.marks.len() < undo_n {
            self.marks.push(Instant::now());
        }
        self.marks.truncate(undo_n);
        while self.redo_marks.len() < redo_n {
            self.redo_marks.push(Instant::now());
        }
        self.redo_marks.truncate(redo_n);
    }

    pub fn pick_undo(&self, scene_can: bool) -> Pick {
        let scene: Option<Instant> = if scene_can { self.marks.last().copied().or(Some(Instant::now())) } else { None };
        match (scene, self.done.last().map(|d| d.at)) {
            (Some(a), Some(b)) => {
                if a >= b {
                    Pick::Scene
                } else {
                    Pick::Other
                }
            }
            (Some(_), None) => Pick::Scene,
            (None, Some(_)) => Pick::Other,
            (None, None) => Pick::Nothing,
        }
    }

    pub fn pick_redo(&self, scene_can: bool) -> Pick {
        let scene: Option<Instant> = if scene_can { self.redo_marks.last().copied().or(Some(Instant::now())) } else { None };
        match (scene, self.undone.last().map(|d| d.at)) {
            (Some(a), Some(b)) => {
                if a >= b {
                    Pick::Scene
                } else {
                    Pick::Other
                }
            }
            (Some(_), None) => Pick::Scene,
            (None, Some(_)) => Pick::Other,
            (None, None) => Pick::Nothing,
        }
    }
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
fn join_res(dir: &str, name: &str) -> String {
    if dir.is_empty() { format!("res://{name}") } else { format!("res://{}/{}", dir.trim_end_matches('/'), name) }
}

impl Engine {
    pub(super) fn record_step(&mut self, step: Step, label: String) {
        if self.xf.x.hist.push(step, label) && self.scene.as_ref().is_some_and(|s| s.can_redo) {
            self.call("clear_redo", Value::Null, Rk::Quiet);
        }
    }

    pub(super) fn record_text(&mut self, path: &Path, before: &str, after: &str) {
        if before == after {
            return;
        }
        self.record_step(
            Step::Text { path: path.to_path_buf(), before: before.to_string(), after: after.to_string() },
            format!("Edit {}", name_of(path)),
        );
    }

    pub(super) fn record_move(&mut self, name: &str, from_dir: &str, to_dir: &str) {
        self.record_step(
            Step::Moved { name: name.to_string(), from_dir: from_dir.to_string(), to_dir: to_dir.to_string() },
            format!("Move {name}"),
        );
    }

    pub(super) fn record_created(&mut self, paths: &[PathBuf]) {
        for p in paths {
            self.record_step(Step::Created { path: p.clone(), held: None }, format!("Create {}", name_of(p)));
        }
    }

    pub(super) fn trash_dir(&self) -> Option<PathBuf> {
        self.project().map(|p| p.join(".kiln").join("trash"))
    }

    pub(super) fn purge_old_trash(&self) {
        let Some(dir) = self.trash_dir() else { return };
        let cutoff = std::time::SystemTime::now() - Duration::from_secs(14 * 24 * 3600);
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < cutoff) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    fn trash_path(&mut self, path: &Path) -> Option<PathBuf> {
        let dir = self.trash_dir()?;
        let id = format!(
            "{}-{}",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0),
            self.xf.x.hist.done.len() + self.xf.x.hist.undone.len()
        );
        let slot = dir.join(id);
        std::fs::create_dir_all(&slot).ok()?;
        let held = slot.join(path.file_name()?);
        std::fs::rename(path, &held).ok()?;
        for suffix in [".import", ".uid"] {
            let side = PathBuf::from(format!("{}{}", path.display(), suffix));
            if side.exists() {
                let _ = std::fs::rename(&side, PathBuf::from(format!("{}{}", held.display(), suffix)));
            }
        }
        Some(held)
    }

    fn restore_path(&mut self, held: &Path, path: &Path) -> bool {
        if path.exists() {
            notify(Level::Warn, format!("{} exists already, so it cannot be put back", name_of(path)));
            return false;
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::rename(held, path).is_err() {
            return false;
        }
        for suffix in [".import", ".uid"] {
            let side = PathBuf::from(format!("{}{}", held.display(), suffix));
            if side.exists() {
                let _ = std::fs::rename(&side, PathBuf::from(format!("{}{}", path.display(), suffix)));
            }
        }
        true
    }

    pub(super) fn rename_with_refs(&mut self, from: &Path, to: &Path) -> bool {
        let Some(project) = self.project() else { return false };
        if (to.exists() && !same_file_other_case(from, to)) || std::fs::rename(from, to).is_err() {
            return false;
        }
        for suffix in [".import", ".uid"] {
            let side = PathBuf::from(format!("{}{}", from.display(), suffix));
            if side.exists() {
                let _ = std::fs::rename(&side, PathBuf::from(format!("{}{}", to.display(), suffix)));
            }
        }
        let mut moved = refs::move_references(&project, &res_path(&project, from), &res_path(&project, to));
        if to.extension().is_some_and(|e| e == "kn") {
            let (old_gd, new_gd) = (from.with_extension("gd"), to.with_extension("gd"));
            let generated = std::fs::read_to_string(&old_gd).ok().filter(|t| t.contains("# kiln-generated-from:"));
            if let Some(text) = generated
                && !new_gd.exists()
                && std::fs::rename(&old_gd, &new_gd).is_ok()
            {
                let old_name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let new_name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let _ = crate::util::files::save_file(
                    &new_gd,
                    text.replace(&format!("# kiln-generated-from: {old_name}"), &format!("# kiln-generated-from: {new_name}")),
                );
                let side = PathBuf::from(format!("{}.uid", old_gd.display()));
                if side.exists() {
                    let _ = std::fs::rename(&side, PathBuf::from(format!("{}.uid", new_gd.display())));
                }
                moved += refs::move_references(&project, &res_path(&project, &old_gd), &res_path(&project, &new_gd));
                self.follow_moved_path(&project, &old_gd, &new_gd);
            }
        }
        if to.extension().is_some_and(|e| e == "cs") {
            let old_class = from.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let new_class = to.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Ok(text) = std::fs::read_to_string(to) {
                let renamed = rename_csharp_class(&text, &old_class, &new_class);
                if renamed != text && self.write_text(to, &renamed) {
                    notify(Level::Info, format!("Renamed the class {old_class} to {new_class} so it matches the file, as Godot needs"));
                }
            }
        }
        self.follow_moved_path(&project, from, to);
        if moved > 0 {
            notify(Level::Success, format!("Updated {moved} file(s) that pointed at it"));
        }
        self.scan_files();
        true
    }

    pub(super) fn follow_moved_path(&mut self, project: &Path, from: &Path, to: &Path) {
        let (old_res, new_res) = (res_path(project, from), res_path(project, to));
        let swap = |path: &str| -> Option<String> {
            if path == old_res {
                Some(new_res.clone())
            } else {
                path.strip_prefix(&format!("{old_res}/")).map(|rest| format!("{new_res}/{rest}"))
            }
        };
        for tab in self.xf.tabs.iter_mut() {
            if let Some(next) = swap(tab) {
                *tab = next;
            }
        }
        let current: Option<String> = self.scene.as_ref().and_then(|s| swap(&s.path));
        if let Some(next) = current {
            let old = self.scene.as_ref().map(|s| s.path.clone()).unwrap_or_default();
            if let Some(s) = self.scene.as_mut() {
                s.path = next.clone();
            }
            self.call("set_scene_path", json!([old, next]), Rk::Quiet);
        }
        let mut pairs: Vec<(String, String)> = vec![];
        if to.is_dir() {
            fn files_in(dir: &Path, out: &mut Vec<PathBuf>) {
                for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        files_in(&path, out);
                    } else {
                        out.push(path);
                    }
                }
            }
            let mut inside = vec![];
            files_in(to, &mut inside);
            for now in inside {
                if let Ok(rest) = now.strip_prefix(to) {
                    pairs.push((res_path(project, &from.join(rest)), res_path(project, &now)));
                }
            }
        } else {
            pairs.push((old_res.clone(), new_res.clone()));
        }
        self.call("res_moved", json!([pairs]), Rk::Quiet);
        for f in self.open_files.iter_mut() {
            if f.path == from {
                f.path = to.to_path_buf();
            } else if let Ok(rest) = f.path.strip_prefix(from) {
                f.path = to.join(rest);
            }
        }
    }

    pub(super) fn delete_to_trash(&mut self, path: &Path) {
        let Some(held) = self.trash_path(path) else {
            notify(Level::Error, "It could not be deleted. It may be open in another program, or you may not have permission");
            return;
        };
        self.record_step(Step::Deleted { path: path.to_path_buf(), held }, format!("Delete {}", name_of(path)));
        self.forget_deleted(path);
        self.scan_files();
    }

    /// Open tabs of a deleted file or folder must go, or saving them would bring the file back.
    pub(super) fn forget_deleted(&mut self, path: &Path) {
        self.open_files.retain(|f| !f.path.starts_with(path));
        if self.center > self.open_files.len() {
            self.center = self.open_files.len();
        }
        let Some(project) = self.project() else { return };
        let res: String = res_path(&project, path);
        let inside = |p: &str| p == res || p.starts_with(&format!("{res}/"));
        self.xf.tabs.retain(|t| !inside(t));
        if self.scene.as_ref().is_some_and(|s| inside(&s.path)) {
            self.ops_cmd(scene_ops::Cmd::Close);
        }
    }

    fn write_text(&mut self, path: &Path, text: &str) -> bool {
        if let Some(i) = self.open_files.iter().position(|f| f.path == path) {
            let mut f = self.open_files.remove(i);
            f.text = text.to_string();
            self.save_open_file(&mut f);
            self.open_files.insert(i, f);
            true
        } else {
            crate::util::files::save_file(path, text).is_ok()
        }
    }

    fn apply_step(&mut self, step: &mut Step, undo: bool) -> bool {
        let Some(project) = self.project() else { return false };
        match step {
            Step::Text { path, before, after } => {
                let text = if undo { before.clone() } else { after.clone() };
                self.write_text(path, &text)
            }
            Step::Moved { name, from_dir, to_dir } => {
                let (src, dst) = if undo { (to_dir.clone(), from_dir.clone()) } else { (from_dir.clone(), to_dir.clone()) };
                self.move_file(&join_res(&src, name), &dst);
                project.join(if dst.is_empty() { name.clone() } else { format!("{dst}/{name}") }).exists()
            }
            Step::MovedMany(items) => {
                let mut order: Vec<(String, String, String)> = items.clone();
                if undo {
                    order.reverse();
                }
                let mut all: bool = true;
                for (name, from_dir, to_dir) in order {
                    let (src, dst) = if undo { (to_dir, from_dir) } else { (from_dir, to_dir) };
                    self.move_file(&join_res(&src, &name), &dst);
                    all &= project.join(if dst.is_empty() { name.clone() } else { format!("{dst}/{name}") }).exists();
                }
                all
            }
            Step::Renamed { from, to } => {
                let (a, b) = if undo { (to.clone(), from.clone()) } else { (from.clone(), to.clone()) };
                self.rename_with_refs(&a, &b)
            }
            Step::Created { path, held } => {
                if undo {
                    match self.trash_path(path) {
                        Some(h) => {
                            *held = Some(h);
                            self.scan_files();
                            true
                        }
                        None => false,
                    }
                } else if let Some(h) = held.clone() {
                    let ok = self.restore_path(&h, path);
                    if ok {
                        self.scan_files();
                    }
                    ok
                } else {
                    false
                }
            }
            Step::Deleted { path, held } => {
                if undo {
                    let ok = self.restore_path(&held.clone(), path);
                    if ok {
                        self.scan_files();
                    }
                    ok
                } else {
                    match self.trash_path(path) {
                        Some(h) => {
                            *held = h;
                            self.forget_deleted(path);
                            self.scan_files();
                            true
                        }
                        None => false,
                    }
                }
            }
        }
    }

    pub(super) fn can_undo_any(&self) -> bool {
        self.scene.as_ref().is_some_and(|s| s.can_undo) || !self.xf.x.hist.done.is_empty()
    }
    pub(super) fn can_redo_any(&self) -> bool {
        self.scene.as_ref().is_some_and(|s| s.can_redo) || !self.xf.x.hist.undone.is_empty()
    }

    pub(super) fn undo_label(&self) -> String {
        let scene_can = self.scene.as_ref().is_some_and(|s| s.can_undo);
        match self.xf.x.hist.pick_undo(scene_can) {
            Pick::Scene => self.xf.x.history.last().cloned().unwrap_or_else(|| "scene edit".into()),
            Pick::Other => self.xf.x.hist.done.last().map(|d| d.label.clone()).unwrap_or_default(),
            Pick::Nothing => String::new(),
        }
    }

    pub(super) fn redo_label(&self) -> String {
        let scene_can = self.scene.as_ref().is_some_and(|s| s.can_redo);
        match self.xf.x.hist.pick_redo(scene_can) {
            Pick::Scene => "scene edit".into(),
            Pick::Other => self.xf.x.hist.undone.last().map(|d| d.label.clone()).unwrap_or_default(),
            Pick::Nothing => String::new(),
        }
    }

    pub(super) fn undo_any(&mut self) {
        let scene_can = self.scene.as_ref().is_some_and(|s| s.can_undo);
        match self.xf.x.hist.pick_undo(scene_can) {
            Pick::Scene => {
                self.xf.x.hist.marks.pop();
                self.call("undo", Value::Null, Rk::Quiet);
                self.xf.x.anim_stale = true;
            }
            Pick::Other => {
                let Some(mut d) = self.xf.x.hist.done.pop() else { return };
                self.xf.x.hist.quiet = true;
                let ok = self.apply_step(&mut d.step, true);
                self.xf.x.hist.quiet = false;
                if ok {
                    d.at = Instant::now();
                    notify(Level::Info, format!("Undid: {}", d.label));
                    self.xf.x.hist.undone.push(d);
                } else {
                    notify(Level::Warn, format!("Could not undo: {}", d.label));
                }
            }
            Pick::Nothing => notify(Level::Info, "Nothing to undo"),
        }
    }

    pub(super) fn redo_any(&mut self) {
        let scene_can = self.scene.as_ref().is_some_and(|s| s.can_redo);
        match self.xf.x.hist.pick_redo(scene_can) {
            Pick::Scene => {
                self.xf.x.hist.redo_marks.pop();
                self.call("redo", Value::Null, Rk::Quiet);
                self.xf.x.anim_stale = true;
            }
            Pick::Other => {
                let Some(mut d) = self.xf.x.hist.undone.pop() else { return };
                self.xf.x.hist.quiet = true;
                let ok = self.apply_step(&mut d.step, false);
                self.xf.x.hist.quiet = false;
                if ok {
                    d.at = Instant::now();
                    notify(Level::Info, format!("Redid: {}", d.label));
                    self.xf.x.hist.done.push(d);
                } else {
                    notify(Level::Warn, format!("Could not redo: {}", d.label));
                }
            }
            Pick::Nothing => notify(Level::Info, "Nothing to redo"),
        }
    }

    pub(super) fn history_rows(&self) -> Vec<(Instant, String)> {
        let h = &self.xf.x.hist;
        let mut rows: Vec<(Instant, String)> = vec![];
        let labels = &self.xf.x.history;
        let off = labels.len().saturating_sub(h.marks.len());
        for (i, t) in h.marks.iter().enumerate() {
            rows.push((*t, labels.get(off + i).cloned().unwrap_or_else(|| "scene edit".into())));
        }
        for d in &h.done {
            rows.push((d.at, d.label.clone()));
        }
        rows.sort_by(|a, b| b.0.cmp(&a.0));
        rows
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/history/tests.rs"]
mod tests;

pub(super) fn rename_csharp_class(text: &str, old: &str, new: &str) -> String {
    if old.is_empty() || new.is_empty() || old == new || !new.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let is_head = line.contains("class ") && {
            let after = line.split("class ").nth(1).unwrap_or("");
            let name: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            name == old
        };
        if is_head {
            out.push_str(&line.replacen(&format!("class {old}"), &format!("class {new}"), 1));
        } else {
            let mut rest = line;
            let mut done = String::new();
            while let Some(at) = rest.find(old) {
                let before_ok = rest[..at].chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
                let after_ok = rest[at + old.len()..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
                let is_ctor = before_ok
                    && after_ok
                    && rest[..at].trim_end().ends_with("public")
                    && rest[at + old.len()..].trim_start().starts_with('(');
                done.push_str(&rest[..at]);
                done.push_str(if is_ctor { new } else { old });
                rest = &rest[at + old.len()..];
            }
            done.push_str(rest);
            out.push_str(&done);
        }
    }
    out
}

/// True when `to` is the very same file as `from` under another spelling, which is how a case-only rename looks on Windows and macOS.
pub(super) fn same_file_other_case(from: &Path, to: &Path) -> bool {
    from != to
        && from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase()
        && matches!((std::fs::canonicalize(from), std::fs::canonicalize(to)), (Ok(a), Ok(b)) if a == b)
}
