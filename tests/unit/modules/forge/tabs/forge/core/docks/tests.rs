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

#[test]
fn the_scene_is_above_the_properties_and_the_classic_layout_has_it_at_the_left() {
    let t = default_tree();
    assert!(t.edge(Side::Left).is_none(), "the view starts at the left edge");
    let right = t.edge(Side::Right).unwrap().names();
    assert_eq!(right, SCENE.iter().chain(&DETAILS).map(|p| p.to_string()).collect::<Vec<_>>());
    let classic = classic_tree();
    assert!(classic.edge(Side::Left).unwrap().names().iter().any(|p| p == PARTS));
    assert!(classic.edge(Side::Right).unwrap().names().iter().any(|p| p == TRAITS));
}

#[test]
fn a_layout_from_an_older_kiln_is_kept_once_as_a_workspace() {
    let ctx = context();
    host::write(&ctx, MODULE, &classic_tree());
    adopt_new_layout(&ctx);
    assert!(host::read(&ctx, MODULE, Tree::default) == default_tree(), "the new layout is shown");
    let kept = |ctx: &egui::Context| workspace::store(ctx, MODULE).saved.iter().filter(|w| w.name == OLD_LAYOUT).count();
    assert_eq!(kept(&ctx), 1);
    // What the user makes of the new one stays.
    host::write(&ctx, MODULE, &classic_tree());
    adopt_new_layout(&ctx);
    assert!(host::read(&ctx, MODULE, Tree::default) == classic_tree());
    assert_eq!(kept(&ctx), 1);
}

#[test]
fn the_animation_tab_shows_states_for_an_animation_tree_and_frames_have_a_tab_of_their_own() {
    let mut engine = make();
    let tree = json!({"n": "Hero", "c": "Node2D", "p": ".", "k": [
        {"n": "Tree", "c": "AnimationTree", "p": "Tree", "k": []},
        {"n": "Look", "c": "AnimatedSprite2D", "p": "Look", "k": []},
    ]});
    engine.scene = Some(Scene { path: "res://hero.tscn".into(), tree, dirty: false, can_undo: false, can_redo: false, is3d: false });
    assert_eq!(engine.page_of(ANIMATE), Bottom::Anim);
    engine.sel = "Tree".into();
    assert_eq!(engine.page_of(ANIMATE), Bottom::States);
    let shows = |engine: &mut Engine, panel| Bodies { engine, acts: &mut vec![] }.shows(panel);
    assert!(!shows(&mut engine, FRAMES) && !shows(&mut engine, TILES) && shows(&mut engine, ANIMATE));
    engine.sel = "Look".into();
    assert!(shows(&mut engine, FRAMES));
}
