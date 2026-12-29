//! Tests of the timeline and its scale, with a pretended mouse.
mod module;

use egui::{Color32, Event, Key as Button, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_look::sizes::{ICON, ROW, gap};
use kiln_work::Timeline;
use kiln_work::time::*;
use module::common::{Screen, harness, seen};
use module::{button, key, left, moved, wheel};

/// 2 seconds at 24 fps over 960 pixels: 20 pixels a frame.
fn axis() -> Axis {
    Axis { left: 100.0, right: 1060.0, start: 0.0, scale: 480.0, length: 2.0, fps: 24.0 }
}

#[test]
fn pixels_and_times_go_both_ways() {
    let a = axis();
    assert_eq!(a.x(1.0), 580.0);
    assert_eq!(a.at(580.0), 1.0);
    assert_eq!(a.time(5000.0), 2.0, "kept inside the clip");
    assert_eq!(a.time(0.0), 0.0);
    assert_eq!(a.frame(a.snap(0.51)), 12);
    assert_eq!(Axis { length: 0.99, ..a }.snap(0.99), 0.99, "never past a length that is not on a frame");
}

#[test]
fn the_ruler_counts_in_parts_of_a_second() {
    assert_eq!(axis().steps(), (3, 1), "24 fps, 20 pixels a frame");
    let far = Axis { scale: 30.0, ..axis() };
    assert_eq!(far.steps(), (48, 8), "two seconds apart, a dot each third of a second: 10 pixels is room enough");
    let (label, dot) = Axis { scale: 0.01, ..axis() }.steps();
    assert!(label > 0 && dot > 0 && label % dot == 0);
}

#[test]
fn the_whole_clip_fits_until_it_is_zoomed() {
    let mut view = TimeView::default();
    let a = view.axis(100.0, 1060.0, 2.0, 24.0);
    assert_eq!((a.x(0.0), a.x(2.0)), (100.0, 1060.0));
    view.zoom_at(2.0, &a, 340.0);
    let b = view.axis(100.0, 1060.0, 2.0, 24.0);
    assert!((b.at(340.0) - a.at(340.0)).abs() < 1e-4, "the time under the pointer stays");
    assert_eq!(b.scale, 2.0 * a.scale);
    view.zoom_at(1e9, &b, 340.0);
    let c = view.axis(100.0, 1060.0, 2.0, 24.0);
    assert!(c.scale / c.fps <= 60.5, "a frame never fills the screen: {}", c.scale / c.fps);
    view.fit();
    assert_eq!(view.axis(100.0, 1060.0, 2.0, 24.0), a);
}

#[test]
fn an_empty_clip_is_no_trouble() {
    let a = TimeView::default().axis(10.0, 5.0, 0.0, 0.0);
    assert!(a.scale.is_finite() && a.x(0.0).is_finite());
    assert_eq!(a.time(400.0), 0.0);
}

/// Every text on the picture.
fn words(shapes: &[egui::Shape]) -> Vec<String> {
    seen::texts(shapes).into_iter().map(|(text, _)| text).collect()
}

/// A timeline of one second at 30 fps, by itself in a window.
struct Bench {
    screen: Screen,
    timeline: Timeline,
    time: f32,
    rows: Vec<Row>,
    /// The row and the time of each key.
    keys: Vec<(usize, f32)>,
    pinned: usize,
    locked: bool,
    axis: Axis,
    lanes: Rect,
    ruler: Rect,
    marks: Vec<(usize, Pos2)>,
    eye: Option<usize>,
    menu_row: Option<usize>,
}

impl Bench {
    fn new() -> Self {
        let rows = vec![
            Row { name: "Head".into(), open: Some(true), ..Default::default() },
            Row { name: "Arm".into(), mark: true, eye: Some(true), ..Default::default() },
        ];
        Self::with(rows, vec![(0, 0.2), (1, 0.5)], 0)
    }
    fn with(rows: Vec<Row>, keys: Vec<(usize, f32)>, pinned: usize) -> Self {
        let mut bench = Bench {
            screen: Screen::sized(vec2(1000.0, 200.0)),
            timeline: Timeline::new(),
            time: 0.0,
            rows,
            keys,
            pinned,
            locked: false,
            axis: axis(),
            lanes: Rect::NOTHING,
            ruler: Rect::NOTHING,
            marks: vec![],
            eye: None,
            menu_row: None,
        };
        bench.frame(vec![]);
        bench.frame(vec![]);
        bench
    }
    fn frame(&mut self, events: Vec<Event>) -> Vec<Act<usize>> {
        let Bench { screen, timeline, time, rows, keys, pinned, locked, .. } = self;
        let out = screen.draw(events, |ui| {
            let key = |(id, (row, time)): (usize, &(usize, f32))| Key {
                row: *row,
                time: *time,
                id,
                shape: Shape::Diamond,
                on: On::No,
                note: String::new(),
            };
            let keys: Vec<Key<usize>> = keys.iter().enumerate().map(key).collect();
            let setup =
                Setup { length: 1.0, fps: 30.0, time: *time, pinned: *pinned, foot: 0.0, locked: locked.then_some("Stop the game first") };
            timeline.show(ui, "Timeline", &setup, rows, &keys)
        });
        (self.axis, self.lanes, self.ruler) = (out.axis, out.lanes, out.ruler);
        (self.marks, self.eye, self.menu_row) = (out.marks, out.eye, out.menu_row);
        out.acts
    }
    /// Presses at the first point, goes over the others and lets go at the last; everything that came back.
    fn drag(&mut self, points: &[Pos2]) -> Vec<Act<usize>> {
        let mut acts = self.frame(moved(points[0]));
        acts.extend(self.frame(left(points[0], true)));
        for p in &points[1..] {
            let now = self.frame(moved(*p));
            for act in &now {
                if let Act::Move { time, .. } = act {
                    self.timeline.moved(*time);
                }
            }
            acts.extend(now);
        }
        acts.extend(self.frame(left(points[points.len() - 1], false)));
        acts
    }
    fn lane(&self, time: f32, row: usize) -> Pos2 {
        pos2(self.axis.x(time), self.lanes.top() + (row as f32 + 0.5) * ROW)
    }
    fn on_ruler(&self, time: f32) -> Pos2 {
        pos2(self.axis.x(time), self.ruler.center().y)
    }
    /// The words on screen that begin with "Row".
    fn names(&mut self) -> Vec<String> {
        let Bench { screen, timeline, rows, pinned, .. } = self;
        let setup = Setup { length: 1.0, fps: 30.0, time: 0.0, pinned: *pinned, foot: 0.0, locked: None };
        let shapes = screen.shapes(|ui| _ = timeline.show::<usize>(ui, "Timeline", &setup, rows, &[]));
        words(&shapes).into_iter().filter(|w| w.starts_with("Row")).collect()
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
    let acts = b.drag(&[b.lane(0.5, 1), b.lane(0.6, 1), b.lane(0.71, 1)]);
    assert!(acts.contains(&Act::Grab { key: 1, add: false }), "{acts:?}");
    let far: f32 = acts.iter().map(|a| if let Act::Move { time, .. } = a { *time } else { 0.0 }).sum();
    assert!((far - 0.2).abs() < 1e-3, "{acts:?}");
    assert_eq!(acts.last(), Some(&Act::Drop));
}

#[test]
fn space_in_the_middle_of_a_drag_does_not_lose_its_end() {
    let mut b = Bench::new();
    let (from, to) = (b.lane(0.5, 1), b.lane(0.7, 1));
    b.frame(moved(from));
    b.frame(left(from, true));
    b.frame(moved(to));
    b.frame(key(Button::Space, true));
    assert_eq!(b.frame(left(to, false)).last(), Some(&Act::Drop));
}

#[test]
fn a_click_picks_a_key_and_a_box_picks_several() {
    let mut b = Bench::new();
    assert_eq!(b.drag(&[b.lane(0.2, 0)]), vec![Act::Click { key: 0, add: false }]);
    let acts = b.drag(&[b.lane(0.05, 0) - vec2(0.0, 5.0), b.lane(0.3, 0), b.lane(0.8, 1) + vec2(0.0, 5.0)]);
    assert_eq!(acts, vec![Act::Box { keys: vec![0, 1], add: false }]);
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
    let grip = pos2(b.axis.x(1.0) + gap::L - 4.0, b.ruler.center().y);
    let acts = b.drag(&[grip]);
    assert!(!acts.iter().any(|a| matches!(a, Act::Length(_) | Act::LengthDone)), "{acts:?}");
    let half = b.axis.scale * 0.5;
    let acts = b.drag(&[grip, grip - vec2(half / 2.0, 0.0), grip - vec2(half, 0.0)]);
    assert!(acts.iter().any(|a| matches!(a, Act::Length(l) if (l - 0.5).abs() < 1e-3)), "{acts:?}");
    assert_eq!(acts.last(), Some(&Act::LengthDone));
}

#[test]
fn a_locked_timeline_only_says_so() {
    let mut b = Bench::new();
    b.locked = true;
    b.frame(vec![]);
    let before = b.axis;
    let acts = b.drag(&[b.lane(0.5, 1), b.lane(0.7, 1)]);
    assert!(!acts.is_empty() && acts.iter().all(|a| *a == Act::Locked), "{acts:?}");
    b.frame(wheel(3.0));
    assert_eq!(b.axis, before);
}

#[test]
fn pinned_rows_stay_while_the_others_scroll() {
    let rows = (0..12).map(|n| Row { name: format!("Row {n}"), ..Default::default() }).collect();
    let mut b = Bench::with(rows, vec![], 1);
    let before = b.names();
    assert_eq!(before[..3], ["Row 0", "Row 1", "Row 2"]);
    // Over the names the wheel scrolls, as in any list.
    b.frame(moved(pos2(80.0, b.lane(0.0, 2).y)));
    b.frame(wheel(-20.0));
    let after = b.names();
    assert_eq!(after[0], "Row 0");
    assert_eq!(after.last().unwrap(), "Row 11");
    assert_eq!(after.len(), before.len());
    assert_eq!(b.axis.start, 0.0);
    assert_eq!(b.timeline.view.zoom(), 1.0);
}

#[test]
fn a_very_low_timeline_still_shows_a_row() {
    let rows = (0..5).map(|n| Row { name: format!("Row {n}"), ..Default::default() }).collect();
    let mut b = Bench::with(rows, vec![], 3);
    b.screen.size.y = 40.0;
    assert_eq!(b.names(), ["Row 0"]);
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
    assert!(b.marks.len() == 1 && b.marks[0].0 == 1 && b.marks[0].1.y == y, "{:?}", b.marks);
    let eye = pos2(b.lanes.left() - gap::M - ICON / 2.0, y);
    assert_eq!(b.drag(&[eye]), vec![], "the eye does not select the row");
    assert_eq!((b.eye, b.menu_row), (Some(1), None));
    let name = pos2(80.0, y);
    b.frame(moved(name));
    b.frame(button(PointerButton::Secondary, name, true));
    assert_eq!(b.frame(button(PointerButton::Secondary, name, false)), vec![]);
    assert_eq!((b.eye, b.menu_row), (None, Some(1)));
}

#[test]
fn the_wheel_zooms_around_the_pointer_and_a_double_click_on_the_ruler_fits() {
    let mut b = Bench::new();
    let at = b.lane(0.7, 1);
    b.frame(moved(at));
    b.frame(wheel(4.0));
    (0..40).for_each(|_| _ = b.frame(vec![]));
    assert!(b.timeline.view.zoom() > 1.2);
    assert!((b.axis.at(at.x) - 0.7).abs() < 1e-3);
    let ruler = b.on_ruler(0.7);
    b.drag(&[ruler]);
    b.drag(&[ruler]);
    b.frame(vec![]);
    assert_eq!(b.timeline.view.zoom(), 1.0);
}

#[test]
fn the_bar_at_the_bottom_scrolls_a_zoomed_timeline() {
    let mut b = Bench::new();
    b.timeline.view.zoom_to(4.0);
    b.frame(vec![]);
    let before = b.axis.start;
    let bar = pos2(b.lanes.center().x, 195.0);
    b.drag(&[bar, bar + vec2(40.0, 0.0), bar + vec2(2000.0, 0.0)]);
    b.frame(vec![]);
    assert!(b.axis.start > before);
    assert!((b.axis.at(b.axis.right) - 1.0).abs() < 1e-3, "to the end, and not past it");
}

/// A graph under a timeline with one line: a straight one from 0 to 10, with two selected keys.
struct Plot {
    screen: Screen,
    timeline: Timeline,
    graph: Graph<usize>,
    locked: bool,
    foot: Rect,
    axis: Axis,
    /// The values of the two keys.
    values: [f32; 2],
    lines: usize,
}

impl Plot {
    fn new() -> Self {
        let screen = Screen::sized(vec2(1000.0, 400.0));
        let mut plot = Plot {
            screen,
            timeline: Timeline::new(),
            graph: Graph::new(),
            locked: false,
            foot: Rect::NOTHING,
            axis: axis(),
            values: [0.0, 10.0],
            lines: 1,
        };
        plot.frame(vec![]);
        plot.frame(vec![]);
        plot
    }
    fn output(&mut self, events: Vec<Event>) -> (Vec<Act<usize>>, Vec<egui::Shape>) {
        let Plot { screen, timeline, graph, locked, values, lines, .. } = self;
        let ((acts, foot, axis), full) = screen.output(events, |ui| {
            let setup = Setup {
                length: 1.0,
                fps: 30.0,
                time: 0.0,
                pinned: 0,
                foot: f32::INFINITY,
                locked: locked.then_some("Stop the game first"),
            };
            let out = timeline.show::<usize>(ui, "Timeline", &setup, &[], &[]);
            let values = *values;
            let line = |n: usize| Line {
                name: format!("Turn {n}"),
                colour: Color32::from_rgb(200, 90 + n as u8, 40),
                value: Box::new(move |t: f32| Some(values[0] + (values[1] - values[0]) * ((t - 0.2) / 0.6).clamp(0.0, 1.0))),
                keys: vec![
                    Dot { id: 0, time: 0.2, value: values[0], selected: true, before: None, after: Some([0.2, 0.0]) },
                    Dot { id: 1, time: 0.8, value: values[1], selected: true, before: Some([-0.2, 0.0]), after: None },
                ],
            };
            let lines: Vec<_> = (0..*lines).map(line).collect();
            let (_, acts) = graph.show(ui, "Values", timeline, &out, 0.0, &lines);
            (acts, out.foot, out.axis)
        });
        (self.foot, self.axis) = (foot, axis);
        (acts, seen::flat(&full))
    }
    fn frame(&mut self, events: Vec<Event>) -> Vec<Act<usize>> {
        self.output(events).0
    }
    fn eased(&mut self, events: Vec<Event>) {
        self.frame(events);
        (0..40).for_each(|_| _ = self.frame(vec![]));
    }
    /// Where a key is, by its picture.
    fn place(&mut self, time: f32) -> Pos2 {
        let x = self.axis.x(time);
        let shapes = self.output(vec![]).1;
        let dot = |s: &egui::Shape| if let egui::Shape::Circle(c) = s { Some(c.center) } else { None };
        shapes.iter().filter_map(dot).find(|c| (c.x - x).abs() < 0.5).unwrap_or_else(|| panic!("no dot at {time}"))
    }
    fn drag(&mut self, from: Pos2, by: Vec2, modifiers: Modifiers) -> Vec<Act<usize>> {
        self.screen.ctx.input_mut(|i| i.modifiers = modifiers);
        let mut acts = self.frame(moved(from));
        let held = |to: Pos2, pressed: bool| {
            vec![Event::ModifiersChanged(modifiers), Event::PointerButton { pos: to, button: PointerButton::Primary, pressed, modifiers }]
        };
        acts.extend(self.frame(held(from, true)));
        for share in [0.5, 1.0] {
            let now = self.frame(moved(from + by * share));
            for act in &now {
                if let Act::Move { time, .. } = act {
                    self.graph.moved(*time);
                }
            }
            acts.extend(now);
        }
        acts.extend(self.frame(held(from + by, false)));
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        acts
    }
}

fn went(acts: &[Act<usize>]) -> (f32, f32) {
    acts.iter().fold((0.0, 0.0), |all, a| if let Act::Move { time, value } = a { (all.0 + time, all.1 + value) } else { all })
}

#[test]
fn a_key_in_the_graph_moves_in_time_and_value() {
    let mut plot = Plot::new();
    let (low, high) = (plot.place(0.2), plot.place(0.8));
    assert!(low.y > high.y, "larger values are higher");
    assert!(plot.foot.contains(low) && plot.foot.contains(high));
    // As far up as the lower key is from the higher one: ten.
    let by = vec2(plot.axis.scale * 0.1, high.y - low.y);
    let acts = plot.drag(low, by, Modifiers::NONE);
    assert_eq!(acts[0], Act::Grab { key: 0, add: false });
    let (time, value) = went(&acts);
    assert!((time - 0.1).abs() < 1e-3 && (value - 10.0).abs() < 0.05, "{time} {value}");
    assert_eq!(acts.last(), Some(&Act::Drop));
    let (time, value) = went(&plot.drag(low, by, Modifiers::SHIFT));
    assert!((time - 0.1).abs() < 1e-3 && value == 0.0, "Shift: only the time");
    let (time, value) = went(&plot.drag(low, by, Modifiers::COMMAND | Modifiers::CTRL));
    assert!(time == 0.0 && (value - 10.0).abs() < 0.05, "Ctrl: only the value");
}

#[test]
fn a_handle_stays_between_its_keys() {
    let mut plot = Plot::new();
    let (key, handle) = (plot.place(0.2), plot.place(0.4));
    assert_eq!(key.y, handle.y);
    let acts = plot.drag(handle, vec2(900.0, 0.0), Modifiers::NONE);
    let Some(Act::Handle { key: 0, after: true, to, alone: false }) = acts.iter().rev().find(|a| **a != Act::Drop) else {
        panic!("{acts:?}")
    };
    assert!((to[0] - 0.6).abs() < 1e-3, "as far as the next key: {to:?}");
    let acts = plot.drag(handle, vec2(-900.0, 0.0), Modifiers::ALT);
    assert!(acts.iter().any(|a| matches!(a, Act::Handle { to, alone: true, .. } if to[0] == 0.0)), "{acts:?}");
}

#[test]
fn handles_in_line_keep_their_length_in_time() {
    assert_eq!(in_line([0.5, 2.0], [-0.25, 7.0]), [-0.25, -1.0]);
    assert_eq!(in_line([0.0, 2.0], [-0.25, 7.0]), [-0.25, 7.0], "straight up there is no line to be in");
}

#[test]
fn the_graph_zooms_time_and_over_its_numbers_the_values() {
    let mut plot = Plot::new();
    let (low, high) = (plot.place(0.2), plot.place(0.8));
    plot.frame(moved(pos2(plot.axis.x(0.5), low.y)));
    plot.eased(wheel(2.0));
    let zoom = plot.timeline.view.zoom();
    assert!(zoom > 1.1, "{zoom}");
    assert_eq!(plot.place(0.2).y, low.y, "the values stayed");
    plot.timeline.view.fit();
    plot.frame(vec![]);
    let numbers = pos2(plot.axis.left - gap::L - 5.0, low.y);
    plot.frame(moved(numbers));
    plot.eased(wheel(2.0));
    assert_eq!(plot.timeline.view.zoom(), 1.0);
    assert!((plot.place(0.2).y - low.y).abs() < 0.1, "what is under the pointer stays");
    let tall = low.y - plot.place(0.8).y;
    assert!(tall > (low.y - high.y) * 1.1);
    // The same hand turns the time as much as the timeline does.
    plot.graph.fit();
    plot.frame(vec![]);
    assert!((plot.place(0.8).y - high.y).abs() < 0.1);
}

#[test]
fn the_values_do_not_fit_themselves_under_a_dragged_key() {
    let mut plot = Plot::new();
    let (low, high) = (plot.place(0.2), plot.place(0.8));
    plot.frame(moved(high));
    plot.frame(left(high, true));
    plot.frame(moved(high - vec2(0.0, 20.0)));
    plot.values[1] = 30.0;
    plot.frame(vec![]);
    assert_eq!(plot.place(0.2).y, low.y);
    plot.frame(left(high, false));
    plot.frame(vec![]);
    let high = plot.place(0.8);
    assert!(plot.foot.contains(high));
}

#[test]
fn a_name_hides_its_line() {
    let mut plot = Plot::new();
    plot.lines = 2;
    let lines = |plot: &mut Plot| {
        let shapes = plot.output(vec![]).1;
        shapes.iter().filter(|s| matches!(s, egui::Shape::Path(p) if p.points.len() > 100)).count()
    };
    plot.frame(vec![]);
    assert_eq!(lines(&mut plot), 2);
    let name = plot.foot.min + vec2(60.0, 1.5 * ROW);
    for left_over in [1, 2] {
        assert_eq!(plot.drag(name, Vec2::ZERO, Modifiers::NONE), vec![]);
        assert_eq!(lines(&mut plot), left_over);
    }
}

#[test]
fn a_locked_graph_says_why() {
    let mut plot = Plot::new();
    plot.locked = true;
    let words = words(&plot.output(vec![]).1);
    assert_eq!(words.iter().filter(|w| *w == "Stop the game first").count(), 1, "{words:?}");
    let at = plot.place(0.2);
    let acts = plot.drag(at, vec2(50.0, 0.0), Modifiers::NONE);
    assert!(!acts.is_empty() && acts.iter().all(|a| *a == Act::Locked), "{acts:?}");
}

/// The bar above a timeline.
struct Play {
    time: f32,
    playing: bool,
    length: f32,
    fps: f32,
    looped: bool,
    keyed: bool,
    view: TimeView,
    last: Moved,
}

fn play_bar(ui: &mut egui::Ui, s: &mut Play) {
    s.view.axis(0.0, 960.0, s.length, s.fps);
    ui.horizontal(|ui| {
        let names = PlayKeys { play: "Space", ..Default::default() };
        let mut moved = play_buttons(ui, &mut s.time, s.playing, (s.length, s.fps), Some(&[0.0, 0.5, 1.0]), &names);
        s.playing ^= moved.play;
        let clip = Clip { length: &mut s.length, fps: &mut s.fps, looped: &mut s.looped };
        moved = moved.and(clip_fields(ui, &mut s.time, clip, None, false));
        if key_button(ui, s.keyed, "Set a key").clicked() {
            s.keyed = !s.keyed;
        }
        zoom_slider(ui, &mut s.view);
        s.last = if moved == Moved::default() { s.last } else { moved };
    });
}

#[test]
fn the_play_buttons_go_through_the_clip() {
    let state = Play {
        time: 0.5,
        playing: false,
        length: 1.0,
        fps: 10.0,
        looped: false,
        keyed: false,
        view: TimeView::default(),
        last: Moved::default(),
    };
    let mut bar = harness(vec2(1000.0, 60.0), state, play_bar);
    let mut click = |name: &str| {
        bar.get_by_label(name).click();
        bar.run_steps(3);
        bar.state().time
    };
    assert_eq!(click("Go to the key before"), 0.0);
    assert_eq!(click("Go to the key before"), 0.0, "there is none");
    assert_eq!(click("One frame back"), 0.0, "never before the start");
    assert!((click("One frame on") - 0.1).abs() < 1e-5);
    assert_eq!(click("Go to the key after"), 0.5);
    assert_eq!(click("Go to the end"), 1.0);
    assert_eq!(click("One frame on"), 1.0, "never past the end");
    assert_eq!(click("Go to the start"), 0.0);
    click("Play");
    click("Loop");
    click("Set a key");
    let state = bar.state();
    assert!(state.playing && state.looped && state.keyed);
    assert!(state.last.clip && state.last.done);
    bar.get_by_label("Pause");
}

#[test]
fn pinned_rows_leave_room_for_the_others() {
    let rows = (0..8).map(|n| Row { name: format!("Row {n}"), ..Default::default() }).collect();
    // More pinned than there are rows, and more than fit.
    let mut b = Bench::with(rows, vec![], 20);
    b.screen.size.y = 40.0 + 3.0 * ROW;
    b.names();
    let before = b.names();
    b.frame(moved(pos2(80.0, b.lane(0.0, 0).y)));
    b.frame(wheel(-30.0));
    let after = b.names();
    assert_eq!((after[0].as_str(), after.last().unwrap().as_str()), ("Row 0", "Row 7"), "{before:?} {after:?}");
}

#[test]
fn a_box_with_shift_adds_even_when_shift_is_let_go_first() {
    let mut b = Bench::new();
    let held = |modifiers| vec![Event::ModifiersChanged(modifiers)];
    let (from, to) = (b.lane(0.05, 0) - vec2(0.0, 5.0), b.lane(0.8, 1) + vec2(0.0, 5.0));
    b.frame(moved(from));
    b.screen.ctx.input_mut(|i| i.modifiers = Modifiers::SHIFT);
    b.frame([held(Modifiers::SHIFT), left(from, true)].concat());
    b.frame([held(Modifiers::SHIFT), moved(to)].concat());
    b.frame(held(Modifiers::NONE));
    assert_eq!(b.frame(left(to, false)), vec![Act::Box { keys: vec![0, 1], add: true }]);
}
