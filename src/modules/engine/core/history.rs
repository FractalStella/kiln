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
        if to.exists() || std::fs::rename(from, to).is_err() {
            return false;
        }
        for suffix in [".import", ".uid"] {
            let side = PathBuf::from(format!("{}{}", from.display(), suffix));
            if side.exists() {
                let _ = std::fs::rename(&side, PathBuf::from(format!("{}{}", to.display(), suffix)));
            }
        }
        let moved = refs::move_references(&project, &res_path(&project, from), &res_path(&project, to));
        if moved > 0 {
            notify(Level::Success, format!("Updated {moved} file(s) that pointed at it"));
        }
        self.scan_files();
        true
    }

    pub(super) fn delete_to_trash(&mut self, path: &Path) {
        let Some(held) = self.trash_path(path) else {
            notify(Level::Error, "It could not be deleted. It may be open in another program, or you may not have permission");
            return;
        };
        self.record_step(Step::Deleted { path: path.to_path_buf(), held }, format!("Delete {}", name_of(path)));
        self.scan_files();
    }

    fn write_text(&mut self, path: &Path, text: &str) -> bool {
        if let Some(i) = self.open_files.iter().position(|f| f.path == path) {
            let mut f = self.open_files.remove(i);
            f.text = text.to_string();
            self.save_open_file(&mut f);
            self.open_files.insert(i, f);
            true
        } else {
            crate::util::save_file(path, text).is_ok()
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
#[path = "../../../../tests/unit/modules/engine/history/tests.rs"]
mod tests;
