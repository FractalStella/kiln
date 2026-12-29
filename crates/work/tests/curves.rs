//! Tests of the curve and gradient editors, with a pretended mouse.
mod module;

use egui::{Color32, Event, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_base::gradient::{Stop, evenly};
use kiln_work::curve::{self, CurveView};
use kiln_work::gradient::{self, Editor, ready_made};
use module::common::{Screen, harness, seen};
use module::{button, left, moved};

/// A curve from 0 to 100 both ways, 200 wide and high.
struct Bench {
    screen: Screen,
    points: Vec<[f32; 2]>,
    keep_ends: bool,
    rect: Rect,
}

impl Bench {
    fn new(points: &[[f32; 2]]) -> Self {
        let mut bench = Bench { screen: Screen::new(), points: points.to_vec(), keep_ends: false, rect: Rect::NOTHING };
        bench.frame(vec![]);
        bench
    }
    fn frame(&mut self, events: Vec<Event>) -> Option<curve::Edit> {
        let Bench { screen, points, keep_ends, .. } = self;
        let (resp, edit) = screen.draw(events, |ui| {
            let view = CurveView::new("Pressure", 0.0..=100.0, 0.0..=100.0, points, 200.0).width(200.0).points(points);
            if *keep_ends { view.keep_ends() } else { view }.show(ui)
        });
        self.rect = resp.rect.shrink(4.0);
        if let Some(edit) = edit {
            edit.apply(&mut self.points);
        }
        edit
    }
    fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.rect.left() + x / 100.0 * self.rect.width(), self.rect.bottom() - y / 100.0 * self.rect.height())
    }
    fn press(&mut self, which: PointerButton, at: Pos2) -> Option<curve::Edit> {
        let frames = [moved(at), button(which, at, true), button(which, at, false)];
        frames.map(|events| self.frame(events)).into_iter().flatten().next()
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        for events in [moved(from), left(from, true), moved(from + (to - from) / 2.0), moved(to), left(to, false)] {
            self.frame(events);
        }
    }
    fn close(&self, wanted: &[[f32; 2]]) {
        let near = |a: &[f32; 2], b: &[f32; 2]| (a[0] - b[0]).abs() < 0.5 && (a[1] - b[1]).abs() < 0.5;
        assert!(self.points.len() == wanted.len() && self.points.iter().zip(wanted).all(|(a, b)| near(a, b)), "{:?}", self.points);
    }
}

#[test]
fn a_click_adds_a_point_and_a_right_click_takes_it_away() {
    let mut b = Bench::new(&[[0.0, 0.0], [100.0, 100.0]]);
    b.press(PointerButton::Primary, b.at(40.0, 80.0));
    b.close(&[[0.0, 0.0], [40.0, 80.0], [100.0, 100.0]]);
    assert_eq!(b.press(PointerButton::Primary, b.at(40.0, 80.0)), None, "a click on a point leaves it");
    assert_eq!(b.press(PointerButton::Secondary, b.at(41.0, 79.0)), Some(curve::Edit::Delete(1)));
    assert_eq!(b.press(PointerButton::Secondary, b.at(50.0, 50.0)), None);
    b.press(PointerButton::Secondary, b.at(100.0, 100.0));
    b.press(PointerButton::Secondary, b.at(0.0, 0.0));
    b.close(&[[0.0, 0.0]]);
}

#[test]
fn kept_ends_stay() {
    let mut b = Bench::new(&[[0.0, 0.0], [50.0, 50.0], [100.0, 100.0]]);
    b.keep_ends = true;
    for at in [0.0, 100.0, 50.0] {
        b.press(PointerButton::Secondary, b.at(at, at));
    }
    b.close(&[[0.0, 0.0], [100.0, 100.0]]);
}

#[test]
fn a_point_lands_where_it_is_let_go_and_stays_between_its_neighbours() {
    let mut b = Bench::new(&[[0.0, 0.0], [50.0, 50.0], [100.0, 100.0]]);
    b.drag(b.at(50.0, 50.0), b.at(70.0, 20.0));
    b.close(&[[0.0, 0.0], [70.0, 20.0], [100.0, 100.0]]);
    b.drag(b.at(70.0, 20.0), b.at(300.0, -40.0));
    b.close(&[[0.0, 0.0], [99.6, 0.0], [100.0, 100.0]]);
}

#[test]
fn a_drag_beside_the_points_adds_one_and_moves_it() {
    let mut b = Bench::new(&[[0.0, 0.0], [100.0, 100.0]]);
    b.drag(b.at(20.0, 80.0), b.at(60.0, 30.0));
    b.close(&[[0.0, 0.0], [60.0, 30.0], [100.0, 100.0]]);
}

#[test]
fn edits_that_come_too_late_do_nothing() {
    let mut points = vec![[0.0, 0.0]];
    curve::Edit::Delete(4).apply(&mut points);
    curve::Edit::Move(4, [1.0, 1.0]).apply(&mut points);
    assert_eq!(points, [[0.0, 0.0]]);
    let mut stops = evenly(&[[0; 3], [200; 3]]);
    gradient::Edit::Delete(5).apply(&mut stops);
    gradient::Edit::Colour(5, [1; 4]).apply(&mut stops);
    assert_eq!(stops, evenly(&[[0; 3], [200; 3]]));
}

#[test]
fn a_picture_of_a_curve_shows_all_it_is_given_and_does_nothing() {
    let mut screen = Screen::new();
    let blue = Color32::from_rgb(20, 40, 250);
    let shapes = screen.shapes(|ui| {
        let view = CurveView::new("Pressure", 0.0..=1.0, 0.0..=1.0, &[[0.0, 0.0], [1.0, 5.0]], 80.0).square().colour(blue);
        let (resp, edit) = view.diagonal().histogram(&[1, 0, 4]).marker(Some([0.5, 0.5])).show(ui);
        assert!(edit.is_none() && !resp.sense.senses_click());
    });
    let box_: Vec<Rect> = seen::fills(&shapes, kiln_look::colours::BAR);
    assert!(box_.iter().any(|r| r.width() == 80.0 && r.height() == 80.0), "{box_:?}");
    assert!(shapes.iter().any(|s| matches!(s, egui::Shape::Circle(c) if c.fill == kiln_look::colours::TEXT)));
}

/// A gradient editor 400 wide.
struct Colours {
    screen: Screen,
    stops: Vec<Stop>,
    ordered: bool,
    strip: Rect,
}

impl Colours {
    fn new(ordered: bool) -> Self {
        let screen = Screen::new();
        let mut c = Colours { screen, stops: evenly(&[[0; 3], [100; 3], [200; 3]]), ordered, strip: Rect::NOTHING };
        c.frame(vec![]);
        c
    }
    fn frame(&mut self, events: Vec<Event>) -> Option<gradient::Edit> {
        let Colours { screen, stops, ordered, .. } = self;
        let (edit, top) = screen.draw(events, |ui| {
            ui.set_width(400.0);
            let top = ui.cursor().min;
            (Editor { name: "Gradient", stops, colours: None, least: 2, ordered: *ordered }.show(ui), top)
        });
        self.strip = Rect::from_min_size(top + vec2(5.0, 0.0), vec2(390.0, 28.0));
        if let Some(edit) = edit {
            edit.apply(&mut self.stops);
        }
        edit
    }
    fn handle(&self, at: f32) -> Pos2 {
        pos2(self.strip.left() + at * self.strip.width(), self.strip.bottom() + 6.0)
    }
    fn places(&self) -> Vec<f32> {
        self.stops.iter().map(|s| (s.at * 100.0).round() / 100.0).collect()
    }
}

#[test]
fn a_click_on_the_strip_adds_a_stop_in_the_colour_that_is_there() {
    let mut c = Colours::new(false);
    let at = pos2(c.handle(0.25).x, c.strip.center().y);
    for events in [moved(at), left(at, true), left(at, false)] {
        c.frame(events);
    }
    assert_eq!(c.places(), [0.0, 0.5, 1.0, 0.25]);
    assert_eq!(c.stops[3].colour, [50, 50, 50, 255]);
}

#[test]
fn a_handle_is_dragged_and_a_right_click_takes_it_away() {
    for (ordered, places) in [(false, [0.0, 1.0, 1.0]), (true, [0.0, 1.0, 1.0])] {
        let mut c = Colours::new(ordered);
        let (from, to) = (c.handle(0.5), c.handle(1.4));
        for events in [moved(from), left(from, true), moved(to), left(to, false)] {
            c.frame(events);
        }
        assert_eq!(c.places(), places);
    }
    let mut c = Colours::new(true);
    c.stops[2].at = 0.75;
    let (from, to) = (c.handle(0.5), c.handle(1.0));
    for events in [moved(from), left(from, true), moved(to), left(to, false)] {
        c.frame(events);
    }
    assert_eq!(c.places(), [0.0, 0.75, 0.75], "in order: not past the next one");
    for _ in 0..2 {
        let at = c.handle(0.0);
        for events in [moved(at), button(PointerButton::Secondary, at, true), button(PointerButton::Secondary, at, false)] {
            c.frame(events);
        }
    }
    assert_eq!(c.stops.len(), 2, "never fewer than the least");
}

#[test]
fn the_buttons_under_it_delete_and_flip() {
    let stops = evenly(&[[0; 3], [100; 3], [200; 3]]);
    let mut screen = harness(vec2(500.0, 200.0), stops, |ui, stops| {
        if let Some(edit) = (Editor { name: "Gradient", stops, colours: None, least: 2, ordered: false }).show(ui) {
            edit.apply(stops);
        }
        if let Some(ready) = ready_made(ui) {
            *stops = ready;
        }
    });
    screen.get_by_label("Flip the gradient").click();
    screen.run_steps(3);
    assert_eq!(screen.state()[0].at, 1.0);
    for left_over in [2, 2] {
        screen.get_by_label("Delete this stop").click();
        screen.run_steps(3);
        assert_eq!(screen.state().len(), left_over);
    }
    screen.get_by_label("Rainbow").click();
    screen.run_steps(3);
    assert_eq!(screen.state().len(), 5);
}

#[test]
fn a_hand_shows_what_can_be_dragged() {
    let mut b = Bench::new(&[[20.0, 20.0], [80.0, 80.0]]);
    for (at, cursor) in [((20.0, 20.0), egui::CursorIcon::Grab), ((50.0, 90.0), egui::CursorIcon::Default)] {
        let at = b.at(at.0, at.1);
        b.frame(moved(at));
        let points = b.points.clone();
        let view = |ui: &mut egui::Ui| {
            _ = CurveView::new("Pressure", 0.0..=100.0, 0.0..=100.0, &points, 200.0).width(200.0).points(&points).show(ui)
        };
        assert_eq!(b.screen.output(vec![], view).1.platform_output.cursor_icon, cursor);
    }
}
