    use super::*;
    #[test] fn open_cards_and_open_bugs_are_listed() {
        let board = serde_json::json!({"boards": [{"columns": [{"name": "To do", "state": 1, "cards": [{"title": "a", "who": "Rae"}, {"title": "gone", "archived": true}]}, {"name": "Done", "state": 3, "cards": [{"title": "old"}]}]}]});
        assert_eq!(tasks_in(&board, Path::new("b")).iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["a"]);
        let bugs = serde_json::json!({"reports": [{"title": "x", "status": 0, "severity": 3}, {"title": "y", "status": 2}]});
        assert_eq!(bugs_in(&bugs, Path::new("p")).len(), 1);
    }
    #[test] fn a_git_folder_reports_its_commits() {
        let d = std::env::temp_dir().join(format!("kiln-overview-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap();
        let repo = git2::Repository::init(&d).unwrap(); { let mut config = repo.config().unwrap(); config.set_str("user.name", "T").unwrap(); config.set_str("user.email", "t@example.com").unwrap(); }
        std::fs::write(d.join("a.txt"), "x").unwrap(); core::commit_all(&d, "first thing").unwrap();
        let git = read_git(&d).unwrap(); assert_eq!((git.commits.len(), git.commits[0].summary.as_str(), git.dirty), (1, "first thing", 0));
        let data = gather(&d, ""); assert!(data.git.is_some() && data.files.is_empty());
        let _ = std::fs::remove_dir_all(d);
    }
