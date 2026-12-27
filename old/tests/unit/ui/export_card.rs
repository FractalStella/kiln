use super::*;
use eframe::egui::{Event, Key, Pos2, Rect, Vec2, pos2, vec2};

const SCREEN: Vec2 = vec2(1000.0, 700.0);

/// A top bar with only Export in it, at the right end.
struct Bar {
    ctx: egui::Context,
    nothing: bool,
    stays: bool,
    off: bool,
}

/// What the last frame drew.
#[derive(Default)]
struct Seen {
    pressed: bool,
    rows: Option<Rect>,
}

impl Bar {
    fn new() -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let me = Bar { ctx, nothing: false, stays: false, off: false };
        me.frame("a", vec![]);
        me.frame("a", vec![]);
        me
    }

    fn frame(&self, module: &str, events: Vec<Event>) -> Seen {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, ..Default::default() };
        let mut seen = Seen::default();
        theme::run_headless(&self.ctx, input, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let card = ExportCard::new(module, "").nothing_when(self.nothing, "Draw something first");
                seen.pressed |= card.show(ui, |ui, end| {
                    ui.label("a row");
                    seen.rows = Some(ui.min_rect());
                    end.main("Export it…");
                    end.off_when(self.off, "Not now");
                    if self.stays {
                        end.stays();
                    }
                });
            });
        });
        seen
    }

    fn click(&self, at: Pos2) -> Seen {
        let press =
            |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        self.frame("a", vec![Event::PointerMoved(at)]);
        self.frame("a", vec![press(true)]);
        self.frame("a", vec![press(false)])
    }

    /// Opens the card and answers where its rows are.
    fn opened(&self) -> Rect {
        open(&self.ctx, "a");
        self.frame("a", vec![]);
        self.frame("a", vec![]).rows.expect("the card is open")
    }

    /// The middle of the main button: it is the last thing in the card, at its right edge.
    fn main_button(&self) -> Pos2 {
        let area = self.ctx.memory(|m| m.areas().visible_layer_ids().into_iter().find(|l| l.order == egui::Order::Foreground));
        let rect = self.ctx.memory(|m| m.area_rect(area.expect("the card's area").id)).expect("the card is open");
        rect.max - Vec2::splat(size::INSET) - vec2(size::CONTROL, size::CONTROL / 2.0)
    }
}

#[test]
fn the_button_opens_the_card_and_closes_it_again() {
    let bar = Bar::new();
    let button = pos2(SCREEN.x - 40.0, 20.0);
    bar.click(button);
    assert!(is_open(&bar.ctx, "a") && bar.frame("a", vec![]).rows.is_some());
    bar.click(button);
    assert!(!is_open(&bar.ctx, "a") && bar.frame("a", vec![]).rows.is_none());
}

#[test]
fn the_card_stays_in_the_window_and_closes_on_esc_or_a_press_beside_it() {
    let bar = Bar::new();
    let rows = bar.opened();
    assert!(rows.left() > 0.0 && rows.right() < SCREEN.x, "{rows}");
    let esc = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    bar.frame("a", vec![esc]);
    assert!(!is_open(&bar.ctx, "a"));
    bar.opened();
    bar.click(pos2(40.0, SCREEN.y - 40.0));
    assert!(!is_open(&bar.ctx, "a"));
}

#[test]
fn the_main_button_answers_once_and_closes_the_card_unless_it_stays() {
    let mut bar = Bar::new();
    bar.opened();
    assert!(bar.click(bar.main_button()).pressed);
    assert!(!is_open(&bar.ctx, "a") && !bar.frame("a", vec![]).pressed);
    bar.stays = true;
    bar.opened();
    assert!(bar.click(bar.main_button()).pressed && is_open(&bar.ctx, "a"));
    bar.off = true;
    bar.frame("a", vec![]);
    assert!(!bar.click(bar.main_button()).pressed, "a greyed button does nothing");
}

#[test]
fn with_nothing_to_export_no_settings_are_drawn() {
    let mut bar = Bar::new();
    bar.nothing = true;
    open(&bar.ctx, "a");
    bar.frame("a", vec![]);
    let seen = bar.frame("a", vec![]);
    assert!(is_open(&bar.ctx, "a") && seen.rows.is_none() && !seen.pressed);
}

#[test]
fn another_module_closes_the_card() {
    let bar = Bar::new();
    bar.opened();
    assert!(bar.frame("b", vec![]).rows.is_none());
    bar.frame("b", vec![]);
    assert!(bar.frame("a", vec![]).rows.is_none(), "it does not come back with the module");
}

#[test]
fn a_format_that_cannot_be_exported_gives_way_to_one_that_can() {
    let list = |off: bool| [Format::new(0, "GIF", "").off_when(off, "Nothing moves"), Format::new(1, "PNG", ""), Format::new(2, "PSD", "")];
    assert_eq!(in_use(&0, &list(false)), 0);
    assert_eq!(in_use(&0, &list(true)), 1, "the first that works");
    assert_eq!(in_use(&2, &list(true)), 2, "the user's own pick");
    assert_eq!(in_use(&9, &list(false)), 0, "a kind that is gone");
}

/// Export is one button in one place: only the card draws it. The hidden modules still have it in their own bars, until
/// their tasks in the UI plan.
#[test]
fn only_the_card_draws_an_export_button() {
    let mut own = vec![];
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut folders = vec![src.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let file = path.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
            let module = file.strip_prefix("modules/").and_then(|f| f.split('/').next()).unwrap_or_default();
            if !file.ends_with(".rs") || file == "ui/export_card.rs" || crate::suite::hidden(module) {
                continue;
            }
            let text: String = std::fs::read_to_string(&path).unwrap().split_whitespace().collect();
            if text.contains("primary_button(ui,\"export\",\"Export\"") {
                own.push(file);
            }
        }
    }
    assert!(own.is_empty(), "draw these with ui::export_card from Tab::bar_end: {own:?}");
}

#[test]
fn a_quiet_export_button_is_not_filled() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let out = theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
        ExportCard::new("a", "").quiet().show(ui, |_, _| {});
    });
    let filled = |c: &egui::epaint::ClippedShape| matches!(&c.shape, egui::Shape::Rect(r) if r.fill == theme::ACCENT_FILL);
    assert!(!out.shapes.iter().any(filled));
}
