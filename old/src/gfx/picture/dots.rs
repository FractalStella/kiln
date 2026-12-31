//! The dots of the board: what a wire carries and which dot of a canvas or node it holds on to. links.rs has the rules
//! that join them.
use serde::{Deserialize, Serialize};

/// What a wire brings.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Carries {
    /// The reading order of a booklet.
    Page,
    Picture,
    Colours,
    /// Where something shows.
    Mask,
    /// A change of colours, for a correction layer.
    Correction,
    /// Pictures of one size, in order.
    Frames,
    Number,
    /// A yes or no.
    Truth,
}

/// "a picture or a palette", for telling what a dot takes.
pub fn in_words(what: &[Carries]) -> String {
    let mut names: Vec<&str> = what.iter().map(|w| w.name()).collect();
    names.dedup();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        Some((last, _)) => (*last).to_string(),
        None => "nothing".into(),
    }
}

impl Carries {
    fn name(self) -> &'static str {
        match self {
            Carries::Page => "a page",
            Carries::Picture => "a picture",
            Carries::Colours => "a palette",
            Carries::Mask => "a mask",
            Carries::Correction => "a correction",
            Carries::Frames => "frames",
            Carries::Number => "a number",
            Carries::Truth => "a yes or no",
        }
    }
    /// Whether a canvas takes it, as a layer.
    pub fn makes_layer(self) -> bool {
        matches!(self, Carries::Picture | Carries::Correction)
    }
}

/// A dot of a canvas or node, on the side the wire is at.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum Dot {
    /// The first dot of a node, and of a canvas its page order or whole picture. Boards saved before dots had names
    /// have only this one.
    #[default]
    Main,
    /// Another dot of a node, by its place in `Kind::takes` or `Kind::gives`.
    Slot(u8),
    /// One layer of a canvas, by its number.
    Layer(u32),
    /// The dot of a node that takes a booklet, by its last page.
    Page,
    /// The dot of a canvas that takes its colours from a palette, which makes it an indexed canvas.
    Palette,
    /// A setting of a node, by its place in `Spec::sets`: the wire sets it in place of its control.
    Set(u8),
}

impl Dot {
    /// The dot of a canvas that makes a layer of what is wired to it. No layer has the number 0.
    pub const NEW_LAYER: Dot = Dot::Layer(0);
    pub fn nth(n: usize) -> Dot {
        if n == 0 { Dot::Main } else { Dot::Slot(n as u8) }
    }
    /// Its place among a node's dots; None for a layer.
    pub fn place(self) -> Option<usize> {
        match self {
            Dot::Main | Dot::Page => Some(0),
            Dot::Slot(n) => Some(n.into()),
            Dot::Layer(_) | Dot::Palette | Dot::Set(_) => None,
        }
    }
    pub fn layer(self) -> Option<u32> {
        if let Dot::Layer(uid) = self { Some(uid) } else { None }
    }
    /// The setting it is of, by its place.
    pub fn setting(self) -> Option<usize> {
        if let Dot::Set(n) = self { Some(n.into()) } else { None }
    }
    /// Whether the canvas itself holds the wire into this dot, in a layer or with its colours, and not the board.
    pub fn is_held(self) -> bool {
        matches!(self, Dot::Layer(_) | Dot::Palette)
    }
    pub(super) fn is_main(&self) -> bool {
        *self == Dot::Main
    }
}

/// A dot that takes a wire into a node.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Takes {
    pub name: &'static str,
    pub what: &'static [Carries],
    /// Any number of wires; the others hold one.
    pub many: bool,
}

/// A dot that gives a wire out of a node.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Gives {
    pub name: &'static str,
    pub what: Carries,
}

impl Takes {
    /// The dot it is, at place `n` of its node.
    pub fn dot(&self, n: usize) -> Dot {
        if self.what == [Carries::Page] { Dot::Page } else { Dot::nth(n) }
    }
}

pub const fn one(name: &'static str, what: &'static [Carries]) -> Takes {
    Takes { name, what, many: false }
}

pub const fn many(name: &'static str, what: &'static [Carries]) -> Takes {
    Takes { name, what, many: true }
}
