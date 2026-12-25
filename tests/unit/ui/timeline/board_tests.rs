use super::*;
use crate::theme;
use eframe::egui::{Event, Modifiers, PointerButton, RawInput};

const SIZE: egui::Vec2 = vec2(1000.0, 200.0);

/// A timeline on its own in a window without a screen, one second at 30 fps with two rows and a key in each.
struct Bench {
    ctx: egui::Context,
    timeline: Timeline,
    time: f32,
    length: f32,
    keys: [f32; 2],
    locked: bool,
    axis: Option<Axis>,
    lanes: Rect,
    ruler: Rect,
    /// What the last frame gave back beside its acts: marks, a clicked eye, a right-clicked name.
    beside: (Vec<(usize, Pos2)>, Option<usize>, Option<usize>),
}

impl Bench {
    fn new() -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let timeline = Timeline::new("test_timeline");
        let (axis, lanes, ruler) = (None, Rect::NOTHING, Rect::NOTHING);
        let mut b = Bench {
            ctx,
            timeline,
            time: 0.0,
            length: 1.0,
            keys: [0.2, 0.5],
            locked: false,
            axis,
            lanes,
            ruler,
            beside: Default::default(),
        };
        b.frame(vec![]);
        b.frame(vec![]);
        b
    }
    fn frame(&mut self, events: Vec<Event>) -> Vec<Act<usize>> {
        let mut acts = vec![];
        let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), SIZE)), events, ..Default::default() };
        let _ = theme::run_headless(&self.ctx.clone(), input, |ui| {
            let rows = [
                Row { name: "Head".into(), open: Some(true), ..Default::default() },
                Row { name: "Arm".into(), mark: true, eye: Some(true), ..Default::default() },
            ];
            let keys: Vec<Key<usize>> =
                (0..2).map(|i| Key { row: i, time: self.keys[i], id: i, shape: Shape::Diamond, on: On::No, note: String::new() }).collect();
            let setup =
                Setup { length: self.length, fps: 30.0, time: self.time, pinned: 0, foot: 0.0, locked: self.locked.then_some("Locked") };
            let out = self.timeline.show(ui, &setup, &rows, &keys);
            self.axis = Some(out.axis);
            self.lanes = out.lanes;
            self.ruler = out.ruler;
            self.beside = (out.marks, out.eye, out.menu_row);
            acts.extend(out.acts);
        });
        acts
    }
    /// Presses at the first point, goes over the others and lets go at the last; everything that came back.
    fn drag(&mut self, points: &[Pos2]) -> Vec<Act<usize>> {
        let button =
            |pos: Pos2, pressed: bool| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let mut acts = self.frame(vec![Event::PointerMoved(points[0])]);
        acts.extend(self.frame(vec![button(points[0], true)]));
        for p in &points[1..] {
            let now = self.frame(vec![Event::PointerMoved(*p)]);
            for act in &now {
                if let Act::Move(by) = act {
                    self.timeline.moved(*by);
                }
            }
            acts.extend(now);
        }
        acts.extend(self.frame(vec![button(points[points.len() - 1], false)]));
        acts
    }
    fn lane(&self, time: f32, row: usize) -> Pos2 {
        pos2(self.axis.unwrap().x(time), self.lanes.top() + (row as f32 + 0.5) * size::ROW)
    }
    fn on_ruler(&self, time: f32) -> Pos2 {
        pos2(self.axis.unwrap().x(time), self.ruler.center().y)
    }
}

#[test]
fn the_ruler_moves_the_playhead_at_once() {
    let mut b = Bench::new();
    let acts = b.drag(&[b.on_ruler(0.5)]);
    assert!(acts.contains(&Act::Time(0.5)), "{acts:?}");
    assert!(acts.iter().all(|a| matches!(a, Act::Time(_))), "{acts:?}");
}

#[test]
fn a_key_is_dragged_by_whole_frames() {
    let mut b = Bench::new();
    let acts = b.drag(&[b.lane(0.5, 1), b.lane(0.6, 1), b.lane(0.7, 1)]);
    assert!(acts.contains(&Act::Grab { key: 1, add: false }), "{acts:?}");
    let far: f32 = acts.iter().map(|a| if let Act::Move(by) = a { *by } else { 0.0 }).sum();
    assert!((far - 0.2).abs() < 1e-3, "{acts:?}");
    assert_eq!(acts.last(), Some(&Act::Drop));
}

#[test]
fn a_click_picks_a_key_and_a_box_picks_several() {
    let mut b = Bench::new();
    assert_eq!(b.drag(&[b.lane(0.2, 0)]), vec![Act::Click { key: 0, add: false }]);
    // The lanes start below the first row's key, so the box begins left of both.
    let acts = b.drag(&[b.lane(0.05, 0), b.lane(0.3, 0), b.lane(0.8, 1)]);
    assert_eq!(acts.last(), Some(&Act::Box { keys: vec![0, 1], add: false }), "{acts:?}");
}

#[test]
fn a_click_beside_the_keys_clears_and_moves_the_playhead() {
    let mut b = Bench::new();
    assert_eq!(b.drag(&[b.lane(0.8, 0)]), vec![Act::Empty { add: false }, Act::Time(0.8)]);
}

#[test]
fn names_select_and_arrows_fold() {
    let mut b = Bench::new();
    let y = b.lane(0.0, 0).y;
    assert_eq!(b.drag(&[pos2(12.0, y)]), vec![Act::Fold(0)]);
    assert_eq!(b.drag(&[pos2(80.0, y)]), vec![Act::Row { row: 0, add: false }]);
}

#[test]
fn the_end_drags_the_length_and_a_click_on_it_does_not() {
    let mut b = Bench::new();
    let grip = pos2(b.axis.unwrap().x(1.0) + END_PAD - 4.0, b.ruler.center().y);
    let acts = b.drag(&[grip]);
    assert!(!acts.iter().any(|a| matches!(a, Act::Length(_) | Act::LengthDone)), "{acts:?}");
    let half = b.axis.unwrap().scale * 0.5;
    let acts = b.drag(&[grip, grip - vec2(half / 2.0, 0.0), grip - vec2(half, 0.0)]);
    assert!(acts.iter().any(|a| matches!(a, Act::Length(l) if (l - 0.5).abs() < 1e-3)), "{acts:?}");
    assert_eq!(acts.last(), Some(&Act::LengthDone));
}

#[test]
fn a_locked_timeline_only_says_so() {
    let mut b = Bench::new();
    b.locked = true;
    b.frame(vec![]);
    let acts = b.drag(&[b.lane(0.5, 1), b.lane(0.7, 1)]);
    assert!(!acts.is_empty() && acts.iter().all(|a| *a == Act::Locked), "{acts:?}");
}

#[test]
fn pinned_rows_stay_while_the_others_scroll() {
    let rows: Vec<_> = visible(10, 1, 3, 4).collect();
    assert_eq!(rows, vec![(0, 0), (4, 1), (5, 2), (6, 3)]);
    assert_eq!(visible(2, 1, 0, 8).collect::<Vec<_>>(), vec![(0, 0), (1, 1)]);
    assert_eq!(visible(5, 3, 0, 1).count(), 1, "a very low timeline still shows a row");
}

#[test]
fn a_free_timeline_does_not_hold_the_playhead_to_frames() {
    let mut b = Bench::new();
    b.timeline.free = true;
    let acts = b.drag(&[b.on_ruler(0.51)]);
    assert!(matches!(acts[0], Act::Time(t) if (t - 0.51).abs() < 1e-4), "{acts:?}");
}

#[test]
fn a_row_has_an_eye_a_mark_and_a_menu() {
    let mut b = Bench::new();
    let y = b.lane(0.0, 1).y;
    let marks = &b.beside.0;
    assert!(marks.len() == 1 && marks[0].0 == 1 && marks[0].1.y == y, "{marks:?}");
    let eye = pos2(b.lanes.left() - size::GAP_M - size::ICON / 2.0, y);
    assert_eq!(b.drag(&[eye]), vec![], "the eye does not select the row");
    assert_eq!((b.beside.1, b.beside.2), (Some(1), None));
    let name = pos2(80.0, y);
    let button = |pressed| Event::PointerButton { pos: name, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
    b.frame(vec![Event::PointerMoved(name)]);
    b.frame(vec![button(true)]);
    assert_eq!(b.frame(vec![button(false)]), vec![]);
    assert_eq!((b.beside.1, b.beside.2), (None, Some(1)));
}
