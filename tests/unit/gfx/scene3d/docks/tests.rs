use super::*;

#[test]
fn every_tool_has_a_badge_for_the_tool_bar() {
    for t in TOOLS {
        assert!(!tool_glyph(t).is_empty(), "{}", t.name());
    }
}

#[test]
fn the_grid_reads_in_metres_without_trailing_zeros() {
    assert_eq!(grid_label(0.25), "Grid 0.25 m");
    assert_eq!(grid_label(1.0), "Grid 1 m");
}

#[test]
fn the_look_tab_is_named_for_each_module() {
    let name = |kind| host(kind).panels.iter().find(|p| p.0 == LOOK).map(|p| p.1.name);
    assert_eq!(name(Kind::Model), Some("Material"));
    assert_eq!(name(Kind::Level), Some("Texture"));
}

#[test]
fn every_panel_has_a_place_and_a_tip() {
    for kind in [Kind::Model, Kind::Level] {
        let t = default_tree(kind);
        for (p, tab) in host(kind).panels {
            assert!(t.shown(p) || t.hidden.iter().any(|h| h == p), "{p} is nowhere");
            assert!(!tip(p).is_empty(), "{} has no tip", tab.name);
        }
    }
}

/// Draws nothing but notes the room each open panel gets.
#[derive(Default)]
struct Room {
    drawn: Vec<(String, Rect)>,
    no_columns: bool,
}

impl Content for Room {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        self.drawn.push((panel.to_string(), ui.max_rect()));
    }
    fn least_body(&self, panel: &str) -> f32 {
        least_body(panel)
    }
    fn hides(&self, side: Side) -> bool {
        self.no_columns && side.upright()
    }
}

fn drawn(kind: Kind, screen: egui::Vec2, no_columns: bool) -> Vec<(String, Rect)> {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut room = Room { no_columns, ..Default::default() };
    for _ in 0..2 {
        room.drawn.clear();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, screen)), ..Default::default() };
        theme::run_headless(&ctx, input, |ui| {
            host(kind).show(ui, || default_tree(kind), false, &mut room);
        });
    }
    room.drawn
}

/// What the bars and the tool column leave of a 1600 x 900 and of a 1024 x 700 window.
const ROOMS: [egui::Vec2; 2] = [egui::vec2(1520.0, 760.0), egui::vec2(944.0, 560.0)];

#[test]
fn position_rotation_and_scale_fit_at_both_sizes() {
    for screen in ROOMS {
        let got = drawn(Kind::Model, screen, false);
        let object = got.iter().find(|d| d.0 == OBJECT).unwrap_or_else(|| panic!("no Object panel at {screen}: {got:?}"));
        assert!(object.1.height() >= LEAST_PROPERTIES, "{screen}: {got:?}");
        // Env and Game use start folded, so the room is the properties'.
        assert!(!got.iter().any(|d| d.0 == ENV || d.0 == GAME_USE), "{got:?}");
        assert!(got.iter().any(|d| d.0 == SHAPES && d.1.height() >= SHELF_BODY), "{screen}: {got:?}");
    }
}

#[test]
fn hiding_the_columns_keeps_the_shelf_and_the_layout() {
    let names: Vec<String> = drawn(Kind::Level, ROOMS[0], true).into_iter().map(|d| d.0).collect();
    assert_eq!(names, [TEXTURES]);
}

#[test]
fn a_hidden_panel_has_somewhere_to_come_back_to() {
    let mut t = default_tree(Kind::Level);
    assert_eq!(home(&t, CHECK), Drop::Into(SHAPES.to_string()));
    t.hide(OBJECT);
    assert_eq!(home(&t, OBJECT), Drop::Into(MODIFIERS.to_string()));
    for p in [MODIFIERS, LOOK, SCENE, SHAPES, TEXTURES, GENERATE, CHECK] {
        t.hide(p);
    }
    assert_eq!(home(&t, OBJECT), Drop::Edge(Side::Right));
    assert_eq!(home(&t, SHAPES), Drop::Edge(Side::Bottom));
}

#[test]
fn an_older_level_layout_gets_generate_and_the_checker_once() {
    let mut t = default_tree(Kind::Level);
    t.hide(GENERATE);
    t.hidden.retain(|h| h != GENERATE);
    t.hide(CHECK);
    assert!(add_shelf_tabs(&mut t));
    assert!(t.shown(GENERATE) && t.shown(CHECK), "{t:?}");
    assert!(t.fronts().iter().any(|p| p == TEXTURES), "{t:?}");
    // Put away by the user, they stay away.
    t.hide(GENERATE);
    t.hide(CHECK);
    assert!(!add_shelf_tabs(&mut t));
    assert!(!t.shown(GENERATE) && !t.shown(CHECK));
}

#[test]
fn a_drawing_in_front_gets_a_tall_row_and_gives_it_back() {
    let mut t = default_tree(Kind::Model);
    assert!(!make_room(&mut t));
    let front = |t: &mut Tree, p: &str| {
        if let Some(Node::Tabs { tabs, active, .. }) = t.group_mut(p) {
            *active = tabs.iter().position(|q| q == p).unwrap();
        }
    };
    front(&mut t, UV);
    assert!(make_room(&mut t));
    assert_eq!(t.size(Side::Bottom), ROW.max);
    front(&mut t, SHAPES);
    assert!(make_room(&mut t));
    assert_eq!(t.size(Side::Bottom), ROW.default);
}

#[test]
fn a_drawing_fills_most_of_its_panel_at_both_sizes() {
    for screen in ROOMS {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut tree = default_tree(Kind::Model);
        if let Some(Node::Tabs { active, .. }) = tree.group_mut(UV) {
            *active = 2;
        }
        make_room(&mut tree);
        host::write(&ctx, "model", &tree);
        let mut room = Room::default();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, screen)), ..Default::default() };
        theme::run_headless(&ctx, input, |ui| {
            host(Kind::Model).show(ui, || default_tree(Kind::Model), false, &mut room);
        });
        let uv = room.drawn.iter().find(|d| d.0 == UV).unwrap_or_else(|| panic!("no UV panel at {screen}: {:?}", room.drawn));
        // The row may take what the view leaves (WORK_SHARE); its header and margins are the small part of it.
        let row = screen.y * (1.0 - size::WORK_SHARE);
        assert!(uv.1.height() >= row * 0.75, "{screen}: {:?}", uv.1);
    }
}

#[test]
fn the_new_panels_come_back_beside_their_neighbours() {
    let level = default_tree(Kind::Level);
    assert!(!level.shown(UV) && !level.shown(NODES));
    assert_eq!(home(&level, UV), Drop::Into(SHAPES.to_string()));
    let mut t = default_tree(Kind::Model);
    t.hide(HISTORY);
    assert_eq!(home(&t, HISTORY), Drop::Into(OUTLINER.to_string()));
}

#[test]
fn only_animate_has_the_timeline() {
    let has = |l: Layout| host(l).panels.iter().any(|p| p.0 == TIMELINE);
    assert!(has(ANIMATE) && !has(Kind::Model.into()) && !has(Kind::Level.into()));
    let (shape, animate) = (default_tree(Kind::Model), default_tree(ANIMATE));
    assert!(animate.fronts().iter().any(|p| p == TIMELINE));
    let rest: Vec<String> = animate.panels().into_iter().filter(|p| p != TIMELINE).collect();
    assert_eq!(rest, shape.panels(), "the other panels stand where Shape has them");
    assert!(!tip(TIMELINE).is_empty());
}

#[test]
fn the_timeline_leaves_the_shelf_as_it_was() {
    for shut in [false, true] {
        let ctx = egui::Context::default();
        let mut tree = default_tree(Kind::Model);
        put_in_front(&mut tree, (TEXTURES.to_string(), shut));
        host::write(&ctx, "model", &tree);
        bring_timeline(&ctx);
        assert!(host::read(&ctx, "model", Tree::default).fronts().iter().any(|p| p == TIMELINE));
        put_timeline_away(&ctx);
        let mut after = host(Kind::Model).load(&ctx, || default_tree(Kind::Model));
        assert!(!after.shown(TIMELINE));
        assert_eq!(front_beside(&mut after, SHAPES), Some((TEXTURES.to_string(), shut)));
    }
}

#[test]
fn a_tab_picked_while_animating_stays_in_front() {
    let ctx = egui::Context::default();
    bring_timeline(&ctx);
    let mut tree = host(ANIMATE).load(&ctx, || default_tree(ANIMATE));
    put_in_front(&mut tree, (UV.to_string(), false));
    host::write(&ctx, "model", &tree);
    put_timeline_away(&ctx);
    let mut after = host(Kind::Model).load(&ctx, || default_tree(Kind::Model));
    assert_eq!(front_beside(&mut after, SHAPES), Some((UV.to_string(), false)));
}

#[test]
fn the_timeline_gets_a_lower_row_than_a_drawing() {
    let mut t = default_tree(ANIMATE);
    assert!(make_room(&mut t));
    assert_eq!(t.size(Side::Bottom), TIMELINE_ROW);
    assert!(TIMELINE_ROW - size::HEADER >= LEAST_TIMELINE);
    put_in_front(&mut t, (UV.to_string(), false));
    assert_eq!(row_wanted(&t), Some(ROW.max));
    put_in_front(&mut t, (SHAPES.to_string(), false));
    assert!(make_room(&mut t));
    assert_eq!(t.size(Side::Bottom), ROW.default);
}

#[test]
fn the_row_keeps_a_dragged_height_until_another_panel_wants_its_own() {
    let mut t = default_tree(ANIMATE);
    assert!(lend_row(&mut t, &mut None));
    t.sizes = [300.0; 4];
    // Kiln starts again: the layout is the saved one, the rest is new.
    let mut lent_for = None;
    assert!(!lend_row(&mut t, &mut lent_for));
    assert_eq!(t.size(Side::Bottom), 300.0);
    put_in_front(&mut t, (UV.to_string(), false));
    assert!(lend_row(&mut t, &mut lent_for));
    assert_eq!(t.size(Side::Bottom), ROW.max);
    put_in_front(&mut t, (TIMELINE.to_string(), false));
    assert!(lend_row(&mut t, &mut lent_for));
    assert_eq!(t.size(Side::Bottom), TIMELINE_ROW);
    put_in_front(&mut t, (SHAPES.to_string(), false));
    assert!(lend_row(&mut t, &mut lent_for));
    assert_eq!(t.size(Side::Bottom), ROW.default);
}
