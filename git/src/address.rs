//! Addresses of repositories: `https://github.com/someone/game`, `ssh://…` or `git@github.com:someone/game.git`.

use std::path::Path;

use gix_url::{Scheme, Url};
use kiln_base::text::file_name;

use crate::run::{Error, Git, Result};

/// The address of a repository on a server.
#[derive(Clone, Debug, PartialEq)]
pub struct Address(Url);

impl Address {
    /// Reads an address, in any way people write it. Any page of a repository on GitHub counts as the repository. None
    /// when it is not on a server.
    pub fn read(text: &str) -> Option<Address> {
        let text = text.trim();
        let whole = if ["github.com/", "www.github.com/"].iter().any(|start| text.starts_with(start)) {
            format!("https://{text}")
        } else {
            text.to_string()
        };
        let mut url = gix_url::parse(whole.as_str()).ok()?;
        // One letter is a Windows disk, as in `C:\games`.
        let on_a_server = matches!(url.scheme, Scheme::Https | Scheme::Http | Scheme::Ssh) && url.host()?.len() > 1;
        if !on_a_server || text.contains(char::is_whitespace) {
            return None;
        }
        if url.scheme != Scheme::Ssh && matches!(url.host(), Some("github.com" | "www.github.com")) {
            let path = url.path.to_string();
            let mut parts = path.split(['?', '#']).next()?.split('/').filter(|part| !part.is_empty());
            let (owner, name) = (parts.next()?, parts.next()?);
            (url.scheme, url.host) = (Scheme::Https, Some("github.com".into()));
            url.path = format!("/{owner}/{}.git", without_git(name)).into();
        }
        Some(Address(url))
    }

    /// Tells whether nobody on the way can read or change what comes from this address.
    pub fn is_safe(&self) -> bool {
        self.0.scheme != Scheme::Http
    }

    /// The address as git takes it, with the login it may hold.
    pub fn full(&self) -> String {
        self.0.to_bstring().to_string()
    }

    /// The address to show, without its login.
    pub fn to_show(&self) -> String {
        let mut url = self.0.clone();
        if url.scheme != Scheme::Ssh {
            url.set_user(None);
        }
        url.set_password(None);
        url.to_bstring().to_string()
    }

    /// The page of the repository, for a browser.
    pub fn web_page(&self) -> String {
        let (scheme, port) = match (&self.0.scheme, self.0.port) {
            (Scheme::Http, port) => ("http", port),
            (Scheme::Https, port) => ("https", port),
            _ => ("https", None), // The port of SSH is not that of the page.
        };
        let port = port.map(|port| format!(":{port}")).unwrap_or_default();
        format!("{scheme}://{}{port}/{}", self.0.host().unwrap_or_default(), self.path())
    }

    /// The name of the repository, which is safe as the name of a folder.
    pub fn name(&self) -> String {
        file_name(self.path().rsplit('/').next().unwrap_or_default(), "repository")
    }

    /// The repository on GitHub, as "owner/name". None when it is somewhere else.
    pub fn github(&self) -> Option<String> {
        let path = self.path();
        (self.0.host()?.eq_ignore_ascii_case("github.com") && path.matches('/').count() == 1).then_some(path)
    }

    /// Copies the repository into a new folder, and passes on what git says meanwhile. Only from a safe address.
    pub fn clone_into(&self, folder: &Path, mut log: impl FnMut(String)) -> Result<()> {
        if !self.is_safe() {
            return Err(Error::Failed("This address is not safe: use one that starts with https://, ssh:// or git@".into()));
        }
        let (full, shown) = (self.full(), self.to_show());
        let git = Git::new(["clone", "--progress", "--", &full]).args([folder]);
        git.log(|line| log(line.replace(&full, &shown)))
    }

    /// The path on the server, without the `/` at its start and the `.git` at its end.
    fn path(&self) -> String {
        without_git(self.0.path.to_string().trim_matches('/')).to_string()
    }
}

/// Cuts the `.git` off the end of an address.
fn without_git(text: &str) -> &str {
    text.strip_suffix(".git").unwrap_or(text)
}
