use super::*;
use crate::theme::bars::PROBES;
use eframe::egui::{Pos2, Rect};

/// Draws a row in a view `width` wide until it has settled. Returns how high it is, texts on other texts, and whether
/// its two ends are apart (None while it does not fit at any fold).
fn draw(engine: &mut Engine, width: f32, row: impl Fn(&mut Engine, &mut egui::Ui)) -> (f32, Vec<String>, Option<bool>) {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut last = (0.0, vec![], None);
    for _ in 0..FOLDS + 2 {
        PROBES.with_borrow_mut(Vec::clear);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 400.0))), ..Default::default() };
        let mut height = 0.0;
        let out = theme::run_headless(&ctx, input, |ui| {
            let top = ui.available_rect_before_wrap().top();
            row(engine, ui);
            height = ui.available_rect_before_wrap().top() - top;
        });
        let apart = PROBES.with_borrow(|l| l.last().map(|p| p.items[0].1.right() <= p.items[1].1.left()));
        last = (height, theme::text_overlaps(&out), apart);
    }
    last
}

fn engine(class: &str, is3d: bool) -> Engine {
    let mut engine = make();
    let tree = json!({"n": "Main", "c": "Node", "k": [{"n": "Thing", "c": class, "p": "Thing", "k": []}]});
    engine.scene = Some(Scene { path: "res://main.tscn".into(), tree, dirty: false, can_undo: false, can_redo: false, is3d });
    engine.sel = "Thing".into();
    engine
}

#[test]
fn the_row_is_one_line_at_every_width_and_nothing_overlaps() {
    // 600 is what the view gets of a 1024 window beside the panels.
    for width in [600.0, 760.0, 1000.0, 1400.0, 2200.0] {
        for (class, is3d) in [("Control", false), ("Sprite2D", false), ("MeshInstance3D", true), ("Camera3D", true)] {
            let mut engine = engine(class, is3d);
            assert!(!engine.pick_list().is_empty(), "{class}");
            let (height, bad, apart) = draw(&mut engine, width, |e, ui| e.tool_row(ui, false, &mut Vec::new()));
            assert!(bad.is_empty(), "{class} at {width}: {bad:?}");
            assert_eq!(apart, Some(true), "{class} at {width}: the two ends touch or the row does not fit");
            assert!(height <= theme::size::BAR + 2.0 * theme::size::GAP_L, "{class} at {width}: {height} is more than one line");
        }
    }
}

#[test]
fn the_row_above_the_game_is_as_high_as_the_row_above_the_scene() {
    for (playing, is3d, width) in [(false, false, 1000.0), (true, false, 1000.0), (true, true, 600.0), (true, true, 1400.0)] {
        let mut engine = engine("Sprite2D", is3d);
        engine.playing = playing;
        let scene = draw(&mut engine, width, |e, ui| e.tool_row(ui, false, &mut Vec::new()));
        let game = draw(&mut engine, width, |e, ui| e.tool_row(ui, true, &mut Vec::new()));
        assert_eq!(scene.0, game.0);
        assert_eq!((game.1.len(), game.2), (0, Some(true)));
    }
}

/// Where the parts of the row lie, once it has settled.
fn places(engine: &mut Engine, width: f32) -> Vec<(String, Rect)> {
    draw(engine, width, |e, ui| e.tool_row(ui, false, &mut Vec::new()));
    // The bar of the selection draws inside this one, so the row's own probe is the last.
    PROBES.with_borrow(|l| l.last().unwrap().items.iter().map(|item| (item.0.to_string(), item.1)).collect())
}

#[test]
fn nothing_moves_when_the_selection_changes() {
    for width in [600.0, 1000.0, 1400.0, 2200.0] {
        let mut nothing = engine("MeshInstance3D", true);
        nothing.sel.clear();
        let still = places(&mut nothing, width);
        for class in ["MeshInstance3D", "Camera3D", "Path3D", "GridMap", "Node3D"] {
            assert_eq!(places(&mut engine(class, true), width), still, "{class} at {width}");
        }
    }
}
