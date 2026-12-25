use super::*;

#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn every_projects_button_can_be_clicked_without_a_crash() {
    let root = std::env::temp_dir().join(format!("kiln_projects_buttons_{}", std::process::id()));
    let game = root.join("game");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("game.kgame"), "config_version=5\n").unwrap();
    crate::platform::git::init(&game).unwrap();
    crate::platform::git::run(&game, &["config", "user.name", "T"]).unwrap();
    crate::platform::git::run(&game, &["config", "user.email", "t@t"]).unwrap();
    vcs::stage(&game, "game.kgame").unwrap();
    vcs::commit_staged(&game, "start", false).unwrap();
    std::fs::write(game.join("new.txt"), "x").unwrap();
    // After the git setup above: with no PATH, the buttons cannot start outside programs (editors, file managers).
    unsafe {
        std::env::set_var("PATH", "");
    }
    let (_, rs) = crate::test_support::gpu::headless();
    let gpu = crate::test_support::gpu::headless().0;
    let mut shared = crate::modules::Shared::default();
    let mut tab = with_root(root.clone());
    tab.refresh();
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    ctx.enable_accesskit();
    let mut when = 0.0;
    let mut step = |tab: &mut Projects, events: Vec<egui::Event>| {
        when += 0.2;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1500.0, 1000.0))),
            time: Some(when),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
            egui::CentralPanel::default().show(ui, |ui| tab.ui(ui, &mut cx));
        })
    };
    for _ in 0..40 {
        let _ = step(&mut tab, vec![]);
        if tab.sel.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if !tab.list.iter().any(|p| p.path == game) {
        tab.list.push(folder::in_workspace(&game));
    }
    tab.sel = Some(game.clone());
    let mut clicked = std::collections::BTreeSet::new();
    for _ in 0..160 {
        let mut next = None;
        for _ in 0..2 {
            let out = step(&mut tab, vec![]);
            if let Some(update) = out.platform_output.accesskit_update {
                next = update.nodes.iter().find_map(|(_, node)| {
                    let wanted =
                        matches!(node.role(), egui::accesskit::Role::Button | egui::accesskit::Role::Tab | egui::accesskit::Role::CheckBox);
                    let label = node.label()?.to_string();
                    let b = node.bounds()?;
                    let at = egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
                    (wanted && !label.is_empty() && !clicked.contains(&label) && at.y > 0.0 && at.y < 1000.0).then_some((label, at))
                });
            }
        }
        let Some((label, at)) = next else { break };
        clicked.insert(label.clone());
        let press =
            |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let _ = step(&mut tab, vec![egui::Event::PointerMoved(at), press(true)]);
        let _ = step(&mut tab, vec![press(false)]);
        for _ in 0..3 {
            let _ = step(&mut tab, vec![]);
        }
        println!("CLICKED {label}");
    }
    assert!(clicked.len() > 15, "only {} buttons were found: {clicked:?}", clicked.len());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_invite_window() {
    crate::test_support::shots::window("git_invite", |_, _| {
        let mut page = with_root(std::env::temp_dir());
        page.invite = Some(String::new());
        move |ui, _, _| page.invite_window(ui.ctx(), &std::env::temp_dir(), Some("owner/demo-game".into()))
    });
}
