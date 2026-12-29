//! The dots of the board: what a wire carries and which dot of a canvas or node it holds on to. links.rs has the rules
//! that join them.
use super::nodes::Kind;
use serde::{Deserialize, Serialize};

/// What a wire brings.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Carries {
    /// The reading order of a booklet.
    Page,
    Picture,
    Colours,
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
}

impl Dot {
    pub fn nth(n: usize) -> Dot {
        if n == 0 { Dot::Main } else { Dot::Slot(n as u8) }
    }
    /// Its place among a node's dots; None for a layer.
    pub fn place(self) -> Option<usize> {
        match self {
            Dot::Main => Some(0),
            Dot::Slot(n) => Some(n.into()),
            Dot::Layer(_) => None,
        }
    }
    pub(super) fn is_main(&self) -> bool {
        *self == Dot::Main
    }
}

/// A dot that takes a wire into a node.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Takes {
    pub what: &'static [Carries],
    /// Any number of wires; the others hold one.
    pub many: bool,
}

const fn one(what: &'static [Carries]) -> Takes {
    Takes { what, many: false }
}

const fn many(what: &'static [Carries]) -> Takes {
    Takes { what, many: true }
}

impl Kind {
    /// The dots on the side a wire comes in, from the top.
    pub fn takes(self) -> &'static [Takes] {
        use Carries::{Colours, Picture};
        match self {
            Kind::Palette | Kind::Match | Kind::Note => const { &[many(&[Picture])] },
            Kind::Shades => const { &[one(&[Colours, Picture])] },
            Kind::Recolour => const { &[one(&[Picture]), one(&[Colours])] },
            Kind::Check | Kind::Print => const { &[one(&[Picture])] },
        }
    }
    /// The dots on the side a wire goes out, from the top.
    pub fn gives(self) -> &'static [Carries] {
        match self {
            Kind::Palette | Kind::Shades => &[Carries::Colours],
            _ => &[],
        }
    }
    pub fn takes_a(self, what: Carries) -> bool {
        self.takes().iter().any(|t| t.what.contains(&what))
    }
}
