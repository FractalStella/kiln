//! What comes from elsewhere: work of a Kiln that crashed, and files that another program changed.
use super::*;

impl OpenProject {
    /// Puts work in the place of what is there, after a crash. It is not saved then. `file` is None for a document that never
    /// was, and that the user knew by `name`.
    pub(crate) fn bring_back(
        &mut self,
        kind: &'static Kind,
        file: Option<PathBuf>,
        name: &str,
        document: document::Document,
        ctx: &Context,
    ) -> Result<()> {
        let files = kind.files.ok_or_else(|| std::io::Error::other("this module opens no files"))?;
        let Look { mut board, .. } = disk::look_in(&files, &document.entries, None)?;
        let id = board.id;
        board.name = name.into();
        let loaded = disk::load_from(&files, document.entries, id)?.0;
        if !self.modules.start(kind, ctx) || self.modules.tell(kind.id, |module| module.open(id, loaded)).is_none() {
            return Err(std::io::Error::other("its module stopped"));
        }
        let stamp = file.as_deref().and_then(stamp);
        let file = file.unwrap_or_else(|| {
            let name = file_name(name, files.name);
            self.project.folder.join(files.folder).join(format!("{name}.{}", files.end))
        });
        let now = Document { state: State::Open, ..Document::new(kind, file, stamp) };
        self.documents.insert(id, now);
        self.boards.insert(id, board);
        self.changed(Mark::Board(id));
        self.start_over(id);
        self.place(kind, id);
        Ok(())
    }

    /// The same for the big canvas.
    pub(crate) fn bring_back_grid(&mut self, document: &document::Document) -> Result<()> {
        let grid = Grid::from_document(self.grid, document)?;
        (self.other, _) = (grid.other, self.boards.insert(self.grid, grid.board));
        self.changed(Mark::Board(self.grid));
        self.start_over(self.grid);
        Ok(())
    }

    /// The files to look at now and then, with what was known of them.
    pub(crate) fn watched(&self) -> Vec<(Id, PathBuf)> {
        let there = self.documents.iter().filter(|(id, document)| self.boards.contains_key(id) && document.stamp.is_some());
        let grid = self.alone.is_none().then(|| (self.grid, grid::file_of(&self.project)));
        there.map(|(id, document)| (*id, document.file.clone())).chain(grid).collect()
    }

    /// The disk says `now` of a file: reads it again when another program changed it, but never over work that is not saved.
    pub(crate) fn changed_outside(&mut self, id: Id, now: disk::Stamp, ctx: &Context) {
        if self.saving.is_some() {
            return;
        }
        if id == self.grid {
            return self.grid_changed_outside(now);
        }
        let Some(document) = self.documents.get_mut(&id).filter(|document| document.stamp.is_some() && document.stamp != now) else {
            return;
        };
        // While it was looked at, Kiln itself can have written it.
        if stamp(&document.file) != now {
            return;
        }
        let (kind, file) = (document.kind, document.file.clone());
        let name = self.name(id);
        if !self.modules.takes_work(kind.id) {
            // It is asked again until the user lets it go on.
            return;
        }
        let document = document_mut(&mut self.documents, id);
        if now.is_none() {
            document.stamp = None;
            // Nobody has the rest of it.
            let all = if document.is_open() { "Save to have it there again" } else { "What was in it is gone with it" };
            self.says(Level::Warning, format!("{name} is gone from its folder. {all}"), Some(file.display().to_string()));
            if !self.documents[&id].is_open() {
                // Its place on the big canvas stays: another branch of git, or its new name, can bring it back.
                self.boards.remove(&id);
                self.documents.remove(&id);
                self.start_over(id);
            }
            return;
        }
        if self.is_unsaved(id) {
            document_mut(&mut self.documents, id).stamp = now;
            self.says(Level::Warning, format!("Another program changed {name}. Saving replaces that with yours"), None);
            return;
        }
        let files = kind.files.expect("it has a file");
        let was_open = self.documents[&id].is_open();
        let read = disk::look(&files, &file, Some(id)).and_then(|look| {
            let loaded = if was_open { Some(disk::load(&self.project, kind, &file, id)?) } else { None };
            Ok((look, loaded))
        });
        let (mut look, loaded) = match read {
            Ok(read) => read,
            Err(e) => {
                document_mut(&mut self.documents, id).stamp = now;
                let words = format!("Another program changed {name}, and it cannot be read now. Saving replaces that with yours");
                return self.says(Level::Error, words, Some(format!("{}\n{e}", file.display())));
            }
        };
        let (light, name) = (look.light, document_mut(&mut self.documents, id).name());
        look.board.name.clone_from(&name);
        let (loaded, lost) = loaded.map_or((None, vec![]), |(loaded, lost)| (Some(loaded), lost));
        let told = self.modules.tell(kind.id, |module| match loaded {
            Some(loaded) => module.open(id, loaded),
            None => module.seen(id, light),
        });
        if told.is_none() {
            return;
        }
        let document = document_mut(&mut self.documents, id);
        (document.stamp, document.job, document.backs_up) = (now, None, !look.wrongs.is_empty() || !lost.is_empty());
        if !was_open {
            document.state = State::Seen;
        }
        self.boards.insert(id, look.board);
        self.from_outside = Some(Instant::now());
        self.start_over(id);
        ctx.request_repaint();
        let wrongs: Vec<String> = look.wrongs.iter().map(ToString::to_string).chain(lost).collect();
        self.tell_of(&name, &wrongs, &look.kept);
        if !look.mended.is_empty() {
            self.changed(Mark::Board(id));
        }
        self.says(Level::Info, format!("{name} was changed by another program, and is up to date again"), None);
    }

    fn grid_changed_outside(&mut self, now: disk::Stamp) {
        let file = grid::file_of(&self.project);
        if self.grid_stamp == now || now.is_none() || stamp(&file) != now {
            return;
        }
        self.grid_stamp = now;
        if self.differs(Mark::Board(self.grid)) {
            return self.says(Level::Warning, "Another program changed the big canvas. Saving replaces that with yours", None);
        }
        match grid::read(&file, self.grid) {
            Ok(read) => {
                let old = self.boards.insert(self.grid, read.board);
                self.other = read.other;
                self.grid_backs_up = !read.wrongs.is_empty();
                // Documents that it does not know keep the place that they had.
                let (old, new) = (old.expect("it is always there"), self.boards.get_mut(&self.grid).expect("it was just put there"));
                for (id, standing) in old.documents {
                    if self.documents.contains_key(&id) && !new.documents.contains_key(&id) {
                        let group = standing.group.filter(|group| new.groups.contains_key(group));
                        new.documents.insert(id, Standing { group, ..standing });
                    }
                }
                self.start_over(self.grid);
                self.says(Level::Info, "The big canvas was changed by another program, and is up to date again", None);
            }
            Err(e) => self.says(Level::Error, "Another program changed the big canvas, and it cannot be read now", Some(e.to_string())),
        }
    }
}
