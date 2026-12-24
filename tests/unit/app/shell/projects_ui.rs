use super::*;
use egui::{Event, Id, Key, Modifiers, Pos2, RawInput, Rect, vec2};

fn draw(app: &mut Shell, ctx: &egui::Context, events: Vec<Event>) {
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024.0, 700.0))), events, ..Default::default() };
    let _ = ctx.run_ui(input, |ui| app.settings_window(ui.ctx()));
}

fn window_of(ctx: &egui::Context, title: &str) -> Option<Rect> {
    ctx.memory(|m| m.area_rect(Id::unique(("kiln_dialog", title))))
}

#[test]
fn the_remove_question_is_its_own_window_and_nothing_grows() {
    let (_, rs) = crate::test_support::gpu::headless();
    let ctx = egui::Context::default();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs);
    let mut app = Shell::new(&cc, None, None, None, None, None);
    let root = tempfile::tempdir().unwrap();
    let folder = app.ws.create("Shot", root.path(), false).unwrap();
    app.projects_ui.settings = Some(folder.clone());
    for _ in 0..6 {
        draw(&mut app, &ctx, vec![]);
    }
    let before = window_of(&ctx, SETTINGS_TITLE).unwrap();
    assert!(window_of(&ctx, &remove_question("Shot")).is_none());

    app.projects_ui.confirm_off = true;
    for _ in 0..6 {
        draw(&mut app, &ctx, vec![]);
    }
    assert!(window_of(&ctx, &remove_question("Shot")).is_some());
    assert_eq!(window_of(&ctx, SETTINGS_TITLE).unwrap().size(), before.size());

    // Cancel goes back to the settings, with the project still listed.
    let esc = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    draw(&mut app, &ctx, vec![esc]);
    for _ in 0..6 {
        draw(&mut app, &ctx, vec![]);
    }
    assert!(!app.projects_ui.confirm_off);
    assert_eq!(app.projects_ui.settings.as_deref(), Some(folder.as_path()));
    assert!(app.ws.projects.iter().any(|p| p.folder == folder));
    assert_eq!(window_of(&ctx, SETTINGS_TITLE).unwrap().size(), before.size());
}

#[test]
fn a_failed_clone_says_what_to_check_and_keeps_what_git_said() {
    let text = clone_failed("Could not reach the server");
    assert!(text.contains("Check the address or your connection"), "{text}");
    assert!(text.ends_with("Could not reach the server"), "{text}");
}
