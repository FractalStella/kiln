use crate::ember::{ide::LintOptions, warnings::Levels};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

struct Cached {
    project: PathBuf,
    modified: Option<SystemTime>,
    levels: Levels,
}

static CACHE: Mutex<Option<Cached>> = Mutex::new(None);

fn project_levels(project: &Path) -> Levels {
    let file: PathBuf = project.join(crate::project::godot::GAME_FILE);
    let modified: Option<SystemTime> = std::fs::metadata(&file).and_then(|metadata| metadata.modified()).ok();
    let Ok(mut cache) = CACHE.lock() else { return Levels::default() };
    if let Some(cached) = cache.as_ref() {
        if cached.project == project && cached.modified == modified {
            return cached.levels.clone();
        }
    }
    let levels: Levels = std::fs::read_to_string(&file).map(|text| Levels::from_project(&text)).unwrap_or_default();
    *cache = Some(Cached { project: project.to_path_buf(), modified, levels: levels.clone() });
    levels
}

pub(super) fn options_for(project: Option<&Path>, file: &Path) -> LintOptions {
    let levels: Levels = project.map(project_levels).unwrap_or_default();
    let resource_path: Option<String> = project.map(|root| super::res_path(root, file));
    LintOptions { levels, resource_path, style_hints: false }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/lint_settings/tests.rs"]
mod tests;
