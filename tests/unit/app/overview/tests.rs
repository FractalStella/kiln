use super::*;
#[test]
fn open_cards_and_open_bugs_are_listed() {
    let board = serde_json::json!({"boards": [{"columns": [{"name": "To do", "state": 1, "cards": [{"title": "a", "who": "Rae"}, {"title": "gone", "archived": true}]}, {"name": "Done", "state": 3, "cards": [{"title": "old"}]}]}]});
    assert_eq!(tasks_in(&board, Path::new("b")).iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["a"]);
    let bugs = serde_json::json!({"reports": [{"title": "x", "status": 0, "severity": 3}, {"title": "y", "status": 2}]});
    assert_eq!(bugs_in(&bugs, Path::new("p")).len(), 1);
}
#[test]
fn a_git_folder_reports_its_commits() {
    let d = std::env::temp_dir().join(format!("kiln-overview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    crate::platform::git::init(&d).unwrap();
    crate::platform::git::run(&d, &["config", "user.name", "T"]).unwrap();
    crate::platform::git::run(&d, &["config", "user.email", "t@example.com"]).unwrap();
    std::fs::write(d.join("a.txt"), "x").unwrap();
    folder::commit_all(&d, "first thing").unwrap();
    let git = read_git(&d).unwrap();
    assert_eq!((git.commits.len(), git.commits[0].summary.as_str(), git.dirty), (1, "first thing", 0));
    let data = gather(&d, "");
    assert!(data.git.is_some() && data.files.is_empty());
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn a_folder_of_a_larger_repository_reports_its_own_commits_and_changes() {
    use crate::platform::git::{init, run};
    let top = std::env::temp_dir().join(format!("kiln-overview-larger-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    init(&top).unwrap();
    run(&top, &["config", "user.name", "T"]).unwrap();
    run(&top, &["config", "user.email", "t@example.com"]).unwrap();
    for game in ["one", "two"] {
        std::fs::create_dir_all(top.join(game)).unwrap();
        std::fs::write(top.join(game).join("a.txt"), "a").unwrap();
        folder::commit_all(&top, game).unwrap();
        std::fs::write(top.join(game).join("a.txt"), "b").unwrap();
    }
    let git = read_git(&top.join("one")).unwrap();
    assert_eq!(git.commits.iter().map(|c| c.summary.as_str()).collect::<Vec<_>>(), ["two", "one"]);
    let git = read_git(&top.join("two")).unwrap();
    assert_eq!((git.commits.len(), git.commits[0].summary.as_str(), git.dirty), (1, "two", 1));
    assert!(git.larger.is_some() && git_chip(Some(&git)).tip.contains("one folder of"));
    let _ = std::fs::remove_dir_all(top);
}
#[test]
fn work_to_pull_that_needs_a_merge_opens_git_tracker_in_a_larger_repository() {
    let git = |larger: Option<PathBuf>| Git { branch: "main".into(), ahead: 1, behind: 1, larger, ..Default::default() };
    let mut o = Overview::default();
    let mut pull = |git: Git| {
        o.data.git = Some(git);
        o.todo(&Default::default(), &[], 0).into_iter().find(|i| i.title.ends_with("to pull")).unwrap()
    };
    let own = pull(git(None));
    assert!(matches!(own.go, Do::Pull) && own.sub == "main");
    let shared = pull(git(Some("/work/mono".into())));
    assert!(matches!(shared.go, Do::Open(_)) && shared.sub == "Needs a merge, see Git Tracker");
    let forward = pull(Git { ahead: 0, ..git(Some("/work/mono".into())) });
    assert!(matches!(forward.go, Do::Pull) && forward.sub == "main, for all of mono");
}
#[test]
fn the_git_chip_shows_one_state_in_plain_words() {
    let g = |started, conflicts, dirty, ahead, behind| Git {
        branch: "main".into(),
        dirty,
        conflicts,
        started,
        ahead,
        behind,
        ..Default::default()
    };
    let icons = [g(false, 0, 3, 0, 0), g(true, 1, 3, 0, 0), g(true, 0, 2, 1, 0), g(true, 0, 0, 0, 2), g(true, 0, 0, 0, 0)]
        .map(|x| git_chip(Some(&x)));
    assert_eq!(icons.each_ref().map(|c| (c.icon, c.count)), [("dashed", 0), ("warning", 1), ("edit", 2), ("sync", 2), ("check", 0)]);
    for c in &icons {
        let t = c.tip.to_lowercase();
        assert!(!["commit", "repo", "head", "no commits"].iter().any(|w| t.contains(w)), "{}", c.tip);
    }
    assert!(icons[4].tip.contains("main"));
    let none = git_chip(None);
    assert!(none.icon == "git" && none.count == 0 && none.tip.contains("Git Tracker"), "without a project it only leads there");
}
#[test]
fn to_do_puts_the_overdue_first_and_hides_what_is_switched_off() {
    let task = |title: &str, due: &str| crate::overview::Task { title: title.into(), due: due.into(), ..Default::default() };
    let mut o = Overview::default();
    o.data.tasks = vec![task("Later", "2030-01-05"), task("Someday", ""), task("Late", "2029-12-30")];
    o.data.git = Some(crate::overview::Git { ahead: 2, ..Default::default() });
    let now = crate::util::time::days("2030-01-01").unwrap() * 86_400;
    let titles = |hidden: &[String]| o.todo(&Default::default(), hidden, now).into_iter().map(|i| i.title).collect::<Vec<_>>();
    assert_eq!(titles(&[]), ["2 commits to push", "Late", "Later", "Someday"]);
    assert_eq!(titles(&["tasks".to_string()]), ["2 commits to push"]);
}
