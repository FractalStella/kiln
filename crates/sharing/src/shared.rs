//! A project whose changes go through git.

use kiln_documents::data::FOLDER;
use kiln_documents::in_git;
use kiln_git::folder::{identity, tracked};
use kiln_git::repo::{Combined, Files, Repo};
use kiln_git::run::{Error, Result};
use kiln_merge::file::{OF_THE_ENGINE, merge};
use kiln_merge::items::Items;
use kiln_project::people::Person;
use kiln_project::project::Project;

/// A kind of document, as the module that it belongs to describes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    /// What the document says it is, such as `paint`.
    pub name: &'static str,
    /// The end of its files, such as `kpaint`. It begins with a `k`.
    pub extension: &'static str,
    /// What the module numbers in it.
    pub items: &'static [Items],
}

/// A project, for git.
pub struct Shared<'a> {
    pub project: &'a Project,
    /// The user. None when they did not say who they are: then git's settings count.
    pub me: Option<&'a Person>,
    /// The documents of all modules.
    pub kinds: &'a [Kind],
}

impl Shared<'_> {
    /// The repository of the project, with every job that git has for it.
    pub fn git(&self) -> Repo<'_> {
        let me = self.me.and_then(|me| {
            let from_git = me.email.trim().is_empty().then(|| identity(Some(&self.project.folder))).flatten();
            me.author(from_git.as_ref().map(|(_, email)| email.as_str()))
        });
        Repo { folder: &self.project.folder, me, files: self }
    }

    /// Tells git which files Kiln merges, for everyone in the project. Call it when a project opens that is in git, or is put
    /// there. A computer without Kiln merges them as text.
    pub fn prepare(&self) -> Result<()> {
        if !tracked(&self.project.folder) {
            return Ok(());
        }
        let extensions = self.kinds.iter().map(|kind| kind.extension).chain(OF_THE_ENGINE);
        let rules: Vec<_> = extensions.map(|extension| format!("*.{extension} merge=kiln")).collect();
        let rules: Vec<_> = rules.iter().map(String::as_str).collect();
        self.project.tell_git(&rules).map_err(|why| Error::Failed(why.to_string()))
    }

    /// What git calls when it merges a file, with what the modules said about it.
    pub(crate) fn merge(kinds: &[Kind], file: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Option<Combined> {
        let items = |name: &str| kinds.iter().find(|kind| kind.name == name).map(|kind| kind.items.to_vec()).unwrap_or_default();
        merge(file, base, mine, theirs, items).map(|merged| Combined { bytes: merged.bytes, clashes: merged.clashes })
    }
}

impl Files for Shared<'_> {
    fn own_folders(&self) -> Vec<String> {
        vec![FOLDER.into()]
    }

    fn before_change(&self) -> Result<()> {
        in_git::before_change(self.project).map_err(failed)
    }

    fn put_aside(&self) -> Result<()> {
        in_git::put_aside(self.project).map_err(failed)
    }

    fn bring_back(&self) -> Result<()> {
        in_git::bring_back(self.project).map_err(failed)
    }

    fn before_commit(&self) -> Result<()> {
        in_git::before_commit(self.project).map_err(failed)
    }

    fn before_push(&self) -> Result<Option<String>> {
        let is_lacking = in_git::is_lacking(self.project).map_err(failed)?;
        Ok(is_lacking.then(|| "Add the data of drawings".into()))
    }

    fn keep(&self, file: &str, bytes: &[u8]) -> Result<()> {
        self.project.keep("project", &self.project.folder.join(file), bytes).map(|_| ()).map_err(failed)
    }

    fn merge(&self, file: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Option<Combined> {
        Shared::merge(self.kinds, file, base, mine, theirs)
    }
}

/// An error of the disk, as one of git.
fn failed(why: std::io::Error) -> Error {
    Error::Failed(why.to_string())
}
