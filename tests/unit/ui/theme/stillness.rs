//! Nothing moves under the pointer (docs/design.md, rule 7): each test changes one thing and looks at what stands beside
//! it.
use super::*;
use eframe::egui::{Event, Pos2, Rect, Ui, pos2, vec2};

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    apply(&ctx);
    ctx.set_fonts(fonts(true));
    ctx
}

/// Draws some frames with the pointer at a place, and gives what the last one answers.
fn draw<R>(ctx: &egui::Context, pointer: Option<Pos2>, mut add: impl FnMut(&mut Ui) -> R) -> R {
    let mut out = None;
    for _ in 0..4 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
            events: pointer.map(Event::PointerMoved).into_iter().collect(),
            ..Default::default()
        };
        let _ = run_headless(ctx, input, |ui| out = Some(add(ui)));
    }
    out.expect("it was drawn")
}

#[test]
fn a_list_keeps_its_width_when_it_grows_past_its_room() {
    let ctx = context();
    let width = |rows: usize| {
        draw(&ctx, None, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let width = ui.available_width();
                for _ in 0..rows {
                    ui.allocate_space(vec2(10.0, size::ROW));
                }
                width
            })
        })
        .inner
    };
    let short = width(2);
    assert_eq!(width(200), short);
    assert_eq!(short, beside_scrollbar_of(&ctx));
}

/// What `beside_scrollbar` leaves of the whole view, which has to be the width the list really has.
fn beside_scrollbar_of(ctx: &egui::Context) -> f32 {
    draw(ctx, None, |ui| beside_scrollbar(ui, ui.available_width(), 0.0))
}

#[test]
fn a_sideways_area_keeps_its_bars_beside_the_content() {
    let ctx = context();
    let (inner, outer) = draw(&ctx, None, |ui| {
        let outer = ui.available_height();
        bars_beside(ui);
        let out = egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| ui.allocate_space(vec2(900.0, 900.0)));
        (out.inner_rect.height(), outer)
    });
    assert!(inner < outer, "the bar below has room of its own: {inner} of {outer}");
}

#[test]
fn a_number_keeps_its_width_while_it_changes() {
    let ctx = context();
    let next = |mut value: f32| {
        draw(&ctx, None, |ui| {
            ui.horizontal(|ui| {
                ui.add(drag_value(&mut value).range(0.0..=5000.0).suffix(" px").fixed_decimals(0));
                ui.label("after").rect.left()
            })
            .inner
        })
    };
    let first = next(1.0);
    assert_eq!(next(4999.0), first);
    assert_eq!(next(20.0), first);
}

#[test]
fn a_choice_keeps_the_width_of_the_longest_it_showed() {
    let ctx = context();
    let after = |chosen: &str| {
        draw(&ctx, None, |ui| {
            ui.horizontal(|ui| {
                kit::ComboBox::from_id_salt("choice").width(60.0).selected_text(chosen).show_ui(ui, |_| {});
                ui.label("after").rect.left()
            })
            .inner
        })
    };
    let short = after("Body");
    let long = after("A long name of a paragraph style");
    assert!(long > short);
    assert_eq!(after("Body"), long);
}

#[test]
fn a_choice_with_a_label_does_not_grow() {
    let ctx = context();
    let width = || {
        draw(&ctx, None, |ui| {
            ui.horizontal(|ui| {
                kit::ComboBox::from_label("Kind").width(60.0).selected_text("A long name").show_ui(ui, |_| {}).response.rect.width()
            })
            .inner
        })
    };
    let first = width();
    assert_eq!(width(), first);
}

/// A row with one of every kind of button; `chosen` is the one that is picked.
fn row(ui: &mut Ui, chosen: usize) -> Vec<Rect> {
    let mut rects = vec![];
    ui.horizontal_wrapped(|ui| {
        for i in 0..4 {
            rects.push(ui.add(kit::Button::selectable(chosen == i, format!("Tool {i}"))).rect);
            rects.push(btn(ui, "Plain").rect);
            rects.push(icon_btn(ui, "plus", "Add").rect);
            rects.push(icon_text_button(ui, "filter", "Filter", chosen == i, "").rect);
            rects.push(ui.add(kit::Button::selectable(chosen == i, "Wide").wide(80.0)).rect);
        }
    });
    rects
}

#[test]
fn picking_and_pointing_at_a_button_moves_no_button() {
    let ctx = context();
    let still = draw(&ctx, None, |ui| row(ui, 0));
    for chosen in 0..4 {
        assert_eq!(draw(&ctx, None, |ui| row(ui, chosen)), still, "picked {chosen}");
    }
    for place in still.iter().map(Rect::center) {
        assert_eq!(draw(&ctx, Some(place), |ui| row(ui, 0)), still, "pointing at {place:?}");
    }
}

#[test]
fn buttons_of_a_row_stand_on_one_line() {
    let ctx = context();
    let rects = draw(&ctx, None, |ui| row(ui, 0));
    let mut lines: Vec<Rect> = vec![];
    for r in rects {
        match lines.last_mut() {
            Some(line) if r.left() > line.right() => {
                assert!((r.center().y - line.center().y).abs() < 0.01, "{r:?} is not level with {line:?}");
                *line = r;
            }
            _ => lines.push(r),
        }
    }
    assert!(lines.len() > 1, "the row wraps in this window");
}

#[test]
fn the_work_under_a_tool_bar_stays_when_the_tool_changes() {
    let ctx = context();
    let top = |tool: &str, settings: usize| {
        draw(&ctx, None, |ui| {
            let values = |ui: &mut Ui| {
                for _ in 0..settings {
                    ui.allocate_space(vec2(90.0, size::CONTROL));
                }
            };
            tool_strip(ui, "still", |ui| {
                crate::ui::dock::tool_bar_drawn(ui, tool, ACCENT, |_, _, _| {}, false, values, |_| {}, |_| {});
            });
            ui.cursor().top()
        })
    };
    let one = top("Select", 1);
    let two = top("Brush", 6);
    assert!(two > one, "the brush needs a second line");
    assert_eq!(top("Select", 1), two);
    assert_eq!(top("Brush", 6), two);
}

#[test]
fn a_greyed_group_takes_the_room_of_a_live_one() {
    let ctx = context();
    let after = |live: bool| {
        draw(&ctx, None, |ui| {
            enabled_group(ui, live, "Pick a layer first", |ui| btn(ui, "Merge"));
            pos2(ui.cursor().left(), ui.cursor().top())
        })
    };
    assert_eq!(after(true), after(false));
}

/// egui closed Kiln here (seen once on Board, 2026-12-27): a list whose bar was pressed in the frame it became empty.
/// Cured in vendor/egui (docs/dependencies.md).
#[test]
fn pressing_the_bar_of_a_list_that_just_shrank_is_safe() {
    for height in [0.0, 0.3, 10.0, 27.9] {
        let ctx = context();
        let list = |height: f32, events: Vec<Event>| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)));
            let mut seen = Rect::NOTHING;
            let _ = run_headless(&ctx, egui::RawInput { screen_rect, events, ..Default::default() }, |ui| {
                let area = egui::ScrollArea::vertical().max_height(height).min_scrolled_height(0.0).auto_shrink([false, false]);
                seen = area.show(ui, |ui| ui.allocate_space(vec2(50.0, 1000.0))).inner_rect;
            });
            seen
        };
        let mut seen = Rect::NOTHING;
        for _ in 0..20 {
            seen = list(100.0, vec![]);
        }
        let on_bar = pos2(seen.right() - 4.0, seen.top() + 80.0);
        list(100.0, vec![Event::PointerMoved(on_bar)]);
        let press =
            Event::PointerButton { pos: on_bar, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE };
        list(height, vec![press]);
        list(height, vec![Event::PointerMoved(on_bar + vec2(0.0, 3.0))]);
    }
}
