//! Open files side by side. In a module with file tabs (`suite::file_tabs`) every open file is a copy of the module, and
//! the module draws them as tabs over its bar (`ui::open_items::files`). The top bar shows such a module once.
use super::*;
use crate::ui::open_items::{self, File, FileAsk, Files};

impl Shell {
    /// The copies of `m` in the main window, in the order of their tabs. Only `m` for a module without file tabs, and
    /// for one in a window of its own.
    pub(super) fn files_of(&self, m: &'static Module) -> Vec<&'static Module> {
        if !suite::file_tabs(m.id) || self.is_popped(m.id) {
            return vec![m];
        }
        let base = suite::base_id(m.id);
        self.open.iter().copied().filter(|o| suite::base_id(o.id) == base && !self.is_popped(o.id)).collect()
    }

    /// The copy that stands for `m` in the top bar: the first of its files.
    pub(super) fn front_of(&self, m: &'static Module) -> &'static Module {
        self.files_of(m).first().copied().unwrap_or(m)
    }

    /// What the top bar calls `m`.
    pub(super) fn title_of(&self, m: &'static Module) -> &'static str {
        let one = suite::file_tabs(m.id) && !self.is_popped(m.id);
        suite::module(suite::base_id(m.id)).filter(|_| one).unwrap_or(m).title
    }

    /// The file of `m` that was shown last, for a click on its tab in the top bar.
    pub(super) fn last_file_of(&self, m: &'static Module) -> &'static Module {
        let used = self.file_used.get(suite::base_id(m.id)).copied();
        self.files_of(m).into_iter().find(|o| Some(o.id) == used).unwrap_or_else(|| self.front_of(m))
    }

    /// Whether `m` or, in a module with file tabs, any of its files has changes that are not saved.
    pub(super) fn shows_unsaved(&self, m: &'static Module) -> bool {
        self.files_of(m).iter().any(|o| self.file_unsaved(o))
    }

    fn file_unsaved(&self, m: &Module) -> bool {
        if self.module.is_some_and(|c| c.id == m.id) { self.dirty_shown } else { self.docs.get(m.id).is_some_and(|d| d.unsaved) }
    }

    fn file_path(&self, m: &Module) -> Option<&PathBuf> {
        let own = if self.module.is_some_and(|c| c.id == m.id) {
            self.project_path.as_ref()
        } else {
            self.docs.get(m.id).and_then(|d| d.path.as_ref())
        };
        self.links.get(m.id).or(own)
    }

    /// Gives the module that is about to be drawn its open files.
    pub(super) fn offer_files(&self, ctx: &egui::Context) {
        let files = self.module.filter(|m| suite::file_tabs(m.id) && !self.is_popped(m.id)).map(|m| {
            let all = self.files_of(m);
            let list = all.iter().map(|o| {
                let path = self.file_path(o);
                File {
                    name: path.and_then(|p| p.file_name()).map_or_else(|| "Untitled".to_string(), |n| n.to_string_lossy().into_owned()),
                    tip: path.map_or_else(|| "Not saved yet".to_string(), |p| p.display().to_string()),
                    unsaved: self.file_unsaved(o),
                }
            });
            let list = list.collect();
            Files { list, cur: all.iter().position(|o| o.id == m.id).unwrap_or(0), recent: self.recent_here(m.id) }
        });
        open_items::offer(ctx, files);
    }

    /// Does what a file tab or its menu asked for.
    pub(super) fn answer_files(&mut self, ctx: &egui::Context) {
        let Some(ask) = open_items::asked(ctx) else { return };
        let Some(m) = self.module.filter(|_| self.unsaved.is_none()) else { return };
        let all = self.files_of(m);
        match ask {
            FileAsk::Show(k) => {
                if let Some(o) = all.get(k) {
                    self.switch_to(Some(*o));
                }
            }
            FileAsk::Close(k) => {
                if let Some(o) = all.get(k) {
                    self.request(Act::CloseTab(o.id), ctx);
                }
            }
            FileAsk::CloseOthers(k) => {
                let rest = all.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, o)| o.id);
                self.tab_closing.extend(rest);
            }
            FileAsk::New => self.request(Act::New, ctx),
            FileAsk::Open => self.open_dialog(ctx),
            FileAsk::Recent(p) => self.open_file(p, ctx),
        }
    }

    /// Whether `p` is open in a copy of `m` other than `m`, in a window of its own too.
    pub(super) fn holder_of(&self, m: &Module, p: &Path) -> Option<&'static Module> {
        if !suite::file_tabs(m.id) {
            return None;
        }
        let same = |o: &&'static Module| suite::base_id(o.id) == suite::base_id(m.id) && o.id != m.id;
        self.open.iter().copied().filter(same).find(|o| self.file_path(o).is_some_and(|at| at == p))
    }

    /// Before a file is made or opened: in a module with file tabs it gets a tab of its own, unless the one that shows
    /// is empty. False when `a` opens a file that has a tab already, which then shows.
    pub(super) fn make_tab_for(&mut self, a: &Act, ctx: &egui::Context) -> bool {
        let Some(m) = self.module.filter(|m| suite::file_tabs(m.id) && !self.is_popped(m.id)) else { return true };
        if !matches!(a, Act::New | Act::Example | Act::Open(_)) {
            return true;
        }
        if let Act::Open(p) = a {
            if self.file_path(m) == Some(p) {
                return true;
            }
            if let Some(o) = self.holder_of(m, p) {
                if self.is_popped(o.id) {
                    self.pop_out(o, ctx);
                } else {
                    self.switch_to(Some(o));
                }
                return false;
            }
        }
        if self.file_path(m).is_some() || self.dirty(true) {
            self.new_instance(m);
        }
        true
    }
}
