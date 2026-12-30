use super::*;

fn inner(w: f32) -> Rect {
    Rect::from_min_size(pos2(8.0, 0.0), vec2(w, 34.0))
}

#[test]
fn the_centre_slot_sits_in_the_middle_when_it_fits() {
    let (l, c, r) = place(inner(1000.0), (200.0, 300.0, 150.0)).unwrap();
    assert_eq!(l, 8.0);
    assert_eq!(c, Some(8.0 + 500.0 - 150.0));
    assert_eq!(r, 1008.0 - 150.0);
}

#[test]
fn a_wide_left_slot_pushes_the_centre_right_but_never_onto_the_right_slot() {
    let (_, c, r) = place(inner(1000.0), (500.0, 300.0, 150.0)).unwrap();
    let c = c.unwrap();
    assert!(c >= 8.0 + 500.0 + size::GAP_L - 0.01);
    assert!(c + 300.0 <= r - size::GAP_L + 0.01);
}

#[test]
fn slots_that_do_not_fit_wrap_instead_of_overlapping() {
    assert_eq!(place(inner(600.0), (300.0, 200.0, 150.0)), None);
    assert!(place(inner(600.0), (300.0, -1.0, 150.0)).is_some());
}

#[test]
fn empty_slots_take_no_gap() {
    let (_, c, _) = place(inner(400.0), (0.0, 400.0, 0.0)).unwrap();
    assert_eq!(c, Some(8.0));
}

#[test]
fn a_slot_not_measured_yet_still_gets_a_place() {
    let (_, c, _) = place(inner(1000.0), (200.0, 0.0, 150.0)).unwrap();
    assert!(c.is_some());
    let (_, none, _) = place(inner(1000.0), (200.0, -1.0, 150.0)).unwrap();
    assert_eq!(none, None);
}

#[test]
fn a_dragged_rail_holds_whole_columns_from_one_to_three() {
    // `super::*` is theme::bars.
    for c in 1..=RAIL_MAX_COLUMNS {
        assert_eq!(rail_columns_for(rail_w(c)), c, "a rail {c} columns wide stays {c}");
    }
    assert_eq!(rail_columns_for(4.0), 1, "the narrowest rail is one vertical line of buttons");
    assert_eq!(rail_columns_for(2000.0), RAIL_MAX_COLUMNS);
}

fn draw(ctx: &egui::Context, add: impl FnMut(&mut egui::Ui)) {
    let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 400.0));
    let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
    let _ = crate::theme::run_headless(ctx, input, add);
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::theme::fonts(true));
    ctx
}

#[test]
fn a_status_bar_is_always_as_high_and_never_taller_than_its_facts() {
    let ctx = context();
    for facts in [0, 1, 30] {
        let mut left_over = 0.0;
        for _ in 0..2 {
            draw(&ctx, |ui| {
                status_bar(
                    ui,
                    "test",
                    |ui| {
                        for i in 0..facts {
                            fact(ui, &format!("fact {i}"), "1 234 things");
                        }
                    },
                    |ui| {
                        fact(ui, "right", "24 fps");
                    },
                );
                left_over = ui.available_height();
            });
        }
        assert_eq!(left_over, 400.0 - size::STATUS, "{facts} facts");
    }
}

#[test]
fn facts_after_a_shorter_one_stay_where_they_were() {
    let ctx = context();
    let at = |text: &str| {
        let mut x = 0.0;
        draw(&ctx, |ui| {
            status_bar(
                ui,
                "test",
                |ui| {
                    fact(ui, "grid", text);
                    x = fact(ui, "after", "3 things").rect.left();
                },
                |_| {},
            )
        });
        x
    };
    let first = at("Grid 0.5 m");
    assert_eq!(first, at("Off"));
}

#[test]
fn every_module_bar_is_as_high_whatever_is_in_it() {
    let ctx = context();
    let high = |add: fn(&mut egui::Ui)| {
        let mut left_over = 0.0;
        for _ in 0..3 {
            draw(&ctx, |ui| {
                module_bar(ui, "test", add, |_| {});
                left_over = ui.available_height();
            });
        }
        400.0 - left_over
    };
    let empty = high(|_| {});
    assert_eq!(
        empty,
        high(|ui| {
            crate::theme::btn(ui, "Save");
        })
    );
    assert_eq!(
        empty,
        high(|ui| {
            crate::theme::primary_button(ui, "export", "Export", "");
        })
    );
}

#[test]
fn a_slot_wider_than_the_bar_stays_wrapped_on_every_frame() {
    let ctx = context();
    let mut heights = vec![];
    for _ in 0..6 {
        draw(&ctx, |ui| {
            let top = ui.cursor().top();
            let left = |ui: &mut egui::Ui| {
                for _ in 0..12 {
                    ui.allocate_exact_size(vec2(100.0, 20.0), egui::Sense::hover());
                }
            };
            bar(ui, "too_wide", 30.0, Slots { left: Some(Box::new(left)), ..Default::default() });
            heights.push(ui.cursor().top() - top);
        });
    }
    let settled = &heights[heights.len() - 3..];
    assert!(settled.iter().all(|h| *h > 45.0), "two lines each time: {heights:?}");
}

#[test]
fn an_empty_right_slot_takes_no_line_when_the_bar_wraps() {
    let high = |right: bool| {
        let ctx = context();
        let mut used = 0.0;
        for _ in 0..4 {
            draw(&ctx, |ui| {
                let top = ui.cursor().top();
                let left = |ui: &mut egui::Ui| {
                    for _ in 0..12 {
                        ui.allocate_exact_size(vec2(100.0, 20.0), egui::Sense::hover());
                    }
                };
                let slots = Slots { left: Some(Box::new(left)), ..Default::default() };
                let slots = if right { Slots { right: Some(Box::new(|_| {})), ..slots } } else { slots };
                bar(ui, "no_right", 30.0, slots);
                used = ui.cursor().top() - top;
            });
        }
        used
    };
    assert_eq!(high(true), high(false));
}

#[test]
fn a_wrapped_bar_puts_the_right_slot_on_the_last_line_when_it_fits() {
    // The bar's height, and where the right slot's one item was drawn.
    let wrapped = |right_w: f32| {
        let ctx = context();
        let (mut used, mut item) = (0.0, egui::Rect::NOTHING);
        let at = std::cell::Cell::new(egui::Rect::NOTHING);
        for _ in 0..4 {
            draw(&ctx, |ui| {
                let (top, room) = (ui.cursor().top(), ui.available_width());
                // One line and a bit: the second line holds one item.
                let count = (room / 100.0) as usize + 1;
                let left = |ui: &mut egui::Ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for _ in 0..count {
                        ui.allocate_exact_size(vec2(100.0, 20.0), egui::Sense::hover());
                    }
                };
                let right = |ui: &mut egui::Ui| at.set(ui.allocate_exact_size(vec2(right_w, 20.0), egui::Sense::hover()).0);
                let slots = Slots { left: Some(Box::new(left)), centre: None, right: Some(Box::new(right)) };
                bar(ui, "shared_line", 30.0, slots);
                used = ui.cursor().top() - top;
                item = at.get().translate(vec2(0.0, -top));
            });
        }
        (used, item)
    };
    let (narrow, wide) = (wrapped(40.0), wrapped(700.0));
    assert!(narrow.0 < wide.0, "it takes no line of its own: {narrow:?}, {wide:?}");
    assert!(narrow.1.top() > 20.0 && narrow.1.bottom() <= narrow.0 + 0.5, "it is on the second line: {narrow:?}");
}

#[test]
fn a_right_slot_that_grows_leaves_the_shared_line_and_comes_back() {
    let ctx = context();
    // The bar's height once it has settled with so many items at its right end.
    let settled = |items: usize| {
        let mut high = 0.0;
        for _ in 0..4 {
            draw(&ctx, |ui| {
                let top = ui.cursor().top();
                let count = (ui.available_width() / 100.0) as usize + 3;
                let row = |count: usize| {
                    move |ui: &mut egui::Ui| {
                        for _ in 0..count {
                            ui.allocate_exact_size(vec2(90.0, 20.0), egui::Sense::hover());
                        }
                    }
                };
                bar(ui, "grows", 30.0, Slots { left: Some(Box::new(row(count))), centre: None, right: Some(Box::new(row(items))) });
                high = ui.cursor().top() - top;
            });
        }
        high
    };
    let shared = settled(1);
    assert!(settled(7) > shared, "seven items do not fit beside the last line");
    assert_eq!(settled(1), shared);
}

#[test]
fn a_right_end_wider_than_the_bar_stays_wrapped_on_every_frame() {
    let ctx = context();
    let mut heights = vec![];
    for _ in 0..6 {
        draw(&ctx, |ui| {
            let top = ui.cursor().top();
            let right = |ui: &mut egui::Ui| {
                for _ in 0..12 {
                    ui.allocate_exact_size(vec2(100.0, 20.0), egui::Sense::hover());
                }
            };
            bar(ui, "right_only", 30.0, Slots { right: Some(Box::new(right)), ..Default::default() });
            heights.push(ui.cursor().top() - top);
        });
    }
    let settled = &heights[heights.len() - 3..];
    assert!(settled.iter().all(|h| *h > 40.0), "two lines each time: {heights:?}");
}

/// The owner's Paint: a column dragged to one button wide in a window too short for it threw every frame away, and no
/// click anywhere in the window arrived (the brush stars).
#[test]
fn a_dragged_rail_that_does_not_fit_draws_each_frame_once() {
    let ctx = egui::Context::default();
    ctx.data_mut(|d| d.insert_persisted(rail_chosen_id("t"), 1usize));
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
    for _ in 0..4 {
        let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| {
            let eight = |ui: &mut egui::Ui, _: usize| {
                for _ in 0..8 {
                    let _ = ui.allocate_space(vec2(size::TOOL_BUTTON, size::TOOL_BUTTON));
                }
            };
            rail(ui, "t", 0.0, eight, |_| {});
        });
        assert_eq!(out.platform_output.num_completed_passes, 1);
    }
}

/// At 150 % the two columns of a rail came out as one, in a strip two buttons wide with the last tools cut off.
#[test]
fn two_rail_columns_stand_side_by_side_at_every_interface_size() {
    for zoom in [1.0, 1.25, 1.4, 1.5] {
        let ctx = egui::Context::default();
        ctx.set_zoom_factor(zoom);
        ctx.data_mut(|d| d.insert_persisted(rail_chosen_id("t"), 2usize));
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 300.0));
        let mut spots = vec![];
        for _ in 0..3 {
            let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                let width = rail_width(ui.ctx(), "t");
                let strip = Rect::from_min_size(ui.max_rect().min, vec2(width, ui.max_rect().height()));
                let two = |ui: &mut egui::Ui, _: usize| {
                    let size = vec2(size::TOOL_BUTTON, size::TOOL_BUTTON);
                    spots = (0..2).map(|_| ui.allocate_exact_size(size, egui::Sense::hover()).0.min).collect();
                };
                ui.scope_builder(egui::UiBuilder::new().max_rect(strip), |ui| rail(ui, "t", 0.0, two, |_| {}));
            });
            out.textures_delta.clear();
        }
        assert_eq!(spots[0].y, spots[1].y, "at {zoom}: {spots:?}");
    }
}
