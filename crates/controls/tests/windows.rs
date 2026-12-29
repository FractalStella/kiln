//! No window or dialog resizes itself: untouched for 120 frames, under the pointer, on another page and with a long
//! message its size stays the same to the pixel. `Window::show` also panics on a size that changes by itself, so every
//! other test that opens a window checks this too.
mod common;

use common::{SCREEN, Screen, button, harness};
use egui::collapsing_header::CollapsingState;
use egui::{Color32, Event, Id, Margin, Rect, Shape, Ui, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_controls::window::{footer, still};
use kiln_controls::{Answer, Button, Dialog, Window};
use kiln_look::Density;

const FRAMES: usize = 120;
/// Frames in which a size may still be measured.
const OPENING: usize = 4;

/// What a window shows: a page, and a message under it.
#[derive(Clone, Copy, Default)]
struct Shown {
    page: usize,
    message: bool,
}

/// Content that breaks egui's own window: page 1 fills the height it is given and adds a footer under it, page 2 is far
/// taller than the screen, page 3 grows by a row on every frame.
fn content(ui: &mut Ui, shown: Shown) {
    ui.label("Title row");
    let rows = match shown.page {
        0 => 3,
        1 => {
            ui.allocate_space(ui.available_size());
            1
        }
        2 => 200,
        _ => ui.ctx().cumulative_frame_nr() as usize,
    };
    for i in 0..rows {
        ui.label(format!("Row {i}"));
    }
    if shown.message {
        ui.label("This went wrong, and here is a long story about why. ".repeat(20));
        ui.add(egui::Label::new("A_path_that_cannot_wrap/".repeat(20)).extend());
    }
    ui.separator();
    footer(ui, |ui| ui.label("Footer"));
}

type Draw = fn(&mut Ui, Shown) -> Rect;

fn window(window: Window<'_>, ui: &Ui, shown: Shown) -> Rect {
    window.show(ui.ctx(), |ui| content(ui, shown)).map_or(Rect::NOTHING, |r| r.response.rect)
}

/// A dialog drawn with this content, and where it is.
fn dialog(ui: &Ui, add: impl FnOnce(&mut Ui)) -> Rect {
    Dialog::new("A").main("Go").id("still").show(ui.ctx(), |ui, _| add(ui));
    ui.ctx().memory(|m| m.area_rect(Id::unique(("kiln_dialog", "still")))).unwrap_or(Rect::NOTHING)
}

const CONTAINERS: &[(&str, Draw)] = &[
    ("window with a size", |ui, s| window(Window::new("A").default_size([400.0, 300.0]), ui, s)),
    ("window with a width", |ui, s| window(Window::new("A").default_width(400.0), ui, s)),
    ("window with no size", |ui, s| window(Window::new("A"), ui, s)),
    ("window with a least height", |ui, s| window(Window::new("A").min_height(420.0), ui, s)),
    ("fixed window", |ui, s| window(Window::new("A").title_bar(false).fixed_size([400.0, 300.0]), ui, s)),
    ("dialog", |ui, s| dialog(ui, |ui| content(ui, s))),
    ("panel", |ui, s| {
        let place = Rect::from_min_size(pos2(20.0, 20.0), vec2(300.0, 200.0));
        let mut part = ui.new_child(egui::UiBuilder::new().max_rect(place));
        still(&mut part, Id::unique("still"), Margin::ZERO, 0.0, |ui| content(ui, s));
        part.min_rect()
    }),
];

/// The sizes seen after opening: a still container has one.
fn sizes(first: usize, draw: Draw) -> Vec<Vec2> {
    let mut screen = Screen::new();
    let mut seen: Vec<Vec2> = Vec::new();
    let mut shown = Shown { page: first, message: false };
    let mut rect = Rect::NOTHING;
    let mut step = |screen: &mut Screen, shown: Shown, events: Vec<Event>, rect: &mut Rect| {
        *rect = screen.draw(events, |ui| draw(ui, shown));
        if screen.ctx.cumulative_frame_nr() as usize > OPENING + 1 && seen.last() != Some(&rect.size()) {
            seen.push(rect.size());
        }
    };
    for _ in 0..FRAMES {
        step(&mut screen, shown, vec![], &mut rect);
    }
    for at in [rect.center(), rect.right_bottom() - vec2(2.0, 2.0), rect.right_bottom(), pos2(1.0, 1.0)] {
        for _ in 0..OPENING {
            step(&mut screen, shown, vec![Event::PointerMoved(at)], &mut rect);
        }
    }
    for page in 0..4 {
        for message in [false, true] {
            shown = Shown { page, message };
            for _ in 0..FRAMES / 4 {
                step(&mut screen, shown, vec![], &mut rect);
            }
        }
    }
    seen
}

#[test]
fn nothing_resizes_itself() {
    let check = |name: &str, draw: Draw| {
        for first in 0..4 {
            let seen = sizes(first, draw);
            assert_eq!(seen.len(), 1, "{name}, opened on page {first}, changed size: {seen:?}");
            assert!(seen[0].x > 50.0 && seen[0].y > 50.0, "{name}: {seen:?}");
        }
    };
    // Each on its own thread: many frames of long pages.
    std::thread::scope(|threads| {
        for (name, draw) in CONTAINERS {
            threads.spawn(move || check(name, *draw));
        }
    });
}

/// The same content in egui's own window and panel does move, so the test above can fail.
#[test]
fn without_the_rule_they_do() {
    let plain: &[(&str, Draw)] = &[
        ("window", |ui, s| {
            egui::Window::new("A")
                .default_size([400.0, 300.0])
                .show(ui.ctx(), |ui| content(ui, s))
                .map_or(Rect::NOTHING, |r| r.response.rect)
        }),
        ("modal", |ui, s| egui::Modal::new(Id::unique("m")).show(ui.ctx(), |ui| content(ui, s)).response.rect),
        ("panel", |ui, s| egui::Panel::bottom("b").resizable(true).default_size(200.0).show(ui, |ui| content(ui, s)).response.rect),
    ];
    for (name, draw) in plain {
        assert!(sizes(0, *draw).len() > 1, "{name} stayed still: the content no longer tests anything");
    }
}

#[test]
fn a_measured_window_opens_with_all_its_content_in_view() {
    let mut screen = Screen::new();
    let mut footer = Rect::NOTHING;
    let mut rect = Rect::NOTHING;
    for _ in 0..FRAMES {
        rect = screen.draw(vec![], |ui| {
            let out = Window::new("A").show(ui.ctx(), |ui| {
                for i in 0..20 {
                    ui.label(format!("Row {i}"));
                }
                footer = ui.label("Footer").rect;
            });
            out.unwrap().response.rect
        });
    }
    assert!(rect.contains_rect(footer), "{footer:?} is outside {rect:?}");
    assert!(rect.bottom() - footer.bottom() < 30.0, "empty room under the content: {footer:?} in {rect:?}");
}

/// A list with a height of its own, and a picture wider than the window asked for: both count while it is measured.
#[test]
fn lists_and_wide_rows_count_in_the_size() {
    let mut screen = Screen::new();
    let (mut place, mut rect) = (Rect::NOTHING, Rect::NOTHING);
    for _ in 0..FRAMES {
        rect = screen.draw(vec![], |ui| {
            let out = Window::new("A").default_width(200.0).show(ui.ctx(), |ui| {
                ui.allocate_space(vec2(320.0, 200.0));
                for list in 0..2 {
                    egui::ScrollArea::vertical().id_salt(list).max_height(180.0).show(ui, |ui| {
                        (0..30).for_each(|i| drop(ui.label(format!("Row {i}"))));
                    });
                }
                place = ui.label("Last").rect;
            });
            out.unwrap().response.rect
        });
    }
    assert!(rect.width() >= 320.0, "{rect:?}");
    assert!(rect.contains_rect(place), "{place:?} is outside {rect:?}");
}

/// A click right after a window opened must land: its size and place are final on the third frame.
#[test]
fn an_opening_window_settles_at_once() {
    let mut screen = Screen::new();
    let mut seen = Vec::new();
    for _ in 0..FRAMES {
        seen.push(screen.draw(vec![], |ui| dialog(ui, |ui| content(ui, Shown::default()))));
    }
    assert!(seen[2..].iter().all(|r| *r == seen[FRAMES - 1]), "the first frames: {:?}", &seen[..8]);
}

#[test]
fn it_measures_again_when_it_opens_again() {
    let mut screen = Screen::new();
    let mut height = |rows: usize| {
        let mut rect = Rect::NOTHING;
        for open in [false, false, true, true, true, true, true, true] {
            rect = screen.draw(vec![], |ui| {
                if !open {
                    return Rect::NOTHING;
                }
                let rows = |ui: &mut Ui| (0..rows).for_each(|i| drop(ui.label(format!("Row {i}"))));
                Window::new("A").show(ui.ctx(), rows).unwrap().response.rect
            });
        }
        rect.height()
    };
    let (tall, short) = (height(20), height(2));
    assert!(short + 100.0 < tall, "{short} after {tall}");
}

#[test]
fn a_drag_resizes_it_and_the_size_stays() {
    let mut screen = Screen::new();
    let mut draw = |ui: &mut Ui| window(Window::new("A").default_pos([100.0, 100.0]).default_size([400.0, 300.0]), ui, Shown::default());
    let mut rect = Rect::NOTHING;
    for _ in 0..FRAMES {
        rect = screen.draw(vec![], &mut draw);
    }
    let before = rect.size();
    let (from, to) = (rect.right_bottom() - vec2(1.0, 1.0), rect.right_bottom() + vec2(79.0, 59.0));
    for events in [
        vec![Event::PointerMoved(from)],
        vec![],
        vec![button(from, true)],
        vec![Event::PointerMoved(from.lerp(to, 0.5))],
        vec![Event::PointerMoved(to)],
        vec![],
        vec![],
        vec![button(to, false)],
    ] {
        screen.draw(events, &mut draw);
    }
    rect = screen.draw(vec![], &mut draw);
    let grown = rect.size() - before;
    assert!((grown - vec2(80.0, 60.0)).abs().max_elem() < 3.0, "a drag of 80 x 60 changed the size by {grown:?}");
    for _ in 0..FRAMES {
        assert_eq!(screen.draw(vec![], &mut draw).size(), rect.size());
    }
}

/// Buttons and sliders inside a window are pressed all the time: only its edges resize it.
#[test]
fn a_press_inside_resizes_nothing() {
    let mut screen = Screen::new();
    let mut draw =
        |ui: &mut Ui| window(Window::new("A").id(Id::unique("A")).default_size([400.0, 300.0]), ui, Shown { page: 2, message: true });
    let mut rect = Rect::NOTHING;
    for _ in 0..FRAMES {
        rect = screen.draw(vec![], &mut draw);
    }
    let at = rect.center();
    for events in [vec![Event::PointerMoved(at)], vec![button(at, true)], vec![Event::PointerMoved(at + vec2(30.0, 40.0))], vec![]] {
        assert_eq!(screen.draw(events, &mut draw).size(), rect.size());
    }
    screen.draw(vec![button(at, false)], &mut draw);
    let by_hand = screen.ctx.data_mut(|d| d.get_persisted::<[f32; 2]>(Id::unique("A").with("kiln_size_by_hand")));
    assert_eq!(by_hand, None, "a press inside was kept as a size chosen by hand");
}

#[test]
fn folding_a_window_gives_its_size_back() {
    let mut screen = Screen::new();
    let mut draw = |ui: &mut Ui| window(Window::new("A").id(Id::unique("A")).default_size([400.0, 300.0]), ui, Shown::default());
    let mut settle = |screen: &mut Screen| (0..FRAMES).map(|_| screen.draw(vec![], &mut draw)).last().unwrap();
    let open = settle(&mut screen);
    let fold = |screen: &Screen, to: bool| {
        let mut state = CollapsingState::load(&screen.ctx, Id::unique("A").with("collapsing")).expect("a window that folds");
        state.set_open(to);
        state.store(&screen.ctx);
    };
    fold(&screen, false);
    let folded = settle(&mut screen);
    assert!(folded.height() < 60.0, "{folded:?}");
    fold(&screen, true);
    assert_eq!(settle(&mut screen).size(), open.size());
}

#[test]
fn another_density_measures_it_again() {
    let mut screen = Screen::new();
    let mut draw = |ui: &mut Ui| {
        let rows = |ui: &mut Ui| (0..10).for_each(|i| drop(ui.label(format!("Row {i}"))));
        Window::new("A").show(ui.ctx(), rows).unwrap().response.rect
    };
    let mut settle = |screen: &mut Screen| (0..FRAMES).map(|_| screen.draw(vec![], &mut draw)).last().unwrap().height();
    let tight = settle(&mut screen);
    Density::Large.apply(&screen.ctx);
    let wide = settle(&mut screen);
    assert!(wide > tight + 9.0, "{tight} became {wide}");
}

/// The main buttons are in view and can be clicked, however far the content above them grew.
#[test]
fn the_footer_stays_in_view() {
    let mut screen = Screen::new();
    let (mut place, mut clicks, mut under) = (Rect::NOTHING, 0, 0);
    let mut last = Rect::NOTHING;
    for frame in 0..FRAMES {
        let rows = if frame < FRAMES / 2 { 4 } else { 60 };
        let at = last.center();
        let events = match frame {
            100 => vec![Event::PointerMoved(at)],
            102 => vec![button(at, true)],
            104 => vec![button(at, false)],
            _ => vec![],
        };
        let rect = screen.draw(events, |ui| {
            let add = |ui: &mut Ui| {
                for i in 0..rows {
                    under += usize::from(Button::new(format!("Row {i}")).show(ui).clicked());
                }
                let out = footer(ui, |ui| Button::main("Save").show(ui));
                place = out.rect;
                clicks += usize::from(out.clicked());
            };
            Window::new("A").show(ui.ctx(), add).unwrap().response.rect
        });
        last = place;
        if frame > OPENING {
            assert!(rect.contains_rect(place), "frame {frame}: the button {place:?} is outside {rect:?}");
            assert!(rect.bottom() - place.bottom() < 20.0, "frame {frame}: {place:?} is not at the bottom of {rect:?}");
        }
    }
    assert_eq!((clicks, under), (1, 0), "a click on the button");
}

#[test]
fn the_buttons_of_a_dialog_stay_in_view() {
    let mut harness = harness(SCREEN, (4, 0, 0), |ui, (rows, under, answers): &mut (usize, usize, usize)| {
        let answer = Dialog::new("Pick").main("Go").show(ui.ctx(), |ui, _| {
            for i in 0..*rows {
                *under += usize::from(Button::new(format!("Row {i}")).show(ui).clicked());
            }
        });
        *answers += usize::from(answer == Answer::Main);
    });
    let before = harness.get_by_label("Go").rect();
    harness.state_mut().0 = 60;
    harness.run_steps(10);
    assert_eq!(harness.get_by_label("Go").rect(), before);
    harness.hover_at(before.center());
    harness.step();
    for pressed in [true, false] {
        harness.event(button(before.center(), pressed));
        harness.step();
    }
    assert_eq!(*harness.state(), (60, 0, 1));
}

#[test]
fn it_shrinks_with_kilns_window_and_comes_back() {
    let mut screen = Screen::new();
    let mut draw = |ui: &mut Ui| window(Window::new("A").default_size([600.0, 500.0]), ui, Shown::default());
    let mut size = |screen: &mut Screen, room: Vec2| {
        (0..FRAMES)
            .map(|_| {
                screen.size = room;
                screen.draw(vec![], &mut draw)
            })
            .last()
            .unwrap()
            .size()
    };
    let before = size(&mut screen, SCREEN);
    let small = size(&mut screen, vec2(500.0, 300.0));
    assert!(small.x <= 500.0 && small.y <= 300.0, "{small:?}");
    assert_eq!(size(&mut screen, SCREEN), before);
}

/// The help window once jumped to another size: it was closed and opened again by the keyboard while its edge was dragged.
#[test]
fn a_drag_from_before_a_window_opened_does_not_change_its_size() {
    let mut screen = Screen::new();
    let mut is_open = true;
    let mut step = |is_open: bool, events: Vec<Event>| {
        screen.draw(events, |ui| if is_open { window(Window::new("A").default_width(400.0), ui, Shown::default()) } else { Rect::NOTHING })
    };
    let mut rect = Rect::NOTHING;
    for _ in 0..OPENING {
        rect = step(is_open, vec![]);
    }
    let edge = rect.right_center();
    step(is_open, vec![Event::PointerMoved(edge)]);
    step(is_open, vec![Event::PointerMoved(edge), button(edge, true)]);
    let to = edge + vec2(60.0, 0.0);
    for _ in 0..OPENING {
        rect = step(is_open, vec![Event::PointerMoved(to)]);
    }
    assert!(rect.width() > 430.0, "the drag widens it: {rect:?}");
    is_open = false;
    for _ in 0..OPENING {
        step(is_open, vec![]);
    }
    is_open = true;
    let opened = step(is_open, vec![]);
    let let_go = step(is_open, vec![button(to, false)]);
    let later = step(is_open, vec![]);
    assert_eq!((opened.size(), let_go.size()), (rect.size(), rect.size()));
    assert_eq!(later.size(), rect.size());
}

#[test]
fn a_window_folds_with_kilns_thin_arrow() {
    let shapes = Screen::new().shapes(|ui| drop(Window::new("Export").show(ui.ctx(), |ui| ui.label("Picture"))));
    let arrows: Vec<_> =
        shapes.iter().filter_map(|s| if let Shape::Path(p) = s { Some(p) } else { None }).filter(|p| p.points.len() == 3).collect();
    assert_eq!(arrows.len(), 1);
    assert!(!arrows[0].closed && arrows[0].fill == Color32::TRANSPARENT, "{:?}", arrows[0]);
}

/// The inside of a window is a fold to egui, and a fold in a fold is a quiet row.
#[test]
fn a_fold_in_a_window_is_a_section_there() {
    use egui_kittest::kittest::Queryable;
    let test = harness(SCREEN, (), |ui, ()| {
        kiln_controls::Window::new("Around").show(ui.ctx(), |ui| {
            kiln_controls::Fold::new("Outer").starts_open(true).show(ui, |ui| {
                kiln_controls::Fold::new("Inner").show(ui, |_| ());
            });
        });
    });
    let high = |name: &str| test.get_by_label(name).rect().height();
    assert!(high("Outer") > high("Inner"), "{} and {}", high("Outer"), high("Inner"));
}
