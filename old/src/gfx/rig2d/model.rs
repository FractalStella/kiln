use std::sync::Arc;

// `Blend` moved to `crates/base/src/blend.rs`.

#[derive(Clone, Copy, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct GroupProps {
    pub blend: u32,
    pub isolated: bool,
}
impl GroupProps {
    pub fn blend(&self) -> Blend {
        Blend::ALL[(self.blend as usize).min(Blend::ALL.len() - 1)]
    }
}

pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub a: Vec<u8>,
    pub init: u8,
}

pub enum ImpNode {
    Group {
        name: String,
        opacity: f32,
        hidden: bool,
        blend: Blend,
        isolated: bool,
        children: Vec<ImpNode>,
    },
    Layer {
        name: String,
        opacity: f32,
        hidden: bool,
        blend: Blend,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        rgba: Vec<u8>,
        masks: Vec<Arc<Mask>>,
        clip_base: Option<usize>,
    },
}
pub struct ImpDoc {
    pub width: u32,
    pub height: u32,
    pub nodes: Vec<ImpNode>,
    pub notes: Vec<String>,
    pub rig: Option<crate::import::gltf_rig::GltfRig>,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ImportOpts {
    pub hidden: bool,
    pub paper: bool,
    pub masks: bool,
    pub clip: bool,
}
impl Default for ImportOpts {
    fn default() -> Self {
        Self { hidden: true, paper: false, masks: true, clip: true }
    }
}
