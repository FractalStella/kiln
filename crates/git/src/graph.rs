//! The commits of all branches as a graph, for a list with lines beside it.

use std::collections::HashMap;
use std::path::Path;

use crate::folder::prefix;
use crate::history::{Commit, log};
use crate::run::{Git, Result};

/// A row of the graph: a commit, and the lines beside it. Lines run in columns, which are counted from the left.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub commit: Commit,
    /// The branches and tags at this commit.
    pub names: Vec<String>,
    /// The column of the commit.
    pub column: usize,
    /// The columns with a line that comes from the row above.
    pub above: Vec<usize>,
    /// Those of them that end at this commit, besides its own.
    pub joining: Vec<usize>,
    /// The columns with a line that goes on to the row below.
    pub below: Vec<usize>,
    /// The columns of the lines from this commit to its parents.
    pub parents: Vec<usize>,
}

/// The newest commits of every branch and tag, `most` at the most. In a larger repository, only those that changed this
/// folder.
pub fn graph(folder: &Path, most: usize) -> Result<Vec<Row>> {
    let mut names = names(folder)?;
    let most = most.to_string();
    let mut args = vec!["--date-order", "--branches", "--remotes", "--tags", "-n", &most];
    if !prefix(folder)?.is_empty() {
        // With `--parents` each one is joined to the next one that is shown.
        args.extend(["--parents", "--", "."]);
    }
    let mut lanes = Lanes::default();
    Ok(log(folder, &args)?.into_iter().map(|commit| lanes.row(names.remove(&commit.id).unwrap_or_default(), commit)).collect())
}

/// The names of the branches and tags, by the commit they are at.
fn names(folder: &Path) -> Result<HashMap<String, Vec<String>>> {
    // A tag with a message is an object of its own: the second id is that of the commit behind it.
    let format = "--format=%(objectname) %(*objectname) %(refname) %(refname:short)";
    let list = Git::at(folder, ["for-each-ref", format, "refs/heads", "refs/remotes", "refs/tags"]).text()?;
    let mut names: HashMap<String, Vec<String>> = HashMap::new();
    for line in list.lines() {
        let parts: Vec<_> = line.splitn(4, ' ').collect();
        let [id, behind, full, short] = parts[..] else { continue };
        // `origin/HEAD` only points at another branch.
        if !full.ends_with("/HEAD") {
            names.entry(if behind.is_empty() { id } else { behind }.into()).or_default().push(short.into());
        }
    }
    Ok(names)
}

/// The commit that each column waits for. None is a free column.
#[derive(Default)]
struct Lanes(Vec<Option<String>>);

impl Lanes {
    /// The columns with a line.
    fn used(&self) -> Vec<usize> {
        self.0.iter().enumerate().filter(|(_, waits)| waits.is_some()).map(|(column, _)| column).collect()
    }

    /// Lets a free column wait for a commit, or a new one.
    fn take(&mut self, id: &str) -> usize {
        let column = self.0.iter().position(Option::is_none).unwrap_or(self.0.len());
        self.0.resize(self.0.len().max(column + 1), None);
        self.0[column] = Some(id.into());
        column
    }

    /// Makes the row of a commit, and goes on to the next one.
    fn row(&mut self, names: Vec<String>, commit: Commit) -> Row {
        let above = self.used();
        let mut waiting = (0..self.0.len()).filter(|n| self.0[*n].as_ref() == Some(&commit.id)).collect::<Vec<_>>().into_iter();
        let column = waiting.next().unwrap_or_else(|| self.take(&commit.id));
        let joining: Vec<_> = waiting.collect();
        joining.iter().for_each(|column| self.0[*column] = None);
        // The first parent goes on in the same column.
        self.0[column] = commit.parents.first().cloned();
        let mut parents = Vec::from_iter(commit.parents.first().map(|_| column));
        for parent in commit.parents.iter().skip(1) {
            let there = self.0.iter().position(|waits| waits.as_ref() == Some(parent));
            parents.push(there.unwrap_or_else(|| self.take(parent)));
        }
        while self.0.last().is_some_and(Option::is_none) {
            self.0.pop();
        }
        Row { commit, names, column, above, joining, below: self.used(), parents }
    }
}
