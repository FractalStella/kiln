//! The wheel, a touchpad, a pinch, the middle button and Space do the same in every work area.
mod module;

use egui::{Color32, Event, Key, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use kiln_work::time::{Graph, Line, Setup};
use kiln_work::{Canvas, NodeCanvas, Timeline};
use module::common::Screen;
use module::graph::Nodes;
use module::*;

const AT: Pos2 = pos2(600.0, 300.0);

/// Draws a frame with these events: how large the content is, and where one point of it stands on screen.
type Area = Box<dyn FnMut(Vec<Event>) -> (f32, Pos2)>;

/// Each work area, by itself in a window.
fn areas() -> Vec<(&'static str, Area)> {
    let screen = || Screen::sized(vec2(1000.0, 700.0));
    let (mut paper, mut canvas) = (screen(), Canvas::new());
    let flat: Area = Box::new(move |events| {
        let view = paper.draw(events, |ui| canvas.show(ui, "Drawing", Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))).view);
        (view.zoom, view.to_screen(pos2(200.0, 100.0)))
    });
    let (mut desk, mut cards, mut graph) = (screen(), NodeCanvas::new(), Nodes::default());
    let nodes: Area = Box::new(move |events| {
        let view = desk.draw(events, |ui| {
            cards.show(ui, "Nodes", &mut graph);
            cards.canvas.view_in(ui.min_rect())
        });
        (view.zoom, view.to_screen(pos2(200.0, 100.0)))
    });
    let time = |with_graph: bool| -> Area {
        let (mut screen, mut timeline, mut graph) = (screen(), Timeline::new(), Graph::<usize>::new());
        // In the middle of a long clip, so there is room to go either way.
        Box::new(move |events| {
            screen.draw(events, |ui| {
                let foot = if with_graph { f32::INFINITY } else { 0.0 };
                let setup = Setup { length: 20.0, fps: 30.0, time: 0.0, pinned: 0, foot, locked: None };
                let out = timeline.show::<usize>(ui, "Timeline", &setup, &[], &[]);
                if with_graph {
                    let line = Line { name: "Turn".into(), colour: Color32::WHITE, value: Box::new(Some), keys: vec![] };
                    graph.show(ui, "Values", &mut timeline, &out, 0.0, &[line]);
                }
                if timeline.view.zoom() == 1.0 {
                    timeline.view.zoom_to(4.0);
                }
                (out.axis.scale, pos2(out.axis.x(10.0), 0.0))
            })
        })
    };
    let mut all = vec![("canvas", flat), ("nodes", nodes), ("timeline", time(false)), ("graph", time(true))];
    for (_, area) in &mut all {
        (0..5).for_each(|_| _ = area(vec![]));
    }
    all
}

/// How much larger the content got, and how far one of its points went, after these frames and all that egui eases in.
fn after(area: &mut Area, frames: &[Vec<Event>]) -> (f32, Vec2) {
    area(moved(AT));
    let before = area(vec![]);
    for events in frames {
        area(events.clone());
    }
    let after = (0..60).map(|_| area(vec![])).last().unwrap();
    (after.0 / before.0, after.1 - before.1)
}

/// What each area does with these frames.
fn all(frames: &[Vec<Event>]) -> Vec<(&'static str, f32, Vec2)> {
    let done = |(name, mut area): (&'static str, Area)| {
        let (zoom, went) = after(&mut area, frames);
        (name, zoom, went)
    };
    areas().into_iter().map(done).collect()
}

#[test]
fn a_wheel_zooms_everything_as_much() {
    let all = all(&[wheel(2.0)]);
    let first = all[0].1;
    assert!(first > 1.1, "{all:?}");
    assert!(all.iter().all(|(_, zoom, _)| (zoom - first).abs() < 0.01), "{all:?}");
}

#[test]
fn a_pinch_zooms_everything_as_much() {
    let all = all(&[pinch(1.5)]);
    assert!(all.iter().all(|(_, zoom, _)| (zoom - 1.5).abs() < 0.01), "{all:?}");
}

#[test]
fn two_fingers_the_middle_button_and_space_slide_everything() {
    let by = vec2(-60.0, 0.0);
    let middle = PointerButton::Middle;
    let ways = [
        vec![fingers(by)],
        vec![button(middle, AT, true), moved(AT + by), button(middle, AT + by, false)],
        vec![key(Key::Space, true), left(AT, true), moved(AT + by), left(AT + by, false), key(Key::Space, false)],
        vec![vec![], wheel_with_shift(-60.0 / 40.0)],
    ];
    for way in ways {
        let all = all(&way);
        for (name, zoom, went) in &all {
            assert!((zoom - 1.0).abs() < 1e-3, "{name} zoomed: {way:?}");
            assert!((went.x - by.x).abs() < 1.0, "{name} went {went:?}: {way:?}");
        }
    }
}
