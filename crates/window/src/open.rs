//! What is open: one list for all of Kiln, each with its module, its file, and whether that is saved. Without a screen.
use crate::module::{Kind, Module};
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Names something that is open, until Kiln closes. Never given twice.
pub type OpenId = u64;

/// What the disk says of a file: when it was written, and its size.
pub(crate) type Stamp = Option<(SystemTime, u64)>;

/// Reads it. None when the file is not there.
pub(crate) fn stamp(file: &Path) -> Stamp {
    let about = fs::metadata(file).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// An open file, or a module without files.
pub struct Opened {
    pub id: OpenId,
    pub kind: &'static Kind,
    pub module: Box<dyn Module>,
    pub file: Option<PathBuf>,
    /// It has a window of its own.
    pub away: bool,
    /// What it said when it broke. It is not drawn until the user says so.
    pub(crate) broke: Option<String>,
    /// The same, from a question that cannot change it: the window breaks it at the end of the frame.
    pub(crate) fell: RefCell<Option<String>>,
    /// [`Module::changes`], as last heard: a broken module is not asked again.
    pub(crate) changes: u64,
    /// What that was when the file was saved. None when the work was brought back after a crash.
    pub(crate) saved: Option<u64>,
    /// Its file is not in its folder any more, so the work is nowhere else.
    pub(crate) gone: bool,
    /// The file as Kiln last read or wrote it.
    pub(crate) stamp: Stamp,
}

impl Opened {
    /// Whether it has work that is not in its file.
    pub fn is_unsaved(&self) -> bool {
        self.kind.files.is_some() && (self.gone || self.saved != Some(self.changes))
    }
    /// Nothing was done in it yet, so a file can open in its place.
    pub fn is_empty(&self) -> bool {
        self.file.is_none() && !self.is_unsaved()
    }
    /// The step that Undo undoes, or that Redo does again.
    pub(crate) fn next_step(&self, redo: bool) -> Option<String> {
        self.peek(|module| module.next_step(redo))
    }
    /// Asks the module something. One that is broken, or breaks now, answers nothing.
    pub(crate) fn peek<R: Default>(&self, ask: impl FnOnce(&dyn Module) -> R) -> R {
        if self.broke.is_some() || self.fell.borrow().is_some() {
            return R::default();
        }
        catch_unwind(AssertUnwindSafe(|| ask(&*self.module))).unwrap_or_else(|why| {
            *self.fell.borrow_mut() = Some(words_of(why));
            R::default()
        })
    }
    /// The name of its file, or of the module when it has none.
    pub fn name(&self) -> String {
        match (&self.file, self.kind.files) {
            (Some(file), _) => file.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            (None, Some(files)) => format!("New {}", files.name.to_lowercase()),
            (None, None) => self.kind.name.into(),
        }
    }
    /// Its work is in this file now, as it was at `changes`.
    pub(crate) fn is_saved_in(&mut self, file: PathBuf, changes: u64) {
        (self.stamp, self.file, self.saved, self.gone) = (stamp(&file), Some(file), Some(changes), false);
    }
}

/// What a module said when it broke.
pub(crate) fn words_of(why: Box<dyn Any + Send>) -> String {
    let why = why.downcast::<String>().map(|why| *why).or_else(|why| why.downcast::<&str>().map(|why| why.to_string()));
    why.unwrap_or_else(|_| "It did not say why.".into())
}

/// Everything that is open.
#[derive(Default)]
pub struct OpenList {
    all: Vec<Opened>,
    /// The one in Kiln's window. None shows Home.
    shown: Option<OpenId>,
    /// The file that a module showed last, by the id of the module.
    last: HashMap<&'static str, OpenId>,
    next: OpenId,
}

impl OpenList {
    /// Adds a module that was made, after the others of its kind. It does not show yet.
    pub fn add(&mut self, kind: &'static Kind, module: Box<dyn Module>) -> OpenId {
        self.next += 1;
        let changes = module.changes();
        let id = self.next;
        let (broke, fell) = (None, RefCell::default());
        self.all.push(Opened {
            id,
            kind,
            module,
            file: None,
            away: false,
            broke,
            fell,
            changes,
            saved: Some(changes),
            gone: false,
            stamp: None,
        });
        id
    }
    /// Every open file, those of a module in the order of their tabs.
    pub fn all(&self) -> &[Opened] {
        &self.all
    }
    /// The same, to change them.
    pub fn all_mut(&mut self) -> &mut [Opened] {
        &mut self.all
    }
    /// The one with this id.
    pub fn get(&self, id: OpenId) -> Option<&Opened> {
        self.all.iter().find(|opened| opened.id == id)
    }
    /// The same, to change it.
    pub fn get_mut(&mut self, id: OpenId) -> Option<&mut Opened> {
        self.all.iter_mut().find(|opened| opened.id == id)
    }
    /// The one in Kiln's window; None for Home.
    pub fn shown(&self) -> Option<&Opened> {
        self.get(self.shown?)
    }
    /// Shows one, or Home.
    pub fn show(&mut self, id: Option<OpenId>) {
        self.shown = id.filter(|id| self.get(*id).is_some());
        if let Some(opened) = self.shown() {
            let (kind, id) = (opened.kind.id, opened.id);
            self.last.insert(kind, id);
        }
    }
    /// The files that are open in a kind of module, in the order of their tabs.
    pub fn of(&self, kind: &str) -> impl Iterator<Item = &Opened> {
        self.all.iter().filter(move |opened| opened.kind.id == kind)
    }
    /// The file that a kind of module shows when its tab is clicked: the last one that showed.
    pub fn front_of(&self, kind: &str) -> Option<&Opened> {
        self.last.get(kind).and_then(|id| self.get(*id)).or_else(|| self.all.iter().rfind(|opened| opened.kind.id == kind))
    }
    /// The one with this file, also when its path is written another way.
    pub fn with_file(&self, file: &Path) -> Option<&Opened> {
        let real = |file: &Path| fs::canonicalize(file).unwrap_or_else(|_| file.into());
        let file = real(file);
        self.all.iter().find(|opened| opened.file.as_deref().is_some_and(|own| real(own) == file))
    }
    /// Moves the tab of a file in front of another one of its module, or to the end.
    pub fn move_before(&mut self, id: OpenId, before: Option<OpenId>) {
        let Some(from) = self.all.iter().position(|opened| opened.id == id).filter(|_| before != Some(id)) else { return };
        let moved = self.all.remove(from);
        let at = before.and_then(|before| self.all.iter().position(|opened| opened.id == before)).unwrap_or(self.all.len());
        self.all.insert(at, moved);
    }
    /// Closes one, whatever is not saved. When it showed, the next file of its module does, else the one before. `false`
    /// when its module has no other, and Home shows until something else is chosen.
    pub fn close(&mut self, id: OpenId) -> bool {
        let Some(kind) = self.get(id).map(|opened| opened.kind.id) else { return true };
        let files: Vec<OpenId> = self.of(kind).map(|opened| opened.id).collect();
        let at = files.iter().position(|other| *other == id).unwrap_or_default();
        let heir = files.get(at + 1).or_else(|| at.checked_sub(1).and_then(|before| files.get(before))).copied();
        self.all.retain(|opened| opened.id != id);
        if self.last.get(kind) == Some(&id) {
            self.last.remove(kind);
            if let Some(heir) = heir {
                self.last.insert(kind, heir);
            }
        }
        if self.shown == Some(id) {
            self.show(heir);
        }
        heir.is_some()
    }
}
