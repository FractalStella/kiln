//! Merging for git in a terminal, or in another program. git starts Kiln for each file that `.gitattributes` gives to it,
//! with the names of three files that hold the common version, mine and theirs. The result goes into mine.

use std::fs;
use std::path::{Path, absolute};

use kiln_git::merge::{OnClash, merge_text};
use kiln_git::run::{Git, Result};
use kiln_project::project::{About, Project};

use crate::shared::{Kind, Shared};

/// The argument that git starts Kiln with. Four names follow, for `run`.
pub const FLAG: &str = "--git-merge-driver";

/// Tells git on this computer to merge with this program. Only this repository changes, and nothing of it is shared.
pub fn install(folder: &Path, program: &Path) -> Result<()> {
    // git gives this to a shell, on Windows too, and reads `%` itself.
    let program = program.to_string_lossy();
    let program = if cfg!(windows) { program.replace('\\', "/") } else { program.into_owned() };
    let program = program.replace('\'', r"'\''").replace('%', "%%");
    Git::at(folder, ["config", "merge.kiln.name", "Kiln"]).bytes()?;
    Git::at(folder, ["config", "merge.kiln.driver", &format!("'{program}' {FLAG} %O %A %B %P")]).bytes().map(|_| ())
}

/// Merges one file for git, and gives the number for Kiln to end with: 0 when it is merged, and 1 when the user has to
/// choose. What is said goes to the terminal.
pub fn run(names: &[String], kinds: &[Kind], mut say: impl FnMut(String)) -> i32 {
    let [base, mine, theirs, name] = names else { return 2 };
    let (Ok(base), Ok(own), Ok(their)) = (fs::read(base), fs::read(mine), fs::read(theirs)) else { return 2 };
    // git gives an empty file when there is no common version.
    let base = Some(base).filter(|base| !base.is_empty());
    // git starts it in the folder of the repository, in which the project can be a folder too.
    // Its `project.kproject` can be halfway through the same merge, and nothing in there matters here.
    let folder = absolute(name).ok().and_then(|file| Project::folder_of(&file).map(Path::to_path_buf));
    let project = folder.map(|folder| Project { folder, about: About::default() });
    let (bytes, clashes) = match Shared::merge(kinds, project.as_ref(), name, base.as_deref(), &own, &their) {
        Some(merged) => {
            let is_whole = merged.clashes.is_empty();
            if is_whole {
                merged.told.iter().for_each(|told| say(format!("{name}: {told}")));
            }
            // Nothing could open it with marks in it, so mine stays.
            (if is_whole { merged.bytes } else { own }, merged.clashes)
        }
        None if own.contains(&0) || their.contains(&0) => (own, vec!["The whole file".into()]),
        None => {
            let marks = OnClash::Mark(["yours", "before both", "theirs"]);
            match merge_text(&base.unwrap_or_default(), &own, &their, marks) {
                Ok((bytes, true)) => (bytes, vec![]),
                Ok((bytes, false)) => (bytes, vec!["The marked lines".into()]),
                Err(_) => return 2,
            }
        }
    };
    if let Err(why) = fs::write(mine, bytes) {
        say(format!("Kiln could not write {name}: {why}"));
        return 2;
    }
    if clashes.is_empty() {
        return 0;
    }
    say(format!("Both sides changed the same in {name}: {}. Choose a version in Kiln", clashes.join(", ")));
    1
}
