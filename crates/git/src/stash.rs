//! Work that is stored for later (git calls it a stash).

use crate::history::{commit_id, has_commits};
use crate::ignored::spare;
use crate::merge::{conflicts, stored};
use crate::repo::{Repo, fail};
use crate::run::{Error, Git, Result};

/// Work that is stored. `id` is the commit that git keeps it in: its place in the list changes with every other one.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub id: String,
    pub name: String,
}

impl Repo<'_> {
    /// Takes everything that is not committed out of the files, new files too, and stores it under a name.
    pub fn store(&self, name: &str) -> Result<()> {
        let _held = self.hold()?;
        self.whole_only()?;
        self.ready()?;
        self.has_started()?;
        if self.changes()?.is_empty() {
            return fail("There is nothing to store");
        }
        self.files.before_change()?;
        // git refuses to leave out a folder that is not there.
        let own = self.files.own_folders().into_iter().filter(|own| self.folder.join(own).is_dir());
        let left_out = own.map(|own| format!(":(exclude,top){own}"));
        let git = self.as_me(&["stash", "push", "-q", "--include-untracked", "-m", name, "--", "."])?;
        git.env("GIT_LITERAL_PATHSPECS", "0").args(left_out).bytes().map(|_| ())
    }

    /// The stored work, the newest first.
    pub fn stored(&self) -> Result<Vec<Stored>> {
        if !has_commits(self.folder) {
            return Ok(vec![]);
        }
        let list = Git::at(self.folder, ["stash", "list", "--format=%H%x1f%gs"]).text()?;
        let read = |line: &str| line.split_once('\x1f').map(|(id, name)| Stored { id: id.into(), name: name.into() });
        Ok(list.lines().filter_map(read).collect())
    }

    /// Puts stored work back into the files, and then forgets it. Where it clashes with newer work the user is asked, and it
    /// stays stored too: gives the files that clash.
    pub fn take_back(&self, id: &str) -> Result<Vec<String>> {
        let _held = self.hold()?;
        self.whole_only()?;
        // Only then is every clash after it one of the stored work, and not a file that is being fixed by hand.
        self.ready()?;
        spare(self.folder, &format!("{id}^"), id, "stored work")?;
        // git would put back the other files and then stop at these.
        let new = self.new_files(id)?;
        if let Some(there) = new.iter().find(|file| self.folder.join(file).symlink_metadata().is_ok()) {
            return fail(format!("{there} is new in the stored work, and is here already. Move it away first. Nothing was changed"));
        }
        self.files.before_change()?;
        let place = self.place(id)?;
        if let Err(why) = self.as_me(&["stash", "pop", "-q", &place])?.bytes() {
            let open = conflicts(self.folder);
            if open.is_empty() {
                return Err(why);
            }
            // The stored version is in no commit once the work is forgotten.
            for file in &open {
                if let Some(theirs) = stored(self.folder, &format!(":3:./{file}"))? {
                    self.files.keep(file, &theirs)?;
                }
            }
            let left = self.combine(open)?;
            if !left.is_empty() {
                return Ok(left);
            }
            if let Some(missing) = new.iter().find(|file| self.folder.join(file).symlink_metadata().is_err()) {
                return fail(format!("{missing} could not be put back, so the work stays stored too"));
            }
            Git::at(self.folder, ["stash", "drop", "-q", &self.place(id)?]).bytes()?;
        }
        Ok(vec![])
    }

    /// Deletes stored work.
    pub fn forget(&self, id: &str) -> Result<()> {
        let _held = self.hold()?;
        Git::at(self.folder, ["stash", "drop", "-q", &self.place(id)?]).bytes().map(|_| ())
    }

    /// git's name for stored work: its place in the list.
    fn place(&self, id: &str) -> Result<String> {
        let place = self.stored()?.iter().position(|stored| stored.id == id);
        place.map(|place| format!("stash@{{{place}}}")).ok_or_else(|| Error::Failed("This work is not stored any more".into()))
    }

    /// The files that were new when the work was stored. git keeps them in a third parent.
    fn new_files(&self, id: &str) -> Result<Vec<String>> {
        let new = format!("{id}^3");
        if commit_id(self.folder, &new).is_none() {
            return Ok(vec![]);
        }
        let list = Git::at(self.folder, ["ls-tree", "-r", "-z", "--name-only", &new]).text()?;
        Ok(list.split_terminator('\0').map(String::from).collect())
    }
}
