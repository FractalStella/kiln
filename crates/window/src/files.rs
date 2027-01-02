//! Opening files, saving the project, and noticing what other programs do to its files.
use crate::disk::{self, stamp};
use crate::leave::Act;
use crate::messages::Level;
use crate::module::{Kind, Request, Requests};
use crate::open::WasSaved;
use crate::views::Where;
use crate::window::{KilnWindow, project_of};
use egui::{Context, ViewportId};
use kiln_base::files::{is_same_place, slashed};
use kiln_nodes::id::Id;
use kiln_project::project::Project;
use kiln_saving::{Asked, Choose};
use kiln_system::background::{self, Job};
use std::io::Result;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often Kiln looks whether another program changed a file of the project.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How many files opened last are remembered.
const RECENT: usize = 20;

/// A copy of a document as one file.
pub(crate) enum Single {
    /// The system's window asks where it goes.
    Asks(Id, Option<Asked>),
    Writes(PathBuf, Option<Job<Result<usize>>>, background::StayOpen),
}

impl Single {
    pub fn is_written(&self) -> bool {
        matches!(self, Single::Writes(..))
    }
}

impl KilnWindow {
    /// The kinds of module that have documents.
    fn kinds_with_files(&self) -> impl Iterator<Item = (&'static Kind, crate::Files)> {
        self.program.kinds().iter().filter_map(|kind| Some((*kind, kind.files?)))
    }

    /// Whether there is a file that Kiln can open.
    pub(crate) fn opens_files(&self) -> bool {
        self.kinds_with_files().next().is_some()
    }

    /// Opens the system's window to choose files.
    pub(crate) fn choose_file(&mut self, ctx: &Context) {
        if self.choosing.is_some() || !self.opens_files() {
            return;
        }
        let ends: Vec<&str> = self.kinds_with_files().map(|(_, files)| files.end).collect();
        let mut choose = Choose::files("Open a file").types("Everything Kiln opens", &ends);
        for (kind, files) in self.kinds_with_files() {
            choose = choose.types(&format!("Files of {}", kind.name), &[files.end]);
        }
        let folder = self.project().map(|project| project.folder.as_path());
        if let Some(folder) = folder.or_else(|| self.alone()?.parent()) {
            choose = choose.starts_in(folder);
        }
        self.choosing = Some(choose.ask(ctx));
    }

    /// Goes to the document in a file. Its project is opened first. One that is in no project opens alone.
    pub(crate) fn open_file(&mut self, file: &Path, ctx: &Context, place: Where) {
        let Some(kind) = self.program.kinds().iter().copied().find(|kind| kind.opens(file)) else {
            return self.say(Level::Info, format!("No module opens {}", name_of(file)));
        };
        let here = Project::folder_of(file);
        if let (Some(open), Some(folder)) = (&mut self.open, here)
            && is_same_place(&open.project.folder, folder)
            && open.in_file(file).is_none()
            && file.exists()
        {
            // It was put there a moment ago.
            let found = disk::look_at(vec![(kind, file.into())], &mut disk::ids_there(open.there()));
            open.take_in(found, ctx);
            self.take_asks(ctx, place);
        }
        if let Some(open) = &self.open
            && let Some(id) = open.in_file(file)
        {
            self.run(Request::Canvas, ctx, place);
            self.enter_document(Some(id), place, true);
            return self.is_recent(file);
        }
        let Some(folder) = here else {
            if !file.is_file() {
                return self.fail(format!("{} is not there", name_of(file)), file.display());
            }
            return self.leave(Act::File(file.into()), ctx);
        };
        let is_here = self.open.as_ref().is_some_and(|open| is_same_place(&open.project.folder, folder));
        if is_here {
            return self.fail(format!("{} could not be opened", name_of(file)), format!("{}\nIt is not on the big canvas", file.display()));
        }
        self.run(Request::Project(Some(folder.into())), ctx, place);
        if self.opening.is_some() || self.leaving.is_some() {
            self.then.push((Request::Open(file.into()), place));
        }
    }

    /// Puts a file at the top of those that were open last.
    pub(crate) fn is_recent(&mut self, file: &Path) {
        let recent = &mut self.remembered.recent;
        recent.retain(|other| other != file);
        recent.insert(0, file.into());
        recent.truncate(RECENT);
    }

    /// Saves everything in the project, on a thread.
    pub(crate) fn save(&mut self, ctx: &Context) {
        let version = self.program.version();
        if let Some(open) = &mut self.open {
            open.save(version, ctx);
            self.take_asks(ctx, None);
        }
    }

    /// Takes the answers of threads and of the system's window.
    pub(crate) fn finish_jobs(&mut self, ctx: &Context) {
        self.finish_opening(ctx);
        self.finish_single(ctx);
        for file in Asked::answer(&mut self.choosing).unwrap_or_default() {
            self.run(Request::Open(file), ctx, None);
        }
        let version = self.program.version();
        if let Some((files, is_fine)) = self.open.as_mut().and_then(|open| open.saved(&version, ctx)) {
            for WasSaved { kind, file, before } in files {
                self.remembered.recent.retain(|other| Some(other) != before.as_ref());
                self.is_recent(&file);
                let mut kiln = Requests::new(project_of(&self.open, &self.opening));
                self.program.saved(kind, &file, &mut kiln);
                let asks = kiln.taken();
                self.answer(asks, ctx, None);
            }
            // The safety copies are older than the files now.
            self.copied_at = None;
            self.take_asks(ctx, None);
            if !is_fine {
                self.stop_leaving();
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

    /// Asks where the copy of a document goes that has everything in it.
    pub(crate) fn choose_single(&mut self, ctx: &Context, place: Where) {
        let (Some((id, _)), Some(open), None) = (self.document_here(place), &self.open, &self.single) else { return };
        let Some((document, files)) = open.documents.get(&id).and_then(|document| Some((document, document.kind.files?))) else { return };
        let choose = Choose::save("Save a copy as one file", name_of(&document.file)).types(files.name, &[files.end]);
        self.single = Some(Single::Asks(id, Some(choose.ask(ctx))));
    }

    /// Writes that copy once the system's window has the answer, and says when it is there.
    fn finish_single(&mut self, ctx: &Context) {
        match &mut self.single {
            None => {}
            Some(Single::Asks(id, asked)) => {
                let (id, Some(files)) = (*id, Asked::answer(asked)) else { return };
                self.single = None;
                let (Some(file), Some(open)) = (files.into_iter().next(), &mut self.open) else { return };
                if open.files().iter().any(|own| is_same_place(own, &file)) {
                    return self.say(Level::Warning, format!("Kiln works with {}. Give the copy another name", name_of(&file)));
                }
                let Some(write) = open.single(id, self.program.version()) else { return };
                let (wake, to) = (ctx.clone(), file.clone());
                let job = background::start(move || wake.request_repaint_of(ViewportId::ROOT), move || write(&to));
                self.single = Some(Single::Writes(file, Some(job), background::stay_open()));
            }
            Some(Single::Writes(file, job, _)) => {
                let (file, Some(done)) = (file.clone(), background::take(job)) else { return };
                self.single = None;
                match done.unwrap_or_else(|| Err(std::io::Error::other("its module stopped while it was written"))) {
                    Ok(0) => self.say(Level::Done, format!("Saved a copy in {}", file.display())),
                    Ok(_) => {
                        let words =
                            "The copy lacks pictures of other canvases that did not come yet. Open it here first, and copy it again";
                        self.say(Level::Warning, words);
                    }
                    Err(e) => {
                        self.fail(format!("{} was not saved", name_of(&file)), format!("{}\n{e}", file.display()));
                        self.stop_leaving();
                    }
                }
            }
        }
    }

    /// Looks whether other programs changed the files of the project, on a thread: a disk of the network can be slow. Files
    /// that are new are looked for when the user comes back to Kiln.
    pub(crate) fn look_at_files(&mut self, ctx: &Context) {
        let is_in_front = ctx.input(|i| i.focused);
        if is_in_front && !std::mem::replace(&mut self.was_in_front, is_in_front) {
            self.find_new(ctx);
        }
        self.was_in_front = is_in_front;
        let stamps = background::take(&mut self.stamps).flatten();
        let found = background::take(&mut self.finding).flatten();
        let Some(open) = &mut self.open else { return };
        for (id, now) in stamps.unwrap_or_default() {
            open.changed_outside(id, now, ctx);
        }
        if let Some(found) = found {
            // What was saved meanwhile is known.
            let known = open.files();
            open.take_in(found.into_iter().filter(|found| !known.contains(&found.file)).collect(), ctx);
        }
        // So every file was looked at once more since the last change.
        open.mend_after(2 * LOOK_EVERY);
        if self.stamps.is_none() && self.looked_at.elapsed() >= LOOK_EVERY {
            self.looked_at = Instant::now();
            let (files, wake) = (open.watched(), ctx.clone());
            let look = move || files.into_iter().map(|(id, file)| (id, stamp(&file))).collect();
            self.stamps = Some(background::start(move || wake.request_repaint_of(ViewportId::ROOT), look));
            ctx.request_repaint_after(LOOK_EVERY);
        }
        self.take_asks(ctx, None);
    }

    /// Looks for documents that were added to the project, such as by a pull.
    pub(crate) fn find_new(&mut self, ctx: &Context) {
        let Some(open) = self.open.as_ref().filter(|open| self.finding.is_none() && open.alone.is_none()) else { return };
        let (folder, known, kinds) = (open.project.folder.clone(), open.files(), self.program.kinds().to_vec());
        let (taken, wake) = (open.there(), ctx.clone());
        let find = move || {
            let files = disk::documents_in(&folder, &kinds).into_iter().filter(|(_, file)| !known.contains(file)).collect();
            // One that is gone has another name now.
            disk::look_at(files, &mut disk::ids_there(taken))
        };
        self.finding = Some(background::start(move || wake.request_repaint_of(ViewportId::ROOT), find));
    }

    /// Opens files that were dropped on a window, or gives them to the module there.
    pub(crate) fn dropped(&mut self, ctx: &Context, place: Where) {
        let files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).collect());
        if files.is_empty() || self.is_busy(ctx) {
            return;
        }
        let view = &self.views[self.at(place)];
        let taken = match (&mut self.open, view.module.filter(|_| self.page == crate::window::Page::Canvas || place.is_some())) {
            (Some(open), Some(module)) => {
                let canvas = view.canvas_of(open, module);
                open.ask(module, |module, kiln| module.drop_files(&files, canvas, kiln))
            }
            _ => None,
        };
        self.take_asks(ctx, place);
        if taken != Some(true) {
            files.into_iter().for_each(|file| self.run(Request::Open(file), ctx, place));
        }
    }

    /// The path of a file as the user knows it: in the project without the folder of that.
    pub(crate) fn path_words(&self, file: &Path) -> String {
        let inside = self.project().and_then(|project| file.strip_prefix(&project.folder).ok());
        inside.map_or_else(|| file.display().to_string(), slashed)
    }
}

/// The name of a file.
pub(crate) fn name_of(file: &Path) -> String {
    file.file_name().unwrap_or(file.as_os_str()).to_string_lossy().into_owned()
}
