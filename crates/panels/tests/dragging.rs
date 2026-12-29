//! Panels dragged with the pointer: they land where the preview showed, and none is ever lost.
mod module;

use egui::{Key, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_panels::layout::Floating;
use kiln_panels::{Fit, Layout, Node, Panels, Side};
use module::*;

/// Numbers that look like chance and are the same in every run.
struct Dice(u64);
impl Dice {
    fn upto(&mut self, most: f32) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32 * most
    }
}

fn close(a: Rect, b: Rect) -> bool {
    (a.min - b.min).length() < 0.6 && (a.max - b.max).length() < 0.6
}

/// Docks that are not floating are whole in the module and not on each other.
fn in_order(test: &Test, size: Vec2) {
    let panels = &test.state().panels;
    let layout = panels.layout();
    let docks: Vec<_> = layout
        .edges
        .values()
        .flat_map(|edge| edge.node.docks())
        .map(|dock| (dock.tabs.clone(), panels.place(&dock.tabs[0]).unwrap()))
        .collect();
    for (i, (name, a)) in docks.iter().enumerate() {
        assert!(Rect::from_min_size(Pos2::ZERO, size).expand(0.5).contains_rect(*a), "{name:?} {a:?} is outside");
        for (other, b) in &docks[i + 1..] {
            let both = a.shrink(0.5).intersect(b.shrink(0.5));
            assert!(!both.is_positive() || a == b, "{name:?} {a:?} is on {other:?} {b:?}");
        }
    }
}

#[test]
fn panels_land_where_the_preview_showed_and_none_is_lost() {
    for (seed, size) in [(1, SCREEN), (2, vec2(900.0, 620.0)), (3, vec2(1920.0, 1080.0)), (4, vec2(620.0, 420.0))] {
        let mut test = screen(size, Module::new());
        let mut dice = Dice(seed);
        let (mut landed, mut tried) = (0, 0);
        while tried < 60 {
            tried += 1;
            let panel = LIST[dice.upto(LIST.len() as f32) as usize];
            test.state_mut().panels.bring(panel.id);
            test.run_steps(2);
            let Some(from) = tab(&test, panel.name).or_else(|| test.query_all_by_label(panel.name).next().map(|node| node.rect())) else {
                continue;
            };
            let to = pos2(dice.upto(size.x), dice.upto(size.y));
            let preview = drag(&mut test, from.center(), to, panel.id);
            // Another floating window was over it.
            let preview = preview.filter(|_| test.state().panels.dragged() == Some(panel.id));
            button(&mut test, to, false);
            test.run_steps(2);
            none_lost(&test.state().panels);
            in_order(&test, size);
            if let Some(preview) = preview {
                let now = test.state().panels.place(panel.id).unwrap();
                assert!(
                    close(preview, now),
                    "{} dropped at {to:?}: showed {preview:?}, is {now:?}\n{:?}",
                    panel.id,
                    test.state().panels.layout()
                );
                landed += 1;
            }
            // A card that opened is in the way of the next one.
            key(&mut test, Key::Escape);
        }
        assert!(landed > 25, "only {landed} of the drags at {size:?} did something");
    }
}

#[test]
fn escape_puts_a_dragged_panel_back() {
    let mut test = screen(SCREEN, Module::new());
    let before = test.state().panels.layout().clone();
    let from = tab(&test, "Layers").unwrap().center();
    let to = pos2(600.0, 300.0);
    assert!(drag(&mut test, from, to, "layers").is_some());
    key(&mut test, Key::Escape);
    move_to(&mut test, pos2(500.0, 300.0));
    button(&mut test, pos2(500.0, 300.0), false);
    assert_eq!(test.state().panels.layout().edges, before.edges);
    assert!(test.state_mut().panels.layout().floating.is_empty());
}

#[test]
fn a_floating_window_moves_with_the_pointer_and_docks() {
    let mut test = screen(SCREEN, Module::new());
    let from = tab(&test, "Layers").unwrap().center();
    drag(&mut test, from, pos2(600.0, 300.0), "layers");
    button(&mut test, pos2(600.0, 300.0), false);
    test.run_steps(2);
    let was = test.state().panels.place("layers").unwrap();
    assert_eq!(was.size(), vec2(280.0, 420.0));
    // By the empty part of its header.
    let hold = was.min + vec2(170.0, 14.0);
    drag(&mut test, hold, hold + vec2(-90.0, 40.0), "layers");
    let moving = test.state().panels.place("layers").unwrap();
    assert!(close(moving, was.translate(vec2(-90.0, 40.0))), "{was:?} {moving:?}");
    assert!(test.state_mut().panels.changed().is_none(), "nothing to save while it is dragged");
    let onto = test.state().panels.place("brushes").unwrap().center();
    move_to(&mut test, onto);
    test.step();
    button(&mut test, onto, false);
    assert_eq!(test.state().panels.layout().at(Side::Left), ["brushes", "sizes", "layers"]);
    assert!(test.state_mut().panels.changed().is_some());
    assert!(test.state_mut().panels.changed().is_none(), "once");
}

#[test]
fn an_icon_dragged_out_of_its_strip_floats() {
    let mut test = screen(SCREEN, Module::new());
    Fit::Strips.apply(&test.ctx);
    test.run_steps(2);
    let from = test.state().panels.place("layers").unwrap().center();
    let to = pos2(500.0, 300.0);
    let preview = drag(&mut test, from, to, "layers").unwrap();
    button(&mut test, to, false);
    test.run_steps(2);
    assert_eq!(test.state().panels.place("layers"), Some(preview));
    assert_eq!(test.state().panels.layout().floating.len(), 1);
}

#[test]
fn a_line_moves_room_between_docks_and_stops_at_the_least() {
    let mut test = screen(SCREEN, Module::new());
    let place = |test: &Test, name: &str| test.state().panels.place(name).unwrap();
    let (colour, layers) = (place(&test, "colour"), place(&test, "layers"));
    let line = pos2(colour.center().x, colour.bottom() + 1.0);
    drag(&mut test, line, line + vec2(0.0, 60.0), "colour");
    button(&mut test, line + vec2(0.0, 60.0), false);
    let now = place(&test, "colour");
    assert!((now.height() - colour.height() - 60.0).abs() < 5.0, "{colour:?} {now:?}");
    assert_eq!(place(&test, "layers").bottom(), layers.bottom());
    let line = pos2(now.center().x, now.bottom() + 1.0);
    drag(&mut test, line, line + vec2(0.0, 900.0), "colour");
    button(&mut test, line, false);
    test.run_steps(1);
    assert!(place(&test, "layers").height() >= 100.0 + 28.0, "{:?}", place(&test, "layers"));
    let edge = pos2(place(&test, "colour").left() - 1.0, 300.0);
    drag(&mut test, edge, edge - vec2(900.0, 0.0), "colour");
    button(&mut test, edge, false);
    assert_eq!(test.state().panels.layout().edges[&Side::Right].size, 480.0, "not wider than it may be");
}

/// Two floating windows, each with one panel over another; `sizes` and `brushes` are behind.
fn two_windows() -> Test {
    let column = |a, b| Node::column([Node::dock([a]), Node::dock([b])]);
    let mut layout = Layout::new().edge(Side::Right, 344.0, Node::dock(["layers", "frames", "filter"]));
    layout.floating = vec![
        Floating { rect: [100.0, 100.0, 260.0, 500.0], node: column("brushes", "sizes") },
        Floating { rect: [450.0, 100.0, 260.0, 500.0], node: column("colour", "swatches") },
    ];
    let mut panels = Panels::new(LIST, start());
    panels.open(Some(layout), None);
    screen(SCREEN, Module::with(panels))
}

#[test]
fn a_line_in_a_window_behind_another_follows_the_first_drag() {
    let mut test = two_windows();
    let before = test.state().panels.place("brushes").unwrap();
    let line = before.center_bottom() + vec2(0.0, 1.0);
    drag(&mut test, line, line + vec2(0.0, 60.0), "brushes");
    let now = test.state().panels.place("brushes").unwrap();
    assert!((now.height() - before.height() - 60.0).abs() < 2.0, "{before:?} {now:?}");
    assert!(test.state_mut().panels.changed().is_none(), "nothing to save while a line is dragged");
    button(&mut test, line + vec2(0.0, 60.0), false);
    test.step();
    assert!(test.state_mut().panels.changed().is_some());
}

#[test]
fn a_drag_is_over_when_another_module_comes() {
    let mut test = screen(SCREEN, Module::new());
    let from = tab(&test, "Layers").unwrap().center();
    let before = test.state().panels.layout().edges.clone();
    drag(&mut test, from, pos2(600.0, 300.0), "layers");
    test.state_mut().away = true;
    test.run_steps(2);
    button(&mut test, pos2(600.0, 300.0), false);
    test.state_mut().away = false;
    test.run_steps(2);
    assert!(test.state().panels.layout().floating.is_empty());
    assert_eq!(test.state().panels.layout().edges, before);
}
