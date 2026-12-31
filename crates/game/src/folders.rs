//! Where each kind of file goes in a project.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use kiln_base::files::slashed;
use kiln_project::project::Project;

use crate::game::{Game, inside};

/// The empty file that makes the engine skip a folder.
const HIDDEN: &str = ".gdignore";

/// A kind of file, such as sprites, and its usual folder.
#[derive(Debug, PartialEq)]
pub struct Kind {
    pub key: &'static str,
    pub label: &'static str,
    pub folder: &'static str,
}

/// The kinds that every project has. Those in `assets/` are in the folder of the game.
pub const KINDS: [Kind; 21] = [
    Kind { key: "sprites", label: "Sprites", folder: "assets/sprites" },
    Kind { key: "textures", label: "Textures", folder: "assets/textures" },
    Kind { key: "backgrounds", label: "Backgrounds", folder: "assets/backgrounds" },
    Kind { key: "ui", label: "UI", folder: "assets/ui" },
    Kind { key: "tilesets", label: "Tilesets", folder: "assets/tilesets" },
    Kind { key: "meshes", label: "Meshes", folder: "assets/meshes" },
    Kind { key: "animations", label: "Animations", folder: "assets/animations" },
    Kind { key: "materials", label: "Materials and shaders", folder: "assets/materials" },
    Kind { key: "effects", label: "Effects", folder: "assets/effects" },
    Kind { key: "fonts", label: "Fonts", folder: "assets/fonts" },
    Kind { key: "sfx", label: "Sound effects", folder: "assets/audio/sfx" },
    Kind { key: "music", label: "Music", folder: "assets/audio/music" },
    Kind { key: "voice", label: "Voice", folder: "assets/audio/voice" },
    Kind { key: "video", label: "Video", folder: "assets/video" },
    Kind { key: "dialogue", label: "Dialogue", folder: "assets/dialogue" },
    Kind { key: "levels", label: "Levels", folder: "assets/levels" },
    Kind { key: "source_art", label: "Art source files", folder: "source/art" },
    Kind { key: "source_models", label: "Model source files", folder: "source/models" },
    Kind { key: "source_audio", label: "Audio source files", folder: "source/audio" },
    Kind { key: "source_levels", label: "Level source files", folder: "source/levels" },
    Kind { key: "docs", label: "Documents", folder: "docs" },
];

/// Finds a kind by its key.
pub fn kind(key: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|kind| kind.key == key)
}

/// Folders on top of a project that hold no part of its game.
const NOT_IN_GAME: [&str; 2] = ["source", "docs"];

/// Where files go in one project, by its settings and its game as they were when this was made. The rest looks at the disk
/// each time, so ask when something opens and not in every frame.
#[derive(Clone, Debug)]
pub struct Places {
    /// The folder of the project.
    pub project: PathBuf,
    /// The folder of its game. A project has one.
    pub game: Option<PathBuf>,
    chosen: BTreeMap<String, String>,
    own_kinds: Vec<(String, String)>,
}

impl Places {
    /// Those of a project that is open.
    pub fn of(project: &Project) -> Places {
        Places {
            project: project.folder.clone(),
            game: Game::of(project).map(|game| game.folder),
            chosen: project.about.folders.clone(),
            own_kinds: project.about.own_kinds.clone(),
        }
    }

    /// The path of a folder of the project. None when it leads out of it.
    pub fn inside(&self, folder: &str) -> Option<PathBuf> {
        inside(&self.project, folder.trim())
    }

    /// How the project names a folder in it: with `/`, and nothing for the project itself. None when it is not in it.
    pub fn name_of(&self, folder: &Path) -> Option<String> {
        let name = slashed(folder.strip_prefix(&self.project).ok()?);
        self.inside(&name).map(|_| name)
    }

    /// Where a kind of file goes: the folder that the user chose, or the usual one, in the game when the game needs it.
    pub fn folder(&self, kind: &Kind) -> String {
        let chosen = self.chosen.get(kind.key).map(|folder| plain(folder)).filter(|folder| !folder.is_empty());
        if let Some(chosen) = chosen.filter(|folder| self.inside(folder).is_some()) {
            return chosen.into();
        }
        let base = self.game.as_ref().filter(|_| kind.folder.starts_with("assets/")).unwrap_or(&self.project);
        self.name_of(&as_it_is_spelled(base, kind.folder)).unwrap_or_else(|| kind.folder.into())
    }

    /// The kinds that the user added: name and folder. Those that lead out of the project are left out.
    pub fn own_kinds(&self) -> impl Iterator<Item = (&str, &str)> {
        let all = self.own_kinds.iter().map(|(name, folder)| (name.trim(), plain(folder)));
        all.filter(|(name, folder)| !name.is_empty() && !folder.is_empty() && self.inside(folder).is_some())
    }

    /// Whether the game sees what is in a folder: it is in the folder of the game, and the engine looks there.
    pub fn is_in_game(&self, folder: &Path) -> bool {
        let Some((game, inside)) = self.game.as_ref().and_then(|game| Some((game, folder.strip_prefix(game).ok()?))) else {
            return false;
        };
        let mut at = game.clone();
        let is_seen = inside.components().all(|part| {
            at.push(part);
            !part.as_os_str().to_string_lossy().starts_with('.') && !at.join(HIDDEN).exists()
        });
        is_seen && self.to_hide(folder).is_none()
    }

    /// Makes a folder of the project. When the project itself is the game, a new `source` or `docs` is hidden from the
    /// engine, which would import every file in it.
    pub fn make(&self, folder: &Path) -> std::io::Result<()> {
        let hide = self.to_hide(folder);
        fs::create_dir_all(folder)?;
        hide.map_or(Ok(()), |top| fs::write(top.join(HIDDEN), ""))
    }

    /// The folder on top of the project that `make` would make and hide.
    fn to_hide(&self, folder: &Path) -> Option<PathBuf> {
        let first = folder.strip_prefix(&self.project).ok()?.components().next()?;
        let top = self.project.join(first);
        let is_kept_out = NOT_IN_GAME.iter().any(|name| first.as_os_str() == *name);
        (is_kept_out && self.game.as_ref() == Some(&self.project) && !top.exists()).then_some(top)
    }
}

/// A folder as the user typed it, without what does not matter.
pub fn plain(folder: &str) -> &str {
    folder.trim().trim_matches('/')
}

/// A folder in `base`, where folders that exist keep their own capitals: `Assets/sprites` when there is an `Assets`.
fn as_it_is_spelled(base: &Path, folder: &str) -> PathBuf {
    folder.split('/').fold(base.to_path_buf(), |at, part| {
        let there = fs::read_dir(&at).into_iter().flatten().flatten().filter(|entry| entry.path().is_dir()).map(|entry| entry.file_name());
        let mut alike: Vec<_> = there.filter(|name| name.to_string_lossy().eq_ignore_ascii_case(part)).collect();
        // On Linux there can be several: the very same name first, then always the same one.
        alike.sort_by_key(|name| (name != part, name.clone()));
        at.join(alike.first().map_or(part.as_ref(), |name| name.as_os_str()))
    })
}
