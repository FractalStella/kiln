//! A board kept in a file of its own, which other programs can read and change. The file wins when both changed.
use super::*;
use std::path::{Path, PathBuf};

pub(super) const STOP: &str = "Stop keeping this board in a file";
const USE: &str = "Use the file";
const EVERY: Duration = Duration::from_millis(700);

/// The file as it was when the two were last alike.
struct Live {
    mtime: Option<SystemTime>,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub(super) struct LiveFiles {
    files: HashMap<String, Live>,
    /// The files chosen on this computer. A path that only came with a project waits until the user says so.
    chosen: HashSet<String>,
    /// The files that cannot be read, once the user was told.
    told: HashSet<String>,
    poll: Option<Instant>,
    /// The board whose file is being asked for.
    pub target: Option<usize>,
}

fn store() -> Option<PathBuf> {
    let test = cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok();
    crate::shell::data_dir(test).map(|d| d.join("board_live.json"))
}

fn stored() -> HashSet<String> {
    store().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn file_name(link: &str) -> String {
    Path::new(link).file_name().map_or_else(|| link.to_string(), |n| n.to_string_lossy().to_string())
}

impl LiveFiles {
    pub fn load() -> LiveFiles {
        LiveFiles { chosen: stored(), ..LiveFiles::default() }
    }
    fn follows(&self, link: &str) -> bool {
        !link.is_empty() && self.chosen.contains(link)
    }
    fn choose(&mut self, link: &str) {
        if !self.chosen.insert(link.to_string()) {
            return;
        }
        // Another window may have added some.
        self.chosen.extend(stored());
        let Some(path) = store() else { return };
        let saved = serde_json::to_vec(&self.chosen).map_err(std::io::Error::from).and_then(|b| crate::util::files::save_file(path, b));
        if let Err(e) = saved {
            notify(Level::Warn, format!("Couldn't remember the live file for the next time: {e}"));
        }
    }
}

impl Board {
    pub(super) fn live_json(&self, k: usize) -> Vec<u8> {
        serde_json::to_vec(&self.doc.boards[k]).unwrap_or_default()
    }
    /// Board `k` is kept in the file the user chose; `bytes` is the board as the file has it.
    pub(super) fn go_live(&mut self, k: usize, path: &Path, bytes: Vec<u8>) {
        let link = path.to_string_lossy().to_string();
        self.live.choose(&link);
        self.live.told.remove(&link);
        self.live.files.insert(link.clone(), Live { mtime: mtime(path), bytes });
        self.set_link(k, link);
    }
    /// A link is not a step of undo: going back to one would load its file over the board.
    fn set_link(&mut self, k: usize, link: String) {
        let old = std::mem::replace(&mut self.doc.boards[k].link, link.clone());
        self.past.keep_link(k, &old, &link, self.doc.boards.len());
    }
    pub(super) fn stop_live(&mut self, k: usize) {
        let link = self.doc.boards[k].link.clone();
        self.set_link(k, String::new());
        self.live.files.remove(&link);
        self.live.told.remove(&link);
    }
    /// The board in front came with a live file that nobody chose on this computer: asks before the file is used.
    pub(super) fn live_bar(&mut self, ui: &mut egui::Ui) {
        let k = self.active.min(self.doc.boards.len() - 1);
        let link = self.doc.boards[k].link.clone();
        if link.is_empty() || self.live.follows(&link) {
            return;
        }
        theme::edge_bar(ui, "board_live", false, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(theme::size::INSET);
                let words = format!("This board is kept in {}. Use it on this computer?", file_name(&link));
                // A long name is cut, so that both answers stay in view.
                let answers: f32 = [USE, STOP].map(|name| theme::button_width(ui, name) + ui.spacing().item_spacing.x).iter().sum();
                ui.scope(|ui| {
                    ui.set_max_width((ui.available_width() - answers).max(0.0));
                    ui.add(egui::Label::new(words).truncate()).on_hover_text(&link);
                });
                if theme::btn(ui, USE).on_hover_text("The board becomes what the file has, then both follow each other").clicked() {
                    self.live.choose(&link);
                }
                if theme::btn(ui, STOP).on_hover_text("Keep the board as it is here. The file is not touched").clicked() {
                    self.stop_live(k);
                }
            });
        });
    }
    fn live_load(&mut self, k: usize, e: &HashMap<String, Vec<u8>>) -> bool {
        let Some(mut doc) = files::entry(e, "boards.json").and_then(|b| crate::project::parse::<Doc>(b)) else { return false };
        repair(&mut doc);
        let Some(mut bd) = doc.boards.into_iter().next() else { return false };
        // What was changed here just before is a step of its own.
        self.commit_now();
        self.adopt_pictures(&mut bd, |name| files::entry(e, name));
        bd.link = self.doc.boards[k].link.clone();
        self.doc.boards[k] = bd;
        true
    }
    pub(super) fn live_sync(&mut self, ctx: &egui::Context) {
        if !self.doc.boards.iter().any(|b| self.live.follows(&b.link)) {
            return;
        }
        ctx.request_repaint_after(EVERY);
        if self.live.poll.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        self.live.poll = Some(Instant::now());
        for k in 0..self.doc.boards.len() {
            if self.live.follows(&self.doc.boards[k].link) {
                self.live_step(k);
            }
        }
        // Also while the tab is hidden, or the file of the project would not be saved with it.
        self.flush_undo(ctx);
    }
    /// Takes over what changed in the file of board `k`, or else writes what changed here.
    pub(super) fn live_step(&mut self, k: usize) {
        let link = self.doc.boards[k].link.clone();
        let path = PathBuf::from(&link);
        let now = mtime(&path);
        let known = self.live.files.get(&link).map(|l| l.mtime);
        if now.is_some() && known != Some(now) {
            let read = match crate::project::load_doc(&path) {
                Ok(e) if self.live_load(k, &e) => Ok(()),
                Ok(_) => Err("there is no board in it".to_string()),
                Err(e) => Err(e.to_string()),
            };
            if let Err(why) = read {
                // Tried again at the next look: another program may be in the middle of writing it.
                if self.live.told.insert(link) {
                    let what = "Nothing is written to it until it can be read";
                    notify(Level::Warn, format!("Couldn't read the live file {}: {why}. {what}", path.display()));
                }
                return;
            }
            self.live.told.remove(&link);
            if known.is_some() {
                notify(Level::Info, format!("Board {} updated from {}", self.doc.boards[k].name, file_name(&link)));
            }
            let bytes = self.live_json(k);
            self.live.files.insert(link, Live { mtime: now, bytes });
            return;
        }
        let bytes = self.live_json(k);
        if self.live.files.get(&link).is_some_and(|l| l.bytes == bytes) {
            return;
        }
        let entries: Vec<(String, Vec<u8>)> = self.board_entries(&[k]).into_iter().map(|(n, v)| (format!("board/{n}"), v)).collect();
        let written = match crate::project::save_doc(&path, &entries) {
            Ok(()) => mtime(&path),
            Err(e) => {
                notify(Level::Warn, format!("Couldn't write {}: {e}", path.display()));
                known.flatten()
            }
        };
        self.live.files.insert(link, Live { mtime: written, bytes });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/live/tests.rs"]
mod tests;
