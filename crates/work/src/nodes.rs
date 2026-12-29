//! The canvas of nodes: cards joined by wires. A module says what its nodes are ([`Graph`]) and keeps them; cards,
//! sockets, wires, groups, the Add card, the map and what the pointer does are the same in every graph.
mod add;
mod cards;
mod frames;
mod layout;
mod map;
mod view;
pub mod wire;

pub use layout::{Group, Layout, Link};
pub use view::{Done, NodeCanvas};

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Ui, Vec2, vec2};
use kiln_controls::text::one_line;
use kiln_look::colours::{DOCK, TEXT};
use kiln_look::sizes::{ROW, gap, text};

/// The width of a card, unless a graph says otherwise.
pub const WIDTH: f32 = 200.0;
/// The height of a card's header.
pub const HEAD: f32 = 28.0;
/// How round a card is.
const ROUND: u8 = 8;

/// A node as it is drawn.
pub struct Card {
    pub title: String,
    /// What this kind of node does; shown over the header.
    pub tip: &'static str,
    /// The colour of its kind: a mark in the header.
    pub tint: Color32,
    pub height: f32,
    pub removable: bool,
}

/// Where a wire begins or ends on a card.
#[derive(Clone, Debug, PartialEq)]
pub struct Socket {
    /// Which input or output of its node.
    pub port: usize,
    /// Where it is, from the top left corner of the card.
    pub at: Vec2,
    pub colour: Color32,
    /// For an input: the node and output that is wired into it.
    pub source: Option<(u32, usize)>,
}

/// One line of the Add card.
pub struct Choice {
    pub group: &'static str,
    pub title: &'static str,
    pub tip: &'static str,
    pub colour: Color32,
}

/// The two ways in which graphs differ. Without either, the wires carry values from an output to any number of inputs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Habits {
    /// The wires say what comes next: an output leads to one node, an input takes many wires. A wire is bent by
    /// dragging it, cut by a double click, unplugged by a right click on a socket, and may be dropped anywhere on a
    /// card. Dropped on the empty canvas it opens the Add card, and the new node is connected already. The keys work
    /// wherever the pointer is.
    pub flow: bool,
    /// 1 to 9 add the first nine kinds of the Add card.
    pub number_keys: bool,
}

/// The nodes of a module.
pub trait Graph {
    /// Every node, those drawn on top last.
    fn ids(&self) -> Vec<u32>;
    /// The top left corner of a node.
    fn at(&self, id: u32) -> Pos2;
    /// Moves a node by this much.
    fn move_by(&mut self, id: u32, by: Vec2);
    /// How a node is drawn; `None` for one that is not there.
    fn card(&self, id: u32) -> Option<Card>;
    /// The sockets at the left of a node.
    fn inputs(&self, id: u32) -> Vec<Socket>;
    /// The sockets at the right of a node.
    fn outputs(&self, id: u32) -> Vec<Socket>;
    /// Wires an output into an input, or says why that cannot be.
    fn connect(&mut self, from: u32, out: usize, to: u32, input: usize) -> Result<(), String>;
    /// Takes the wire out of an input.
    fn disconnect(&mut self, to: u32, input: usize);
    /// Deletes a node and its wires. The canvas forgets its groups and bends.
    fn remove(&mut self, id: u32);
    /// The rows under the header, drawn inside `card`. True when a value changed.
    fn body(&mut self, ui: &mut Ui, id: u32, card: Rect) -> bool;
    /// The kinds of nodes that can be added.
    fn choices(&self) -> Vec<Choice>;
    /// Adds the node of `choices()[choice]` with its top left corner at `at`.
    fn add(&mut self, choice: usize, at: Pos2) -> Option<u32>;
    /// The groups and the bends of the wires, saved with the graph.
    fn layout(&self) -> &Layout;
    fn layout_mut(&mut self) -> &mut Layout;

    /// How this graph differs from one of values.
    fn habits(&self) -> Habits {
        Habits::default()
    }
    fn width(&self, _id: u32) -> f32 {
        WIDTH
    }
    /// The fill of a card.
    fn ground(&self, _id: u32) -> Color32 {
        DOCK
    }
    /// Draws the header: a mark in the colour of the kind, then the title.
    fn head(&mut self, ui: &mut Ui, _id: u32, head: Rect, card: &Card) {
        let mark = Rect::from_center_size(head.left_center() + vec2(gap::L, 0.0), Vec2::splat(gap::M));
        ui.painter().rect_filled(mark, CornerRadius::same(2), card.tint);
        let left = head.left_center() + vec2(gap::XXL, 0.0);
        let title = one_line(ui.painter(), &card.title, FontId::proportional(text::BODY), TEXT, head.right() - gap::S - left.x);
        ui.painter().galley(Align2::LEFT_CENTER.anchor_size(left, title.size()).min, title, TEXT);
    }
    /// Every wire. Without this, what the inputs name as their `source`.
    fn links(&self) -> Vec<Link> {
        let of = |to: u32| {
            let wired = move |s: Socket| s.source.map(|(from, out)| Link { from, out, to, input: s.port, hidden: false });
            self.inputs(to).into_iter().filter_map(wired)
        };
        self.ids().into_iter().flat_map(of).collect()
    }
    /// Takes one wire away.
    fn cut(&mut self, link: Link) {
        self.disconnect(link.to, link.input);
    }
    /// Moves several nodes at once, for a graph where more has to move along.
    fn shift(&mut self, ids: &[u32], by: Vec2) {
        for id in ids {
            self.move_by(*id, by);
        }
    }
    /// [`Graph::add`] for a node asked for from the output `from`: it is connected to the first input that takes it.
    fn add_from(&mut self, choice: usize, at: Pos2, from: Option<(u32, usize)>) -> Option<u32> {
        let id = self.add(choice, at)?;
        if let Some((node, out)) = from {
            let ports: Vec<usize> = self.inputs(id).iter().map(|s| s.port).collect();
            let _ = ports.into_iter().any(|input| self.connect(node, out, id, input).is_ok());
        }
        Some(id)
    }
    /// Rows of its own in the menu of a right click, above Group and Delete, for the selected nodes. True when the graph
    /// changed.
    fn menu(&mut self, _ui: &mut Ui, _picked: &[u32]) -> bool {
        false
    }
    /// Why Delete is off for a card that is not removable.
    fn why_kept(&self) -> &'static str {
        "The result stays"
    }
    /// A double click on a card, `at` from its top left corner.
    fn opened(&mut self, _id: u32, _at: Vec2) {}
    /// The node that runs now, which is marked.
    fn playing(&self) -> Option<u32> {
        None
    }
}

/// The height of a row in the body of a card.
pub const CARD_ROW: f32 = ROW;

/// Where a card stands; `None` for a node that is not there.
fn card_rect(g: &impl Graph, id: u32) -> Option<Rect> {
    g.card(id).map(|c| Rect::from_min_size(g.at(id), vec2(g.width(id), c.height)))
}
