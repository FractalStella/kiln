//! A model's sheet open in Paint: its layers go there, and what changes on either side since goes to the other one.
use super::mailbox;
use crate::gfx::picture::layers::{Copied, Shares};
use std::sync::{Arc, Weak};

/// A sheet that can be open in Paint, on the model's side. The tie is gone when this is.
#[derive(Default)]
pub struct Lent {
    alive: Arc<()>,
    pub shares: Shares,
}
impl Lent {
    pub fn link(&self) -> SheetLink {
        SheetLink(Arc::downgrade(&self.alive))
    }
}

/// Which sheet it is, of all the open models.
#[derive(Clone)]
pub struct SheetLink(Weak<()>);
impl SheetLink {
    /// Whether its model is still open.
    pub fn is_open(&self) -> bool {
        self.0.strong_count() > 0
    }
}
impl PartialEq for SheetLink {
    fn eq(&self, other: &SheetLink) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

/// The layers of a sheet, to be opened as a canvas of Paint, or to change the one that is open.
pub struct ToPaint {
    pub from: SheetLink,
    pub name: String,
    pub layers: Copied,
}
/// What changed on that canvas, for the sheet.
struct FromPaint {
    to: SheetLink,
    layers: Copied,
}

/// Sends what changed on a canvas to its sheet, together with what still waits there.
pub fn send_back(to: &SheetLink, layers: Copied) {
    let waiting = mailbox::receive_if(|m: &FromPaint| m.to == *to || !m.to.is_open());
    let layers = waiting.into_iter().rev().filter(|m| m.to == *to).fold(layers, |new, m| new.after(m.layers));
    if to.is_open() && layers.is_news() {
        mailbox::send(FromPaint { to: to.clone(), layers });
    }
}
/// What waits for a sheet.
pub fn came_back(to: &SheetLink) -> Option<Copied> {
    mailbox::receive_if(|m: &FromPaint| m.to == *to).pop().map(|m| m.layers)
}
