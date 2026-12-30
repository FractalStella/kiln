//! Opening files, saving them on a thread, and noticing what other programs do to them.
use crate::messages::Level;
use crate::module::{Kind, Requests, Write};
use crate::open::{OpenId, stamp};
use crate::own_window::viewport;
use crate::window::KilnWindow;
use egui::Context;
use kiln_base::files::slashed;
use kiln_base::text::file_name;
use kiln_controls::{Answer as Said, Button, Dialog, dialog};
use kiln_documents::document;
use kiln_saving::{Answer, Asked, Choose, SaveInto};
use kiln_system::background::{self, Job};
use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often Kiln looks whether another program changed an open file.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How many files opened last are remembered.
const RECENT: usize = 20;

/// A file that is being written.
pub(crate) struct Saving {
    pub id: OpenId,
    /// It is only a copy, as one file: the work stays in the file it is in.
    is_copy: bool,
    file: PathBuf,
    /// [`changes`](crate::Module::changes) of what is written.
    changes: u64,
    job: Option<Job<Result<()>>>,
    /// Where to save it once more after that: only one write of an open file runs at a time.
    again: Option<PathBuf>,
}

impl KilnWindow {
    /// Begins a new file in a module, or shows the one where nothing was done yet.
    pub(crate) fn new_file(&mut self, kind: &str, ctx: &Context) {
        let empty = self.open.of(kind).find(|opened| opened.is_empty() && opened.broke.is_none()).map(|opened| opened.id);
        let id = empty.or_else(|| self.open_empty(kind, ctx));
        if id.is_some() {
            self.show_tab(id, ctx);
        }
    }

    /// Opens the system's window to choose files.
    pub(crate) fn choose_file(&mut self, ctx: &Context) {
        if self.choosing.is_some() {
            return;
        }
        let kinds = self.program.kinds().iter().filter_map(|kind| Some((kind.name, kind.files?))).collect::<Vec<_>>();
        let ends = |files: &crate::Files| [&[files.end], files.also].concat();
        let mut every: Vec<&str> = kinds.iter().flat_map(|(_, files)| ends(files)).collect();
        every.sort_unstable();
        every.dedup();
        let mut choose = Choose::files("Open a file").types("Everything Kiln opens", &every);
        for (name, files) in &kinds {
            choose = choose.types(&format!("Files of {name}"), &ends(files));
        }
        let beside = self.open.shown().and_then(|opened| opened.file.as_ref()?.parent().map(Path::to_owned));
        if let Some(folder) = beside.or_else(|| self.project.as_ref().map(|project| project.folder.clone())) {
            choose = choose.starts_in(&folder);
        }
        self.choosing = Some(choose.ask(ctx));
    }

    /// Opens a file in the module that does. When several do, the one that shows has it, or else the user is asked.
    pub fn open_file(&mut self, file: &Path, ctx: &Context) {
        if let Some(id) = self.open.with_file(file).map(|opened| opened.id) {
            return self.show_tab(Some(id), ctx);
        }
        let able: Vec<&'static Kind> = self.program.kinds().iter().copied().filter(|kind| kind.opens(file)).collect();
        let own = |kind: &&&'static Kind| kind.files.is_some_and(|files| file.extension().is_some_and(|end| end == files.end));
        let shown = self.open.shown().map(|opened| opened.kind.id);
        let picked = able.iter().find(own).or_else(|| able.iter().find(|kind| Some(kind.id) == shown));
        match (picked, &able[..]) {
            (Some(kind), _) | (None, [kind]) => self.open_in(kind, file, ctx),
            (None, []) => self.say(Level::Info, format!("No module opens {}", name_of(file))),
            _ => self.which = Some(file.into()),
        }
    }

    /// Opens a file in this kind of module: in the place of one where nothing was done yet, or in a tab of its own.
    pub(crate) fn open_in(&mut self, kind: &'static Kind, file: &Path, ctx: &Context) {
        let front = self.open.front_of(kind.id).filter(|opened| opened.is_empty() && opened.broke.is_none()).map(|opened| opened.id);
        let Some(id) = front.or_else(|| self.open_empty(kind.id, ctx)) else { return };
        if self.read(id, file, ctx) {
            self.show_tab(Some(id), ctx);
            self.is_recent(file);
        } else if front.is_none() {
            self.close_now(id);
        }
    }

    /// Lets a module read its file, and says why when it could not.
    pub(crate) fn read(&mut self, id: OpenId, file: &Path, ctx: &Context) -> bool {
        match self.ask_module(id, ctx, |module, kiln| module.open(file, kiln)) {
            Some(Ok(())) => {
                if let Some(opened) = self.open.get_mut(id) {
                    opened.is_saved_in(file.into(), opened.changes);
                }
                true
            }
            Some(Err(e)) => {
                self.fail(format!("{} could not be opened", name_of(file)), format!("{}\n{e}", file.display()));
                false
            }
            None => false,
        }
    }

    /// Puts a file at the top of those that were open last.
    fn is_recent(&mut self, file: &Path) {
        let recent = &mut self.remembered.recent;
        recent.retain(|other| other != file);
        recent.insert(0, file.into());
        recent.truncate(RECENT);
    }

    /// Saves a file, on a thread. One that has no name yet, or `anew` for another one, asks where first.
    pub(crate) fn save(&mut self, id: OpenId, anew: bool, ctx: &Context) {
        let Some(opened) = self.open.get(id) else { return };
        let Some(files) = opened.kind.files else {
            return self.say(Level::Info, format!("{} saves by itself", opened.kind.name));
        };
        if opened.broke.is_some() {
            return self.say(Level::Warning, format!("{} stopped. Press Try again there before you save", opened.kind.name));
        }
        match opened.file.clone().filter(|_| !anew) {
            Some(file) => self.save_in(id, file, ctx),
            None => {
                let what = files.name.to_lowercase();
                let name = opened.file.as_deref().and_then(Path::file_stem).map(|name| name.to_string_lossy().into_owned());
                let title = format!("Save the {what}");
                let own = SaveInto::file(self.project.as_ref(), opened.kind.id, &title, &name.unwrap_or_else(|| format!("New {what}")));
                let mut own = own.types(files.name, &[files.end]).kinds(files.folders).own_file();
                if let Some(folder) = opened.file.as_deref().and_then(Path::parent) {
                    own = own.starts_in(folder);
                }
                self.placing = Some((id, own));
            }
        }
    }

    /// Writes an open file here.
    fn save_in(&mut self, id: OpenId, file: PathBuf, ctx: &Context) {
        if let Some(saving) = self.saving.iter_mut().find(|saving| saving.id == id && !saving.is_copy) {
            saving.again = Some(file);
            return;
        }
        let Some((write, changes)) = self.ask_module(id, ctx, |module, _| (module.write(), module.changes())) else { return };
        self.start_writing(id, file, changes, write, false, ctx);
    }

    /// Writes a file on a thread, which Kiln waits for before it closes.
    fn start_writing(&mut self, id: OpenId, file: PathBuf, changes: u64, write: Write, is_copy: bool, ctx: &Context) {
        let (stay, wake, to) = (background::stay_open(), ctx.clone(), file.clone());
        let job = background::start(
            move || wake.request_repaint_of(egui::ViewportId::ROOT),
            move || {
                let _stay = stay;
                write(&to)
            },
        );
        self.saving.push(Saving { id, is_copy, file, changes, job: Some(job), again: None });
    }

    /// Takes the answers of threads and of the system's window.
    pub(crate) fn finish_jobs(&mut self, ctx: &Context) {
        self.write_single(ctx);
        for file in Asked::answer(&mut self.choosing).unwrap_or_default() {
            self.open_file(&file, ctx);
        }
        for mut saving in std::mem::take(&mut self.saving) {
            let Some(done) = background::take(&mut saving.job) else {
                self.saving.push(saving);
                continue;
            };
            match done {
                Some(Ok(())) if saving.is_copy => self.say(Level::Done, format!("Saved a copy in {}", saving.file.display())),
                Some(Ok(())) => {
                    self.is_recent(&saving.file);
                    if let Some(opened) = self.open.get_mut(saving.id) {
                        opened.is_saved_in(saving.file.clone(), saving.changes);
                        let mut kiln = Requests::new(self.project.as_ref(), Some(&saving.file), opened.away);
                        self.program.saved(opened.kind, &saving.file, &mut kiln);
                        let taken = kiln.taken();
                        self.answer(taken, ctx, Some(saving.id));
                    }
                    // Its safety copy is older than the file now.
                    self.copied_at = None;
                }
                failed => {
                    let why = failed.and_then(Result::err).map_or("The module broke while it was written.".into(), |e| e.to_string());
                    self.fail(format!("{} was not saved", name_of(&saving.file)), format!("{}\n{why}", saving.file.display()));
                    self.stop_leaving();
                }
            }
            if let Some(file) = saving.again {
                self.save_in(saving.id, file, ctx);
            }
        }
        if let Some(copied) = self.copies.as_mut().and_then(|copies| copies.finished()) {
            match copied {
                Ok(failed) if failed.is_empty() => {
                    self.brought_back.extract_if(.., |(_, has_copy)| *has_copy).for_each(|(left, _)| left.forget());
                }
                Ok(failed) => self.fail("Some work has no safety copy. Save it soon", failed.join("\n")),
                Err(e) => self.fail("The safety copies could not be made. Save your work soon", e),
            }
        }
    }

    /// Whether a file is open or being written, by another one than `id`.
    fn has_file(&self, file: &Path, id: Option<OpenId>) -> bool {
        let is_written =
            |saving: &Saving| (saving.is_copy || Some(saving.id) != id) && (saving.file == file || saving.again.as_deref() == Some(file));
        self.open.with_file(file).is_some_and(|other| Some(other.id) != id) || self.saving.iter().any(is_written)
    }

    /// Draws the question where a file goes.
    pub(crate) fn show_placing(&mut self, ctx: &Context) {
        let Some((id, mut place)) = self.placing.take() else { return };
        if self.open.get(id).is_none() {
            return;
        }
        match place.show(ctx) {
            None => self.placing = Some((id, place)),
            Some(Answer::Save(file)) => match self.has_file(&file, Some(id)) {
                true => {
                    self.say(Level::Warning, format!("{} is open in another tab. Close it there first", name_of(&file)));
                    self.stop_leaving();
                }
                false => self.save_in(id, file, ctx),
            },
            Some(Answer::Cancel) => self.stop_leaving(),
        }
    }

    /// Whether a file can be saved as a single one: anywhere but in a project a document already is one.
    pub(crate) fn can_be_single(&self, file: Option<&Path>) -> std::result::Result<(), &'static str> {
        match (file, &self.project) {
            (None, _) => Err("Save it first"),
            (Some(file), Some(project)) if file.starts_with(&project.folder) => Ok(()),
            _ => Err("Outside a project it already is one file"),
        }
    }

    /// Asks where the copy of a document goes that has everything in it.
    pub(crate) fn choose_single(&mut self, id: OpenId, ctx: &Context) {
        let Some((opened, files)) = self.open.get(id).and_then(|opened| Some((opened, opened.kind.files?))) else { return };
        if self.placing_single.is_none() {
            let choose = Choose::save("Save a copy as one file", opened.name()).types(files.name, &[files.end]);
            self.placing_single = Some((id, Some(choose.ask(ctx))));
        }
    }

    /// Writes that copy once the system's window has the answer.
    fn write_single(&mut self, ctx: &Context) {
        let Some((id, asked)) = &mut self.placing_single else { return };
        let (id, Some(files)) = (*id, Asked::answer(asked)) else { return };
        self.placing_single = None;
        let Some(file) = files.into_iter().next() else { return };
        if self.has_file(&file, None) {
            return self.say(Level::Warning, format!("{} is open. Give the copy another name", name_of(&file)));
        }
        if let Some(work) = self.ask_module(id, ctx, |module, _| module.work()) {
            let write = Box::new(move |file: &Path| document::save_single(file, &work()?));
            self.start_writing(id, file, 0, write, true, ctx);
        }
    }

    /// Asks for another name of a file, and gives it that.
    pub(crate) fn show_naming(&mut self, ctx: &Context) {
        let Some((id, mut name)) = self.naming.take() else { return };
        match dialog::ask_text(ctx, "Rename the file", &mut name, "Hero", "Rename") {
            Said::Main => self.rename(id, name.trim(), ctx),
            Said::Waiting => self.naming = Some((id, name)),
            _ => {}
        }
    }

    /// Gives a file another name, with the same ending. Never that of another file.
    fn rename(&mut self, id: OpenId, name: &str, ctx: &Context) {
        let Some((kind, from)) = self.open.get(id).and_then(|opened| Some((opened.kind, opened.file.clone()?))) else { return };
        let end = from.extension().map(|end| format!(".{}", end.to_string_lossy())).unwrap_or_default();
        let to = from.with_file_name(format!("{name}{end}"));
        if to == from {
            return;
        }
        if self.saving.iter().any(|saving| saving.id == id) {
            return self.say(Level::Info, "The file is being written. Rename it in a moment");
        }
        if name.is_empty() || file_name(name, "") != name {
            return self.say(Level::Warning, "This name does not work on every computer. Use letters, digits, spaces, - and _");
        }
        // On Windows, hero and Hero are the same file: that is only another way to write its name. Never through a link.
        let real = |file: &Path| fs::canonicalize(file).ok();
        let is_same = name_of(&to).to_lowercase() == name_of(&from).to_lowercase() && !from.is_symlink() && real(&to) == real(&from);
        if to.exists() && !is_same {
            return self.say(Level::Warning, format!("There is already a {}", name_of(&to)));
        }
        if let Err(e) = fs::rename(&from, &to) {
            return self.fail(format!("{} was not renamed", name_of(&from)), e);
        }
        if let Some(opened) = self.open.get_mut(id) {
            (opened.file, opened.stamp) = (Some(to.clone()), stamp(&to));
        }
        self.remembered.recent.retain(|file| *file != from);
        self.is_recent(&to);
        let mut kiln = Requests::new(self.project.as_ref(), Some(&to), false);
        self.program.renamed(kind, &from, &to, &mut kiln);
        let taken = kiln.taken();
        self.answer(taken, ctx, Some(id));
    }

    /// Looks whether other programs changed the open files, on a thread: a disk of the network can be slow.
    pub(crate) fn look_at_files(&mut self, ctx: &Context) {
        if let Some(Some(stamps)) = background::take(&mut self.stamps) {
            for (id, now) in stamps {
                self.changed_outside(id, now, ctx);
            }
        }
        if self.stamps.is_some() || self.looked_at.elapsed() < LOOK_EVERY {
            return;
        }
        self.looked_at = Instant::now();
        let files: Vec<_> = self.open.all().iter().filter_map(|opened| Some((opened.id, opened.file.clone()?))).collect();
        if !files.is_empty() {
            let wake = ctx.clone();
            let look = move || files.into_iter().map(|(id, file)| (id, stamp(&file))).collect();
            self.stamps = Some(background::start(move || wake.request_repaint_of(egui::ViewportId::ROOT), look));
            ctx.request_repaint_after(LOOK_EVERY);
        }
    }

    /// The disk says `now` of an open file: reads it again when it is another one, but never over work that is not saved.
    fn changed_outside(&mut self, id: OpenId, now: crate::open::Stamp, ctx: &Context) {
        let is_saving = self.saving.iter().any(|saving| saving.id == id);
        // While it was looked at, Kiln itself can have written it.
        let Some(opened) = self.open.get_mut(id).filter(|opened| opened.stamp != now && !is_saving) else { return };
        let Some(file) = opened.file.clone().filter(|file| stamp(file) == now) else { return };
        opened.stamp = now;
        let name = opened.name();
        if now.is_none() {
            opened.gone = true;
            self.say(Level::Warning, format!("{name} is gone from its folder. Save it to have it there again"));
            return;
        }
        opened.gone = false;
        if opened.is_unsaved() {
            self.say(Level::Warning, format!("Another program changed {name}. Saving yours replaces that; Save as keeps both"));
        } else if self.read(id, &file, ctx) {
            self.say(Level::Info, format!("{name} was changed by another program, and is up to date again"));
        }
    }

    /// Opens files that were dropped on a window, or gives them to the module there.
    pub(crate) fn dropped(&mut self, ctx: &Context, place: Option<OpenId>) {
        let files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).collect());
        if files.is_empty() || self.is_busy(ctx) {
            return;
        }
        let here = place.or_else(|| self.open.shown().filter(|opened| !opened.away).map(|opened| opened.id));
        let taken = here.and_then(|id| self.ask_module(id, ctx, |module, kiln| module.drop_files(&files, kiln)));
        if taken != Some(true) {
            files.iter().for_each(|file| self.open_file(file, ctx));
        }
    }

    /// Asks which module opens a file.
    pub(crate) fn show_which(&mut self, ctx: &Context) {
        let Some(file) = self.which.clone() else { return };
        let mut picked = None;
        let kinds: Vec<_> = self.program.kinds().iter().copied().filter(|kind| kind.opens(&file)).collect();
        let answer = Dialog::new(format!("Open {} with", name_of(&file))).id("kiln_which").show(ctx, |ui, buttons| {
            for kind in kinds {
                if Button::new(kind.name).with_icon(kind.icon).tip(kind.about).width(ui.available_width()).show(ui).clicked() {
                    picked = Some(kind);
                    buttons.pick(Said::Main);
                }
            }
        });
        if !answer.waiting() {
            self.which = None;
        }
        if let Some(kind) = picked {
            self.which = None;
            self.open_in(kind, &file, ctx);
        }
    }

    /// Closes one at once, whatever is not saved.
    pub(crate) fn close_now(&mut self, id: OpenId) {
        let Some(module) = self.open.get(id).map(|opened| opened.kind) else { return };
        let kind = module.id;
        // What was not saved is thrown away on purpose: its safety copy too.
        self.copied_at = None;
        let was_shown = self.open.shown().is_some_and(|opened| opened.id == id);
        if !self.open.close(id) {
            self.program.closed(module);
            let order = &mut self.remembered.order;
            let at = order.open.iter().position(|open| open == kind).unwrap_or_default();
            order.remove(kind);
            if was_shown {
                // The tab before it, or the one that takes its place.
                let beside = order.open.get(at.saturating_sub(1)).cloned();
                let next = beside.and_then(|kind| self.open.front_of(&kind)).map(|opened| opened.id);
                self.open.show(next);
            }
        }
    }

    /// The path of a file as the user knows it: in the project without the folder of that.
    pub(crate) fn path_words(&self, file: &Path) -> String {
        let inside = self.project.as_ref().and_then(|project| file.strip_prefix(&project.folder).ok());
        inside.map_or_else(|| file.display().to_string(), slashed)
    }

    /// Whether this window of the system is one of an open file.
    pub(crate) fn window_of(&self, ctx: &Context) -> Option<OpenId> {
        self.open.all().iter().find(|opened| opened.away && viewport(opened.id) == ctx.viewport_id()).map(|opened| opened.id)
    }
}

/// The name of a file.
pub(crate) fn name_of(file: &Path) -> String {
    file.file_name().unwrap_or(file.as_os_str()).to_string_lossy().into_owned()
}
