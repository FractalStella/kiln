//! Document model shared by importers, the GPU compositor and the editor.
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Blend {
    #[default] Normal, Multiply, Screen, Overlay, SoftLight, HardLight, ColorDodge, ColorBurn, LinearDodge, LinearBurn,
    Darken, Lighten, Difference, Exclusion, Subtract, Divide, VividLight, LinearLight, PinLight, HardMix,
}
impl Blend {
    pub const ALL: [Blend; 20] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Overlay, Blend::SoftLight, Blend::HardLight, Blend::ColorDodge, Blend::ColorBurn, Blend::LinearDodge, Blend::LinearBurn, Blend::Darken, Blend::Lighten, Blend::Difference, Blend::Exclusion, Blend::Subtract, Blend::Divide, Blend::VividLight, Blend::LinearLight, Blend::PinLight, Blend::HardMix];
    pub fn index(self) -> u32 { Self::ALL.iter().position(|b| *b == self).unwrap_or(0) as u32 }
    pub fn label(self) -> &'static str {
        match self { Blend::Normal => "Normal", Blend::Multiply => "Multiply", Blend::Screen => "Screen", Blend::Overlay => "Overlay", Blend::SoftLight => "Soft light", Blend::HardLight => "Hard light", Blend::ColorDodge => "Color dodge", Blend::ColorBurn => "Color burn", Blend::LinearDodge => "Linear dodge (add)", Blend::LinearBurn => "Linear burn", Blend::Darken => "Darken", Blend::Lighten => "Lighten", Blend::Difference => "Difference", Blend::Exclusion => "Exclusion", Blend::Subtract => "Subtract", Blend::Divide => "Divide", Blend::VividLight => "Vivid light", Blend::LinearLight => "Linear light", Blend::PinLight => "Pin light", Blend::HardMix => "Hard mix" }
    }
}

/// Per-group compositing options (side table in `Ext`; a missing entry = flat, Normal: how old projects behave).
#[derive(Clone, Copy, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct GroupProps { pub blend: u32, pub isolated: bool }
impl GroupProps { pub fn blend(&self) -> Blend { Blend::ALL[(self.blend as usize).min(19)] } }

/// A mask in document pixels. `a` is coverage 0..255; outside the rectangle the value is `init`.
pub struct Mask { pub x: i32, pub y: i32, pub w: u32, pub h: u32, pub a: Vec<u8>, pub init: u8 }

/// What an importer produces: a tree, bottom layer first.
pub enum ImpNode {
    /// `blend` / `isolated`: an isolated group is composited on its own first and then blended as a whole (Clip Studio folders, Photoshop groups that are not "pass through").
    Group { name: String, opacity: f32, hidden: bool, blend: Blend, isolated: bool, children: Vec<ImpNode> },
    Layer { name: String, opacity: f32, hidden: bool, blend: Blend, x: i32, y: i32, w: u32, h: u32, rgba: Vec<u8>, masks: Vec<Arc<Mask>>, clip_base: Option<usize> },
}
pub struct ImpDoc { pub width: u32, pub height: u32, pub nodes: Vec<ImpNode>, pub notes: Vec<String>, /** glTF / GLB rigs bring bones, skins and clips (see import/gltf_rig.rs) */ pub rig: Option<crate::import::gltf_rig::GltfRig> }

#[derive(Clone, Copy, Debug)]
pub struct ImportOpts { pub hidden: bool, pub paper: bool, pub masks: bool, pub clip: bool }
impl Default for ImportOpts { fn default() -> Self { Self { hidden: false, paper: false, masks: true, clip: true } } }
