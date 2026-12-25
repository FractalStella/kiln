use super::*;
use crate::platform::git;

struct Place(PathBuf);
impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A project that git keeps, with a game in it that has its own history and a cloned add-on.
fn place(tag: &str) -> (Place, PathBuf) {
    let project = std::env::temp_dir().join(format!("kiln-histories-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    let game = project.join("Racer [old]");
    let addon = game.join("addons").join("dialog");
    std::fs::create_dir_all(&addon).unwrap();
    std::fs::write(game.join("game.kgame"), "").unwrap();
    std::fs::write(addon.join("plugin.gd"), "").unwrap();
    for folder in [&project, &game, &addon] {
        git::init(folder).unwrap();
    }
    (Place(project), game)
}

fn new_files(project: &Path) -> Vec<String> {
    let out = git::run(project, &["status", "--porcelain", "--untracked-files=all", "-z"]).unwrap();
    out.split('\0').filter(|l| !l.is_empty()).map(|l| l[3..].to_string()).collect()
}

#[test]
fn only_a_history_inside_another_is_asked_about() {
    let (project, game) = place("found");
    let addon = game.join("addons").join("dialog");
    assert_eq!(inside(&game, &project.0), [game.clone(), addon.clone()]);
    assert_eq!(inside(&game, &game), [addon], "the game stays where it is, as its own project");
}

#[test]
fn a_kept_history_is_skipped_by_the_one_around_it() {
    let (project, game) = place("keep");
    settle(&game, &project.0, Choice::Keep).unwrap();
    settle(&game, &project.0, Choice::Keep).unwrap();
    assert_eq!(std::fs::read_to_string(project.0.join(".gitignore")).unwrap(), "/Racer \\[old]/\n");
    assert_eq!(new_files(&project.0), [".gitignore"]);
    assert_eq!(new_files(&game), [".gitignore", "game.kgame"]);
}

#[test]
fn a_fresh_start_tracks_the_files_and_keeps_the_old_history() {
    let (project, game) = place("fresh");
    settle(&game, &project.0, Choice::Fresh).unwrap();
    let mut files = new_files(&project.0);
    files.sort();
    assert_eq!(files, ["Racer [old]/addons/dialog/plugin.gd", "Racer [old]/game.kgame"]);
    assert!(game.join(ASIDE).join("HEAD").is_file());
    assert!(inside(&game, &project.0).is_empty());
}

#[test]
fn a_submodule_is_left_alone_and_a_history_kept_elsewhere_is_not() {
    let (project, game) = place("file");
    let addon = game.join("addons").join("dialog");
    let modules = game.join(".git").join("modules");
    std::fs::create_dir_all(&modules).unwrap();
    std::fs::rename(addon.join(".git"), modules.join("dialog")).unwrap();
    std::fs::write(addon.join(".git"), "gitdir: ../../.git/modules/dialog\n").unwrap();
    assert_eq!(inside(&game, &project.0), [game.clone()]);
    let elsewhere = project.0.join("elsewhere");
    std::fs::rename(modules.join("dialog"), &elsewhere).unwrap();
    std::fs::write(addon.join(".git"), format!("gitdir: {}\n", elsewhere.display())).unwrap();
    assert_eq!(inside(&game, &game), [addon.clone()]);
    settle(&game, &game, Choice::Fresh).unwrap();
    assert!(!addon.join(".git").exists() && addon.join(ASIDE).is_file());
}
