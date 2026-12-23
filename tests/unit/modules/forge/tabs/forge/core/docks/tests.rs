use super::*;
use eframe::egui::{Pos2, Rect, vec2};

/// One frame of Forge's docks alone in a `screen` window: the room left for the scene view, and text on other text.
fn frame(ctx: &egui::Context, engine: &mut Engine, screen: egui::Vec2) -> (Rect, Vec<String>) {
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)), ..Default::default() };
    let mut left = Rect::NOTHING;
    let out = theme::run_headless(ctx, input, |ui| {
        engine.docks_ui(ui, false, &mut Vec::new());
        left = ui.available_rect_before_wrap();
    });
    (left, theme::text_overlaps(&out))
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    ctx
}

#[test]
fn the_view_keeps_its_share_and_no_dock_overlaps_text() {
    // The second is what Forge gets of a 1024 x 700 window under Kiln's bars.
    for screen in [vec2(1024.0, 700.0), vec2(1024.0, 560.0), vec2(1366.0, 640.0), vec2(1600.0, 900.0)] {
        let (ctx, mut engine) = (context(), make());
        for tool in [Bottom::Library, Bottom::Anim, Bottom::Tiles, Bottom::Audio, Bottom::Output, Bottom::Debug, Bottom::Git] {
            engine.open_tool(tool);
            frame(&ctx, &mut engine, screen);
            let (view, bad) = frame(&ctx, &mut engine, screen);
            assert!(view.width() >= screen.x * size::WORK_SHARE - 1.0, "{screen:?}: {view:?}");
            assert!(view.height() >= screen.y * size::WORK_SHARE - 1.0, "{screen:?}: {view:?}");
            assert!(engine.tool_open(tool) && bad.is_empty(), "{screen:?}: {bad:?}");
        }
    }
}

#[test]
fn a_tool_opens_in_front_and_hides() {
    let (ctx, mut engine) = (context(), make());
    let screen = vec2(1600.0, 900.0);
    assert!(engine.tool_open(Bottom::Library));
    engine.open_tool(Bottom::Problems);
    assert!(engine.tool_open(Bottom::Problems), "it counts as open before the docks are drawn");
    frame(&ctx, &mut engine, screen);
    assert!(engine.tool_open(Bottom::Problems));
    assert!(!engine.tool_open(Bottom::Output) && !engine.tool_open(Bottom::Library));
    engine.hide_tool(Bottom::Problems);
    frame(&ctx, &mut engine, screen);
    assert!(!engine.tool_open(Bottom::Problems));
    assert!(HOST.load(&ctx, default_tree).hidden.contains(&OUTPUT.to_string()));
    // It comes back on the page it had.
    engine.open_tool(Bottom::Problems);
    frame(&ctx, &mut engine, screen);
    assert!(engine.tool_open(Bottom::Problems));
}

#[test]
fn every_hidden_panel_comes_back_at_its_edge() {
    for (panel, _) in PANELS {
        let mut t = default_tree();
        let home = Side::ALL.into_iter().find(|s| t.edge(*s).is_some_and(|n| n.names().iter().any(|p| p == panel))).unwrap();
        t.hide(panel);
        assert!(!t.shown(panel));
        bring_back(&mut t, panel);
        assert!(t.edge(home).unwrap().names().iter().any(|p| p == panel), "{panel}");
    }
}

#[test]
fn the_key_folds_the_open_dock_and_opens_a_folded_one() {
    let (ctx, mut engine) = (context(), make());
    let screen = vec2(1600.0, 900.0);
    let full = frame(&ctx, &mut engine, screen).0.height();
    engine.toggle_tool(Bottom::Library);
    let folded = frame(&ctx, &mut engine, screen).0.height();
    assert!(folded > full);
    engine.toggle_tool(Bottom::Library);
    assert_eq!(frame(&ctx, &mut engine, screen).0.height(), full);
}

#[test]
fn the_animation_workspace_is_taller_and_gives_the_height_back() {
    let (ctx, mut engine) = (context(), make());
    let screen = vec2(1600.0, 900.0);
    let full = frame(&ctx, &mut engine, screen).0.height();
    engine.apply_workspace(super::workspaces::WORKSPACE_ANIM);
    assert!(frame(&ctx, &mut engine, screen).0.height() < full);
    engine.apply_workspace(1);
    assert_eq!(frame(&ctx, &mut engine, screen).0.height(), full);
}
