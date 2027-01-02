//! What goes out of a canvas and through the nodes of Paint.

use kiln_layers::Pixels;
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
