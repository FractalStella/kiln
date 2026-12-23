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
    core::commit_all(&d, "first thing").unwrap();
    let git = read_git(&d).unwrap();
    assert_eq!((git.commits.len(), git.commits[0].summary.as_str(), git.dirty), (1, "first thing", 0));
    let data = gather(&d, "");
    assert!(data.git.is_some() && data.files.is_empty());
    let _ = std::fs::remove_dir_all(d);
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
        remote: String::new(),
        commits: vec![],
    };
    let icons =
        [g(false, 0, 3, 0, 0), g(true, 1, 3, 0, 0), g(true, 0, 2, 1, 0), g(true, 0, 0, 0, 2), g(true, 0, 0, 0, 0)].map(|x| git_chip(&x));
    assert_eq!(icons.each_ref().map(|c| (c.icon, c.count)), [("dashed", 0), ("warning", 1), ("pencil", 2), ("sync", 2), ("check", 0)]);
    for c in &icons {
        let t = c.tip.to_lowercase();
        assert!(!["commit", "repo", "head", "no commits"].iter().any(|w| t.contains(w)), "{}", c.tip);
    }
    assert!(icons[4].tip.contains("main"));
}
#[test]
fn to_do_puts_the_overdue_first_and_hides_what_is_switched_off() {
    let task = |title: &str, due: &str| crate::overview::Task { title: title.into(), due: due.into(), ..Default::default() };
    let mut o = Overview::default();
    o.data.tasks = vec![task("Later", "2030-01-05"), task("Someday", ""), task("Late", "2029-12-30")];
    o.data.git = Some(crate::overview::Git { ahead: 2, ..Default::default() });
    let now = crate::util::time::days("2030-01-01").unwrap() * 86_400;
    let titles = |hidden: &[String]| o.todo(&Default::default(), hidden, now).into_iter().map(|i| i.title).collect::<Vec<_>>();
    assert_eq!(titles(&[]), ["Late", "Later", "2 commits to push", "Someday"]);
    assert_eq!(titles(&["tasks".to_string()]), ["2 commits to push"]);
}
