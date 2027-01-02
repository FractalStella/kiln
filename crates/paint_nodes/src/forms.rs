//! What goes out of a canvas and through the nodes of Paint.

use kiln_layers::Pixels;
use kiln_layers::correction::Correction;
use kiln_nodes::form::{Form, Thing, is};

/// A picture, for the wires of every module.
pub const PICTURE: Form = Form { key: "picture", name: "picture", colour: 5, sets: None };

/// What a `PICTURE` wire brings. A copy shares its pixels.
#[derive(Clone, Debug)]
pub struct Picture(pub Pixels);

impl Thing for Picture {
    /// Squares that did not change are shared, so only the others are looked at.
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<Picture>(other).is_some_and(|other| self.0 == other.0)
    }
}

/// Several pictures in their order, for the wires of every module: the pieces of a sheet, or an animation.
pub const FRAMES: Form = Form { key: "frames", name: "frames", colour: 6, sets: None };

/// What a `FRAMES` wire brings.
#[derive(Clone, Debug)]
pub struct Frames(pub Vec<Pixels>);

impl Thing for Frames {
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<Frames>(other).is_some_and(|other| self.0 == other.0)
    }
}

/// A change of colours, which a canvas makes a correction layer of.
pub const CORRECTION: Form = Form { key: "correction", name: "correction", colour: 2, sets: None };

/// What a `CORRECTION` wire brings.
#[derive(Clone, Debug, PartialEq)]
pub struct Corrects(pub Correction);

impl Thing for Corrects {
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<Corrects>(other) == Some(self)
    }
}
