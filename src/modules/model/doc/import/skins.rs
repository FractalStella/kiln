//! The pictures of a material in a file, as one skin for a sheet.
use super::super::sheets::{MOST_PIXELS, Skin};
use crate::{
    formats::glb,
    gfx::gfx3d::render::{srgb_of, srgb_to_lin},
    imgfmt::decode_rgba,
};
use std::{path::Path, sync::Arc};

/// The files of a material's pictures, and the numbers that go with them.
#[derive(Default)]
pub(super) struct Files {
    pub colour: Option<Vec<u8>>,
    /// With the part of a pixel that says it: 0 red to 3 alpha.
    pub rough: Option<(Vec<u8>, usize)>,
    pub metal: Option<(Vec<u8>, usize)>,
    pub normal: Option<Vec<u8>>,
    /// What the pictures are multiplied by, or what counts without one. The colour as on screen.
    pub tint: [f32; 3],
    pub roughness: f32,
    pub metalness: f32,
    pub is_opaque: bool,
}

type Pixels = (u32, u32, Vec<u8>);

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The pixels of a picture stretched to `size`, each from the nearest there is: the pictures of a material hardly ever
/// have different sizes.
fn stretched((w, h, px): Pixels, size: [u32; 2]) -> Vec<u8> {
    if [w, h] == size {
        return px;
    }
    let near = |at: u32, from: u32, to: u32| (at as u64 * from as u64 / to as u64) as usize;
    let mut out = Vec::with_capacity(size[0] as usize * size[1] as usize * 4);
    for y in 0..size[1] {
        let row = near(y, h, size[1]) * w as usize;
        for x in 0..size[0] {
            let i = (row + near(x, w, size[0])) * 4;
            out.extend_from_slice(&px[i..i + 4]);
        }
    }
    out
}

impl Files {
    /// None when no picture can be read. What those that cannot be read were for goes into `broken`.
    pub fn skin(self, broken: &mut Vec<&'static str>) -> Option<Skin> {
        let mut read = |file: Option<Vec<u8>>, what: &'static str| {
            let read = decode_rgba(&file?).filter(|(w, h, _)| *w > 0 && *h > 0);
            if read.is_none() {
                broken.push(what);
            }
            read
        };
        let (rough, rough_part) = self.rough.map_or((None, 0), |(f, part)| (Some(f), part));
        let (metal, metal_part) = self.metal.map_or((None, 0), |(f, part)| (Some(f), part));
        let colour = read(self.colour, "colour");
        let rough = read(rough, "roughness");
        let metal = read(metal, "metal");
        let normal = read(self.normal, "normal");
        let size = [&colour, &rough, &metal, &normal].into_iter().flatten().map(|(w, h, _)| [*w, *h]).next()?;
        let size = size.map(|n| n.min(MOST_PIXELS));
        let pixels = size[0] as usize * size[1] as usize;
        let mut painted = colour.map_or_else(|| vec![u8::MAX; pixels * 4], |px| stretched(px, size));
        let tint = self.tint.map(srgb_to_lin);
        for px in painted.chunks_exact_mut(4) {
            if self.tint != [1.0; 3] {
                for k in 0..3 {
                    px[k] = byte(srgb_of(srgb_to_lin(px[k] as f32 / 255.0) * tint[k]));
                }
            }
            if self.is_opaque {
                px[3] = u8::MAX;
            }
        }
        let has_surface = rough.is_some() || metal.is_some();
        let one = |picture: Option<Pixels>, part: usize, times: f32| -> Vec<u8> {
            match picture {
                Some(px) => stretched(px, size).chunks_exact(4).map(|p| byte(p[part] as f32 / 255.0 * times)).collect(),
                None => vec![byte(times); pixels],
            }
        };
        let surface = has_surface.then(|| {
            let (rough, metal) = (one(rough, rough_part, self.roughness), one(metal, metal_part, self.metalness));
            rough.into_iter().zip(metal).flat_map(|(r, m)| [u8::MAX, r, m, u8::MAX]).collect()
        });
        let normal = normal.map(|px| stretched(px, size));
        Some(Skin {
            size,
            colour: Arc::new(painted),
            surface: surface.map(Arc::new),
            roughness: self.roughness,
            metal: self.metalness,
            normal: normal.map(Arc::new),
        })
    }
}

/// The file of a picture that a glTF file holds or names.
pub(super) fn file_of(picture: &gltf::Texture, buffers: &[Vec<u8>], base: Option<&Path>) -> Option<Vec<u8>> {
    match picture.source().source() {
        gltf::image::Source::View { view, .. } => {
            let from = view.offset();
            Some(buffers.get(view.buffer().index())?.get(from..from.checked_add(view.length())?)?.to_vec())
        }
        gltf::image::Source::Uri { uri, .. } => glb::load_uri(uri, base).ok(),
    }
}
