//! What a layer is, and what it refuses: one place for a kind's icon, colour and name, and one place for the reasons an
//! edit can't go on the current layer (status bar now, greyed menu tips later).
use eframe::egui::Color32;

use super::{Layer, Stack};

/// The kind of a layer. It is read from the layer's own data (`folder`, `fill`, `text`), so saved files keep their
/// shape; code asks `kind()` instead of testing those fields one by one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayerKind {
    /// Pixels painted by hand (a raster layer).
    Pixels,
    /// A folder: no pixels of its own, it mixes the layers in it.
    Folder,
    /// A fill layer: its pixels are made from its fill settings until it is rasterized.
    Fill,
    /// A text layer: its pixels are made from its words until it is rasterized.
    Text,
}

impl LayerKind {
    pub fn icon(self) -> &'static str {
        match self {
            LayerKind::Pixels => "brush",
            LayerKind::Folder => "folder",
            LayerKind::Fill => "bucket",
            LayerKind::Text => "text",
        }
    }
    pub fn colour(self) -> Color32 {
        match self {
            LayerKind::Pixels => crate::theme::GROUP_2,
            LayerKind::Folder => crate::theme::glyph_tint("folder"),
            LayerKind::Fill => crate::theme::GROUP_4,
            LayerKind::Text => crate::theme::GROUP_7,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            LayerKind::Pixels => "Picture layer",
            LayerKind::Folder => "Folder",
            LayerKind::Fill => "Fill layer",
            LayerKind::Text => "Text layer",
        }
    }
    /// Its pixels are made from settings, so paint tools leave them alone (its mask still takes paint).
    pub fn made(self) -> bool {
        matches!(self, LayerKind::Fill | LayerKind::Text)
    }
}

impl Layer {
    pub fn kind(&self) -> LayerKind {
        if self.folder {
            LayerKind::Folder
        } else if self.text.is_some() {
            LayerKind::Text
        } else if self.fill.is_some() {
            LayerKind::Fill
        } else {
            LayerKind::Pixels
        }
    }
}

/// An edit of the current layer that a layer can refuse.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    /// Change its pixels: paint tools, fills, clearing.
    Paint,
    /// Run a filter or adjustment on it: also needs the layer shown, as a hidden one shows no preview or result.
    Filter,
    /// Move or transform its pixels: also needs its position unlocked.
    Transform,
}

impl Stack {
    /// Why `edit` can't go on the current target (the active layer, or its mask while the mask is edited), or None
    /// when it can. The reason says how to fix it.
    pub fn why_not(&self, edit: Edit) -> Option<&'static str> {
        let k = self.active;
        let l = self.list.get(k)?;
        let kind = l.kind();
        // A folder's or a made layer's mask takes paint (QA-0194); their own pixels don't.
        if kind == LayerKind::Folder && !self.mask_edit {
            return Some("This is a folder: pick a layer in it to paint on");
        }
        if self.hidden_by_folder(k) {
            return Some("This layer's folder is hidden: show the folder to paint on the layer");
        }
        if edit == Edit::Filter && !l.shown {
            return Some("This layer is hidden: show it to change it");
        }
        if l.lock_pixels {
            return Some("This layer's pixels are locked: unlock it in the Layers panel to change them");
        }
        if kind.made() && !self.mask_edit {
            return Some(match kind {
                LayerKind::Text => "This is a text layer: pick Rasterize text in its layer menu to paint on it",
                _ => "This is a fill layer: pick Rasterize fill in its layer menu to paint on it",
            });
        }
        if edit == Edit::Transform && l.lock_pos {
            return Some("This layer's position is locked: unlock it in the Layers panel to move it");
        }
        None
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/kind/tests.rs"]
mod tests;
