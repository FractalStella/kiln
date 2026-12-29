//! Tests of Kiln's folders.

use std::fs;

use kiln_settings::folders::Folders;

#[test]
fn a_beta_has_folders_of_its_own() {
    let (normal, beta) = (Folders::of_user(false).unwrap(), Folders::of_user(true).unwrap());
    let all = |folders: Folders| [folders.settings, folders.library, folders.state, folders.tools, folders.cache];
    for (normal, beta) in all(normal).into_iter().zip(all(beta)) {
        assert!(normal.is_absolute() && !beta.starts_with(normal.parent().unwrap()), "{normal:?} {beta:?}");
        assert_eq!(normal.file_name(), beta.file_name());
    }
}

#[test]
fn a_beta_begins_like_the_normal_kiln_once() {
    let at = tempfile::tempdir().unwrap();
    let (normal, beta) = (Folders::inside(&at.path().join("a")), Folders::inside(&at.path().join("b")));
    beta.begin_like(&normal, &[]).unwrap();
    assert!(!beta.settings.exists(), "there was nothing to begin with");
    for (folder, text) in [(normal.settings.join("favourites"), "1"), (normal.state.clone(), "2"), (normal.tools.clone(), "3")] {
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.json"), text).unwrap();
    }
    // An earlier try that was stopped, with only the state there.
    fs::create_dir_all(&beta.state).unwrap();
    fs::write(beta.state.join("a.json"), "2").unwrap();
    fs::create_dir_all(beta.settings.with_extension("part")).unwrap();
    fs::create_dir_all(beta.settings.with_extension("part").join("favourites")).unwrap();
    fs::write(beta.settings.with_extension("part").join("favourites/a.json"), "ha").unwrap();
    beta.begin_like(&normal, &[]).unwrap();
    let read = |file| fs::read_to_string(file).unwrap();
    assert_eq!((read(beta.settings.join("favourites/a.json")), read(beta.state.join("a.json"))), ("1".into(), "2".into()));
    assert!(!beta.tools.exists() && !beta.settings.with_extension("part").exists());

    fs::write(normal.state.join("a.json"), "4").unwrap();
    beta.begin_like(&normal, &[]).unwrap();
    assert_eq!(read(beta.state.join("a.json")), "2", "later changes stay apart");

    // Nothing was ever chosen, but there are projects.
    let (normal, beta) = (Folders::inside(&at.path().join("c")), Folders::inside(&at.path().join("d")));
    fs::create_dir_all(&normal.state).unwrap();
    fs::write(normal.state.join("projects.json"), "1").unwrap();
    beta.begin_like(&normal, &[]).unwrap();
    assert_eq!(read(beta.state.join("projects.json")), "1");
    fs::create_dir_all(&normal.settings).unwrap();
    beta.begin_like(&normal, &[]).unwrap();
    assert!(!beta.settings.exists());
}

#[test]
fn a_beta_leaves_what_only_the_normal_kiln_may_touch() {
    let at = tempfile::tempdir().unwrap();
    let (normal, beta) = (Folders::inside(&at.path().join("a")), Folders::inside(&at.path().join("b")));
    fs::create_dir_all(normal.state.join("window/unsaved/1")).unwrap();
    fs::write(normal.state.join("window/tabs.json"), "1").unwrap();
    fs::write(normal.state.join("window/unsaved/1/lock"), "").unwrap();
    beta.begin_like(&normal, &["window/unsaved"]).unwrap();
    assert!(beta.state.join("window/tabs.json").exists() && !beta.state.join("window/unsaved").exists());
}
