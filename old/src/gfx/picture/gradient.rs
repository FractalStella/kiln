//! Paint's gradient tool: what the two ends are (colour to colour, colour to invisible, invisible to colour,
//! QA-0036), how it spreads from the drag, and a lookup table for drawing it. Stops and their editor are the shared
//! `ui::gradient`.

use crate::ui::gradient::{Stop, segment};
use serde::{Deserialize, Serialize};

/// What the two ends of a gradient are. The default lays the two colours over the drawing, opaque.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum Fade {
    /// Brush colour to second colour.
    #[default]
    Colours,
    /// Brush colour to invisible: the drawing shows through at the far end.
    ToClear,
    /// Invisible to brush colour: the drawing shows through at the near end.
    FromClear,
}

/// The presets with their icon, button label and one-line tip (`theme::segmented_icons`).
pub const PRESETS: [(Fade, &str, &str, &str); 3] = [
    (Fade::Colours, "blend", "Colours", "Brush colour to second colour"),
    (Fade::ToClear, "right", "To clear", "Brush colour fading to clear"),
    (Fade::FromClear, "left", "From clear", "Clear fading to brush colour"),
];

/// Icon-only choices in the tool bar, named by their tips (`theme::segmented_icons`).
pub const SHAPES: [(Shape, &str, &str, &str); 5] = [
    (Shape::Linear, "measure", "", "Linear: straight from the start to the end of the drag"),
    (Shape::Radial, "radial", "", "Radial: rings round the start"),
    (Shape::Reflected, "mirror", "", "Reflected: mirrored on both sides of the start"),
    (Shape::Diamond, "poly", "", "Diamond: square rings round the start"),
    (Shape::Angle, "rotate", "", "Angle: a sweep round the start"),
];

/// The two end colours (straight RGBA) the mode gives. An invisible end keeps the other end's RGB, so nothing
/// between the two shifts in colour.
pub fn ends(mode: Fade, a: [u8; 4], o: [u8; 4]) -> ([u8; 4], [u8; 4]) {
    match mode {
        Fade::Colours => (a, o),
        Fade::ToClear => (a, [a[0], a[1], a[2], 0]),
        Fade::FromClear => ([a[0], a[1], a[2], 0], a),
    }
}
