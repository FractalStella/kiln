//! What the user marked as a favourite. Each module has a file of its own, `settings/favourites/<module>.json`. A module that
//! shows things of another one opens the file of that one: Paint shows the favourite brushes of Brushes.

use std::collections::BTreeMap;
use std::io::Result;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::folders::Folders;
use crate::kept::{Kept, Loaded};

/// The folder with the files, in `settings/`.
pub(crate) const FOLDER: &str = "favourites";
/// Where the favourites that belong to one project are in a file.
const PROJECTS: &str = "projects";

/// The ids of the favourites of each kind.
type Kinds = BTreeMap<String, Vec<String>>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Marked {
    everywhere: Kinds,
    /// By the folder of the project.
    projects: BTreeMap<String, Kinds>,
}

/// Things that can be favourites and are shown together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group<'a> {
    /// What they are, such as `brush`.
    pub kind: &'a str,
    /// The folder of their project. None for what is there in all projects.
    pub project: Option<&'a Path>,
}

/// The favourites of a module.
#[derive(Debug)]
pub struct Favourites(Kept<Marked>);

impl Favourites {
    /// Reads the favourites of a module, by its id.
    pub fn open(folders: &Folders, module: &str) -> Result<Loaded<Favourites>> {
        let Loaded { value, damaged } = Kept::open(folders.settings.join(FOLDER).join(format!("{module}.json")))?;
        Ok(Loaded { value: Favourites(value), damaged })
    }

    /// Tells whether something is a favourite. The id must stay the same when its name on the screen changes.
    pub fn has(&self, group: Group, id: &str) -> bool {
        self.0.get().list(group).iter().any(|own| own == id)
    }

    /// The favourites of a group, the one marked last at the end.
    pub fn of(&self, group: Group) -> Vec<String> {
        self.0.get().list(group).to_vec()
    }

    /// Makes something a favourite, or no longer.
    pub fn set(&self, group: Group, id: &str, is_favourite: bool) -> Result<()> {
        self.0.change(|marked| {
            let kinds = match group.project {
                Some(project) => marked.projects.entry(name_of(project)).or_default(),
                None => &mut marked.everywhere,
            };
            let ids = kinds.entry(group.kind.into()).or_default();
            if !is_favourite {
                ids.retain(|own| own != id);
            } else if !ids.iter().any(|own| own == id) {
                ids.push(id.into());
            }
            // Nothing is left behind of what has no favourites any more.
            kinds.retain(|_, ids| !ids.is_empty());
            marked.projects.retain(|_, kinds| !kinds.is_empty());
        })
    }

    /// Reads the file again, after an import.
    pub fn look_again(&self) -> Result<Option<std::path::PathBuf>> {
        self.0.look_again()
    }
}

impl Marked {
    fn list(&self, group: Group) -> &[String] {
        let kinds = match group.project {
            Some(project) => self.projects.get(&name_of(project)),
            None => Some(&self.everywhere),
        };
        kinds.and_then(|kinds| kinds.get(group.kind)).map_or(&[], Vec::as_slice)
    }
}

/// The folder of a project as text, for the file.
fn name_of(project: &Path) -> String {
    project.to_string_lossy().into_owned()
}

/// Changes what a file has for single projects to what another one has. Their folders are only on this computer, so an export
/// has none, and an import leaves them as they are.
pub(crate) fn with_projects_of(mut file: Value, other: &Value) -> Value {
    if let Some(file) = file.as_object_mut() {
        file.remove(PROJECTS);
        if let Some(projects) = other.get(PROJECTS) {
            file.insert(PROJECTS.into(), projects.clone());
        }
    }
    file
}
