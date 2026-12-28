//! The list of Kiln's versions, one file on its site for stable versions and betas.

use std::collections::HashMap;
use std::time::Duration;

use kiln_downloads::get::{Error, Result, Source};
use kiln_downloads::tools::Tool;
use semver::Version;
use serde::Deserialize;

/// How long the site may take to answer.
const PATIENCE: Duration = Duration::from_secs(30);

/// A version of Kiln.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Release {
    pub version: Version,
    /// The day it came out, as `2026-12-28`.
    pub date: String,
    /// What is new, in Markdown.
    pub notes: String,
    /// Its files by their name: the program and the engine for each system, the Blender scripts.
    files: HashMap<String, File>,
}

/// A file of a version. Kiln runs what is in it, so a list that leaves out a checksum is not read at all.
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct File {
    url: String,
    sha256: String,
    size: u64,
    /// The version of what is inside, for a file that does not change with each Kiln, such as the engine.
    version: Option<String>,
}

/// The list, as it is on the site.
#[derive(Deserialize)]
struct List {
    versions: Vec<Release>,
}

/// Reads the list of versions from the site. It waits for the network.
pub fn read(url: &str) -> Result<Vec<Release>> {
    let request = ureq::get(url).header("User-Agent", "kiln").config().timeout_global(Some(PATIENCE));
    // The checksums are only worth something when nobody can change the list on its way.
    let request = request.https_only(url.starts_with("https:")).build();
    let text = request.call().and_then(|mut answer| answer.body_mut().read_to_string());
    let text = text.map_err(|e| Error::Failed(format!("Could not look for new versions ({e})")))?;
    let list = serde_json::from_str::<List>(&text);
    Ok(list.map_err(|e| Error::Failed(format!("The list of versions cannot be read ({e})")))?.versions)
}

/// The versions that are newer than this Kiln, the newest first: that one is to be installed, and the others tell what
/// else is new. Without `betas`, only finished versions.
pub fn newer(list: Vec<Release>, own: &Version, betas: bool) -> Vec<Release> {
    let wanted = |release: &Release| release.version > *own && (betas || release.version.pre.is_empty());
    let mut newer: Vec<_> = list.into_iter().filter(wanted).collect();
    newer.sort_by(|a, b| b.version.cmp(&a.version));
    newer
}

impl Release {
    /// Where to download a file of this version.
    pub fn source(&self, file: &str) -> Result<Source> {
        let File { url, sha256, size, .. } = self.file(file)?;
        // One more than the size: at the very limit, the download counts as too big.
        Ok(Source { url: url.clone(), sha256: Some(sha256.clone()), most: size + 1 })
    }

    /// A part of Kiln that comes as an archive, such as the engine, as a tool with a folder for each version. `program` is
    /// a file that must be in the archive.
    pub fn tool(&self, name: &str, file: &str, program: &str) -> Result<Tool> {
        Ok(Tool {
            name: name.into(),
            version: self.file(file)?.version.clone().unwrap_or(self.version.to_string()),
            source: self.source(file)?,
            program: program.into(),
            unused: vec![],
            trial: None,
        })
    }

    fn file(&self, name: &str) -> Result<&File> {
        self.files.get(name).ok_or_else(|| Error::Failed(format!("Kiln {} has no {name}", self.version)))
    }
}
