use super::*;

/// The part of the width and of the height that the canvas keeps of a module `size` large, with `want` asked for.
fn canvas_share(size: egui::Vec2, want: Option<&'static str>) -> [f32; 2] {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = Shared::default();
    let mut story = DialogueTab::new();
    make_sample(&mut story.d, &mut |_, _| 1);
    story.fix_refs();
    let ctx = egui::Context::default();
    ctx.set_fonts(theme::fonts(true));
    theme::apply(&ctx);
    story.panels.want = want;
    let mut share = [0.0; 2];
    for _ in 0..4 {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let all = ui.available_size();
            story.docks_ui(ui, &mut TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 });
            let left = ui.available_rect_before_wrap().size();
            share = [left.x / all.x, left.y / all.y];
        });
    }
    assert_eq!(story.panels.play_test, want == Some(PLAY));
    share
}

#[test]
fn the_canvas_keeps_60_percent_with_the_panels_open() {
    for size in [vec2(1024.0, 620.0), vec2(1280.0, 720.0), vec2(1600.0, 816.0), vec2(1920.0, 996.0)] {
        for want in [None, Some(PLAY), Some(INK)] {
            let share = canvas_share(size, want);
            assert!(share.iter().all(|s| *s >= size::WORK_SHARE - 0.01), "{size:?}, {want:?}: {share:?}");
        }
    }
}

#[test]
fn every_panel_has_one_place_and_a_tip() {
    let t = default_tree();
    assert_eq!(t.panels().len(), PANELS.len());
    for (panel, _) in PANELS {
        assert!(t.shown(panel) && !tip(panel).is_empty(), "{panel}");
    }
}

#[test]
fn a_panel_comes_back_beside_the_ones_it_started_with() {
    let mut t = default_tree();
    assert_eq!(home(&t, INK), Drop::Into(PLAY.into()));
    assert_eq!(home(&t, CHARACTERS), Drop::Into(CONVERSATIONS.into()));
    assert_eq!(home(&t, PROPERTIES), Drop::beside(CONVERSATIONS, Side::Bottom));
    for p in UNDER.iter().chain(&LISTS) {
        t.hide(p);
    }
    assert_eq!(home(&t, PLAY), Drop::Edge(Side::Bottom));
    assert_eq!(home(&t, CHARACTERS), Drop::beside(PROPERTIES, Side::Top));
    t.hide(PROPERTIES);
    assert_eq!(home(&t, PROPERTIES), Drop::Edge(Side::Right));
}

/// The front tab once a node was selected, in a dock of `tabs` that shows its first one.
fn front_after_selecting(tabs: &[&str], folded: bool) -> usize {
    let ctx = egui::Context::default();
    let mut t = Tree::default();
    let dock = Node::Tabs { tabs: tabs.iter().map(|p| p.to_string()).collect(), active: 0, folded };
    t.set_edge(Side::Right, dock, size::DOCK_SIDE.default);
    host::write(&ctx, HOST.module, &t);
    DialogueTab::new().show_properties(&ctx);
    let mut t = HOST.load(&ctx, default_tree);
    let Some(Node::Tabs { active, .. }) = t.group_mut(PROPERTIES) else { panic!("Properties is gone") };
    *active
}

#[test]
fn selecting_a_node_shows_its_properties_but_never_over_the_play_test() {
    assert_eq!(front_after_selecting(&[CONVERSATIONS, PROPERTIES], false), 1);
    assert_eq!(front_after_selecting(&[PLAY, PROPERTIES], false), 0);
    assert_eq!(front_after_selecting(&[CONVERSATIONS, PROPERTIES], true), 0, "a folded dock stays as it is");
}

#[test]
fn a_search_finds_part_of_a_name() {
    assert!(found("Night shift", " SHIFT ") && found("Night shift", ""));
    assert!(!found("Night shift", "gull"));
}
