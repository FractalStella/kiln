//! The light around a scene: sky, sun, fog and lamps, as the game gets them.
use crate::util::color::hex_to_f32 as hex;
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightKind {
    Omni,
    Spot,
    Dir,
    Area,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Light {
    pub kind: LightKind,
    pub color: [f32; 3],
    pub energy: f32,
    pub range: f32,
    pub angle: f32,
    #[serde(default = "soft_size")]
    pub size: f32,
}
fn soft_size() -> f32 {
    0.25
}
impl Default for Light {
    fn default() -> Self {
        Light { kind: LightKind::Omni, color: [1.0, 0.85, 0.63], energy: 1.5, range: 8.0, angle: 40.0, size: 0.25 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fog {
    pub on: bool,
    pub color: [f32; 3],
    pub exp: bool,
    pub near: f32,
    pub far: f32,
    pub density: f32,
    #[serde(default)]
    pub exp2: bool,
    #[serde(default = "one")]
    pub light_energy: f32,
    #[serde(default)]
    pub sun_scatter: f32,
    #[serde(default)]
    pub aerial: f32,
    #[serde(default = "one")]
    pub sky_affect: f32,
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub height_density: f32,
    #[serde(default = "one")]
    pub curve: f32,
    #[serde(default = "one")]
    pub strength: f32,
}
fn one() -> f32 {
    1.0
}
impl Default for Fog {
    fn default() -> Self {
        Fog {
            on: false,
            color: [0.5; 3],
            exp: false,
            near: 10.0,
            far: 100.0,
            density: 0.01,
            exp2: false,
            light_energy: 1.0,
            sun_scatter: 0.0,
            aerial: 0.0,
            sky_affect: 1.0,
            height: 0.0,
            height_density: 0.0,
            curve: 1.0,
            strength: 1.0,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vol {
    pub on: bool,
    pub density: f32,
    pub albedo: [f32; 3],
    pub emission: [f32; 3],
    pub emission_energy: f32,
    pub gi_inject: f32,
    pub anisotropy: f32,
    pub length: f32,
    pub detail_spread: f32,
    pub ambient_inject: f32,
    pub sky_affect: f32,
    pub temporal: bool,
    pub temporal_amount: f32,
}
impl Default for Vol {
    fn default() -> Self {
        Vol {
            on: false,
            density: 0.05,
            albedo: [1.0; 3],
            emission: [0.0; 3],
            emission_energy: 1.0,
            gi_inject: 1.0,
            anisotropy: 0.2,
            length: 64.0,
            detail_spread: 2.0,
            ambient_inject: 0.0,
            sky_affect: 1.0,
            temporal: true,
            temporal_amount: 0.9,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sky {
    pub top: [f32; 3],
    pub horizon: [f32; 3],
    pub ground: [f32; 3],
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sun {
    pub on: bool,
    pub color: [f32; 3],
    pub energy: f32,
    pub yaw: f32,
    pub pitch: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Env {
    #[serde(default)]
    pub extra: crate::godot_props::Opts,
    #[serde(default)]
    pub sky_physical: bool,
    #[serde(default)]
    pub sky_panorama: bool,
    #[serde(default)]
    pub links: crate::godot_props::Links,
    #[serde(default)]
    pub vol: Vol,
    pub fog: Fog,
    pub sky: Sky,
    pub ambient: [f32; 3],
    pub ambient_energy: f32,
    pub sun: Sun,
    pub tonemap: String,
    pub glow: bool,
    pub glow_intensity: f32,
}
impl Default for Env {
    fn default() -> Self {
        Env {
            extra: Default::default(),
            sky_physical: false,
            sky_panorama: false,
            links: Default::default(),
            vol: Vol::default(),
            fog: Fog { on: true, color: hex(0x2a2622), exp: false, near: 6.0, far: 40.0, density: 0.04, ..Default::default() },
            sky: Sky { top: hex(0x1b1d24), horizon: hex(0x4a3b30), ground: hex(0x14110e) },
            ambient: hex(0x8a7f70),
            ambient_energy: 0.6,
            sun: Sun { on: true, color: hex(0xffe2b8), energy: 0.9, yaw: 35.0, pitch: -50.0 },
            tonemap: "filmic".into(),
            glow: false,
            glow_intensity: 0.6,
        }
    }
}
impl Env {
    /// The picture that surrounds the scene instead of the sky's gradient.
    pub fn panorama(&self) -> Option<u32> {
        self.links.get("PanoramaSkyMaterial.panorama").filter(|_| self.sky_panorama)?.parse().ok()
    }
    pub fn sun_dir(&self) -> Vec3 {
        let (y, p) = (self.sun.yaw.to_radians(), self.sun.pitch.to_radians());
        Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos())
    }
}
