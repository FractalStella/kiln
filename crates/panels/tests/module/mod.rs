//! A pretended module with panels, moved with a real pointer and keyboard.
#![allow(dead_code)]
#[path = "../../../controls/tests/common/mod.rs"]
pub mod common;

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Pos2, Rect, Ui, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kiln_look::Icon;
use kiln_panels::{Content, Layout, Node, Panel, Panels, Place, Side};

pub const SCREEN: Vec2 = vec2(1200.0, 800.0);

pub const LIST: [Panel; 7] = [
    Panel::new("brushes", "Brushes", Icon::Brush).tip("Every brush"),
    Panel::new("sizes", "Sizes", Icon::Sliders),
    Panel::new("colour", "Colour", Icon::Eyedropper).least(120.0).tight(90.0),
    Panel::new("swatches", "Swatches", Icon::Grid),
    Panel::new("layers", "Layers", Icon::Layers).least(100.0),
    Panel::new("frames", "Frames", Icon::Frames),
    Panel::new("filter", "Filter", Icon::Filter).card(240.0, 200.0),
];

pub fn start() -> Layout {
    Layout::new()
        .edge(Side::Left, 260.0, Node::dock(["brushes", "sizes"]))
        .edge(Side::Right, 344.0, Node::column([Node::dock(["colour", "swatches"]), Node::dock(["layers"])]))
        .edge(Side::Bottom, 120.0, Node::dock(["frames"]))
        .hide_at("filter", Place::With("layers".into()))
}

/// What the module draws, and what it was asked to draw.
#[derive(Default)]
pub struct Drawn {
    pub work: Rect2,
    pub panels: Vec<(String, Rect)>,
    pub without: Vec<&'static str>,
}

/// A rectangle that starts as nothing.
pub struct Rect2(pub Rect);
impl Default for Rect2 {
    fn default() -> Self {
        Rect2(Rect::NOTHING)
    }
}

impl Content for Drawn {
    fn work(&mut self, ui: &mut Ui) {
        self.work.0 = ui.max_rect();
    }
    fn panel(&mut self, ui: &mut Ui, panel: &str) {
        self.panels.push((panel.into(), ui.max_rect()));
        ui.label(format!("In {panel}"));
    }
    fn menu(&mut self, ui: &mut Ui, panel: &str) {
        if panel == "layers" {
            kiln_controls::menu::Item::new("Merge all").show(ui);
        }
    }
    fn count(&self, panel: &str) -> usize {
        if panel == "layers" { 120 } else { 0 }
    }
    fn shows(&self, panel: &str) -> bool {
        !self.without.contains(&panel)
    }
}

pub struct Module {
    pub panels: Panels,
    pub drawn: Drawn,
    /// Panels with a button in the bar at the top.
    pub buttons: Vec<&'static str>,
    pub kept: Option<&'static str>,
    /// Whether the menu of panels is in the bar.
    pub menu: bool,
    /// Whether another module is shown.
    pub away: bool,
}

impl Module {
    pub fn new() -> Self {
        Self::with(Panels::new(LIST, start()))
    }
    pub fn with(panels: Panels) -> Self {
        Module { panels, drawn: Drawn::default(), buttons: vec![], kept: None, menu: false, away: false }
    }
    fn show(&mut self, ui: &mut Ui) {
        self.drawn.panels.clear();
        if self.away {
            return;
        }
        if !self.buttons.is_empty() || self.menu {
            ui.horizontal(|ui| {
                for panel in &self.buttons {
                    let lit = self.panels.is_lit(panel);
                    let button = kiln_controls::Button::quiet(format!("Open {panel}")).chosen(lit).show(ui);
                    self.panels.opened_by(&button, panel);
                }
                if self.menu {
                    kiln_controls::Button::quiet("Panels").menu_that_stays(ui, |ui| self.panels.menu(ui));
                }
            });
        }
        if let Some(panel) = self.kept {
            self.panels.keep_in_sight(panel, egui::Align2::LEFT_TOP);
        }
        self.panels.show(ui, &mut self.drawn);
    }
}

pub type Test = Harness<'static, Module>;

/// The module on a screen.
pub fn screen(size: Vec2, module: Module) -> Test {
    let mut test = Harness::builder().with_size(size).with_step_dt(0.05).with_context_setup(kiln_look::apply).build_ui_state(
        |ui, module: &mut Module| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| module.show(ui));
        },
        module,
    );
    test.run_steps(4);
    test
}

pub fn move_to(test: &mut Test, at: Pos2) {
    test.event(Event::PointerMoved(at));
    test.step();
}

pub fn button(test: &mut Test, at: Pos2, pressed: bool) {
    test.event(common::button(at, pressed));
    test.step();
}

pub fn click(test: &mut Test, at: Pos2) {
    move_to(test, at);
    button(test, at, true);
    button(test, at, false);
    test.run_steps(2);
}

pub fn key(test: &mut Test, key: Key) {
    test.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    test.step();
    test.run_steps(2);
}

/// Where the tab with this name is.
pub fn tab(test: &Test, name: &str) -> Option<Rect> {
    test.query_all_by_role_and_label(Role::Tab, name).next().map(|node| node.rect())
}

/// Presses at `from` and moves to `to`, without letting go. The answer is where the panel would land.
pub fn drag(test: &mut Test, from: Pos2, to: Pos2, panel: &str) -> Option<Rect> {
    move_to(test, from);
    button(test, from, true);
    for step in 1..=4 {
        move_to(test, from + (to - from) * step as f32 / 4.0);
    }
    test.step();
    test.state().panels.place(panel)
}

/// Every panel is in one place, and only one.
pub fn none_lost(panels: &Panels) {
    let mut there = panels.layout().panels();
    there.sort();
    let mut all: Vec<&str> = LIST.iter().map(|panel| panel.id).collect();
    all.sort();
    assert_eq!(there, all, "{:?}", panels.layout());
}
