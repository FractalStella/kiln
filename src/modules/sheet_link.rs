//! A model's sheet open in Paint: its layers go there, and come back each time Paint has finished with a change.
use super::mailbox;
use crate::gfx::picture::layers::Copied;

/// Which sheet of which open model: a number for the model, and the sheet's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SheetLink {
    pub model: u64,
    pub sheet: u32,
}

/// The layers of a sheet, to be opened as a canvas of Paint, or to change the one that is open.
pub struct ToPaint {
    pub from: SheetLink,
    pub name: String,
    pub layers: Copied,
}
/// The layers of that canvas, for the sheet.
pub struct FromPaint {
    pub to: SheetLink,
    pub layers: Copied,
}

/// Sends a canvas back to its sheet. Only the newest waits: a model that was closed never takes any.
pub fn send_back(to: SheetLink, layers: Copied) {
    drop(mailbox::receive_if(|m: &FromPaint| m.to == to));
    mailbox::send(FromPaint { to, layers });
}
