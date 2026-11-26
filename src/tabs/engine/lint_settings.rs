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
    let file: PathBuf = project.join("project.godot");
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
mod tests {
    use super::*;
    use crate::ember::{ide::{lint_with, Db}, warnings::Code, Style};

    fn project_folder(label: &str, settings: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("kiln-lintsettings-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("addons/kit")).unwrap();
        std::fs::write(folder.join("project.godot"), settings).unwrap();
        folder
    }

    const UNUSED: &str = "extends Node\nfunc f():\n\tvar unused = 1\n";

    fn unused_count(project: &Path, file: &str) -> Vec<bool> {
        let options: LintOptions = options_for(Some(project), &project.join(file));
        lint_with(UNUSED, Style::Gd, &Db::new(), &[], &options).into_iter().filter(|diagnostic| diagnostic.code == Some(Code::UnusedVariable)).map(|diagnostic| diagnostic.warn).collect()
    }

    #[test]
    fn a_project_without_settings_uses_godots_defaults_and_skips_addons() {
        let project: PathBuf = project_folder("defaults", "config_version=5\n");
        assert_eq!(unused_count(&project, "game.gd"), vec![true]);
        assert!(unused_count(&project, "addons/kit/plugin.gd").is_empty());
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn project_settings_change_the_level_and_the_cache_follows_edits() {
        let project: PathBuf = project_folder("levels", "[debug]\n\ngdscript/warnings/unused_variable=2\n");
        assert_eq!(unused_count(&project, "game.gd"), vec![false]);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(project.join("project.godot"), "[debug]\n\ngdscript/warnings/unused_variable=0\n").unwrap();
        assert!(unused_count(&project, "game.gd").is_empty());
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn no_project_means_default_levels() {
        let options: LintOptions = options_for(None, Path::new("/somewhere/a.gd"));
        assert!(options.resource_path.is_none() && options.levels.enabled && !options.style_hints);
    }
}
