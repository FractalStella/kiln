use super::*;

#[test]
fn every_panel_has_a_place_at_both_widths() {
    for width in [1024.0, 1920.0] {
        let t = default_tree(width);
        for (panel, _) in PANELS {
            assert!(t.shown(panel), "{panel} at {width}");
        }
    }
}

/// A 1024 window keeps both sides docked, so the grid stays in sight.
#[test]
fn a_narrow_window_keeps_the_grid_docked() {
    let ctx = egui::Context::default();
    let tree = default_tree(1024.0);
    let plan = HOST.plan(&ctx, &tree, vec2(1024.0, 644.0), false, &FontTab::default());
    assert!(matches!(plan.left, crate::ui::dock::adaptive::Side::Dock { .. }), "{plan:?}");
    assert!(matches!(plan.right, crate::ui::dock::adaptive::Side::Dock { .. }), "{plan:?}");
}

/// At 1600 wide the sets and the grid keep the widths they were given: names whole, seven characters in a row.
#[test]
fn side_by_side_nothing_is_narrowed() {
    let ctx = egui::Context::default();
    let tree = default_tree(SIDE_BY_SIDE);
    let plan = HOST.plan(&ctx, &tree, vec2(SIDE_BY_SIDE, 800.0), false, &FontTab::default());
    assert_eq!(plan.left, crate::ui::dock::adaptive::Side::Dock { width: SETS_W + CHARS_W }, "{plan:?}");
}

/// The whole module draws at 1024 x 700 and 1920 x 1080, in both views.
#[test]
fn both_views_draw() {
    for (w, h) in [(1024.0, 700.0), (1920.0, 1080.0)] {
        for view in [View::Draw, View::Paper] {
            let ctx = egui::Context::default();
            ctx.set_fonts(theme::fonts(true));
            theme::apply(&ctx);
            let mut app = FontTab { view, find: "capital".into(), ..FontTab::default() };
            // A drawn character, so its spacing, kerning pairs and mark show too.
            app.set_mask('A', Some(vec![255; CELL * CELL]));
            kern::add(&mut app.doc.kern, 'A', "VT".chars());
            app.doc.marks.insert('A', marks::Mark::Redraw);
            for _ in 0..3 {
                let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                    app.rebuild_list();
                    app.sync_textures(ui.ctx());
                    app.status(ui);
                    app.docks_ui(ui);
                    app.draw_bar(ui);
                    egui::CentralPanel::default().show(ui, |ui| match app.view {
                        View::Draw => app.canvas_ui(ui),
                        View::Paper => app.paper_view(ui),
                    });
                });
            }
        }
    }
}

#[test]
fn every_tool_is_in_the_key_list() {
    let list = &crate::modules::fonts::key_lists::FONTS;
    for (_, _, name, id, _) in TOOLS {
        let action = list.actions().find(|a| a.id == id);
        assert_eq!(action.map(|a| a.label), Some(name));
    }
}
