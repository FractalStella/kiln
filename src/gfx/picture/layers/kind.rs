//! What a layer is, and what it refuses: one place for a kind's icon, colour and name, and one place for the reasons an
//! edit can't go on the current layer (status bar now, greyed menu tips later).
use eframe::egui::Color32;

use super::{Layer, Stack};

/// The kind of a layer. It is read from the layer's own data (`folder`, `rulers`, `fill`, `text`, `linked`, `flats`, `decal`), so saved files keep their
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
    /// A flats layer: its pixels are the flat colours made from its scribbles until it is rasterized.
    Flats,
    /// A page of comic panels, with words on it or not: made from its settings like a text layer.
    Panels,
    /// A ruler layer (card 229): drawing rulers and a symmetry setup, no paint.
    Rulers,
    /// A correction layer: it recolours what is under it by its settings.
    Correction,
    /// A linked layer: its picture comes in over a wire of the board.
    Linked,
    /// A picture or words put on a model: made from its settings.
    Decal,
}

impl LayerKind {
    pub fn icon(self) -> &'static str {
        match self {
            LayerKind::Pixels => "brush",
            LayerKind::Folder => "folder",
            LayerKind::Fill => "filled_layer",
            LayerKind::Text => "text",
            LayerKind::Flats => "scribble",
            LayerKind::Panels => "columns",
            LayerKind::Rulers => "measure",
            LayerKind::Correction => "sliders",
            LayerKind::Linked => "link",
            LayerKind::Decal => "decal",
        }
    }
    pub fn colour(self) -> Color32 {
        match self {
            LayerKind::Pixels | LayerKind::Linked | LayerKind::Decal => crate::theme::Thing::Picture.colour(),
            LayerKind::Folder => crate::theme::Thing::Folder.colour(),
            LayerKind::Fill | LayerKind::Flats => crate::theme::Thing::Material.colour(),
            LayerKind::Text | LayerKind::Panels => crate::theme::Thing::Text.colour(),
            // The drawing rulers' own colour on the canvas.
            LayerKind::Rulers => crate::theme::GROUP_6,
            // The adjustments' own colour in the menus.
            LayerKind::Correction => crate::theme::GROUP_2,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            LayerKind::Pixels => "Picture layer",
            LayerKind::Folder => "Folder",
            LayerKind::Fill => "Fill layer",
            LayerKind::Text => "Text layer",
            LayerKind::Flats => "Flats layer",
            LayerKind::Panels => "Panel layer",
            LayerKind::Rulers => "Ruler layer",
            LayerKind::Correction => "Correction layer",
            LayerKind::Linked => "Linked layer: its picture comes in over a wire on the artboards",
            LayerKind::Decal => "Decal: a picture or words put on a model",
        }
    }
    /// What it shows is made from settings or comes in over a wire, so paint tools leave it alone (its mask still takes paint).
    pub fn made(self) -> bool {
        use LayerKind::{Correction, Decal, Fill, Flats, Linked, Panels, Text};
        matches!(self, Fill | Flats | Text | Panels | Correction | Linked | Decal)
    }
    /// It has pixels of its own to merge (a folder mixes others; a ruler or correction layer holds none).
    pub fn has_pixels(self) -> bool {
        !matches!(self, LayerKind::Folder | LayerKind::Rulers | LayerKind::Correction)
    }
}

impl Layer {
    pub fn kind(&self) -> LayerKind {
        if self.folder {
            LayerKind::Folder
        } else if self.rulers.is_some() {
            LayerKind::Rulers
        } else if self.correction.is_some() {
            LayerKind::Correction
        } else if let Some(t) = &self.text {
            if t.sheet.is_some() { LayerKind::Panels } else { LayerKind::Text }
        } else if self.fill.is_some() {
            LayerKind::Fill
        } else if self.linked.is_some() && self.wired {
            LayerKind::Linked
        } else if self.flats.is_some() {
            LayerKind::Flats
        } else if self.decal.is_some() {
            LayerKind::Decal
        } else {
            LayerKind::Pixels
        }
    }
    pub fn has_pixels(&self) -> bool {
        self.kind().has_pixels()
    }
}

/// An edit of the current layer that a layer can refuse.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    /// Change its pixels: paint tools, fills, clearing.
    Paint,
    /// Run a filter or adjustment on it: also needs the layer shown, as a hidden one shows no preview or result.
    Filter,
    /// Move or transform its pixels (Move tool, transform box): also needs its position unlocked.
    Transform,
}

pub const FOLDER_HIDDEN: &str = "This layer's folder is hidden: show the folder first";
pub(super) const PIXELS_LOCKED: &str = "This layer's pixels are locked: unlock them in the Layers panel";
pub(super) const PLACE_LOCKED: &str = "This layer's position is locked: unlock it in the Layers panel";

impl Stack {
    /// Alpha lock holds for what is painted on now: the current layer has it on, and it is not its mask that is edited.
    pub fn keeps_alpha(&self) -> bool {
        self.list[self.active].keep_alpha && !self.mask_edit
    }
    /// Why `edit` can't go on the current target (the active layer, or its mask while the mask is edited), or None
    /// when it can. The reason says how to fix it.
    pub fn why_not(&self, edit: Edit) -> Option<&'static str> {
        let k = self.active;
        let l = self.list.get(k)?;
        let kind = l.kind();
        // A folder's or a made layer's mask takes paint (QA-0194); their own pixels don't.
        if kind == LayerKind::Folder && !self.mask_edit {
            return Some("This is a folder: pick a layer in it");
        }
        // Not even on a mask: a ruler layer shows no pixels at all.
        if kind == LayerKind::Rulers {
            return Some("This is a ruler layer: pick a picture layer to paint on");
        }
        if self.hidden_by_folder(k) {
            return Some(FOLDER_HIDDEN);
        }
        if edit == Edit::Filter && !l.shown {
            return Some("This layer is hidden: show it to change it");
        }
        if l.lock_pixels {
            return Some(PIXELS_LOCKED);
        }
        // A linked layer moves and turns as a whole, whatever picture comes in.
        let placed = kind == LayerKind::Linked && edit == Edit::Transform;
        if kind.made() && !placed && !self.mask_edit {
            return Some(match kind {
                LayerKind::Text => "This is a text layer: change it with the Text tool, or rasterize it from its layer menu",
                LayerKind::Flats => "This is a flats layer: use the Scribble flats tool, or rasterize it from its layer menu",
                LayerKind::Panels => "This is a panel layer: change it with the Panels tool, or rasterize it from its layer menu",
                LayerKind::Correction => "This is a correction layer: paint on its mask, or pick a picture layer",
                LayerKind::Linked => "This is a linked layer: paint on the canvas it comes from, or rasterize it from its layer menu",
                LayerKind::Decal => "This is a decal: pick another layer to paint on, or rasterize it from its layer menu",
                _ => "This is a fill layer: paint on its mask, or rasterize it from its layer menu",
            });
        }
        if edit == Edit::Transform && l.lock_pos {
            return Some(PLACE_LOCKED);
        }
        None
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/kind/tests.rs"]
mod tests;
