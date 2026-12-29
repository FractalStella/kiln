//! The column of tools and the groups in it.
#[path = "../../controls/tests/common/mod.rs"]
mod common;

use common::{button, harness};
use egui::accesskit::Role;
use egui::{Event, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kiln_controls::Button;
use kiln_look::Icon;
use kiln_panels::tools::{Tool, Tools};

#[derive(Default)]
struct Module {
    tools: Tools,
    count: usize,
    chosen: Option<usize>,
    picked: Vec<usize>,
    work: f32,
    dragged: bool,
}

const SHAPES: [&str; 3] = ["Rectangle", "Ellipse", "Polygon"];

fn column(height: f32, count: usize) -> Harness<'static, Module> {
    harness(vec2(400.0, height), Module { count, ..Default::default() }, |ui, module| {
        module.tools.show(ui, "tools", |column| {
            for i in 0..module.count {
                column.add(|ui| Button::tool(Icon::Brush, format!("Tool {i}")).show(ui));
            }
            column.gap();
            let shapes = SHAPES.map(|name| Tool::new(Icon::Rect, name).keys("U").tip("Draws one"));
            column.drags("Drag it to another place");
            let (picked, group) = column.group("shapes", &shapes, module.chosen);
            module.picked.extend(picked);
            module.dragged |= group.drag_started();
        });
        module.work = ui.available_rect_before_wrap().left();
    })
}

fn place(test: &Harness<Module>, name: &str) -> Rect {
    test.get_by_role_and_label(Role::Button, name).rect()
}

/// In how many columns the tools stand.
fn columns(test: &Harness<Module>) -> usize {
    let mut left: Vec<i32> = (0..test.state().count).map(|i| place(test, &format!("Tool {i}")).left() as i32).collect();
    left.sort();
    left.dedup();
    left.len()
}

fn pointer(test: &mut Harness<Module>, event: Event) {
    test.event(event);
    test.step();
}

#[test]
fn a_short_window_has_the_tools_in_two_columns() {
    assert_eq!(columns(&column(600.0, 12)), 1);
    let mut test = column(300.0, 12);
    assert_eq!(columns(&test), 2);
    let work = test.state().work;
    test.run_steps(5);
    assert_eq!((columns(&test), test.state().work), (2, work), "it stands still");
    for i in 0..12 {
        assert!(place(&test, &format!("Tool {i}")).bottom() <= 292.0);
    }
    test.set_size(vec2(400.0, 700.0));
    test.run_steps(3);
    assert_eq!(columns(&test), 1);
}

#[test]
fn the_edge_drags_to_one_two_or_three_columns() {
    let mut test = column(600.0, 6);
    let edge = |test: &Harness<Module>| Pos2::new(test.state().work - 1.0, 400.0);
    let from = edge(&test);
    for (by, wanted) in [(34.0, 2), (68.0, 3), (300.0, 3), (-100.0, 1)] {
        let from = if by == 34.0 { from } else { edge(&test) };
        pointer(&mut test, Event::PointerMoved(from));
        pointer(&mut test, button(from, true));
        let to = Pos2::new(edge(&test).x.min(39.0 + 8.0) + by, 400.0);
        pointer(&mut test, Event::PointerMoved(to));
        pointer(&mut test, button(to, false));
        // Long enough that it is no double-click.
        test.run_steps(10);
        assert_eq!((columns(&test), test.state().tools.columns), (wanted, Some(wanted)), "{by}");
    }
    let at = edge(&test);
    pointer(&mut test, Event::PointerMoved(at));
    for down in [true, false, true, false] {
        pointer(&mut test, button(at, down));
    }
    assert_eq!(test.state().tools.columns, None, "a double-click follows the window again");
}

#[test]
fn a_click_on_a_group_takes_the_tool_it_shows() {
    let mut test = column(600.0, 2);
    test.get_by_label("Rectangle").click();
    test.run_steps(2);
    assert_eq!(test.state().picked, [0]);
    assert!(test.query_by_label("Ellipse").is_none());
}

#[test]
fn holding_a_group_shows_all_its_tools() {
    let mut test = column(600.0, 2);
    let at = place(&test, "Rectangle").center();
    pointer(&mut test, Event::PointerMoved(at));
    pointer(&mut test, button(at, true));
    test.run_steps(9);
    assert!(test.query_by_label("Ellipse").is_some(), "while it is still held");
    pointer(&mut test, button(at, false));
    test.run_steps(2);
    assert!(test.state().picked.is_empty() && test.query_by_label("Ellipse").is_some(), "letting go takes nothing");
    test.get_by_label("Ellipse").click();
    test.run_steps(3);
    assert_eq!(test.state().picked, [1]);
    assert!(test.query_by_label("Rectangle").is_none(), "the button now shows what was picked");
    let text = serde_json::to_string(&test.state().tools).unwrap();
    assert!(serde_json::from_str::<Tools>(&text).unwrap().last["shapes"] == "Ellipse", "and still does next time");
}

#[test]
fn a_right_click_shows_the_group_and_the_tool_in_use_is_on_the_button() {
    let mut test = column(600.0, 2);
    test.state_mut().chosen = Some(2);
    test.run_steps(2);
    let at = place(&test, "Polygon").center();
    pointer(&mut test, Event::PointerMoved(at));
    for pressed in [true, false] {
        pointer(&mut test, Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Default::default() });
    }
    test.run_steps(2);
    assert!(SHAPES.iter().all(|name| test.query_all_by_label(name).next().is_some()));
}

#[test]
fn a_tool_can_be_dragged_and_is_not_picked_then() {
    let mut test = column(600.0, 2);
    let at = place(&test, "Rectangle").center();
    pointer(&mut test, Event::PointerMoved(at));
    pointer(&mut test, button(at, true));
    pointer(&mut test, Event::PointerMoved(at + vec2(0.0, -40.0)));
    pointer(&mut test, button(at + vec2(0.0, -40.0), false));
    assert!(test.state().dragged);
    assert!(test.state().picked.is_empty());
}

#[test]
fn the_tools_go_with_the_panels() {
    let mut test = column(600.0, 2);
    kiln_panels::hide(&test.ctx, true);
    test.run_steps(2);
    assert_eq!(test.query_all_by_role_and_label(Role::Button, "Tool 0").count(), 0);
    assert!(test.state().work < 10.0, "the work has the room");
}
