//! One layer or folder, with everything that is set on it.

use std::collections::BTreeMap;

use kiln_base::blend::Blend;
use kiln_nodes::id::Id;
use kiln_nodes::wires::From;
use serde_json::Value;

use crate::correction::Correction;
use crate::effects::Effects;
use crate::fill::Filled;
use crate::flats::Flats;
use crate::pixels::{Pixel, Pixels};
use crate::received::Received;
use crate::rulers::Rulers;

/// A layer, or a folder of layers.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: Id,
    pub name: String,
    pub kind: Kind,
    /// Where the wire comes from that brings what it is. Without one, it is edited here.
    pub from: Option<From>,
    pub brought: Brought,
    /// The folder it is in. [`crate::Layers`] changes it, as what is in a folder also has its place in the list.
    pub folder: Option<Id>,
    pub shown: bool,
    /// 0 to 1.
    pub opacity: f32,
    pub blend: Blend,
    /// Shown in this colour: dark parts take it, light parts fade to white. Its pixels keep their own.
    pub tint: Option<[u8; 3]>,
    /// It only shows where the first layer below it that is not clipped has paint.
    pub clipped: bool,
    /// Painting changes its colours, not where it has paint.
    pub keep_alpha: bool,
    /// Nothing can paint on it.
    pub lock_pixels: bool,
    /// It cannot be moved.
    pub lock_position: bool,
    /// The fill tool and the wand look at this one instead of the layer that is painted on. One layer at a time has it.
    pub reference: bool,
    /// It has a dot of its own on the canvas, for a wire that takes only this layer.
    pub has_dot: bool,
    /// Only to look at: it is in no export, and no other canvas gets it.
    pub only_here: bool,
    pub mask: Option<Mask>,
    pub effects: Effects,
    /// Fields that this Kiln does not know. They are saved again as they were.
    pub other: BTreeMap<String, Value>,
}

/// Which version of what its wire brings a layer has, for who brings it. None when nobody said anything yet.
///
/// What came belongs to where it was made: it is no part of the drawing, and another version is no step to undo. So two of
/// these are always the same.
#[derive(Clone, Copy, Debug, Default)]
pub struct Brought(pub Option<u64>);

impl PartialEq for Brought {
    fn eq(&self, _: &Brought) -> bool {
        true
    }
}

/// What a layer is.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Painted by hand.
    Paint(Pixels),
    /// It has no pixels: it shows the layers in it.
    Folder {
        /// They are mixed with each other first, and the result is laid over like one layer. Otherwise they mix straight
        /// with what is below the folder: see [`Layer::passes_through`].
        isolated: bool,
    },
    /// One colour, or a pattern.
    Fill(Filled),
    /// It has no pixels: it changes the colours of what is below it.
    Correction(Correction),
    /// The picture that its wire brings.
    Received(Received),
    /// It has no pixels, and is in no picture: strokes follow what is on it.
    Rulers(Rulers),
    /// Flat colours that follow lines, from rough strokes.
    Flats(Flats),
    /// A kind that this Kiln does not know, by its name in files, with the pixels it was saved with.
    Unknown(String, Pixels),
}

/// A picture that hides its layer where it is dark.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    /// Pixels like those of a layer, so that every tool can paint on it. See [`shows`].
    pub pixels: Pixels,
    /// Off, it hides nothing.
    pub on: bool,
}

/// How much a pixel of a mask shows of the layer, 0 to 255: how light it is, and how opaque. So the eraser hides, as black
/// paint does.
pub fn shows([r, g, b, a]: Pixel) -> u8 {
    let light = (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000;
    (light * u32::from(a) / 255) as u8
}

impl Mask {
    /// One that shows all of the layer.
    pub fn open(size: [u32; 2]) -> Mask {
        Mask { pixels: Pixels::filled(size, [255; 4]), on: true }
    }

    /// From how much it shows at each place, row by row, such as a selection. None when there are too few or too many.
    pub fn from_values(size: [u32; 2], values: &[u8]) -> Option<Mask> {
        let pixels: Vec<Pixel> = values.iter().map(|v| [*v, *v, *v, 255]).collect();
        Some(Mask { pixels: Pixels::from_rows(size, &pixels)?, on: true })
    }
}

/// Something the user wants to do with the pixels of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Paint, fill or erase.
    Paint,
    /// Change all of it with a filter. It has to be seen, or there is nothing to judge.
    Filter,
    /// Move or turn it.
    Transform,
}

impl Layer {
    /// A new one that shows its pixels as they are. A new folder passes through.
    pub fn new(name: impl Into<String>, kind: Kind) -> Layer {
        Layer {
            id: Id::random(),
            name: name.into(),
            kind,
            from: None,
            brought: Brought::default(),
            folder: None,
            shown: true,
            opacity: 1.0,
            blend: Blend::Normal,
            tint: None,
            clipped: false,
            keep_alpha: false,
            lock_pixels: false,
            lock_position: false,
            reference: false,
            has_dot: false,
            only_here: false,
            mask: None,
            effects: Effects::default(),
            other: BTreeMap::new(),
        }
    }

    pub fn is_folder(&self) -> bool {
        matches!(self.kind, Kind::Folder { .. })
    }

    /// The rulers on it, when it is a layer of those.
    pub fn rulers(&self) -> Option<&Rulers> {
        if let Kind::Rulers(rulers) = &self.kind { Some(rulers) } else { None }
    }

    /// Its pixels. A folder, a correction and rulers have none.
    pub fn pixels(&self) -> Option<&Pixels> {
        match &self.kind {
            Kind::Paint(pixels) | Kind::Unknown(_, pixels) => Some(pixels),
            Kind::Fill(filled) => Some(filled.pixels()),
            Kind::Received(received) => Some(received.pixels()),
            Kind::Flats(flats) => Some(flats.pixels()),
            Kind::Folder { .. } | Kind::Correction(_) | Kind::Rulers(_) => None,
        }
    }

    /// The pixels that can be painted on: only those of a layer painted by hand.
    pub fn paint(&mut self) -> Option<&mut Pixels> {
        match &mut self.kind {
            Kind::Paint(pixels) => Some(pixels),
            _ => None,
        }
    }

    /// Its mask, when it has one that is on.
    pub fn hides(&self) -> Option<&Pixels> {
        self.mask.as_ref().filter(|mask| mask.on).map(|mask| &mask.pixels)
    }

    /// Whether it is a folder whose layers mix straight with what is below it, as if there was no folder. Its opacity and its
    /// mask then fade them in. Everything else that can be set needs a picture of the folder by itself.
    pub fn passes_through(&self) -> bool {
        matches!(self.kind, Kind::Folder { isolated: false })
            && self.blend == Blend::Normal
            && self.tint.is_none()
            && !self.clipped
            && !self.effects.is_drawn()
    }

    /// Whether it looks the same but for its pixels and those of its mask.
    pub(crate) fn is_same_but_pixels(&self, other: &Layer) -> bool {
        let kinds = match (&self.kind, &other.kind) {
            (Kind::Paint(_), Kind::Paint(_)) | (Kind::Fill(_), Kind::Fill(_)) | (Kind::Received(_), Kind::Received(_)) => true,
            (Kind::Flats(_), Kind::Flats(_)) => true,
            // They are in no picture.
            (Kind::Rulers(_), Kind::Rulers(_)) => true,
            (Kind::Unknown(a, _), Kind::Unknown(b, _)) => a == b,
            (a @ (Kind::Folder { .. } | Kind::Correction(_)), b) => a == b,
            _ => false,
        };
        let masks = match (&self.mask, &other.mask) {
            (Some(a), Some(b)) => a.on == b.on,
            (a, b) => a.is_none() && b.is_none(),
        };
        // Every field is named, so that one that is new cannot be forgotten here.
        let Layer {
            id,
            name: _,
            kind: _,
            from: _,
            brought: _,
            folder,
            shown,
            opacity,
            blend,
            tint,
            clipped,
            keep_alpha: _,
            lock_pixels: _,
            lock_position: _,
            reference: _,
            has_dot: _,
            only_here: _,
            mask: _,
            effects,
            other: _,
        } = self;
        kinds
            && masks
            && (id, folder, shown, opacity, blend) == (&other.id, &other.folder, &other.shown, &other.opacity, &other.blend)
            && (tint, clipped, effects) == (&other.tint, &other.clipped, &other.effects)
    }
}
