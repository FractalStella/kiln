//! Reference pictures: drawings and photos that stand in the scene to model after. A game never gets them.
use super::{Body, Doc, Id, Kind, Object, Place};
use crate::{
    gfx::gfx3d::mesh::{Mesh, layers::UV},
    modules::{PictureTags, SharedTex},
};
use glam::{EulerRot, Quat, Vec3};
use std::sync::Arc;

/// The side of the model that a picture shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shows {
    Front,
    Side,
    Top,
}
impl Shows {
    /// Where it stands: behind the middle, so that the model is in front of it, and looking at who sees that side.
    fn place(self) -> Place {
        const BEHIND: f32 = 2.0;
        let (at, turn) = match self {
            Shows::Front => (Vec3::NEG_Z * BEHIND, Quat::IDENTITY),
            Shows::Side => (Vec3::NEG_X * BEHIND, Quat::from_rotation_y(90f32.to_radians())),
            // Below the ground only just: from above it is behind everything anyway.
            Shows::Top => (Vec3::new(0.0, -0.01, HEIGHT / 2.0), Quat::from_rotation_x(-90f32.to_radians())),
        };
        let (y, x, z) = turn.to_euler(EulerRot::YXZ);
        Place { at: at.to_array(), turn: [x, y, z].map(f32::to_degrees), ..Default::default() }
    }
}
/// How high a new picture is, in metres.
const HEIGHT: f32 = 2.0;
/// How strong a new one shows, so that the model stands out from it.
const STRENGTH: f32 = 0.5;

#[derive(Clone)]
pub struct Picture {
    /// The file as it was: it is saved again without loss.
    pub file: Arc<Vec<u8>>,
    /// How strong it shows, 0 to 1.
    strength: f32,
    /// The pixels of the file, and as they are drawn.
    pixels: Arc<Vec<u8>>,
    pub drawn: SharedTex,
    /// The sheet that it is on.
    pub body: Body,
}
impl Picture {
    /// None when the file is no picture.
    pub fn read(id: Id, file: Vec<u8>, strength: f32) -> Option<Picture> {
        let decoded = crate::imgfmt::decode_rgba(&file).filter(|(w, h, _)| *w > 0 && *h > 0)?;
        Some(Picture::new(id, file, decoded, strength))
    }
    /// An empty sheet for a file that cannot be read, so that saving the scene again does not lose it.
    pub fn unread(id: Id, file: Vec<u8>, strength: f32) -> Picture {
        Picture::new(id, file, (1, 1, vec![u8::MAX; 4]), strength)
    }
    fn new(id: Id, file: Vec<u8>, (w, h, pixels): (u32, u32, Vec<u8>), strength: f32) -> Picture {
        let pixels = Arc::new(pixels);
        let tags = PictureTags { dpi: PictureTags::SCREEN_DPI, linear: false };
        let drawn = SharedTex { id, name: String::new(), w, h, rgba: pixels.clone(), rev: 0, tags };
        let half = HEIGHT / 2.0 * w as f32 / h as f32;
        let corners = [[-half, 0.0], [half, 0.0], [half, HEIGHT], [-half, HEIGHT]].map(|[x, y]| Vec3::new(x, y, 0.0));
        let mut sheet = Mesh::new(corners.to_vec(), &[], [[0, 1, 2, 3]]).0;
        sheet.layer_mut(UV, "").copy_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        let mut picture = Picture { file: Arc::new(file), strength: 1.0, pixels, drawn, body: Body::new(sheet, vec![id]) };
        picture.set_strength(strength);
        picture
    }
    /// The memory that another strength of it takes.
    pub fn bytes(&self) -> usize {
        self.drawn.rgba.len()
    }
    pub fn strength(&self) -> f32 {
        self.strength
    }
    pub fn set_strength(&mut self, strength: f32) {
        self.strength = strength.clamp(0.0, 1.0);
        let mut pixels = (*self.pixels).clone();
        for alpha in pixels.iter_mut().skip(3).step_by(4) {
            *alpha = (f32::from(*alpha) * self.strength).round() as u8;
        }
        self.drawn.rgba = Arc::new(pixels);
        self.drawn.rev = super::stamp() as u32;
    }
}
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Picture {} x {} at {}", self.drawn.w, self.drawn.h, self.strength)
    }
}
impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.file, &other.file) && self.strength == other.strength
    }
}

impl Doc {
    pub fn picture(&self, id: Id) -> Option<&Picture> {
        self.pictures.get(&id).map(|p| &**p)
    }
    pub fn picture_mut(&mut self, id: Id) -> Option<&mut Picture> {
        self.pictures.get_mut(&id).map(Arc::make_mut)
    }
    pub fn pictures(&self) -> impl Iterator<Item = (Id, &Picture)> {
        self.pictures.iter().map(|(id, p)| (*id, &**p))
    }
    /// The picture that an object shows.
    pub fn picture_of(&self, object: Id) -> Option<Id> {
        match self.object(object)?.kind {
            Kind::Picture(id) => Some(id),
            _ => None,
        }
    }
    /// Stands a picture in the scene, locked so that a click goes to the model. None when the file is no picture.
    pub fn add_picture(&mut self, name: &str, file: Vec<u8>, shows: Shows) -> Option<Id> {
        let last = self.last;
        let id = self.next();
        let Some(picture) = Picture::read(id, file, STRENGTH) else {
            // Then nothing has changed, and there is no step to undo.
            self.last = last;
            return None;
        };
        self.pictures.insert(id, Arc::new(picture));
        let object = self.add(name, Kind::Picture(id), None, shows.place());
        if let Some(Object { locked, .. }) = self.object_mut(object) {
            *locked = true;
        }
        Some(object)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/pictures/tests.rs"]
pub(super) mod tests;
