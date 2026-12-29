//! Putting a project on GitHub.

use kiln_auth::github::GitHub;
use kiln_git::folder::{larger, remote_url};
use kiln_git::history::has_commits;
use kiln_git::run::{Error, Result};

use crate::shared::Shared;

impl Shared<'_> {
    /// Makes a repository in the user's account on GitHub, and sends it the project. Gives its address. When GitHub made it
    /// and the push fails, the project has its address already, so `push` tries again.
    pub fn publish(&self, github: &GitHub, name: &str, is_private: bool) -> Result<String> {
        let folder = &self.project.folder;
        // Everything that can be known before GitHub makes something.
        let why = if larger(folder).is_some() {
            Some("This project is only one folder of a larger repository, so it cannot get one of its own")
        } else if remote_url(folder, "origin").is_some() {
            Some("This project is on a server already")
        } else if !has_commits(folder) {
            Some("Make a first commit first")
        } else {
            None
        };
        if let Some(why) = why {
            return Err(Error::Failed(why.into()));
        }
        let git = self.git();
        git.ready()?;
        let address = github.new_repository(name, is_private).map_err(|why| Error::Failed(why.to_string()))?;
        git.publish(&address)?;
        Ok(address)
    }
}
