//! A pretended project on a pretended screen, with a pretended mouse and keyboard.
use super::common::harness;
use super::project::Project;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kiln_nodes::board::{Board, Place};
use kiln_nodes::wires::Wire;

pub const SCREEN: Vec2 = vec2(1200.0, 800.0);

pub struct Desk<'a>(pub Harness<'a, Project>);

impl Desk<'_> {
    pub fn new(project: Project) -> Self {
        Desk(harness(SCREEN, project, |ui, project: &mut Project| project.show(ui)))
    }
    pub fn project(&mut self) -> &mut Project {
        self.0.state_mut()
    }
    pub fn at(&self, place: Place) -> Rect {
        self.0.state().view.place_of(place).expect("it is on the board")
    }
    /// The name above a canvas.
    pub fn name(&self, canvas: Place) -> Pos2 {
        self.at(canvas).left_top() + vec2(14.0, -12.0)
    }
    /// The title of a node.
    pub fn head(&self, node: Place) -> Pos2 {
        let at = self.at(node);
        at.center_top() + vec2(0.0, at.width() * 0.05)
    }
    pub fn steps(&mut self, count: usize) {
        self.0.run_steps(count);
    }
    pub fn button(&mut self, button: PointerButton, at: Pos2, pressed: bool, modifiers: Modifiers) {
        self.0.event(Event::PointerButton { pos: at, button, pressed, modifiers });
        self.steps(1);
    }
    pub fn move_to(&mut self, at: Pos2) {
        self.0.event(Event::PointerMoved(at));
        self.steps(2);
    }
    /// Presses, and goes on to each of these places.
    pub fn hold(&mut self, way: &[Pos2]) {
        self.move_to(way[0]);
        self.button(PointerButton::Primary, way[0], true, Modifiers::NONE);
        for at in &way[1..] {
            self.move_to(*at);
        }
    }
    pub fn let_go(&mut self, at: Pos2) {
        self.button(PointerButton::Primary, at, false, Modifiers::NONE);
        self.steps(3);
    }
    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.hold(&[from, from + (to - from) * 0.5, to]);
        self.let_go(to);
    }
    pub fn click_with(&mut self, button: PointerButton, at: Pos2, modifiers: Modifiers) {
        // Long enough after the last one not to be a double click.
        self.steps(12);
        self.move_to(at);
        self.0.event(Event::ModifiersChanged(modifiers));
        self.button(button, at, true, modifiers);
        self.button(button, at, false, modifiers);
        self.0.event(Event::ModifiersChanged(Modifiers::NONE));
        self.steps(3);
    }
    pub fn click(&mut self, at: Pos2) {
        self.click_with(PointerButton::Primary, at, Modifiers::NONE);
    }
    pub fn double_click(&mut self, at: Pos2) {
        self.steps(12);
        self.move_to(at);
        for pressed in [true, false, true, false] {
            self.button(PointerButton::Primary, at, pressed, Modifiers::NONE);
        }
        self.steps(3);
    }
    pub fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.0.key_press_modifiers(modifiers, key);
        self.steps(3);
    }
    pub fn type_in(&mut self, words: &str) {
        self.0.event(Event::Text(words.into()));
        self.steps(2);
        self.key(Modifiers::NONE, Key::Enter);
    }
    pub fn press(&mut self, name: &str) {
        let at = self.0.get_all_by_label(name).next().expect(name).rect().center();
        self.click(at);
    }
    /// Where something with this name is on the screen.
    pub fn place_of(&self, name: &str) -> Pos2 {
        self.0.get_all_by_label(name).next().expect(name).rect().center()
    }
    pub fn has(&self, name: &str) -> bool {
        self.0.query_all_by_label(name).next().is_some()
    }
    pub fn wires(&mut self) -> Vec<Wire> {
        self.project().change(|whole| whole.wires())
    }
    pub fn joined(&mut self, from: Place, to: Place) -> bool {
        self.wires().iter().any(|wire| wire.from.place == from && wire.to.place == to)
    }
    pub fn board(&self) -> &Board {
        let project = self.0.state();
        &project.boards[&project.pictures]
    }
    pub fn undo(&mut self) {
        let done = self.project().done();
        self.project().go_to(done - 1);
        self.steps(3);
    }
}
