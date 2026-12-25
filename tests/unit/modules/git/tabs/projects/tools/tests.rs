use super::*;
#[test]
fn every_page_draws_and_shows_what_it_is_for() {
    let d = std::env::temp_dir().join(format!("kiln-tools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    crate::platform::git::init(&d).unwrap();
    crate::platform::git::run(&d, &["config", "user.name", "T"]).unwrap();
    crate::platform::git::run(&d, &["config", "user.email", "t@t"]).unwrap();
    std::fs::write(d.join("a.txt"), "x").unwrap();
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    let mut t = GitTools { open: true, ..Default::default() };
    let mut cfg = accounts::Cfg::default();
    let mut form = Commit::default();
    let project = crate::project::repo::folder::in_workspace(&d);
    let mut wrong = vec![];
    // Each page draws, and shows the thing it is for (a whole line of its text).
    for (page, shows) in [
        (Page::History, "Oldest first. Only rewrite commits you have not pushed."),
        (Page::ByHash, "Undo it"),
        (Page::GitHub, "Sign in to GitHub"),
        (Page::Setup, "Your name"),
    ] {
        t.open_at(page);
        let mut text = String::new();
        for _ in 0..2 {
            let out = crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
                t.show(ui.ctx(), &project, Some("a/b"), &mut cfg, &mut form);
            });
            text = crate::theme::long_text(&out, 0).join("\n");
        }
        if !text.lines().any(|l| l == shows) {
            wrong.push(format!("the page that shows {shows:?} drew:\n{text}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn another_project_starts_with_empty_fields() {
    let (one, two) = (std::env::temp_dir().join("kiln-tools-one"), std::env::temp_dir().join("kiln-tools-two"));
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    let mut t = GitTools { open: true, ..Default::default() };
    let mut cfg = accounts::Cfg::default();
    let mut form = Commit::default();
    let mut draw = |t: &mut GitTools, at: &Path| {
        let project = Project { path: at.to_path_buf(), ..Default::default() };
        crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
            t.show(ui.ctx(), &project, None, &mut cfg, &mut form);
        });
    };
    draw(&mut t, &one);
    t.issue_title = "For the first".into();
    draw(&mut t, &one);
    assert_eq!(t.issue_title, "For the first");
    draw(&mut t, &two);
    assert!(t.issue_title.is_empty() && t.open);
}
