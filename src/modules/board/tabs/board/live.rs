//! A board kept in a file of its own, which other programs can read and change. The file wins when both changed.
use super::*;
use crate::ui::background::{self, Pending};
use std::path::{Path, PathBuf};

pub(super) const STOP: &str = "Stop keeping this board in a file";
const USE: &str = "Use the file";
const EVERY: Duration = Duration::from_millis(700);

/// What is known of the file of a board.
enum Live {
    /// It was just chosen, so the board is written to it, whatever it holds.
    Chosen,
    /// When it was written and what the board was when the two were last alike.
    Alike { mtime: Option<SystemTime>, board: Bd },
}

/// What a look at the file of a board needs.
struct Job {
    path: PathBuf,
    chosen: bool,
    /// When the file was written, as far as is known.
    mtime: Option<SystemTime>,
    /// The board, when the file does not have it like this.
    board: Option<Bd>,
    next_img: u32,
    imgs: HashMap<u32, Img>,
}

enum Found {
    Alike,
    /// Something else wrote the file.
    News(Option<SystemTime>, files::Came),
    Unreadable(String),
    /// The board was written, or that failed (`trouble`).
    Wrote {
        mtime: Option<SystemTime>,
        board: Bd,
        trouble: Option<String>,
    },
}

impl Job {
    /// Reads the file when it has changed, or else writes what changed here.
    fn run(self) -> Found {
        let now = crate::util::files::written_at(&self.path);
        if !self.chosen && now.is_some() && now != self.mtime {
            return match files::read_file(&self.path, &self.imgs) {
                Ok((mtime, came)) => Found::News(mtime, came),
                Err(why) => Found::Unreadable(why),
            };
        }
        let Some(board) = self.board else { return Found::Alike };
        let known = if self.chosen { now } else { self.mtime };
        let written = crate::project::save_doc(&self.path, &files::own_file(board.clone(), self.next_img, &self.imgs));
        Found::Wrote {
            mtime: if written.is_ok() { crate::util::files::written_at(&self.path) } else { known },
            board,
            trouble: written.err().map(|e| e.to_string()),
        }
    }
}

/// A job that runs. The file of a board has one at a time.
struct Look {
    answer: Option<Pending<Found>>,
    /// The board is not kept in the file any more, or was put in it anew: what this finds does not count.
    stale: bool,
}

#[derive(Default)]
pub(super) struct LiveFiles {
    files: HashMap<String, Live>,
    looks: HashMap<String, Look>,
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

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().to_string()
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
    fn forget(&mut self, link: &str) {
        self.files.remove(link);
        self.told.remove(link);
        if let Some(look) = self.looks.get_mut(link) {
            look.stale = true;
        }
    }
}

impl Board {
    /// Board `k` is kept in the file the user chose. `read` says when that was written, for a board that was just read from
    /// it; without it the board is written to the file.
    pub(super) fn go_live(&mut self, k: usize, path: &Path, read: Option<SystemTime>) {
        let link = path.to_string_lossy().to_string();
        self.live.choose(&link);
        self.live.forget(&link);
        // A file holds one board.
        for other in (0..self.doc.boards.len()).filter(|i| *i != k) {
            if self.doc.boards[other].link == link {
                self.set_link(other, String::new());
            }
        }
        self.set_link(k, link.clone());
        let known = match read {
            Some(_) => Live::Alike { mtime: read, board: self.doc.boards[k].clone() },
            None => Live::Chosen,
        };
        self.live.files.insert(link, known);
    }
    /// Shows the board that is already kept in the file at `path`. False when there is none.
    pub(super) fn show_live(&mut self, path: &Path) -> bool {
        let link = path.to_string_lossy();
        let Some(k) = self.doc.boards.iter().position(|b| b.link == link) else { return false };
        self.live.choose(&link);
        self.show_board(k);
        true
    }
    /// A link is not a step of undo: going back to one would load its file over the board.
    fn set_link(&mut self, k: usize, link: String) {
        let old = std::mem::replace(&mut self.doc.boards[k].link, link.clone());
        self.past.keep_link(k, &old, &link, self.doc.boards.len());
    }
    pub(super) fn stop_live(&mut self, k: usize) {
        let link = self.doc.boards[k].link.clone();
        self.set_link(k, String::new());
        self.live.forget(&link);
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
                let words = format!("This board is kept in {}. Use it on this computer?", file_name(Path::new(&link)));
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
    /// Follows the live files; call it once a frame, also while the tab is hidden.
    pub(super) fn live_sync(&mut self, ctx: &egui::Context) {
        let found = self.take_looks();
        if !self.doc.boards.iter().any(|b| self.live.follows(&b.link)) {
            return;
        }
        ctx.request_repaint_after(EVERY);
        let due = self.live.poll.is_none_or(|t| t.elapsed() >= EVERY);
        if due {
            self.live.poll = Some(Instant::now());
            for k in 0..self.doc.boards.len() {
                self.look(k);
            }
        }
        if due || found {
            // The project would not be saved with it otherwise while the tab is hidden.
            self.flush_undo(ctx);
        }
    }
    /// Looks at the file of board `k` in the background.
    fn look(&mut self, k: usize) {
        let link = self.doc.boards[k].link.clone();
        if !self.live.follows(&link) || self.live.looks.contains_key(&link) {
            return;
        }
        let job = self.job(k);
        // The project is saved with what is written here, so Kiln closing half way would bring the old board back.
        let saving = job.board.is_some().then(background::saving);
        let work = move || {
            let _saving = saving;
            job.run()
        };
        self.live.looks.insert(link, Look { answer: Some(background::start(work)), stale: false });
    }
    fn job(&self, k: usize) -> Job {
        let board = &self.doc.boards[k];
        let known = self.live.files.get(&board.link);
        let (mtime, alike) = match known {
            Some(Live::Alike { mtime, board: as_filed }) => (*mtime, as_filed == board),
            Some(Live::Chosen) | None => (None, false),
        };
        Job {
            path: PathBuf::from(&board.link),
            chosen: matches!(known, Some(Live::Chosen)),
            mtime,
            board: (!alike).then(|| board.clone()),
            next_img: self.doc.next_img,
            imgs: self.imgs.clone(),
        }
    }
    /// Takes in what the looks found. True when one ended.
    fn take_looks(&mut self) -> bool {
        let mut ended = vec![];
        self.live.looks.retain(|link, look| {
            let Some(found) = background::done(&mut look.answer) else { return true };
            ended.extend(found.filter(|_| !look.stale).map(|found| (link.clone(), found)));
            false
        });
        let any = !ended.is_empty();
        for (link, found) in ended {
            self.found(link, found);
        }
        any
    }
    fn found(&mut self, link: String, found: Found) {
        let Some(k) = self.doc.boards.iter().position(|b| b.link == link) else { return };
        let path = PathBuf::from(&link);
        match found {
            Found::Alike => {}
            Found::News(mtime, mut came) => {
                self.live.told.remove(&link);
                // What was changed here just before is a step of its own.
                self.commit_now();
                let mut board = came.boards.swap_remove(0);
                self.adopt_pictures(&mut board, &came.pictures);
                board.link = link.clone();
                board.share = self.doc.boards[k].share.clone();
                // A program that does not know the field leaves it out: that must not put a hidden card on the public page.
                let hidden: HashSet<u32> = self.doc.boards[k].cards().filter(|c| c.hidden).map(|c| c.id).collect();
                share::hide(&mut board, &hidden);
                self.doc.boards[k] = board.clone();
                let name = board.name.clone();
                // The first time it only comes with the project.
                if self.live.files.insert(link, Live::Alike { mtime, board }).is_some() {
                    notify(Level::Info, format!("Board {name} updated from {}", file_name(&path)));
                }
            }
            Found::Unreadable(why) => {
                // Tried again at the next look: another program may be in the middle of writing it.
                if self.live.told.insert(link) {
                    let what = "Nothing is written to it until it can be read";
                    notify(Level::Warn, format!("Couldn't read the live file {}: {why}. {what}", path.display()));
                }
            }
            Found::Wrote { mtime, board, trouble } => {
                if let Some(why) = trouble {
                    notify(Level::Warn, format!("Couldn't write {}: {why}", path.display()));
                }
                self.live.files.insert(link, Live::Alike { mtime, board });
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/live/tests.rs"]
mod tests;
