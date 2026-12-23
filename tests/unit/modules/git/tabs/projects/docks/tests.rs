use super::*;

#[test]
fn every_panel_has_one_place() {
    let t = default_tree();
    for (panel, ..) in PANELS {
        assert!(t.shown(panel), "{panel}");
    }
    assert_eq!(t.edge(Side::Left).unwrap().names(), [PROJECTS, BRANCHES, CHANGES]);
    assert_eq!(t.edge(Side::Bottom).unwrap().names(), [HISTORY, ISSUES, RELEASE, OUTPUT]);
}

#[test]
fn a_hidden_panel_comes_back_at_its_side() {
    let ctx = egui::Context::default();
    let now = || host::read(&ctx, HOST.module, default_tree);
    for (panel, _, side, _) in PANELS {
        HOST.put_away(&ctx, default_tree, panel);
        assert!(!now().shown(panel), "{panel}");
        HOST.bring(&ctx, default_tree, panel, |t| home(t, panel));
        assert!(now().edge(side).unwrap().names().iter().any(|p| p == panel), "{panel}");
    }
    // Never a tab behind the names: the commit form stays in sight.
    assert!(home(&default_tree(), CHANGES) == Drop::Edge(Side::Left));
}

/// A project with one commit and one changed file, read as the module reads it.
fn page(name: &str) -> (PathBuf, Projects) {
    use crate::platform::git;
    let dir = std::env::temp_dir().join(format!("kiln-git-docks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git::init(&dir).unwrap();
    git::run(&dir, &["config", "user.name", "T"]).unwrap();
    git::run(&dir, &["config", "user.email", "t@t"]).unwrap();
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    vcs::stage_all(&dir).unwrap();
    vcs::commit_staged(&dir, "The first commit", false).unwrap();
    std::fs::write(dir.join("a.txt"), "two\n").unwrap();
    let mut page = with_root(dir.clone());
    page.list = vec![core::in_workspace(&dir)];
    page.sel = Some(dir.clone());
    page.commit.open(&dir);
    page.shown = Some(dir.clone());
    page.repo = Repo::read(&dir, COMMITS_SHOWN);
    page.repo_of = Some(dir.clone());
    (dir, page)
}

#[test]
fn the_commit_form_the_branches_and_the_diff_fit_in_the_smallest_window() {
    let (dir, mut page) = page("small");
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    HOST.front(&ctx, default_tree, BRANCHES);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1024.0, 700.0));
    let mut seen = vec![];
    for _ in 0..4 {
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let out = ctx.run_ui(input, |ui| {
            page.headline(ui);
            page.status_bar(ui);
            page.docks_ui(ui);
            page.work_area(ui);
        });
        seen = theme::long_text(&out, 0);
    }
    for text in ["Commit 1 file", "current", "The first commit", "1 added", "Publish to GitHub…"] {
        assert!(seen.iter().any(|s| s.lines().any(|l| l == text)), "{text} is not on screen: {seen:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_panel_draws_with_and_without_a_project() {
    let (dir, mut full) = page("panels");
    full.log = vec!["Pushing…".into()];
    let mut empty = with_root(dir.clone());
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    for page in [&mut empty, &mut full] {
        for (panel, ..) in PANELS {
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| page.body(ui, panel));
        }
    }
    assert!(full.acts.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}
