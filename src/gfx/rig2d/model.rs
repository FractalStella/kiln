use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    SoftLight,
    HardLight,
    ColorDodge,
    ColorBurn,
    LinearDodge,
    LinearBurn,
    Darken,
    Lighten,
    Difference,
    Exclusion,
    Subtract,
    Divide,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Hue,
    Saturation,
    Color,
    Luminosity,
    DarkerColor,
    LighterColor,
    Dissolve,
}
impl Blend {
    pub const ALL: [Blend; 27] = [
        Blend::Normal,
        Blend::Multiply,
        Blend::Screen,
        Blend::Overlay,
        Blend::SoftLight,
        Blend::HardLight,
        Blend::ColorDodge,
        Blend::ColorBurn,
        Blend::LinearDodge,
        Blend::LinearBurn,
        Blend::Darken,
        Blend::Lighten,
        Blend::Difference,
        Blend::Exclusion,
        Blend::Subtract,
        Blend::Divide,
        Blend::VividLight,
        Blend::LinearLight,
        Blend::PinLight,
        Blend::HardMix,
        Blend::Hue,
        Blend::Saturation,
        Blend::Color,
        Blend::Luminosity,
        Blend::DarkerColor,
        Blend::LighterColor,
        Blend::Dissolve,
    ];
    pub fn index(self) -> u32 {
        Self::ALL.iter().position(|b| *b == self).unwrap_or(0) as u32
    }
    pub fn label(self) -> &'static str {
        match self {
            Blend::Normal => "Normal",
            Blend::Multiply => "Multiply",
            Blend::Screen => "Screen",
            Blend::Overlay => "Overlay",
            Blend::SoftLight => "Soft light",
            Blend::HardLight => "Hard light",
            Blend::ColorDodge => "Colour dodge",
            Blend::ColorBurn => "Colour burn",
            Blend::LinearDodge => "Linear dodge (add)",
            Blend::LinearBurn => "Linear burn",
            Blend::Darken => "Darken",
            Blend::Lighten => "Lighten",
            Blend::Difference => "Difference",
            Blend::Exclusion => "Exclusion",
            Blend::Subtract => "Subtract",
            Blend::Divide => "Divide",
            Blend::VividLight => "Vivid light",
            Blend::LinearLight => "Linear light",
            Blend::PinLight => "Pin light",
            Blend::HardMix => "Hard mix",
            Blend::Hue => "Hue",
            Blend::Saturation => "Saturation",
            Blend::Color => "Colour",
            Blend::Luminosity => "Luminosity",
            Blend::DarkerColor => "Darker colour",
            Blend::LighterColor => "Lighter colour",
            Blend::Dissolve => "Dissolve",
        }
    }
}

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
