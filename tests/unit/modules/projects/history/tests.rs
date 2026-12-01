use super::*;
use crate::tabs::projects::vcs::{commit_staged, stage};

fn repo(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-history-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let r = Repository::init(&d).unwrap();
    let mut c = r.config().unwrap();
    c.set_str("user.name", "T").unwrap();
    c.set_str("user.email", "t@t").unwrap();
    d
}

fn commit(d: &Path, file: &str, text: &str, message: &str) {
    std::fs::write(d.join(file), text).unwrap();
    stage(d, file).unwrap();
    commit_staged(d, message, false).unwrap();
}

fn subjects(d: &Path) -> Vec<String> {
    editable(d, 20).into_iter().map(|s| s.message).collect()
}

#[test]
fn history_can_be_reordered_renamed_joined_and_dropped() {
    let d = repo("edit");
    commit(&d, "base", "0", "base");
    commit(&d, "a", "a", "add a");
    commit(&d, "b", "b", "add b");
    commit(&d, "c", "c", "add c");
    commit(&d, "d", "d", "add d");
    let mut steps = editable(&d, 4);
    steps.swap(0, 1);
    steps[1].action = Action::Rename;
    steps[1].message = "better a".into();
    steps[2].action = Action::Join;
    steps[3].action = Action::Drop;
    rewrite(&d, &steps).unwrap();
    assert_eq!(subjects(&d), vec!["add b".to_string(), "better a\n\nadd c".to_string()]);
    assert!(d.join("a").is_file() && d.join("b").is_file() && d.join("c").is_file() && !d.join("d").exists());
    assert!(crate::tabs::projects::vcs::file_states(&d).is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_clash_or_a_stale_list_changes_nothing() {
    let d = repo("clash");
    commit(&d, "base", "0", "base");
    commit(&d, "f", "one\n", "one");
    commit(&d, "f", "two\n", "two");
    let tip = || Repository::open(&d).unwrap().head().unwrap().target().unwrap();
    let before = tip();
    let mut steps = editable(&d, 2);
    steps.swap(0, 1);
    assert!(rewrite(&d, &steps).unwrap_err().contains("Nothing was changed"));
    assert_eq!(tip(), before);
    assert_eq!(std::fs::read_to_string(d.join("f")).unwrap(), "two\n");
    let stale = editable(&d, 2);
    commit(&d, "g", "g", "three");
    assert!(rewrite(&d, &stale).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

fn file_url(p: &Path) -> String {
    format!("file:///{}", p.display().to_string().replace('\\', "/").trim_start_matches('/'))
}

#[test]
fn a_submodule_is_listed_and_fetched_into_a_fresh_clone() {
    let part = repo("part");
    commit(&part, "inside.txt", "x", "inside");
    let whole = repo("whole");
    commit(&whole, "base", "0", "base");
    {
        let r = Repository::open(&whole).unwrap();
        let url = file_url(&part);
        let mut module = r.submodule(&url, Path::new("lib"), true).unwrap();
        module.clone(None).unwrap();
        module.add_finalize().unwrap();
    }
    stage(&whole, ".gitmodules").unwrap();
    commit_staged(&whole, "add lib", false).unwrap();
    let copy = std::env::temp_dir().join(format!("kiln-history-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&copy);
    Repository::clone(&file_url(&whole), &copy).unwrap();
    assert_eq!(submodules(&copy), vec![("lib".to_string(), false)]);
    update_submodules(&copy, "").unwrap();
    assert_eq!(std::fs::read_to_string(copy.join("lib/inside.txt")).unwrap(), "x");
    assert_eq!(submodules(&copy), vec![("lib".to_string(), true)]);
    for d in [part, whole, copy] {
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn a_patch_pairs_old_and_new_lines() {
    let rows = side_by_side("@@ -1,3 +1,3 @@\n same\n-old one\n-old two\n+new one\n end\n+tail\n");
    let some = |s: &str| Some(s.to_string());
    assert_eq!(
        rows[1..],
        [
            (some("same"), some("same")),
            (some("old one"), some("new one")),
            (some("old two"), None),
            (some("end"), some("end")),
            (None, some("tail"))
        ]
    );
}
