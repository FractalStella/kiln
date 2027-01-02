//! Tests of the flat canvas, moved with a pretended mouse, touchpad and keyboard.
mod module;

use egui::{Color32, Event, Key, PointerButton, Pos2, Rect, Shape, Vec2, pos2, vec2};
use kiln_work::Canvas;
use kiln_work::canvas::{Ruler, SelectBox, View, ZoomKeys, grid, step_for, ticks, zoom_buttons};
use module::common::{Screen, harness};
use module::*;

const PICTURE: Rect = Rect::from_min_max(Pos2::ZERO, pos2(400.0, 200.0));

/// A canvas that fills a window of 800 by 600.
struct Paper {
    screen: Screen,
    canvas: Canvas,
    picture: Rect,
    /// Whether a tool has the pointer, and how far it dragged.
    tool: bool,
    drawn: Vec2,
    clicks: usize,
}

impl Paper {
    fn new() -> Self {
        let screen = Screen::sized(vec2(800.0, 600.0));
        let mut paper = Paper { screen, canvas: Canvas::new(), picture: PICTURE, tool: false, drawn: Vec2::ZERO, clicks: 0 };
        paper.frame(vec![]);
        paper
    }
    fn frame(&mut self, events: Vec<Event>) -> View {
        let Paper { screen, canvas, picture, tool, drawn, clicks } = self;
        screen.draw(events, |ui| {
            let shown = canvas.show(ui, "Drawing", *picture);
            *tool = shown.tool().is_some();
            if let Some(hand) = shown.tool() {
                *drawn += hand.drag_delta();
                *clicks += hand.clicked() as usize;
            }
            shown.view
        })
    }
    /// The events, and the frames in which egui eases them in.
    fn eased(&mut self, events: Vec<Event>) -> View {
        self.frame(events);
        (0..40).map(|_| self.frame(vec![])).last().unwrap()
    }
}

fn near(a: Pos2, b: Pos2) -> bool {
    a.distance(b) < 0.02
}

#[test]
fn it_opens_with_the_whole_picture_in_the_middle() {
    let view = Paper::new().frame(vec![]);
    let shown = view.part_to_screen(PICTURE);
    assert!(near(shown.center(), view.rect.center()));
    assert!(view.rect.contains_rect(shown) && shown.width() > view.rect.width() * 0.9, "{shown:?}");
    // There and back.
    for at in [pos2(0.0, 0.0), pos2(33.0, 180.0), pos2(-50.0, 900.0)] {
        assert!(near(view.to_picture(view.to_screen(at)), at));
    }
    assert!(view.seen().contains_rect(PICTURE));
}

#[test]
fn what_is_under_the_pointer_stays_there_while_it_zooms() {
    let at = pos2(610.0, 170.0);
    for (what, events, larger) in
        [("wheel", wheel(2.0), true), ("wheel back", wheel(-2.0), false), ("pinch", pinch(1.4), true), ("pinch back", pinch(0.7), false)]
    {
        let mut paper = Paper::new();
        let before = paper.frame(moved(at));
        let after = paper.eased(events);
        assert_eq!(after.zoom > before.zoom, larger, "{what}");
        assert!((after.zoom - before.zoom).abs() > 0.05, "{what}");
        assert!(near(after.to_picture(at), before.to_picture(at)), "{what}");
    }
}

#[test]
fn a_notch_of_the_wheel_zooms_as_much_in_and_out() {
    let mut paper = Paper::new();
    let before = paper.frame(moved(pos2(100.0, 100.0)));
    paper.eased(wheel(3.0));
    let after = paper.eased(wheel(-3.0));
    assert!((after.zoom / before.zoom - 1.0).abs() < 0.01 && after.middle.distance(before.middle) < 0.5);
}

#[test]
fn two_fingers_and_shift_with_the_wheel_slide() {
    let mut paper = Paper::new();
    let before = paper.frame(moved(pos2(300.0, 300.0)));
    let after = paper.eased(fingers(vec2(40.0, -25.0)));
    assert_eq!(after.zoom, before.zoom);
    let corner = after.to_screen(Pos2::ZERO) - before.to_screen(Pos2::ZERO);
    assert!((corner - vec2(40.0, -25.0)).length() < 0.1, "the picture follows the fingers: {corner:?}");
    let sideways = paper.eased(wheel_with_shift(1.0));
    let corner = sideways.to_screen(Pos2::ZERO) - after.to_screen(Pos2::ZERO);
    assert!(sideways.zoom == before.zoom && corner.x.abs() > 10.0 && corner.y.abs() < 0.1, "{corner:?}");
}

#[test]
fn the_middle_button_and_space_move_the_view_and_no_tool_sees_it() {
    for space in [false, true] {
        let mut paper = Paper::new();
        let which = if space { PointerButton::Primary } else { PointerButton::Middle };
        let before = paper.frame(moved(pos2(300.0, 300.0)));
        if space {
            paper.frame(key(Key::Space, true));
            assert!(!paper.tool, "Space alone already takes the pointer");
        }
        paper.frame(button(which, pos2(300.0, 300.0), true));
        paper.frame(moved(pos2(350.0, 320.0)));
        // Space let go first: the drag is still not one of the tool.
        paper.frame(key(Key::Space, false));
        // Over the edge of the canvas and back.
        paper.frame(moved(pos2(900.0, 320.0)));
        paper.frame(moved(pos2(360.0, 330.0)));
        let after = paper.frame(button(which, pos2(360.0, 330.0), false));
        assert!((after.to_screen(Pos2::ZERO) - before.to_screen(Pos2::ZERO) - vec2(60.0, 30.0)).length() < 0.1, "space: {space}");
        assert_eq!((paper.drawn, paper.clicks), (Vec2::ZERO, 0), "space: {space}");
        paper.frame(moved(pos2(400.0, 400.0)));
        assert!(paper.tool, "afterwards the tool has the pointer again");
        assert_eq!(paper.frame(vec![]).middle, after.middle);
    }
}

#[test]
fn space_in_the_middle_of_a_stroke_leaves_the_stroke_alone() {
    let mut paper = Paper::new();
    let before = paper.frame(moved(pos2(300.0, 300.0)));
    paper.frame(left(pos2(300.0, 300.0), true));
    paper.frame(moved(pos2(330.0, 300.0)));
    paper.frame(key(Key::Space, true));
    let after = paper.frame(moved(pos2(360.0, 300.0)));
    assert!(paper.tool && after.middle == before.middle && paper.drawn.x > 50.0);
}

#[test]
fn space_typed_in_a_field_moves_nothing() {
    let mut canvas = Canvas::new();
    let mut words = String::new();
    let mut tool = true;
    let mut screen = Screen::new();
    for events in [vec![], key(Key::Space, true), moved(pos2(300.0, 300.0)), vec![]] {
        tool = screen.draw(events, |ui| {
            kiln_controls::Field::line(&mut words, "Name").show(ui).request_focus();
            canvas.show(ui, "Drawing", PICTURE).tool().is_some()
        });
    }
    assert!(tool);
}

#[test]
fn a_fitted_picture_stays_fitted_until_the_user_moves_it() {
    let mut paper = Paper::new();
    paper.screen.size = vec2(400.0, 300.0);
    let small = paper.frame(vec![]);
    assert!(small.rect.contains_rect(small.part_to_screen(PICTURE)));
    paper.frame(moved(pos2(200.0, 150.0)));
    let moved = paper.eased(fingers(vec2(10.0, 0.0)));
    paper.screen.size = vec2(800.0, 600.0);
    let large = paper.frame(vec![]);
    assert_eq!((large.zoom, large.middle), (moved.zoom, moved.middle), "a larger window shows more, not larger");
    paper.canvas.fit();
    let again = paper.frame(vec![]);
    assert!(near(again.middle, PICTURE.center()) && again.zoom > large.zoom);
}

#[test]
fn a_module_can_show_a_part_or_a_place() {
    let mut paper = Paper::new();
    let part = Rect::from_min_max(pos2(300.0, 150.0), pos2(340.0, 170.0));
    paper.canvas.show_part(part);
    let view = paper.frame(vec![]);
    assert!(view.rect.contains_rect(view.part_to_screen(part)) && view.zoom > 10.0);
    paper.canvas.reveal(part.shrink(1.0));
    assert_eq!(paper.frame(vec![]), view, "it was in view already");
    let far = Rect::from_min_max(pos2(0.0, 0.0), pos2(20.0, 20.0));
    paper.canvas.reveal(far);
    let there = paper.frame(vec![]);
    assert!(there.seen().contains_rect(far) && there.zoom == view.zoom);
    paper.canvas.go_to(pos2(7.0, 8.0));
    assert_eq!(paper.frame(vec![]).middle, pos2(7.0, 8.0));
}

#[test]
fn zoom_has_ends_and_strange_pictures_do_no_harm() {
    let mut paper = Paper::new();
    paper.canvas = Canvas::new().zooms(0.5..=4.0);
    paper.frame(moved(pos2(200.0, 200.0)));
    assert_eq!(paper.eased(pinch(1000.0)).zoom, 4.0);
    assert_eq!(paper.eased(pinch(0.0001)).zoom, 0.5);
    for picture in [Rect::NOTHING, Rect::from_min_size(Pos2::ZERO, Vec2::ZERO), Rect::from_min_size(Pos2::ZERO, vec2(1e9, 1.0))] {
        paper.picture = picture;
        paper.canvas = Canvas::new();
        let view = paper.frame(vec![]);
        assert!(view.zoom.is_finite() && view.zoom > 0.0 && view.middle.x.is_finite(), "{picture:?}: {view:?}");
    }
}

#[test]
fn pixel_art_fits_in_whole_steps_and_small_pictures_can_stay_small() {
    let mut paper = Paper::new();
    paper.picture = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
    paper.canvas = Canvas::new().whole_pixels();
    assert_eq!(paper.frame(vec![]).zoom, 5.0);
    paper.canvas = Canvas::new().fits_up_to(1.0);
    assert_eq!(paper.frame(vec![]).zoom, 1.0);
}

#[test]
fn a_box_gives_what_it_covers_even_when_the_view_zooms_on_the_way() {
    let mut paper = Paper::new();
    let mut select = SelectBox::default();
    let view = paper.frame(moved(pos2(300.0, 300.0)));
    let from = view.to_picture(pos2(300.0, 300.0));
    select.start(from, true);
    let run = |paper: &mut Paper, select: &mut SelectBox, events: Vec<Event>| {
        let canvas = &mut paper.canvas;
        paper.screen.draw(events, |ui| {
            let shown = canvas.show(ui, "Drawing", PICTURE);
            (select.show(ui, &shown.painter, &shown.view), shown.view)
        })
    };
    run(&mut paper, &mut select, left(pos2(300.0, 300.0), true));
    run(&mut paper, &mut select, pinch(2.0));
    let (none, view) = run(&mut paper, &mut select, moved(pos2(420.0, 340.0)));
    assert!(none.is_none() && select.is_open());
    let (covered, adds) = run(&mut paper, &mut select, left(pos2(420.0, 340.0), false)).0.unwrap();
    assert!(near(covered.min, from) && adds && near(covered.max, view.to_picture(pos2(420.0, 340.0))));
    assert!(!select.is_open());
    // Esc drops it.
    select.start(from, true);
    run(&mut paper, &mut select, left(pos2(300.0, 300.0), true));
    assert!(run(&mut paper, &mut select, key(Key::Escape, true)).0.is_none() && !select.is_open());
}

#[test]
fn numbers_of_a_ruler_have_room_and_stand_where_they_belong() {
    assert_eq!([step_for(1.0), step_for(0.1), step_for(20.0), step_for(64.0)], [100.0, 1000.0, 5.0, 1.0]);
    for zoom in [0.013, 0.4, 1.0, 7.0, -3.0] {
        let marks = ticks(20.0, 900.0, 130.0, zoom);
        assert!(marks.len() > 1, "{zoom}");
        for (at, number) in &marks {
            assert!((20.0..=900.0).contains(at) && (130.0 + *number as f32 * zoom - at).abs() < 0.1, "{zoom}");
        }
        assert!(marks.windows(2).all(|m| (m[1].0 - m[0].0).abs() >= 63.0), "{zoom}");
    }
    assert!(ticks(0.0, 100.0, 0.0, 0.0).is_empty() && ticks(100.0, 0.0, 0.0, 1.0).is_empty());
}

#[test]
fn a_grid_draws_only_what_is_in_view_and_never_a_grey_surface() {
    let lines = |zoom: f32| {
        let view = View::new(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0)), pos2(500.0, 500.0), zoom);
        let part = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1000.0));
        let shapes = Screen::new().shapes(|ui| grid(ui.painter(), &view, part, Vec2::splat(1.0), Color32::RED));
        shapes.iter().filter(|s| matches!(s, Shape::LineSegment { .. })).count()
    };
    assert_eq!(lines(20.0), 22, "11 lines in each direction");
    assert_eq!(lines(1.0), 0);
}

#[test]
fn rulers_are_drawn_at_both_sides() {
    let strip = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 300.0));
    let shapes = Screen::new().shapes(|ui| {
        Ruler::Top.draw(ui.painter(), strip.with_max_y(16.0), 10.0, 1.0);
        Ruler::Left.draw(ui.painter(), strip.with_max_x(16.0), 30.0, 1.0);
    });
    let texts: Vec<String> = module::common::seen::texts(&shapes).into_iter().map(|t| t.0).collect();
    assert_eq!(texts, ["0", "100", "200", "0", "100", "200"]);
}

#[test]
fn the_buttons_of_the_bar_zoom() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness(vec2(500.0, 500.0), (Canvas::new(), true), |ui, (canvas, on)| {
        ui.horizontal(|ui| zoom_buttons(ui, canvas, *on, ZoomKeys::default()));
        canvas.show(ui, "Drawing", PICTURE);
    });
    let whole = h.state().0.zoom();
    h.get_by_label(&format!("{:.0}%", whole * 100.0)).click();
    h.run_steps(3);
    assert_eq!(h.state().0.zoom(), 1.0);
    h.get_by_label("Zoom in").click();
    h.run_steps(3);
    assert_eq!(h.state().0.zoom(), 1.25);
    h.get_by_label("Zoom out").click();
    h.run_steps(3);
    assert_eq!(h.state().0.zoom(), 1.0);
    h.get_by_label("Show all").click();
    h.run_steps(3);
    assert_eq!(h.state().0.zoom(), whole);
    h.state_mut().1 = false;
    h.run_steps(3);
    h.get_by_label("Zoom in").click();
    h.run_steps(3);
    assert_eq!(h.state().0.zoom(), whole, "off while nothing is open");
}

#[test]
fn the_buttons_stand_in_the_same_order_at_both_ends_of_a_bar() {
    use egui_kittest::kittest::Queryable;
    for layout in [egui::Layout::left_to_right(egui::Align::Center), egui::Layout::right_to_left(egui::Align::Center)] {
        let h = harness(vec2(500.0, 100.0), Canvas::new(), move |ui, canvas| {
            ui.with_layout(layout, |ui| zoom_buttons(ui, canvas, true, ZoomKeys::default()));
        });
        let x = |name: &str| h.get_by_label(name).rect().left();
        assert!(x("Zoom out") < x("100%") && x("100%") < x("Zoom in") && x("Zoom in") < x("Show all"));
    }
}

#[test]
fn a_turned_and_flipped_view_leads_there_and_back() {
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
    let plain = View::new(rect, pos2(200.0, 100.0), 2.0);
    for (turn, flip) in [(0.0, true), (0.5, false), (-2.0, true)] {
        let view = View { turn, flip, ..plain };
        assert!(!view.is_upright() || turn == 0.0);
        assert!(near(view.to_screen(pos2(200.0, 100.0)), rect.center()), "the middle stays");
        for at in [pos2(0.0, 0.0), pos2(33.0, 180.0), pos2(-50.0, 900.0)] {
            assert!(near(view.to_picture(view.to_screen(at)), at));
            let way = view.to_screen(at) - view.to_screen(Pos2::ZERO);
            assert!((view.way_to_screen(at.to_vec2()) - way).length() < 0.02 && (view.way_to_picture(way) - at.to_vec2()).length() < 0.02);
        }
        let box_on_screen = view.part_to_screen(PICTURE).expand(0.01);
        assert!(view.corners(PICTURE).iter().all(|corner| box_on_screen.contains(*corner)));
        assert!(rect.expand(0.01).contains(view.to_screen(view.seen().center())));
    }
    // To the right, as the hands of a clock go, and mirrored from left to right.
    assert!(near(View { turn: std::f32::consts::FRAC_PI_2, ..plain }.to_screen(pos2(210.0, 100.0)), pos2(400.0, 320.0)));
    assert!(near(View { flip: true, ..plain }.to_screen(pos2(210.0, 110.0)), pos2(380.0, 320.0)));
}

#[test]
fn a_turned_picture_fits_whole() {
    let mut paper = Paper::new();
    paper.canvas.turn_to(0.7);
    paper.canvas.fit();
    let view = paper.frame(vec![]);
    assert!(view.corners(PICTURE).iter().all(|corner| view.rect.contains(*corner)), "{:?}", view.corners(PICTURE));
}

#[test]
fn a_turn_stays_within_half_a_turn() {
    let mut canvas = Canvas::new();
    for (turn, wanted) in [(1.0, 1.0), (4.0, 4.0 - std::f32::consts::TAU), (-4.0, std::f32::consts::TAU - 4.0)] {
        canvas.turn_to(turn);
        assert!((canvas.turn() - wanted).abs() < 1e-4, "{turn} became {}", canvas.turn());
    }
}
