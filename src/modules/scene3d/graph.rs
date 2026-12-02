use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ty {
    Number,
    Vector,
    Colour,
    Shape,
}

#[derive(Clone, Copy, Debug)]
pub enum Edit {
    Slide { min: f32, max: f32, speed: f32 },
    Whole { min: i32, max: i32 },
    Switch,
    Pick(&'static [&'static str]),
    Point,
    Paint,
    Picture,
    Wire,
}

#[derive(Clone, Copy, Debug)]
pub struct Port {
    pub name: &'static str,
    pub ty: Ty,
    pub edit: Edit,
    pub start: [f32; 3],
}

pub const fn wire(name: &'static str, ty: Ty) -> Port {
    Port { name, ty, edit: Edit::Wire, start: [0.0; 3] }
}
pub const fn number(name: &'static str, start: f32, min: f32, max: f32) -> Port {
    Port { name, ty: Ty::Number, edit: Edit::Slide { min, max, speed: 0.01 }, start: [start, start, start] }
}
pub const fn whole(name: &'static str, start: i32, min: i32, max: i32) -> Port {
    Port { name, ty: Ty::Number, edit: Edit::Whole { min, max }, start: [start as f32; 3] }
}
pub const fn switch(name: &'static str, on: bool) -> Port {
    Port { name, ty: Ty::Number, edit: Edit::Switch, start: [if on { 1.0 } else { 0.0 }; 3] }
}
pub const fn pick(name: &'static str, of: &'static [&'static str]) -> Port {
    Port { name, ty: Ty::Number, edit: Edit::Pick(of), start: [0.0; 3] }
}
pub const fn point(name: &'static str, start: [f32; 3]) -> Port {
    Port { name, ty: Ty::Vector, edit: Edit::Point, start }
}
pub const fn colour(name: &'static str, start: [f32; 3]) -> Port {
    Port { name, ty: Ty::Colour, edit: Edit::Paint, start }
}
pub const fn picture(name: &'static str) -> Port {
    Port { name, ty: Ty::Number, edit: Edit::Picture, start: [0.0; 3] }
}

pub struct Def {
    pub key: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub inputs: &'static [Port],
    pub outputs: &'static [(&'static str, Ty)],
    pub tip: &'static str,
}

pub struct Book {
    pub defs: &'static [Def],
    pub output: &'static str,
}
impl Book {
    pub fn def(&self, key: &str) -> Option<&'static Def> {
        self.defs.iter().find(|d| d.key == key)
    }
}

pub fn fits(from: Ty, to: Ty) -> bool {
    (from == Ty::Shape) == (to == Ty::Shape)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: u32,
    pub key: String,
    pub at: [f32; 2],
    #[serde(default)]
    pub values: Vec<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub from: u32,
    pub out: usize,
    pub to: u32,
    pub input: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    #[serde(default)]
    pub next: u32,
    #[serde(default, skip_serializing_if = "is_plain")]
    pub layout: crate::ui::nodekit::Layout,
}

fn is_plain(l: &crate::ui::nodekit::Layout) -> bool {
    l.groups.is_empty() && l.bends.is_empty()
}

impl Graph {
    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn add(&mut self, book: &Book, key: &str, at: [f32; 2]) -> Option<u32> {
        let def = book.def(key)?;
        self.next = self.next.max(self.nodes.iter().map(|n| n.id).max().unwrap_or(0)) + 1;
        self.nodes.push(Node { id: self.next, key: key.into(), at, values: def.inputs.iter().map(|p| p.start).collect() });
        Some(self.next)
    }
    pub fn remove(&mut self, id: u32) {
        self.nodes.retain(|n| n.id != id);
        self.links.retain(|l| l.from != id && l.to != id);
        self.layout.forget(id);
    }
    pub fn source(&self, to: u32, input: usize) -> Option<Link> {
        self.links.iter().find(|l| l.to == to && l.input == input).copied()
    }
    pub fn feeds(&self, from: u32, into: u32) -> bool {
        let mut seen = HashSet::new();
        let mut queue = vec![from];
        while let Some(n) = queue.pop() {
            if n == into {
                return true;
            }
            if seen.insert(n) {
                queue.extend(self.links.iter().filter(|l| l.from == n).map(|l| l.to));
            }
        }
        false
    }
    pub fn connect(&mut self, book: &Book, link: Link) -> Result<(), &'static str> {
        let (Some(a), Some(b)) = (self.node(link.from), self.node(link.to)) else { return Err("That node is gone") };
        let (Some(a), Some(b)) = (book.def(&a.key), book.def(&b.key)) else { return Err("Unknown node") };
        let (Some(out), Some(input)) = (a.outputs.get(link.out), b.inputs.get(link.input)) else { return Err("No such socket") };
        if !fits(out.1, input.ty) {
            return Err("Those sockets carry different things");
        }
        if matches!(input.edit, Edit::Pick(_) | Edit::Switch | Edit::Picture) {
            return Err("That setting cannot be wired");
        }
        if self.feeds(link.to, link.from) {
            return Err("That would make a loop");
        }
        self.links.retain(|l| !(l.to == link.to && l.input == link.input));
        self.links.push(link);
        Ok(())
    }
    pub fn value(&self, node: &Node, book: &Book, input: usize) -> [f32; 3] {
        node.values
            .get(input)
            .copied()
            .or_else(|| book.def(&node.key).and_then(|d| d.inputs.get(input)).map(|p| p.start))
            .unwrap_or([0.0; 3])
    }
    pub fn output_node(&self, book: &Book) -> Option<u32> {
        self.nodes.iter().find(|n| n.key == book.output).map(|n| n.id)
    }
    pub fn tidy(&mut self, book: &Book) {
        self.nodes.retain(|n| book.def(&n.key).is_some());
        for n in &mut self.nodes {
            if let Some(d) = book.def(&n.key) {
                for i in n.values.len()..d.inputs.len() {
                    n.values.push(d.inputs[i].start);
                }
                n.values.truncate(d.inputs.len());
            }
        }
        let kept: Vec<Link> = std::mem::take(&mut self.links);
        for l in kept {
            let _ = self.connect(book, l);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/graph/tests.rs"]
mod tests;
