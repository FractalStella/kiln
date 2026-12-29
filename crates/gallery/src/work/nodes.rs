//! Nodes that add and multiply numbers.
use egui::{Align2, Color32, FontId, Pos2, Rect, Ui, Vec2, pos2, vec2};
use kiln_controls::{Button, Number};
use kiln_look::Icon;
use kiln_look::colours::{GROUP_2, GROUP_4, GROUP_8, TEXT, TEXT_SECONDARY};
use kiln_look::sizes::{gap, text};
use kiln_work::NodeCanvas;
use kiln_work::nodes::{CARD_ROW, Card, Choice, Graph, HEAD, Layout, Socket, WIDTH};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Number(f32),
    Add,
    Multiply,
    Show,
}

/// What a kind is called, what it does and its colour.
fn about(kind: Kind) -> (&'static str, &'static str, Color32) {
    match kind {
        Kind::Number(_) => ("Number", "A number to begin with", GROUP_2),
        Kind::Add => ("Add", "Both numbers together", GROUP_8),
        Kind::Multiply => ("Multiply", "One number times the other", GROUP_8),
        Kind::Show => ("Result", "What comes out in the end", GROUP_4),
    }
}

/// The kinds that can be added.
const KINDS: [Kind; 3] = [Kind::Number(1.0), Kind::Add, Kind::Multiply];

#[derive(Clone, PartialEq, Debug)]
struct Sum {
    id: u32,
    at: Pos2,
    kind: Kind,
    /// The node that each input takes its number from.
    from: [Option<u32>; 2],
}

/// The graph.
#[derive(Clone, PartialEq, Debug)]
pub struct Sums {
    list: Vec<Sum>,
    layout: Layout,
}

impl Sums {
    pub fn start() -> Self {
        let sum = |id, x, y, kind, from| Sum { id, at: pos2(x, y), kind, from };
        let list = vec![
            sum(1, 0.0, 0.0, Kind::Number(3.0), [None; 2]),
            sum(2, 0.0, 120.0, Kind::Number(4.5), [None; 2]),
            sum(3, 270.0, 40.0, Kind::Add, [Some(1), Some(2)]),
            sum(4, 540.0, 60.0, Kind::Show, [Some(3), None]),
        ];
        Sums { list, layout: Layout::default() }
    }
    fn get(&self, id: u32) -> Option<&Sum> {
        self.list.iter().find(|s| s.id == id)
    }
    fn change(&mut self, id: u32) -> Option<&mut Sum> {
        self.list.iter_mut().find(|s| s.id == id)
    }
    fn value(&self, id: u32) -> f32 {
        let Some(sum) = self.get(id) else { return 0.0 };
        let [a, b] = sum.from.map(|from| from.map_or(0.0, |from| self.value(from)));
        match sum.kind {
            Kind::Number(n) => n,
            Kind::Add => a + b,
            Kind::Multiply => a * b,
            Kind::Show => a,
        }
    }
    /// Whether `id` needs what `other` gives, or is it.
    fn needs(&self, id: u32, other: u32) -> bool {
        id == other || self.get(id).is_some_and(|s| s.from.iter().flatten().any(|from| self.needs(*from, other)))
    }
    fn input_count(kind: Kind) -> usize {
        match kind {
            Kind::Number(_) => 0,
            Kind::Show => 1,
            _ => 2,
        }
    }
}

/// How far down the middle of a row of the body is.
fn row(n: usize) -> f32 {
    HEAD + gap::S + (n as f32 + 0.5) * CARD_ROW
}

impl Graph for Sums {
    fn ids(&self) -> Vec<u32> {
        self.list.iter().map(|s| s.id).collect()
    }
    fn at(&self, id: u32) -> Pos2 {
        self.get(id).map_or(Pos2::ZERO, |s| s.at)
    }
    fn move_by(&mut self, id: u32, by: Vec2) {
        self.change(id).into_iter().for_each(|s| s.at += by);
    }
    fn card(&self, id: u32) -> Option<Card> {
        let kind = self.get(id)?.kind;
        let (title, tip, tint) = about(kind);
        let height = row(Self::input_count(kind).max(1) - 1) + CARD_ROW / 2.0 + gap::S;
        Some(Card { title: title.into(), tip, tint, height, removable: kind != Kind::Show })
    }
    fn inputs(&self, id: u32) -> Vec<Socket> {
        let Some(sum) = self.get(id) else { return vec![] };
        let socket = |port: usize| Socket { port, at: vec2(0.0, row(port)), colour: GROUP_2, source: sum.from[port].map(|from| (from, 0)) };
        (0..Self::input_count(sum.kind)).map(socket).collect()
    }
    fn outputs(&self, id: u32) -> Vec<Socket> {
        let gives = self.get(id).is_some_and(|s| s.kind != Kind::Show);
        gives.then(|| Socket { port: 0, at: vec2(WIDTH, row(0)), colour: GROUP_2, source: None }).into_iter().collect()
    }
    fn connect(&mut self, from: u32, _: usize, to: u32, input: usize) -> Result<(), String> {
        if self.needs(from, to) {
            return Err("A node cannot need its own result".into());
        }
        self.change(to).into_iter().for_each(|s| s.from[input] = Some(from));
        Ok(())
    }
    fn disconnect(&mut self, to: u32, input: usize) {
        self.change(to).into_iter().for_each(|s| s.from[input] = None);
    }
    fn remove(&mut self, id: u32) {
        self.list.retain(|s| s.id != id);
        for from in self.list.iter_mut().flat_map(|s| &mut s.from) {
            *from = from.filter(|from| *from != id);
        }
    }
    fn body(&mut self, ui: &mut Ui, id: u32, card: Rect) -> bool {
        let value = self.value(id);
        let left = card.left() + gap::L;
        if let Some(Sum { kind: Kind::Number(number), .. }) = self.change(id) {
            let place = Rect::from_center_size(pos2(card.center().x, card.top() + row(0)), vec2(card.width() - 2.0 * gap::L, CARD_ROW));
            return ui.place(place, |ui: &mut Ui| Number::new(number, "Number").speed(0.1).show(ui)).changed();
        }
        let words =
            |at: Pos2, side: Align2, words: String, ink| _ = ui.painter().text(at, side, words, FontId::proportional(text::BODY), ink);
        words(pos2(card.right() - gap::L, card.top() + row(0)), Align2::RIGHT_CENTER, format!("{value:.2}"), TEXT);
        for (n, socket) in self.inputs(id).iter().enumerate() {
            words(pos2(left, card.top() + socket.at.y), Align2::LEFT_CENTER, ["First", "Second"][n].into(), TEXT_SECONDARY);
        }
        false
    }
    fn choices(&self) -> Vec<Choice> {
        let choice = |kind| {
            let (title, tip, colour) = about(kind);
            Choice { group: if matches!(kind, Kind::Number(_)) { "Numbers" } else { "Sums" }, title, tip, colour }
        };
        KINDS.map(choice).into()
    }
    fn add(&mut self, choice: usize, at: Pos2) -> Option<u32> {
        let id = self.list.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        self.list.push(Sum { id, at, kind: *KINDS.get(choice)?, from: [None; 2] });
        Some(id)
    }
    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn layout_mut(&mut self) -> &mut Layout {
        &mut self.layout
    }
}

/// The buttons that a bar of nodes has.
pub fn buttons(ui: &mut Ui, nodes: &mut NodeCanvas) {
    let add = Button::icon(Icon::Plus, "Add a node").keys("Shift+A").show(ui);
    if add.clicked() {
        nodes.open_add(add.rect.left_bottom() + vec2(0.0, gap::S));
    }
    if Button::quiet("Add a number").show(ui).clicked() {
        nodes.add_kind(0, None, None);
    }
    let some = !nodes.picked.is_empty();
    if Button::icon(Icon::Group, "Group").keys("Ctrl+G").on_if(some).why_off("Select nodes first").show(ui).clicked() {
        nodes.group_picked();
    }
}
