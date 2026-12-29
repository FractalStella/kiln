//! A pretended graph on a canvas of nodes.
use super::common::Screen;
use super::*;
use egui::{Color32, FullOutput, Rect, Ui, Vec2, pos2, vec2};
use kiln_work::NodeCanvas;
use kiln_work::nodes::{Card, Choice, Done, Graph, Habits, Layout, Link, Socket, WIDTH};

pub const HEIGHT: f32 = 80.0;

#[derive(Clone, PartialEq, Debug)]
pub struct Node {
    pub id: u32,
    pub at: Pos2,
    pub kind: usize,
}

/// Nodes with one output and one input each. The one with id 1 always stays.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Nodes {
    pub list: Vec<Node>,
    pub links: Vec<(u32, u32)>,
    pub layout: Layout,
    pub flow: bool,
    pub opened: Vec<u32>,
    /// The body of each card has a button, which was pressed this often.
    pub pressed: usize,
    pub playing: Option<u32>,
}

impl Nodes {
    pub fn new(places: &[(f32, f32)], links: &[(u32, u32)], flow: bool) -> Self {
        let node = |(n, at): (usize, &(f32, f32))| Node { id: n as u32 + 1, at: pos2(at.0, at.1), kind: 0 };
        Nodes { list: places.iter().enumerate().map(node).collect(), links: links.to_vec(), flow, ..Default::default() }
    }
    pub fn rect(&self, id: u32) -> Rect {
        Rect::from_min_size(self.at(id), vec2(WIDTH, HEIGHT))
    }
    pub fn output(&self, id: u32) -> Pos2 {
        self.rect(id).right_center()
    }
    pub fn input(&self, id: u32) -> Pos2 {
        self.rect(id).left_center()
    }
}

impl Graph for Nodes {
    fn ids(&self) -> Vec<u32> {
        self.list.iter().map(|n| n.id).collect()
    }
    fn at(&self, id: u32) -> Pos2 {
        self.list.iter().find(|n| n.id == id).unwrap().at
    }
    fn move_by(&mut self, id: u32, by: Vec2) {
        self.list.iter_mut().find(|n| n.id == id).unwrap().at += by;
    }
    fn card(&self, id: u32) -> Option<Card> {
        self.list.iter().find(|n| n.id == id).map(|n| Card {
            title: format!("Node {id}"),
            tip: "What it does",
            tint: [Color32::RED, Color32::GREEN, Color32::BLUE][n.kind],
            height: HEIGHT,
            removable: id != 1,
        })
    }
    fn inputs(&self, id: u32) -> Vec<Socket> {
        let source = self.links.iter().find(|l| l.1 == id).map(|l| (l.0, 0));
        vec![Socket { port: 0, at: vec2(0.0, HEIGHT / 2.0), colour: Color32::YELLOW, source }]
    }
    fn outputs(&self, _: u32) -> Vec<Socket> {
        vec![Socket { port: 0, at: vec2(WIDTH, HEIGHT / 2.0), colour: Color32::YELLOW, source: None }]
    }
    fn connect(&mut self, from: u32, _: usize, to: u32, _: usize) -> Result<(), String> {
        if from == to {
            return Err("A node cannot lead to itself".into());
        }
        self.links.retain(|l| if self.flow { l.0 != from } else { l.1 != to });
        self.links.push((from, to));
        Ok(())
    }
    fn disconnect(&mut self, to: u32, _: usize) {
        self.links.retain(|l| l.1 != to);
    }
    fn remove(&mut self, id: u32) {
        self.list.retain(|n| n.id != id);
        self.links.retain(|l| l.0 != id && l.1 != id);
    }
    fn body(&mut self, ui: &mut Ui, id: u32, card: Rect) -> bool {
        let place = Rect::from_min_size(card.min + vec2(60.0, 48.0), vec2(80.0, 22.0));
        let hit = ui.place(place, |ui: &mut Ui| kiln_controls::Button::new(format!("Press {id}")).show(ui));
        self.pressed += hit.clicked() as usize;
        hit.clicked()
    }
    fn choices(&self) -> Vec<Choice> {
        let choice = |group, title| Choice { group, title, tip: "", colour: Color32::RED };
        vec![choice("Numbers", "Add"), choice("Numbers", "Divide"), choice("Pictures", "Blur")]
    }
    fn add(&mut self, kind: usize, at: Pos2) -> Option<u32> {
        let id = self.list.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        self.list.push(Node { id, at, kind });
        Some(id)
    }
    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn layout_mut(&mut self) -> &mut Layout {
        &mut self.layout
    }
    fn habits(&self) -> Habits {
        Habits { flow: self.flow, number_keys: self.flow }
    }
    fn links(&self) -> Vec<Link> {
        self.links.iter().map(|l| Link { from: l.0, out: 0, to: l.1, input: 0, hidden: false }).collect()
    }
    fn cut(&mut self, link: Link) {
        self.links.retain(|l| *l != (link.from, link.to));
    }
    fn opened(&mut self, id: u32, _: Vec2) {
        self.opened.push(id);
    }
    fn playing(&self) -> Option<u32> {
        self.playing
    }
}

/// The graph in a window of its own.
pub struct Desk {
    pub screen: Screen,
    pub nodes: Nodes,
    pub canvas: NodeCanvas,
    /// The names of the finished changes.
    pub steps: Vec<&'static str>,
    pub refused: Option<String>,
    pub modifiers: Modifiers,
}

impl Desk {
    pub fn new(nodes: Nodes) -> Self {
        Self::sized(nodes, vec2(1000.0, 700.0))
    }
    pub fn sized(nodes: Nodes, size: Vec2) -> Self {
        let canvas = NodeCanvas::new();
        let mut desk = Desk { screen: Screen::sized(size), nodes, canvas, steps: vec![], refused: None, modifiers: Modifiers::NONE };
        desk.rest();
        desk
    }
    pub fn output(&mut self, mut events: Vec<Event>) -> (Done, FullOutput) {
        for event in &mut events {
            if let Event::PointerButton { modifiers, .. } | Event::Key { modifiers, .. } = event {
                *modifiers = self.modifiers;
            }
        }
        events.insert(0, Event::ModifiersChanged(self.modifiers));
        let Desk { screen, nodes, canvas, .. } = self;
        let (done, out) = screen.output(events, |ui| canvas.show(ui, "Nodes", nodes));
        self.steps.extend(done.finished);
        self.refused = done.refused.clone().or(self.refused.take());
        (done, out)
    }
    pub fn frame(&mut self, events: Vec<Event>) -> Done {
        self.output(events).0
    }
    /// Frames without the user, until all that eases in has.
    pub fn rest(&mut self) {
        for _ in 0..30 {
            self.frame(vec![]);
        }
    }
    /// Where a place in the graph is on screen.
    pub fn on_screen(&self, at: Pos2) -> Pos2 {
        let view = self.canvas.canvas.view_in(Rect::from_min_size(Pos2::ZERO, self.screen.size));
        view.to_screen(at)
    }
    pub fn click(&mut self, at: Pos2) {
        self.press(PointerButton::Primary, at);
    }
    pub fn press(&mut self, which: PointerButton, at: Pos2) {
        let at = self.on_screen(at);
        self.frame(moved(at));
        self.frame(button(which, at, true));
        self.frame(button(which, at, false));
    }
    pub fn double_click(&mut self, at: Pos2) {
        self.click(at);
        self.click(at);
    }
    /// Drags from one place of the graph to another.
    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.drag_with(PointerButton::Primary, from, to);
    }
    pub fn drag_with(&mut self, which: PointerButton, from: Pos2, to: Pos2) {
        let [from, to] = [from, to].map(|p| self.on_screen(p));
        self.frame(moved(from));
        self.frame(button(which, from, true));
        for part in [0.3, 0.7, 1.0, 1.0] {
            self.frame(moved(from.lerp(to, part)));
        }
        self.frame(button(which, to, false));
        self.frame(vec![]);
    }
    pub fn key(&mut self, which: Key) {
        self.frame(key(which, true));
        self.frame(key(which, false));
    }
    pub fn holding(&mut self, modifiers: Modifiers, mut act: impl FnMut(&mut Self)) {
        self.modifiers = modifiers;
        act(self);
        self.modifiers = Modifiers::NONE;
        self.frame(vec![]);
    }
}
