//! Layers that were deleted or merged, to bring back also when undo has forgotten them.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::few::FewColours;
use crate::layer::Layer;
use crate::layers::Layers;

/// Layers that went in one go.
#[derive(Clone, Debug)]
pub struct Removed {
    /// Each with all that was in it, and the place of its lowest in the list. They went in this order, the topmost first.
    pub(crate) groups: Vec<(usize, Vec<Layer>)>,
    /// The colours the canvas had, when it had few.
    pub(crate) colours: Option<Arc<FewColours>>,
}

impl Removed {
    /// Every layer that went.
    pub fn layers(&self) -> impl Iterator<Item = &Layer> {
        self.groups.iter().flat_map(|(_, layers)| layers)
    }
}

/// The last layers that went. It is no part of the drawing and of no step.
#[derive(Default)]
pub struct Bin {
    /// The newest is last.
    list: VecDeque<Removed>,
}

impl Bin {
    /// How many times of deleting it remembers.
    pub const MOST: usize = 32;

    pub fn put(&mut self, removed: Removed) {
        self.list.push_back(removed);
        while self.list.len() > Bin::MOST {
            self.list.pop_front();
        }
    }

    /// What `Bring back` would bring back. Layers that are there again, as undo brought them back, do not count.
    pub fn next(&self, now: &Layers) -> Option<&Removed> {
        self.list.iter().rev().find(|removed| is_gone(removed, now))
    }

    /// The same, taken out.
    pub fn take(&mut self, now: &Layers) -> Option<Removed> {
        let at = self.list.iter().rposition(|removed| is_gone(removed, now))?;
        self.list.remove(at)
    }
}

/// Whether none of these layers is there.
fn is_gone(removed: &Removed, now: &Layers) -> bool {
    removed.layers().all(|layer| now.get(layer.id).is_none())
}
