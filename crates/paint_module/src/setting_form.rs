//! The settings of a correction or a filter in a panel: the same as on its node, with the same controls.
use crate::correction_form::{self, Tones};
use egui::Ui;
use kiln_layers::correction::Correction;
use kiln_nodes::board::Node;
use kiln_nodes::kind::Kind;
use kiln_paint_nodes::{correction_of, kinds, saved};
use kiln_work::board;

/// Draws them in all the width there is. `tones` are those of the picture that is changed, and `inks` the two colours that the user
/// paints with. True when something changed.
pub(crate) fn show(ui: &mut Ui, kind: &Kind, node: &mut Node, tones: Option<&Tones>, inks: [[u8; 3]; 2]) -> bool {
    let mut is_changed = false;
    if let Some(mut correction) = correction_of(kind, node)
        && correction_form::show(ui, &mut correction, tones, inks)
    {
        node.settings = saved::write(&correction);
        is_changed = true;
    }
    board::settings(ui, kind, node) | is_changed
}

/// A node that is set as this correction is, and its kind.
pub(crate) fn node_of(correction: &Correction) -> Option<(&'static Kind, Node)> {
    let kind = kinds().get(correction.key())?;
    Some((kind, Node { kind: kind.key.into(), settings: saved::write(correction), ..Node::default() }))
}

/// Whether the form of this kind shows how often each tone is in the picture.
pub(crate) fn shows_tones(kind: &str) -> bool {
    ["levels", "curves", "threshold"].contains(&kind)
}
