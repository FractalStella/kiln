use super::*;
#[test]
fn every_page_draws() {
    let d = std::env::temp_dir().join(format!("kiln-tools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    crate::platform::git::init(&d).unwrap();
    crate::platform::git::run(&d, &["config", "user.name", "T"]).unwrap();
    crate::platform::git::run(&d, &["config", "user.email", "t@t"]).unwrap();
    std::fs::write(d.join("a.txt"), "x").unwrap();
    let ctx = egui::Context::default();
    let mut t = GitTools { open: true, ..Default::default() };
    let mut cfg = net::Cfg::default();
    for tab in [TTab::Files, TTab::Branches, TTab::Merge, TTab::GitHub, TTab::Setup] {
        t.tab = tab;
        for _ in 0..2 {
            let _ = crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
                t.show(ui.ctx(), &d, "main", Some("a/b"), &mut cfg);
            });
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}
