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
fn no_project_lists_pinned_projects_first_and_a_click_switches() {
    let p = |name: &str, pinned| workspace::Project {
        about: workspace::About { name: name.into(), ..Default::default() },
        folder: PathBuf::from(format!("/p/{name}")),
        pinned,
        ..Default::default()
    };
    let ws = workspace::Workspace { projects: vec![p("Zed", false), p("Amber", false), p("Pinned", true)], ..Default::default() };
    let ctx = egui::Context::default();
    let frame = |events: Vec<egui::Event>| {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(300.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut acts = vec![];
        let _ = ctx.run_ui(raw, |ui| Overview::no_project(ui, 280.0, &ws, &mut acts));
        acts
    };
    assert!(frame(vec![]).is_empty());
    let press = |at, pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    // Click down the column until a row answers: the first one must be the pinned project.
    let hit = (0..60).map(|k| egui::pos2(60.0, 5.0 + k as f32 * 5.0)).find_map(|at| {
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![press(at, true)]);
        frame(vec![press(at, false)]).into_iter().next()
    });
    match hit {
        Some(Do::Project(workspace::Ask::Switch(Some(f)))) => assert_eq!(f, PathBuf::from("/p/Pinned")),
        _ => panic!("no project row answered a click"),
    }
}
