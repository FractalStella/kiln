use super::super::PanelTab;
use super::super::host::Content;
use super::super::tree::{Node, Side};
use super::*;
use crate::theme;
use eframe::egui::{Event, Key, Pos2, Vec2, pos2};

const SCREEN: Vec2 = vec2(1600.0, 900.0);
const WIDTH: f32 = 300.0;
/// Two samples: a short card and one with more rows.
const SAMPLES: [(&str, PanelTab<'static>); 2] = [
    ("colour", PanelTab { glyph: "paint", name: "Colour", colour: theme::TEXT }),
    ("checker", PanelTab { glyph: "check", name: "Checker", colour: theme::TEXT }),
];

fn rows(ui: &mut egui::Ui, panel: &str) {
    for i in 0..if panel == "colour" { 3 } else { 9 } {
        ui.label(format!("{panel} row {i}"));
    }
}

/// Where the buttons and bodies were drawn in the last frame.
#[derive(Default)]
struct Seen {
    buttons: Vec<Rect>,
    cards: Vec<(String, Rect)>,
    panels: Vec<(String, Rect)>,
    /// Whether Esc was there to read before and after the cards were drawn.
    esc_before: bool,
    esc_after: bool,
}

impl Content for Seen {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        self.panels.push((panel.to_string(), ui.max_rect()));
        scrolled(ui, |ui| rows(ui, panel));
    }
}

/// A module whose tool bar has a button for each sample.
struct Module {
    ctx: egui::Context,
    /// How many of the buttons are drawn.
    buttons: usize,
    /// Whether the docks are hidden (Tab).
    hidden: bool,
    /// Whether the buttons are `home_button`s.
    home: bool,
}

impl Module {
    fn new() -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let me = Module { ctx, buttons: SAMPLES.len(), hidden: false, home: false };
        me.frame(vec![]);
        me.frame(vec![]);
        me
    }

    fn frame(&self, events: Vec<Event>) -> Seen {
        let host = Host { module: "popouts", panels: &SAMPLES, column: size::DOCK_MEDIUM, row: size::DOCK_BOTTOM, fixed: 0.0 };
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, ..Default::default() };
        let mut seen = Seen::default();
        theme::run_headless(&self.ctx, input, |ui| {
            // A frame may take more than one pass: the last one counts, but only the first gets the keys.
            seen = Seen { esc_before: seen.esc_before, esc_after: seen.esc_after, ..Default::default() };
            let ctx = ui.ctx().clone();
            let outs = SAMPLES.map(|s| Popout { host: &host, panel: s.0, width: WIDTH });
            ui.horizontal(|ui| {
                ui.add_space(SCREEN.x / 2.0);
                for (s, out) in SAMPLES.iter().zip(&outs).take(self.buttons) {
                    let r = theme::btn(ui, s.1.name);
                    seen.buttons.push(r.rect);
                    if self.home {
                        out.home_button(&r, Tree::default);
                    } else {
                        out.button(&r, Tree::default);
                    }
                }
            });
            seen.esc_before |= theme::esc_pressed(&ctx);
            for out in &outs {
                out.show(&ctx, Tree::default, |ui| {
                    seen.cards.push((out.panel.to_string(), ui.max_rect()));
                    rows(ui, out.panel);
                });
            }
            seen.esc_after |= theme::esc_pressed(&ctx);
            host.show(ui, Tree::default, self.hidden, &mut seen);
        });
        seen
    }

    fn press(&self, at: Pos2, pressed: bool) -> Seen {
        self.frame(vec![Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }])
    }

    fn click(&self, at: Pos2) -> Seen {
        self.frame(vec![Event::PointerMoved(at)]);
        self.press(at, true);
        self.press(at, false);
        self.frame(vec![])
    }

    fn click_button(&self, i: usize) -> Seen {
        let at = self.frame(vec![]).buttons[i].center();
        self.click(at)
    }

    /// Picks up what is at `from` and holds it over `to`.
    fn drag(&self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.press(from, true);
        for t in [0.2, 0.5, 0.8, 1.0] {
            self.frame(vec![Event::PointerMoved(from + (to - from) * t)]);
        }
    }

    fn press_key(&self, key: Key) -> Seen {
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }])
    }

    fn key(&self, key: Key) -> Seen {
        self.press_key(key);
        self.frame(vec![])
    }

    fn tree(&self) -> Tree {
        host::read(&self.ctx, "popouts", Tree::default)
    }
}

/// The first tab of a card or float at `at`.
fn tab_at(at: Pos2) -> Pos2 {
    at + vec2(size::INSET + size::GAP_M, size::HEADER / 2.0)
}

/// The top left corner and the pin of a card whose body is `body`.
fn card_corner(body: Rect) -> Pos2 {
    body.min - vec2(size::INSET, size::GAP_S + size::HEADER)
}

fn pin_of(body: Rect) -> Pos2 {
    card_corner(body) + vec2(WIDTH - size::INSET - size::CONTROL / 2.0, size::HEADER / 2.0)
}

fn names(drawn: &[(String, Rect)]) -> Vec<&str> {
    drawn.iter().map(|d| d.0.as_str()).collect()
}

#[test]
fn both_samples_open_from_their_button_and_close_with_esc() {
    for (i, (panel, _)) in SAMPLES.iter().enumerate() {
        let m = Module::new();
        let seen = m.click_button(i);
        assert_eq!((names(&seen.cards), seen.panels.len()), (vec![*panel], 0));
        assert!(seen.cards[0].1.top() > seen.buttons[i].bottom(), "it hangs under its button");
        assert!(m.key(Key::Escape).cards.is_empty(), "{panel}: Esc closes it");
        assert_eq!(m.tree(), Tree::default(), "a card that was not pinned leaves no trace");
    }
}

#[test]
fn both_samples_pin_float_dock_and_close_from_their_button() {
    for (i, (panel, _)) in SAMPLES.iter().enumerate() {
        let m = Module::new();
        let body = m.click_button(i).cards[0].1;
        let seen = m.click(pin_of(body));
        assert_eq!((seen.cards.len(), names(&seen.panels)), (0, vec![*panel]), "the pin makes it a panel");
        let float = m.tree().floats[0].rect;
        let corner = card_corner(body);
        assert!((pos2(float[0], float[1]) - corner).length() < 4.0, "it stays where it was: {float:?}, card at {corner:?}");
        assert_eq!(names(&m.key(Key::Escape).panels), [*panel], "a pinned panel stays on Esc");
        // It opened close under the top edge: a click on its header or its fold arrow must not dock it there.
        let header = pos2(float[0] + WIDTH / 2.0, float[1] + size::HEADER / 2.0);
        m.click(header);
        // Nor a long press: egui calls it a drag after 0.8 seconds (a frame here is 1/60).
        m.press(header, true);
        for _ in 0..60 {
            m.frame(vec![]);
        }
        m.press(header, false);
        m.frame(vec![]);
        assert_eq!(m.tree().floats[0].rect, float);
        let arrow = pos2(float[0] + float[2] - size::INSET - size::CONTROL / 2.0, float[1] + size::HEADER / 2.0);
        assert!(m.click(arrow).panels.is_empty(), "folded");
        assert_eq!(
            names(&m.click(pos2(float[0] + size::DOCK_MEDIUM.min.min(float[2]) - size::INSET - size::CONTROL / 2.0, arrow.y)).panels),
            [*panel]
        );
        assert_eq!(m.tree().floats[0].rect, float);

        // Dragged to the right edge it docks there.
        let edge = pos2(SCREEN.x - 4.0, SCREEN.y / 2.0);
        m.drag(tab_at(pos2(float[0], float[1])), edge);
        m.press(edge, false);
        m.frame(vec![]);
        let tree = m.tree();
        assert_eq!((tree.floats.len(), tree.edge(Side::Right).map(Node::names)), (0, Some(vec![panel.to_string()])));

        // Its button closes the panel, and the next click opens the card again.
        assert!(m.click_button(i).panels.is_empty());
        assert_eq!(names(&m.click_button(i).cards), [*panel]);
    }
}

#[test]
fn dragging_the_header_of_a_card_floats_it_and_one_drag_can_dock_it() {
    let m = Module::new();
    let from = tab_at(card_corner(m.click_button(0).cards[0].1));
    let to = pos2(400.0, 500.0);
    m.drag(from, to);
    m.press(to, false);
    m.frame(vec![]);
    let at = m.tree().floats[0].rect;
    assert!((tab_at(pos2(at[0], at[1])) - to).length() < 12.0, "it follows the pointer: {at:?}");

    let m = Module::new();
    let from = tab_at(card_corner(m.click_button(1).cards[0].1));
    let edge = pos2(SCREEN.x - 4.0, SCREEN.y / 2.0);
    m.drag(from, edge);
    m.press(edge, false);
    m.frame(vec![]);
    assert_eq!(m.tree().edge(Side::Right).map(Node::names), Some(vec!["checker".to_string()]));
}

#[test]
fn the_button_brings_back_a_folded_panel_before_it_closes_it() {
    let m = Module::new();
    let body = m.click_button(0).cards[0].1;
    m.click(pin_of(body));
    let mut tree = m.tree();
    if let Some(Node::Tabs { folded, .. }) = tree.group_mut("colour") {
        *folded = true;
    }
    host::write(&m.ctx, "popouts", &tree);
    assert!(m.frame(vec![]).panels.is_empty());
    assert_eq!(names(&m.click_button(0).panels), ["colour"]);
    assert!(m.click_button(0).panels.is_empty());
}

#[test]
fn a_card_closes_on_a_press_outside_and_with_its_button() {
    let m = Module::new();
    m.click_button(0);
    assert!(m.click(pos2(200.0, 700.0)).cards.is_empty());
    assert_eq!(names(&m.click_button(0).cards), ["colour"]);
    assert_eq!(names(&m.click_button(1).cards), ["checker"], "one card at a time");
    let without = Module { ctx: m.ctx.clone(), buttons: 0, hidden: false, home: false };
    assert!(without.frame(vec![]).cards.is_empty(), "the button went with its tool");
}

#[test]
fn the_empty_part_of_the_header_floats_a_card_too() {
    let m = Module::new();
    let from = card_corner(m.click_button(0).cards[0].1) + vec2(WIDTH / 2.0, size::HEADER / 2.0);
    let to = pos2(400.0, 500.0);
    m.drag(from, to);
    m.press(to, false);
    m.frame(vec![]);
    assert_eq!(m.tree().floats.len(), 1);
}

#[test]
fn with_the_docks_hidden_it_is_only_a_card() {
    let mut m = Module::new();
    let body = m.click_button(0).cards[0].1;
    m.click(pin_of(body));
    m.hidden = true;
    m.frame(vec![]);
    // Pinned before the docks were hidden: the button still shows its settings, and leaves the panel where it was.
    let body = m.click_button(0).cards[0].1;
    let before = m.tree();
    assert_eq!(names(&m.click(pin_of(body)).cards), ["colour"], "there is no pin to press");
    assert!(m.key(Key::Escape).cards.is_empty());
    assert_eq!(m.tree(), before);
}

#[test]
fn the_button_closes_a_panel_open_from_an_icon_strip_however_slow_the_click() {
    let m = Module::new();
    let mut tree = Tree::default();
    tree.set_edge(Side::Right, Node::tabs(&["colour"]), size::DOCK_SIDE.default);
    host::write(&m.ctx, "popouts", &tree);
    super::super::adaptive::set_fit(&m.ctx, super::super::adaptive::Fit::Strips);
    m.frame(vec![]);
    assert_eq!(names(&m.click_button(0).panels), ["colour"], "its strip card opens");
    let at = m.frame(vec![Event::PointerMoved(Pos2::ZERO)]).buttons[0].center();
    m.frame(vec![Event::PointerMoved(at)]);
    m.press(at, true);
    for _ in 0..6 {
        m.frame(vec![]);
    }
    m.press(at, false);
    assert!(m.frame(vec![]).panels.is_empty());
    assert!(!m.tree().shown("colour"));
}

#[test]
fn the_esc_that_closes_a_card_does_nothing_else() {
    let m = Module::new();
    m.click_button(0);
    let seen = m.press_key(Key::Escape);
    assert_eq!((seen.esc_before, seen.esc_after), (true, false), "the card takes it");
    m.frame(vec![]);
    let seen = m.press_key(Key::Escape);
    assert_eq!((seen.esc_before, seen.esc_after), (true, true), "with no card open the work area gets it");
}

#[test]
fn a_home_button_never_shuts_its_panel() {
    let mut m = Module::new();
    m.home = true;
    let body = m.click_button(0).cards[0].1;
    m.click(pin_of(body));
    assert_eq!(names(&m.click_button(0).panels), [SAMPLES[0].0]);
    assert_eq!(names(&m.click_button(0).panels), [SAMPLES[0].0]);
}
