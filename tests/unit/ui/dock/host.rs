use super::*;

#[test]
fn a_clamped_edge_keeps_its_saved_width_until_its_seam_moves() {
    // A narrow window draws a 520 px column narrowed to 340: the saved 520 stays for when room comes back.
    assert_eq!(resized(520.0, 340.0, 0.0, 240.0, 340.0), 520.0);
    // Dragging the seam starts from what is drawn.
    assert_eq!(resized(520.0, 340.0, -20.0, 240.0, 340.0), 320.0);
    assert_eq!(resized(300.0, 300.0, 500.0, 240.0, 340.0), 340.0);
}

#[test]
fn icon_strips_only_when_picked_or_when_room_folded_the_right_side() {
    use adaptive::Side as S;
    let plan = |fit, left, right| Plan { fit, left, right, hidden: false };
    // Icon strips with panels on one side only still shows strips, not a full column.
    assert!(strips_only(&plan(Fit::Strips, S::Strip, S::Off)));
    assert!(strips_only(&plan(Fit::Docks, S::Strip, S::Strip)));
    assert!(strips_only(&plan(Fit::Docks, S::Off, S::Strip)));
    assert!(!strips_only(&plan(Fit::Docks, S::Strip, S::Dock { width: 300.0 })));
    assert!(!strips_only(&plan(Fit::Docks, S::Dock { width: 260.0 }, S::Dock { width: 300.0 })));
}

/// A module with two panels, one over the other at the right, whose bodies note where they were drawn.
#[derive(Default)]
struct Sample {
    drawn: Vec<(String, Rect)>,
}

const LEAST: f32 = 200.0;

impl Content for Sample {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        self.drawn.push((panel.to_string(), ui.max_rect()));
    }
    fn least_body(&self, _panel: &str) -> f32 {
        LEAST
    }
}

const SAMPLE: [(&str, PanelTab<'static>); 2] = [
    ("list", PanelTab { glyph: "layers", name: "List", colour: theme::TEXT }),
    ("notes", PanelTab { glyph: "paint", name: "Notes", colour: theme::TEXT }),
];

fn sample_tree() -> Tree {
    let mut t = Tree::default();
    t.set_edge(Side::Right, Node::split(Axis::Column, vec![Node::tabs(&["list"]), Node::tabs(&["notes"])]), size::DOCK_SIDE.default);
    t
}

/// One frame of the sample module in a `screen` window; where its open bodies were drawn.
fn frame(ctx: &egui::Context, screen: egui::Vec2, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
    let mut content = Sample::default();
    let host = Host { module: "sample", panels: &SAMPLE, column: size::DOCK_MEDIUM, row: size::DOCK_BOTTOM, fixed: 0.0 };
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)), events, ..Default::default() };
    theme::run_headless(ctx, input, |ui| {
        host.show(ui, sample_tree, false, &mut content);
    });
    content.drawn
}

fn button(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
}

fn drag(ctx: &egui::Context, screen: egui::Vec2, from: Pos2, to: Pos2) {
    frame(ctx, screen, vec![egui::Event::PointerMoved(from)]);
    frame(ctx, screen, vec![button(from, true)]);
    for t in [0.3, 0.6, 1.0] {
        frame(ctx, screen, vec![egui::Event::PointerMoved(from + (to - from) * t)]);
    }
    frame(ctx, screen, vec![button(to, false)]);
    frame(ctx, screen, vec![]);
}

fn click(ctx: &egui::Context, screen: egui::Vec2, at: Pos2) {
    frame(ctx, screen, vec![egui::Event::PointerMoved(at)]);
    frame(ctx, screen, vec![button(at, true)]);
    frame(ctx, screen, vec![button(at, false)]);
    frame(ctx, screen, vec![]);
}

/// The first tab of a dock whose top left corner is `at`.
fn tab_at(at: Pos2) -> Pos2 {
    at + vec2(size::INSET + size::GAP_M, size::HEADER / 2.0)
}

/// The fold arrow of a dock whose top right corner is `at`.
fn arrow_at(at: Pos2) -> Pos2 {
    at + vec2(-size::INSET - size::CONTROL / 2.0, size::HEADER / 2.0)
}

fn names(drawn: &[(String, Rect)]) -> Vec<&str> {
    drawn.iter().map(|d| d.0.as_str()).collect()
}

fn sample_now(ctx: &egui::Context) -> Tree {
    read(ctx, "sample", sample_tree)
}

#[test]
fn a_panel_floats_folds_docks_and_comes_back_after_a_restart() {
    let screen = vec2(1600.0, 900.0);
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    frame(&ctx, screen, vec![]);
    let drawn = frame(&ctx, screen, vec![]);
    assert_eq!(names(&drawn), ["list", "notes"]);
    let left = screen.x - size::DOCK_SIDE.default;
    assert!(drawn.iter().all(|d| d.1.left() >= left && d.1.right() <= screen.x), "the right side is 344 wide: {drawn:?}");

    // Its tab dropped over the work area floats it.
    drag(&ctx, screen, tab_at(pos2(left + size::SPLIT, 0.0)), pos2(500.0, 300.0));
    let t = sample_now(&ctx);
    assert_eq!((t.floats.len(), t.edge(Side::Right).unwrap().names()), (1, vec!["notes".to_string()]));

    // Its arrow folds it to its header.
    let r = t.floats[0].rect;
    click(&ctx, screen, arrow_at(pos2(r[0] + r[2], r[1])));
    assert!(sample_now(&ctx).floats[0].node.all_folded());
    assert_eq!(names(&frame(&ctx, screen, vec![])), ["notes"]);

    // Dropped at the window's left edge it docks there.
    drag(&ctx, screen, tab_at(pos2(r[0], r[1])), pos2(2.0, 450.0));
    let docked = sample_now(&ctx);
    assert!(docked.floats.is_empty());
    assert_eq!(docked.edge(Side::Left).unwrap().names(), ["list"]);

    // What egui keeps between runs brings the same layout back.
    let kept = ctx.data(|d| serde_json::to_string(d)).unwrap();
    let again = egui::Context::default();
    theme::apply(&again);
    again.data_mut(|d| *d = serde_json::from_str(&kept).unwrap());
    assert_eq!(sample_now(&again), docked);
    assert_eq!(names(&frame(&again, screen, vec![])), names(&frame(&ctx, screen, vec![])));
}

#[test]
fn a_short_column_folds_the_dock_used_longest_ago_and_a_click_swaps_them() {
    // Room for one dock open and a header, not for two.
    let screen = vec2(1600.0, 2.0 * super::super::open_height(LEAST) - 40.0);
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    frame(&ctx, screen, vec![]);
    let drawn = frame(&ctx, screen, vec![]);
    assert_eq!(names(&drawn), ["list"]);
    assert!(drawn[0].1.height() >= LEAST, "{drawn:?}");
    let left = screen.x - size::DOCK_SIDE.default + size::SPLIT;
    click(&ctx, screen, tab_at(pos2(left, screen.y - super::super::folded_height())));
    let drawn = frame(&ctx, screen, vec![]);
    assert_eq!(names(&drawn), ["notes"]);
    assert!(drawn[0].1.height() >= LEAST, "{drawn:?}");
    // The saved layout says nothing of it: with room both are open again.
    assert_eq!(sample_now(&ctx), sample_tree());
    assert_eq!(names(&frame(&ctx, vec2(1600.0, 900.0), vec![])), ["list", "notes"]);
}

#[test]
fn a_column_too_short_for_one_dock_becomes_icons() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let screen = vec2(1600.0, LEAST);
    frame(&ctx, screen, vec![]);
    assert!(frame(&ctx, screen, vec![]).is_empty());
}

#[test]
fn a_bottom_row_folded_for_height_stays_open_once_the_user_opens_it() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut t = Tree::default();
    t.set_edge(Side::Bottom, Node::tabs(&["list"]), size::DOCK_BOTTOM.default);
    t.set_edge(Side::Left, Node::tabs(&["notes"]), size::DOCK_MEDIUM.default);
    write(&ctx, "sample", &t);
    let screen = vec2(1600.0, super::super::open_height(LEAST) + 100.0);
    frame(&ctx, screen, vec![]);
    assert_eq!(names(&frame(&ctx, screen, vec![])), ["notes"]);
    let left = size::DOCK_MEDIUM.default;
    click(&ctx, screen, tab_at(pos2(left, screen.y - size::HEADER)));
    assert_eq!(names(&frame(&ctx, screen, vec![])), ["notes", "list"]);
    // Working in another dock does not fold it again.
    click(&ctx, screen, pos2(left / 2.0, screen.y / 2.0));
    assert_eq!(names(&frame(&ctx, screen, vec![])), ["notes", "list"]);
}

#[test]
fn a_panel_a_saved_layout_never_heard_of_joins_without_taking_the_front() {
    let ctx = egui::Context::default();
    let host = Host { module: "sample", panels: &SAMPLE, column: size::DOCK_MEDIUM, row: size::DOCK_BOTTOM, fixed: 0.0 };
    let old = || {
        let mut t = Tree::default();
        t.set_edge(Side::Right, Node::tabs(&["list"]), size::DOCK_SIDE.default);
        t
    };
    host.adopt(&ctx, old, "notes", |_| Drop::Into("list".into()));
    let tree = sample_now(&ctx);
    assert!(tree.shown("notes"));
    assert_eq!(tree.fronts(), ["list"]);
    // One the user hid stays hidden.
    host.put_away(&ctx, old, "notes");
    host.adopt(&ctx, old, "notes", |_| Drop::Into("list".into()));
    assert!(!sample_now(&ctx).shown("notes"));
}

/// Two panels that each hold a list, scrolled to its own place.
struct Lists {
    offsets: Vec<f32>,
}

impl Content for Lists {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        let mut list = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if panel == "list" && self.offsets.is_empty() {
            list = list.vertical_scroll_offset(LEAST);
        }
        let out = list.show(ui, |ui| ui.allocate_space(vec2(LEAST, 4.0 * size::DOCK_SIDE.default)));
        self.offsets.push(out.state.clamped_offset().y);
    }
}

#[test]
fn the_lists_of_two_docks_scroll_apart() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let host = Host { module: "lists", panels: &SAMPLE, column: size::DOCK_MEDIUM, row: size::DOCK_BOTTOM, fixed: 0.0 };
    let mut content = Lists { offsets: vec![] };
    for _ in 0..3 {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0))), ..Default::default() };
        theme::run_headless(&ctx, input, |ui| {
            host.show(ui, sample_tree, false, &mut content);
        });
    }
    let last = &content.offsets[content.offsets.len() - 2..];
    assert_eq!(last, [LEAST, 0.0], "only the first list was scrolled");
}
