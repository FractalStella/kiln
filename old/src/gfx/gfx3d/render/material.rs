//! What a surface looks like to the renderer, and the pictures made for it.
use super::srgb_to_lin;
use crate::modules::SharedTex;
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlphaMode {
    Opaque,
    Cutout,
    Blend,
}
impl AlphaMode {
    pub fn label(self) -> &'static str {
        match self {
            AlphaMode::Opaque => "Opaque",
            AlphaMode::Cutout => "Cutout (alpha test)",
            AlphaMode::Blend => "Blend",
        }
    }
}

fn half() -> f32 {
    0.5
}
fn glass() -> f32 {
    1.5
}
fn white() -> [f32; 3] {
    [1.0; 3]
}
fn coat_rough() -> f32 {
    0.03
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coat {
    #[serde(default)]
    pub clearcoat: f32,
    #[serde(default = "coat_rough")]
    pub clearcoat_rough: f32,
    #[serde(default)]
    pub transmission: f32,
    #[serde(default = "glass")]
    pub ior: f32,
    #[serde(default = "half")]
    pub specular: f32,
    #[serde(default = "white")]
    pub specular_tint: [f32; 3],
    #[serde(default)]
    pub height_scale: f32,
}
impl Default for Coat {
    fn default() -> Self {
        Coat {
            clearcoat: 0.0,
            clearcoat_rough: 0.03,
            transmission: 0.0,
            ior: 1.5,
            specular: 0.5,
            specular_tint: [1.0; 3],
            height_scale: 0.0,
        }
    }
}
impl Coat {
    pub fn plain(&self) -> bool {
        *self == Coat::default()
    }
}

/// Places in `Material::maps` and in what `pack_maps` takes.
pub const ROUGHNESS: usize = 0;
pub const METAL: usize = 1;
pub const OCCLUSION: usize = 2;
pub const HEIGHT: usize = 3;

/// A material as it is drawn. Pictures go by the number of their shared texture.
#[derive(Clone, Debug)]
pub struct Material {
    pub id: u32,
    pub texture: Option<u32>,
    /// The normal map and its strength.
    pub normal: Option<(u32, f32)>,
    /// By `ROUGHNESS`, `METAL`, `OCCLUSION` and `HEIGHT`.
    pub maps: [Option<u32>; 4],
    /// Instead of `maps`, one picture that has them already as `pack_maps` makes it.
    pub packed: Option<u32>,
    pub color: [f32; 3],
    pub alpha: AlphaMode,
    pub cutoff: f32,
    pub double_sided: bool,
    pub unlit: bool,
    pub emissive: [f32; 3],
    pub emissive_strength: f32,
    pub roughness: f32,
    pub metallic: f32,
    pub coat: Coat,
    /// One of the project's own shaders instead of all this.
    pub shader: Option<String>,
}
impl Material {
    pub fn new(id: u32, texture: Option<u32>) -> Material {
        Material {
            id,
            texture,
            normal: None,
            maps: [None; 4],
            packed: None,
            color: [1.0; 3],
            alpha: AlphaMode::Opaque,
            cutoff: 0.5,
            double_sided: false,
            unlit: false,
            emissive: [0.0; 3],
            emissive_strength: 1.0,
            roughness: 1.0,
            metallic: 0.0,
            coat: Coat::default(),
            shader: None,
        }
    }
    /// Every picture but `maps`, which are packed into one of their own.
    pub(super) fn plain_textures(&self) -> impl Iterator<Item = u32> {
        self.texture.into_iter().chain(self.normal.map(|n| n.0)).chain(self.packed)
    }
}

fn grey_at(t: &SharedTex, u: f32, v: f32) -> u8 {
    let (x, y) = (((u * t.w as f32) as u32).min(t.w.saturating_sub(1)), ((v * t.h as f32) as u32).min(t.h.saturating_sub(1)));
    let i = ((y * t.w + x) * 4) as usize;
    t.rgba.get(i..i + 3).map_or(255, |c| ((u32::from(c[0]) * 54 + u32::from(c[1]) * 183 + u32::from(c[2]) * 19) / 256) as u8)
}

pub fn pack_maps(maps: [Option<&SharedTex>; 4]) -> Option<(u32, u32, Vec<u8>)> {
    let (rough, metal, occlusion, height) = (maps[ROUGHNESS], maps[METAL], maps[OCCLUSION], maps[HEIGHT]);
    let w = maps.iter().flatten().map(|t| t.w).max()?.clamp(1, 2048);
    let h = maps.iter().flatten().map(|t| t.h).max()?.clamp(1, 2048);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let read = |t: Option<&SharedTex>, otherwise: u8| t.map_or(otherwise, |t| grey_at(t, u, v));
            out.extend_from_slice(&[read(occlusion, 255), read(rough, 255), read(metal, 255), read(height, 128)]);
        }
    }
    Some((w, h, out))
}

pub fn harmonics(w: u32, h: u32, rgba: &[u8], strength: f32) -> [[f32; 4]; 9] {
    let mut sum = [[0.0f32; 3]; 9];
    let (sw, sh) = (w.clamp(1, 128), h.clamp(1, 64));
    if rgba.len() < (w * h * 4) as usize {
        return [[0.0; 4]; 9];
    }
    let mut total = 0.0;
    for y in 0..sh {
        let theta = (y as f32 + 0.5) / sh as f32 * std::f32::consts::PI;
        let area = theta.sin();
        for x in 0..sw {
            let phi = ((x as f32 + 0.5) / sw as f32 - 0.5) * std::f32::consts::TAU;
            let d = Vec3::new(theta.sin() * phi.sin(), theta.cos(), -theta.sin() * phi.cos());
            let (px, py) = ((x * w / sw).min(w - 1), (y * h / sh).min(h - 1));
            let i = ((py * w + px) * 4) as usize;
            let c = [0, 1, 2].map(|k| srgb_to_lin(f32::from(rgba[i + k]) / 255.0));
            for (j, b) in basis(d).iter().enumerate() {
                for k in 0..3 {
                    sum[j][k] += c[k] * b * area;
                }
            }
            total += area;
        }
    }
    let norm = 4.0 * std::f32::consts::PI / total.max(1e-6);
    let band = [1.0, 2.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 0.25, 0.25, 0.25, 0.25, 0.25];
    let mut out = [[0.0; 4]; 9];
    for j in 0..9 {
        for k in 0..3 {
            out[j][k] = sum[j][k] * norm * band[j] * strength;
        }
    }
    out[0][3] = 1.0;
    out
}

fn basis(d: Vec3) -> [f32; 9] {
    [
        0.282_095,
        0.488_603 * d.y,
        0.488_603 * d.z,
        0.488_603 * d.x,
        1.092_548 * d.x * d.y,
        1.092_548 * d.y * d.z,
        0.315_392 * (3.0 * d.z * d.z - 1.0),
        1.092_548 * d.x * d.z,
        0.546_274 * (d.x * d.x - d.y * d.y),
    ]
}

/// The numbered squares that show how a UV map lies.
pub fn checker_pixels(size: u32) -> Vec<u8> {
    let size = size.max(64);
    let cell = size / 8;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (cx, cy) = (x / cell, y / cell);
            let dark = (cx + cy) % 2 == 1;
            let hue = [(cx * 28 + 40) as u8, (cy * 24 + 60) as u8, 150];
            let rim = x % cell == 0 || y % cell == 0 || (x % cell < cell / 3 && y % cell < cell / 12);
            let c = if rim {
                [245, 245, 245]
            } else if dark {
                [hue[0] / 3 + 20, hue[1] / 3 + 20, hue[2] / 3 + 20]
            } else {
                hue
            };
            out.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/render/material/tests.rs"]
mod tests;
