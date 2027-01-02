//! What is not saved, and how it is written: to its files, to safety copies, and as one file for someone else.
use super::*;

/// A file that was saved.
pub struct WasSaved {
    pub kind: &'static Kind,
    pub file: PathBuf,
    /// Its name from before, when it has another one now.
    pub before: Option<PathBuf>,
}

impl OpenProject {
    /// Whether what this mark is about is another one than in its file.
    pub(super) fn differs(&self, mark: Mark) -> bool {
        if self.alone.is_some() && mark == Mark::Board(self.grid) {
            return false;
        }
        let at = |marks: &Marks| marks.get(&mark).copied().unwrap_or_default();
        at(&self.marks) != at(&self.saved)
    }

    /// Whether a document has to be written, or its file put away.
    pub fn is_unsaved(&self, id: Id) -> bool {
        let Some(document) = self.documents.get(&id) else { return false };
        let Some(board) = self.boards.get(&id) else {
            // One that could not be read keeps its file, even when it was deleted.
            return document.stamp.is_some() && !matches!(document.state, State::Failed(_));
        };
        document.stamp.is_none()
            || self.differs(Mark::Board(id))
            || board.canvases.keys().any(|canvas| self.differs(Mark::Canvas(Place::canvas(id, *canvas))))
    }

    /// Whether the project has work that is not in its files.
    pub fn has_unsaved(&self) -> bool {
        self.differs(Mark::Board(self.grid)) || self.documents.keys().any(|id| self.is_unsaved(*id))
    }

    /// The names of what is not saved.
    pub fn unsaved_names(&self) -> Vec<String> {
        let documents = self.documents.iter().filter(|(id, _)| self.is_unsaved(**id)).map(|(id, _)| self.name(*id));
        let grid = self.differs(Mark::Board(self.grid)).then(|| GRID_NAME.into());
        documents.chain(grid).collect()
    }

    /// Whether it is being written.
    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    /// Writes all that is not saved, on a thread.
    pub(crate) fn save(&mut self, version: Version, ctx: &Context) {
        if self.saving.is_some() {
            self.saves_again = true;
            return;
        }
        let unsaved: Vec<Id> = self.documents.keys().copied().filter(|id| self.is_unsaved(*id)).collect();
        let (mut documents, mut gone) = (vec![], vec![]);
        for id in unsaved {
            let (kind, before) = (self.documents[&id].kind, self.documents[&id].file.clone());
            let file = self.file_for(id);
            if file != before && self.boards.contains_key(&id) {
                // Nothing may look for it under its old name then.
                self.open_now(id);
            }
            let Some(board) = self.boards.get(&id).cloned() else {
                // Undo can bring it back, and its file will not be there.
                self.open_now(id);
                if self.documents[&id].is_open() {
                    gone.push((id, kind, before));
                }
                continue;
            };
            let source = match self.source(id) {
                Ok(source) => source,
                Err(why) => {
                    self.says(Level::Error, format!("{} was not saved", self.name(id)), Some(why));
                    continue;
                }
            };
            let Document { stamp, mut backs_up, .. } = self.documents[&id];
            // What it gives may be half changed.
            backs_up |= self.modules.is_stopped(kind.id);
            documents.push(ToWrite { id, kind, file, before: stamp.map(|_| before), source, board, backs_up });
        }
        let grid = self.differs(Mark::Board(self.grid));
        let grid = grid.then(|| (self.boards[&self.grid].clone(), self.other.clone(), self.grid_backs_up));
        if documents.is_empty() && gone.is_empty() && grid.is_none() {
            return;
        }
        let names = documents.iter().map(|one| (one.id, one.board.name.clone())).collect();
        let written: BTreeSet<Id> = documents.iter().map(|one: &ToWrite| one.id).collect();
        let follow = self.followers(&written);
        let todo = Todo { project: self.project.clone(), version, documents, follow, gone, grid };
        let wake = ctx.clone();
        let job = background::start(move || wake.request_repaint(), move || disk::write(todo));
        self.saving = Some(Saving { marks: self.marks.clone(), names, job: Some(job), _stay: background::stay_open() });
    }

    /// The open documents that are not written but show something of one that is. Not those where something is still on its way:
    /// their pictures stay older, and are made when they are seen next.
    fn followers(&mut self, written: &BTreeSet<Id>) -> Vec<(&'static Kind, Loaded, Board)> {
        let open = self.documents.iter().filter(|(id, document)| document.is_open() && !written.contains(id));
        let open: Vec<(Id, &'static Kind)> = open.map(|(id, document)| (*id, document.kind)).collect();
        let mut all = vec![];
        for (id, kind) in open.into_iter().filter(|(_, kind)| kind.files.is_some_and(|files| files.results.is_some())) {
            let Some(board) = self.boards.get(&id).cloned() else { continue };
            let own: Vec<Place> = board.canvases.keys().map(|canvas| Place::canvas(id, *canvas)).collect();
            let shows = self.change_freely(|whole| whole.needed(&own)).keys().any(|place| written.contains(&place.document));
            let is_done = |place: &Place| matches!(self.states.get(place), None | Some(follow::State::Ready));
            if shows && own.iter().all(is_done) {
                all.extend(self.copy_of(kind, id).map(|loaded| (kind, loaded, board)));
            }
        }
        all
    }

    /// Reads all of a document now.
    pub(super) fn open_now(&mut self, id: Id) {
        let mut hands = hands!(self);
        hands.open_now(id);
        let asks = hands.kiln.taken();
        self.asks.add(asks);
    }

    /// The file that a document has when it is saved: with the name that the user gave it.
    fn file_for(&self, id: Id) -> PathBuf {
        let file = &self.documents[&id].file;
        let now = self.documents[&id].name();
        // Nobody renamed it: a name that another program gave stays as it is.
        if self.name(id) == now {
            return file.clone();
        }
        let name = file_name(&self.name(id), &now);
        // Of two with one name, the second has a number. It keeps that.
        if name == now {
            file.clone()
        } else {
            file.with_file_name(format!("{name}.{}", file.extension().unwrap_or_default().to_string_lossy()))
        }
    }

    /// What a document is written from now.
    fn source(&mut self, id: Id) -> std::result::Result<Source, String> {
        let document = &self.documents[&id];
        let kind = document.kind;
        match &document.state {
            State::Seen => Ok(Source::File),
            State::Failed(why) => Err(format!("It could not be read, so its file stays as it is\n{why}")),
            // One that broke is asked too: most often only what it draws is wrong.
            State::Open => self.copy_of(kind, id).map(Source::Module).ok_or_else(|| format!("{} stopped", kind.name)),
        }
    }

    fn copy_of(&self, kind: &Kind, id: Id) -> Option<Loaded> {
        self.modules.peek_anyway(kind.id, |module| module.copy(id))
    }

    /// Takes what was written. None while it goes on, or nothing did. Else the files that were saved, and whether all went
    /// well.
    pub(crate) fn saved(&mut self, version: &Version, ctx: &Context) -> Option<(Vec<WasSaved>, bool)> {
        let written = background::take(&mut self.saving.as_mut()?.job)?;
        let Saving { marks, names: written_names, .. } = self.saving.take()?;
        let Some(written) = written else {
            self.says(Level::Error, "Your work was not saved", Some("Kiln made a mistake while it was written.".into()));
            return Some((vec![], false));
        };
        let (mut files, mut failed, mut damaged) = (vec![], vec![], vec![]);
        for (id, file, done) in written.documents {
            let Some(document) = self.documents.get_mut(&id) else { continue };
            match done {
                Ok(disk::Saved { stamp, lost }) => {
                    if !lost.is_empty() {
                        damaged.push((document.name(), lost));
                    }
                    let (was_new, before) = (document.stamp.is_none(), std::mem::replace(&mut document.file, file.clone()));
                    (document.stamp, document.backs_up) = (stamp, false);
                    // A file cannot have every name, and the one that was wanted can be taken.
                    if let Some(board) = self.boards.get_mut(&id)
                        && written_names.get(&id) == Some(&board.name)
                    {
                        board.name = document.name();
                    }
                    let own = |mark: &Mark| match mark {
                        Mark::Board(own) => *own == id,
                        Mark::Canvas(canvas) => canvas.document == id,
                    };
                    self.saved.retain(|mark, _| !own(mark));
                    self.saved.extend(marks.iter().filter(|(mark, _)| own(mark)).map(|(mark, number)| (*mark, *number)));
                    self.previews.forget(id);
                    let before = Some(before).filter(|before| !was_new && *before != file);
                    files.push(WasSaved { kind: document.kind, file, before });
                }
                Err(e) => {
                    failed.push(format!("{}\n{e}", file.display()));
                    document.file = file;
                }
            }
        }
        for (name, lost) in damaged {
            self.says(Level::Warning, format!("Parts of {name} could not be read. Kiln kept the old file"), Some(lost.join("\n")));
        }
        for (id, file, done) in written.gone {
            match (done, self.documents.get_mut(&id)) {
                (Ok(()), Some(document)) => document.stamp = None,
                (Err(e), _) => failed.push(format!("{} could not be put away\n{e}", file.display())),
                _ => {}
            }
        }
        match written.grid {
            Some(Ok(stamp)) => {
                (self.grid_stamp, self.grid_backs_up) = (stamp, false);
                let mark = Mark::Board(self.grid);
                match marks.get(&mark) {
                    Some(number) => _ = self.saved.insert(mark, *number),
                    None => _ = self.saved.remove(&mark),
                }
            }
            Some(Err(e)) => failed.push(format!("{}\n{e}", grid::file_of(&self.project).display())),
            None => {}
        }
        // The rest can have been changed meanwhile.
        self.project.about.kiln_version = written.project.about.kiln_version;
        let is_fine = failed.is_empty();
        if !is_fine {
            self.says(Level::Error, format!("{} not saved", was(failed.len())), Some(failed.join("\n\n")));
        }
        if std::mem::take(&mut self.saves_again) && is_fine {
            self.save(version.clone(), ctx);
        }
        Some((files, is_fine))
    }

    /// Everything that is not saved, for the safety copies.
    pub(crate) fn work(&mut self, version: &Version) -> Vec<Unsaved> {
        let mut all = vec![];
        if self.differs(Mark::Board(self.grid)) {
            let (board, other, version) = (self.boards[&self.grid].clone(), self.other.clone(), version.clone());
            all.push(Unsaved {
                id: self.grid,
                changes: self.marks_of(self.grid),
                kind: grid::KIND.into(),
                name: GRID_NAME.into(),
                file: None,
                work: Box::new(move || grid::to_document(&board, &other, &version)),
            });
        }
        let unsaved: Vec<Id> = self.documents.keys().copied().filter(|id| self.boards.contains_key(id) && self.is_unsaved(*id)).collect();
        for id in unsaved {
            let document = &self.documents[&id];
            let (kind, name, file) = (document.kind, self.name(id), document.file.clone());
            let own = document.stamp;
            let (source, board, version, path) = (self.source(id), self.boards[&id].clone(), version.clone(), file.clone());
            // A new one has only the name of a file that is not there yet, and that another one can take.
            // A file without a project is found again by its name alone.
            let own = (own.is_some() || self.alone.is_some()).then_some(file);
            let project = self.project.clone();
            let work = move || {
                let loaded = match source.map_err(std::io::Error::other)? {
                    Source::Module(loaded) => loaded,
                    Source::File => disk::load(&project, kind, &path, id)?.0,
                };
                disk::document_of(kind, &loaded, &board, &version)
            };
            all.push(Unsaved { id, changes: self.marks_of(id), kind: kind.id.into(), name, file: own, work: Box::new(work) });
        }
        all
    }

    /// At which steps a document is.
    fn marks_of(&self, id: Id) -> Marks {
        let own = |mark: &Mark| matches!(mark, Mark::Board(own) if *own == id) || matches!(mark, Mark::Canvas(own) if own.document == id);
        self.marks.iter().filter(|(mark, _)| own(mark)).map(|(mark, number)| (*mark, *number)).collect()
    }

    /// Writes one document as a single file, with all that is in it, for someone else. Gives what has to run on a thread, which
    /// says how much of what others give it is not in the copy.
    pub(crate) fn single(&mut self, id: Id, version: Version) -> Option<impl FnOnce(&Path) -> Result<usize> + Send + 'static> {
        let (kind, file) = (self.documents.get(&id)?.kind, self.documents.get(&id)?.file.clone());
        let (source, board, project) = (self.source(id), self.boards.get(&id)?.clone(), self.project.clone());
        Some(move |to: &Path| {
            let mut loaded = match source.map_err(std::io::Error::other)? {
                Source::Module(loaded) => loaded,
                Source::File => disk::load(&project, kind, &file, id)?.0,
            };
            let results = kind.files.and_then(|files| files.results);
            let missing = results.map_or(0, |results| (results.take_in)(&mut loaded, &board));
            document::save_single(to, &disk::document_of(kind, &loaded, &board, &version)?)?;
            Ok(missing)
        })
    }
}
