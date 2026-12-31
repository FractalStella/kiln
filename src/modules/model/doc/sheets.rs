//! The sheets of a scene: the pictures that its materials are painted on. A sheet can serve several materials. The
//! painting itself, with its layers and undo, is the screen's (`screen::paintings`); the scene knows how far it has come,
//! so that one undo goes through both in the order things were done.
use super::{Doc, Id, Material, stamp};
use crate::gfx::gfx3d::render::material::AlphaMode;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Sheet {
    pub id: Id,
    pub name: String,
    /// Across and down, in pixels.
    pub size: [u32; 2],
    /// The colour, and how rough and how metal it is, where nobody painted that.
    #[serde(default = "white")]
    pub colour: [f32; 3],
    pub roughness: f32,
    pub metal: f32,
    /// How deep the painted bumps are.
    #[serde(default = "one")]
    pub depth: f32,
    /// How many steps of its painting are done (`Painting::at`). A file starts to count again.
    #[serde(skip)]
    pub painted: u64,
    /// The bumps that the painted ones lie on: baked from sculpted detail, or those of an imported file. The painting saves
    /// it, as a picture.
    #[serde(skip)]
    pub under: Option<Normals>,
}

/// A normal map as large as its sheet, four bytes for each pixel. Two are the same when neither was made anew.
#[derive(Clone)]
pub struct Normals {
    key: u64,
    px: Arc<Vec<u8>>,
}
impl Normals {
    pub fn new(px: Arc<Vec<u8>>) -> Normals {
        Normals { key: stamp(), px }
    }
    pub fn key(&self) -> u64 {
        self.key
    }
    pub fn px(&self) -> &Arc<Vec<u8>> {
        &self.px
    }
}
impl PartialEq for Normals {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
impl std::fmt::Debug for Normals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Normals {}", self.key)
    }
}

fn white() -> [f32; 3] {
    [1.0; 3]
}
fn one() -> f32 {
    1.0
}

/// A sheet's finished pictures, as games and other programs take them: four bytes for each pixel.
#[derive(Clone, PartialEq, Debug)]
pub struct Skin {
    pub size: [u32; 2],
    pub colour: Arc<Vec<u8>>,
    /// How rough in green and how metal in blue, as glTF and the renderer have it; none where the numbers say it all.
    pub surface: Option<Arc<Vec<u8>>>,
    pub roughness: f32,
    pub metal: f32,
    pub normal: Option<Arc<Vec<u8>>>,
}
pub type Skins = BTreeMap<Id, Skin>;

impl Doc {
    pub fn sheets(&self) -> &[Sheet] {
        &self.sheets
    }
    pub fn sheets_mut(&mut self) -> &mut [Sheet] {
        &mut self.sheets
    }
    pub fn sheet(&self, id: Id) -> Option<&Sheet> {
        self.sheets.iter().find(|s| s.id == id)
    }
    pub fn sheet_mut(&mut self, id: Id) -> Option<&mut Sheet> {
        self.sheets.iter_mut().find(|s| s.id == id)
    }
    /// Whether nothing painted on a sheet is seen through: no material on it has holes or is glass.
    pub fn is_solid(&self, sheet: Id) -> bool {
        self.materials.iter().filter(|m| m.sheet == Some(sheet)).all(|m| m.alpha == AlphaMode::Opaque)
    }
    /// The sheet that a material is painted on.
    pub fn sheet_of(&self, material: Id) -> Option<&Sheet> {
        self.sheet(self.material(material)?.sheet?)
    }
    /// Gives a material a sheet of its own, which starts with its colour, as rough and metal as it is. None when it is gone.
    pub fn add_sheet(&mut self, material: Id, size: [u32; 2]) -> Option<Id> {
        let m = self.material(material)?.clone();
        let id = self.next();
        let is_taken = |name: &str| self.sheets.iter().any(|s| s.name == name);
        let name = crate::util::text::numbered_name(&m.name, " ", is_taken);
        self.sheets.push(Sheet {
            id,
            name,
            size,
            colour: m.colour,
            roughness: m.roughness,
            metal: m.metal,
            depth: one(),
            painted: 0,
            under: None,
        });
        self.material_mut(material)?.sheet = Some(id);
        self.drop_unused_sheets();
        Some(id)
    }
    /// Paints a material on a sheet that is there already, or makes it plain again.
    pub fn set_sheet(&mut self, material: Id, sheet: Option<Id>) {
        let is_there = sheet.is_none_or(|id| self.sheet(id).is_some());
        if let Some(m) = self.material_mut(material).filter(|_| is_there) {
            m.sheet = sheet;
            self.drop_unused_sheets();
        }
    }
    /// Its materials are plain again.
    pub(super) fn delete_sheet(&mut self, id: Id) {
        self.materials.iter_mut().filter(|m| m.sheet == Some(id)).for_each(|m| m.sheet = None);
        self.drop_unused_sheets();
    }
    /// A sheet goes with the last material on it. Undo brings both back.
    pub(super) fn drop_unused_sheets(&mut self) {
        self.sheets.retain(|s| self.materials.iter().any(|m| m.sheet == Some(s.id)));
    }
    /// After a damaged file: no material points at a sheet that is not there.
    pub(super) fn mend_sheets(&mut self) {
        for s in &mut self.sheets {
            s.size = s.size.map(|n| n.clamp(1, MOST_PIXELS));
            (s.roughness, s.metal) = (s.roughness.clamp(0.0, 1.0), s.metal.clamp(0.0, 1.0));
            s.depth = s.depth.clamp(0.0, MOST_DEPTH);
        }
        let sheets = &self.sheets;
        for m in &mut self.materials {
            m.sheet = m.sheet.filter(|id| sheets.iter().any(|s| s.id == *id));
        }
        self.drop_unused_sheets();
    }
}

/// The longest side of a sheet, as far as every graphics card goes.
pub const MOST_PIXELS: u32 = 8192;
pub const MOST_DEPTH: f32 = 8.0;

impl Material {
    /// It as its painted sheet makes it: the pictures hold the colours as they are, so its own must not mix in.
    pub fn painted(&self, skin: &Skin) -> Material {
        let (roughness, metal) = if skin.surface.is_some() { (1.0, 1.0) } else { (skin.roughness, skin.metal) };
        Material { colour: [1.0; 3], roughness, metal, ..self.clone() }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/sheets/tests.rs"]
mod tests;
