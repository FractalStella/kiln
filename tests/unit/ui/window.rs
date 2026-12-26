//! No window, modal, drop-down or docked panel resizes itself: untouched for 120 frames, under the pointer, on another
//! page and with a long message its size stays the same to the pixel. `Window::show` and `still` also panic on a size
//! that changes by itself, so every other test that opens a window checks this too.
use super::*;
use eframe::egui::{Event, Modifiers, PointerButton, RawInput, Rect, pos2};

const FRAMES: usize = 120;
/// Frames in which a size may still be measured.
const OPENING: usize = 4;
const SCREEN: Vec2 = vec2(1024.0, 700.0);

/// What a window shows: a page, and a message under it.
#[derive(Clone, Copy, Default)]
struct Shown {
    page: usize,
    message: bool,
}

/// Content that breaks egui's own window: page 1 fills the height it is given and adds a footer under it, page 2 is far
/// taller than the screen, page 3 grows by a row on every frame.
fn content(ui: &mut Ui, shown: Shown, frame: usize) {
    ui.label("Title row");
    let rows = match shown.page {
        0 => 3,
        1 => {
            ui.allocate_space(ui.available_size());
            1
        }
        2 => 200,
        _ => frame,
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

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

struct Screen {
    ctx: Context,
    frame: usize,
}

impl Screen {
    fn new() -> Self {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        Self { ctx, frame: 0 }
    }

    /// Draws one frame and gives the size `draw` answers with.
    fn draw(&mut self, size: Vec2, events: Vec<Event>, draw: &mut dyn FnMut(&mut Ui, usize) -> Rect) -> Rect {
        self.frame += 1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(self.frame as f64 / 60.0),
            events,
            ..Default::default()
        };
        let frame = self.frame;
        let mut rect = Rect::NOTHING;
        let _ = self.ctx.run_ui(input, |ui| rect = draw(ui, frame));
        rect
    }
}

type Draw = fn(&mut Ui, Shown, usize) -> Rect;

fn window(window: Window<'_>, ui: &Ui, shown: Shown, frame: usize) -> Rect {
    window.show(ui.ctx(), |ui| content(ui, shown, frame)).map_or(Rect::NOTHING, |r| r.response.rect)
}

/// A dialog drawn with this content, and where it is.
fn dialog(ui: &Ui, add: impl FnOnce(&mut Ui)) -> Rect {
    crate::ui::dialog::Dialog::new("A").main("Go").id("still").show(ui.ctx(), |ui, _| add(ui));
    ui.ctx().memory(|m| m.area_rect(Id::unique(("kiln_dialog", "still")))).unwrap_or(Rect::NOTHING)
}

const CONTAINERS: &[(&str, Draw)] = &[
    ("window with a size", |ui, s, f| window(Window::new("A").default_size([400.0, 300.0]), ui, s, f)),
    ("window with a width", |ui, s, f| window(Window::new("A").default_width(400.0), ui, s, f)),
    ("window with no size", |ui, s, f| window(Window::new("A"), ui, s, f)),
    ("window with a least height", |ui, s, f| window(Window::new("A").min_height(420.0), ui, s, f)),
    ("fixed window", |ui, s, f| window(Window::new("A").title_bar(false).fixed_size([400.0, 300.0]), ui, s, f)),
    ("dialog", |ui, s, f| dialog(ui, |ui| content(ui, s, f))),
    ("drop-down panel", |ui, s, f| {
        let mut rect = Rect::NOTHING;
        crate::ui::dock::drop_panel(
            ui.ctx(),
            "d",
            Rect::from_min_size(pos2(20.0, 20.0), vec2(80.0, 20.0)),
            300.0,
            egui::Margin::ZERO,
            0.0,
            |ui| {
                rect = ui.clip_rect();
                content(ui, s, f);
            },
        );
        rect
    }),
    ("bottom panel", |ui, s, f| {
        let panel = egui::Panel::bottom("b").resizable(true).default_size(200.0).size_range(100.0..=600.0);
        panel.show_still(ui, |ui| content(ui, s, f)).response.rect
    }),
    ("side panel", |ui, s, f| {
        egui::Panel::right("r").resizable(true).default_size(260.0).show_still(ui, |ui| content(ui, s, f)).response.rect
    }),
];

/// The sizes seen after opening: a still container has one.
fn sizes(first: usize, draw: Draw) -> Vec<Vec2> {
    let mut screen = Screen::new();
    let mut seen: Vec<Vec2> = Vec::new();
    let mut shown = Shown { page: first, message: false };
    let mut rect = Rect::NOTHING;
    let mut step = |screen: &mut Screen, shown: Shown, events: Vec<Event>, rect: &mut Rect| {
        *rect = screen.draw(SCREEN, events, &mut |ui, f| draw(ui, shown, f));
        if screen.frame > OPENING && seen.last() != Some(&rect.size()) {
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
    for (name, draw) in CONTAINERS {
        for first in 0..4 {
            let seen = sizes(first, *draw);
            assert_eq!(seen.len(), 1, "{name}, opened on page {first}, changed size: {seen:?}");
            assert!(seen[0].x > 50.0 && seen[0].y > 50.0, "{name}: {seen:?}");
        }
    }
}

/// The same content in egui's own window and panel does move, so the test above can fail.
#[test]
fn without_the_rule_they_do() {
    let plain: &[(&str, Draw)] = &[
        ("window", |ui, s, f| {
            egui::Window::new("A")
                .default_size([400.0, 300.0])
                .show(ui.ctx(), |ui| content(ui, s, f))
                .map_or(Rect::NOTHING, |r| r.response.rect)
        }),
        ("modal", |ui, s, f| egui::Modal::new(Id::unique("m")).show(ui.ctx(), |ui| content(ui, s, f)).response.rect),
        ("panel", |ui, s, f| egui::Panel::bottom("b").resizable(true).default_size(200.0).show(ui, |ui| content(ui, s, f)).response.rect),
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
        rect = screen.draw(SCREEN, vec![], &mut |ui, _| {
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
        rect = screen.draw(SCREEN, vec![], &mut |ui, _| {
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
        seen.push(screen.draw(SCREEN, vec![], &mut |ui, f| dialog(ui, |ui| content(ui, Shown::default(), f))));
    }
    assert!(seen[2..].iter().all(|r| *r == seen[FRAMES - 1]), "the first frames: {:?}", &seen[..8]);
}

#[test]
fn it_measures_again_when_it_opens_again() {
    let mut screen = Screen::new();
    let mut height = |rows: usize| {
        let mut rect = Rect::NOTHING;
        for open in [false, false, true, true, true, true, true, true] {
            rect = screen.draw(SCREEN, vec![], &mut |ui, _| {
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
    let mut draw =
        |ui: &mut Ui, f: usize| window(Window::new("A").default_pos([100.0, 100.0]).default_size([400.0, 300.0]), ui, Shown::default(), f);
    let mut rect = Rect::NOTHING;
    for _ in 0..FRAMES {
        rect = screen.draw(SCREEN, vec![], &mut draw);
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
        screen.draw(SCREEN, events, &mut draw);
    }
    rect = screen.draw(SCREEN, vec![], &mut draw);
    let grown = rect.size() - before;
    assert!((grown - vec2(80.0, 60.0)).abs().max_elem() < 3.0, "a drag of 80 x 60 changed the size by {grown:?}");
    for _ in 0..FRAMES {
        assert_eq!(screen.draw(SCREEN, vec![], &mut draw).size(), rect.size());
    }
}

/// Buttons and sliders inside a window are pressed all the time: only its edges resize it.
#[test]
fn a_press_inside_resizes_nothing() {
    let mut screen = Screen::new();
    let mut draw = |ui: &mut Ui, f: usize| {
        window(Window::new("A").id(Id::unique("A")).default_size([400.0, 300.0]), ui, Shown { page: 2, message: true }, f)
    };
    let mut rect = Rect::NOTHING;
    for _ in 0..FRAMES {
        rect = screen.draw(SCREEN, vec![], &mut draw);
    }
    let at = rect.center();
    for events in [vec![Event::PointerMoved(at)], vec![button(at, true)], vec![Event::PointerMoved(at + vec2(30.0, 40.0))], vec![]] {
        assert_eq!(screen.draw(SCREEN, events, &mut draw).size(), rect.size());
    }
    screen.draw(SCREEN, vec![button(at, false)], &mut draw);
    let by_hand = screen.ctx.data_mut(|d| d.get_persisted::<[f32; 2]>(Id::unique("A").with("kiln_size_by_hand")));
    assert_eq!(by_hand, None, "a press inside was kept as a size chosen by hand");
}

#[test]
fn folding_a_window_gives_its_size_back() {
    let mut screen = Screen::new();
    let mut draw =
        |ui: &mut Ui, f: usize| window(Window::new("A").id(Id::unique("A")).default_size([400.0, 300.0]), ui, Shown::default(), f);
    let mut settle = |screen: &mut Screen| (0..FRAMES).map(|_| screen.draw(SCREEN, vec![], &mut draw)).last().unwrap();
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
    let mut draw = |ui: &mut Ui, _: usize| {
        let rows = |ui: &mut Ui| (0..10).for_each(|i| drop(ui.label(format!("Row {i}"))));
        Window::new("A").show(ui.ctx(), rows).unwrap().response.rect
    };
    let mut settle = |screen: &mut Screen| (0..FRAMES).map(|_| screen.draw(SCREEN, vec![], &mut draw)).last().unwrap().height();
    let tight = settle(&mut screen);
    screen.ctx.all_styles_mut(|s| s.spacing.item_spacing.y += 10.0);
    let wide = settle(&mut screen);
    assert!((wide - tight - 90.0).abs() < 12.0, "{tight} became {wide}");
}

/// The main buttons are in view and can be clicked, however far the content above them grew.
#[test]
fn the_footer_stays_in_view() {
    for in_dialog in [false, true] {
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
            let rect = screen.draw(SCREEN, events, &mut |ui, _| {
                let add = |ui: &mut Ui| {
                    for i in 0..rows {
                        under += usize::from(crate::theme::btn(ui, &format!("Row {i}")).clicked());
                    }
                    let out = footer(ui, |ui| crate::theme::btn(ui, "Save"));
                    place = out.rect;
                    clicks += usize::from(out.clicked());
                };
                if in_dialog { dialog(ui, add) } else { Window::new("A").show(ui.ctx(), add).unwrap().response.rect }
            });
            last = place;
            if frame > OPENING {
                assert!(rect.contains_rect(place), "frame {frame}: the button {place:?} is outside {rect:?}");
                assert!(rect.bottom() - place.bottom() < 20.0, "frame {frame}: {place:?} is not at the bottom of {rect:?}");
            }
        }
        assert_eq!((clicks, under), (1, 0), "a click on the button (dialog: {in_dialog})");
    }
}

#[test]
fn it_shrinks_with_kilns_window_and_comes_back() {
    let mut screen = Screen::new();
    let mut draw = |ui: &mut Ui, f: usize| window(Window::new("A").default_size([600.0, 500.0]), ui, Shown::default(), f);
    let mut size = |screen: &mut Screen, room: Vec2| (0..FRAMES).map(|_| screen.draw(room, vec![], &mut draw)).last().unwrap().size();
    let before = size(&mut screen, SCREEN);
    let small = size(&mut screen, vec2(500.0, 300.0));
    assert!(small.x <= 500.0 && small.y <= 300.0, "{small:?}");
    assert_eq!(size(&mut screen, SCREEN), before);
}

fn sources(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            let name = path.to_string_lossy().replace('\\', "/");
            out.push((name, std::fs::read_to_string(&path).unwrap()));
        }
    }
}

/// Every window and every panel with a size of its own goes through the rule.
#[test]
fn every_window_and_panel_is_on_the_rule() {
    let mut files = Vec::new();
    sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let mut wrong = Vec::new();
    for (name, text) in files.iter().filter(|(name, _)| !name.ends_with("src/ui/window.rs")) {
        for own in ["egui::Window::new(", "egui::Modal::new("] {
            if text.contains(own) {
                wrong.push(format!("{name}: {own}) instead of crate::ui::window"));
            }
        }
        // Imported, it would be spelled without `egui::`.
        for import in text.split(';').filter_map(|s| Some(s.split_once("use ")?.1)) {
            let from_egui = import.starts_with("egui::") || import.starts_with("eframe::");
            if from_egui && import.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "Window" || w == "Modal") {
                wrong.push(format!("{name}: imports egui's own window instead of crate::ui::window"));
            }
        }
        for start in ["egui::Panel::left(", "egui::Panel::right(", "egui::Panel::top(", "egui::Panel::bottom(", "dock::side_panel("] {
            for (at, _) in text.match_indices(start) {
                let Some((chain, shown)) = text[at..].split_once(".show") else { continue };
                let sized = start == "dock::side_panel(" || chain.contains(".default_size(") || chain.contains(".resizable(true)");
                // The statement ends before a `;`: past it the `.show` belongs to something else.
                if !sized || chain.contains(';') {
                    continue;
                }
                let head: String = shown.chars().take(120).collect();
                if !head.starts_with("_still(") && !head.contains("fixed_panel(") {
                    let line = text[..at].lines().count();
                    wrong.push(format!("{name}:{line}: a panel shown with .show(: use .show_still( (crate::ui::window::StillPanel)"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "these can resize themselves:\n{}", wrong.join("\n"));
}

/// The help window once jumped to another size: it was closed and opened again by the keyboard while its edge was dragged.
#[test]
fn a_drag_from_before_a_window_opened_does_not_change_its_size() {
    let mut screen = Screen::new();
    let mut is_open = true;
    let mut step = |is_open: bool, events: Vec<Event>| {
        screen.draw(SCREEN, events, &mut |ui, f| {
            if is_open { window(Window::new("A").default_width(400.0), ui, Shown::default(), f) } else { Rect::NOTHING }
        })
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
