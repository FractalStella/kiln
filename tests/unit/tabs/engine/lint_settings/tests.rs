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
