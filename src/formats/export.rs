use crate::{
    doc::*,
    gpu::*,
    rig::{scene::CamView, *},
};
use anyhow::{Result, bail};
use rayon::prelude::*;
use serde_json::{Value, json};
pub mod fbx;
mod gltf;
pub mod vrm;
pub use gltf::glb_for;
#[allow(unused_imports)]
use gltf::*;
mod frames;
#[allow(unused_imports)]
use frames::*;
pub use frames::{
    AnimOpts, GIF_MAX_FPS, Progress, anim_bounds, anim_image, anim_image_with, anim_rate, export_camera, filter_note, fit_scale,
    render_frames_at, render_frames_in, sheet, sheet_files, sheet_files_p, sheet_p, sprite_frames_tres,
};
mod godot_out;
#[allow(unused_imports)]
use godot_out::*;
pub use godot_out::{
    KILN_FX_SCRIPT, glb_has_fx, glb_needs_script, godot_scene, refresh_fx_scripts, res_path, rig_import_cleared, sfx_files,
};

fn png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    Ok(crate::util::imgfmt::png_small(w, h, rgba)?)
}

struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
    accs: Vec<Value>,
}
impl Bin {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while self.data.len() % 4 != 0 {
            self.data.push(0);
        }
        let off = self.data.len();
        self.data.extend_from_slice(bytes);
        let mut v = json!({"buffer": 0, "byteOffset": off, "byteLength": bytes.len()});
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.views.push(v);
        self.views.len() - 1
    }
    fn acc(
        &mut self,
        bytes: &[u8],
        target: Option<u32>,
        comp: u32,
        count: usize,
        ty: &str,
        minmax: Option<([f32; 3], [f32; 3])>,
        _norm: bool,
    ) -> usize {
        let bv = self.view(bytes, target);
        let mut a = json!({"bufferView": bv, "componentType": comp, "count": count, "type": ty});
        if let Some((mn, mx)) = minmax {
            let nc = match ty {
                "SCALAR" => 1,
                "VEC2" => 2,
                _ => 3,
            };
            a["min"] = json!(&mn[..nc]);
            a["max"] = json!(&mx[..nc]);
        }
        self.accs.push(a);
        self.accs.len() - 1
    }
    fn f32s(&mut self, v: &[f32], ty: &str, count: usize, minmax: Option<([f32; 3], [f32; 3])>) -> usize {
        self.acc(bytemuck::cast_slice(v), None, 5126, count, ty, minmax, false)
    }
}
pub fn slug(s: &str) -> String {
    let r: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    if r.is_empty() { "unnamed".into() } else { r }
}
fn color_fx(ty: &str) -> bool {
    matches!(ty, "flicker" | "tint")
}
fn lin(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
fn godot_loops_name(n: &str) -> bool {
    let l = n.to_lowercase();
    let t = l.trim_end_matches(|c: char| c.is_ascii_digit() || c <= ' ' || c == '_');
    ["loop", "cycle"].iter().any(|w| l.starts_with(w) || l.ends_with(w) || t.ends_with(w) || l.contains(&format!("${w}")))
}
pub fn clip_names(doc: &Doc) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    doc.anims
        .iter()
        .map(|a| {
            let b = slug(&a.name);
            let mut n = b.clone();
            let mut i = 2;
            while !seen.insert(n.clone()) {
                n = format!("{b}_{i}");
                i += 1;
            }
            n
        })
        .collect()
}
fn clip_gltf_name(name: &str, looping: bool, godot: bool) -> String {
    if !godot {
        name.into()
    } else if looping {
        format!("{name}-loop")
    } else if godot_loops_name(name) {
        format!("{name}-once")
    } else {
        name.into()
    }
}
// Blend modes Kiln's engine applies on import (godot/patches/kiln/kiln_gltf.h reads them from the material's extras).
fn godot_blend(b: crate::model::Blend) -> Option<&'static str> {
    use crate::model::Blend as B;
    match b {
        B::Normal => Some(""),
        B::Multiply => Some("mul"),
        B::LinearDodge => Some("add"),
        B::Subtract => Some("sub"),
        _ => None,
    }
}

type AttMap = std::collections::HashMap<Id, (usize, [f32; 5])>;
fn att_xf(att: &AttMap, id: Id, base: Xf) -> Xf {
    att.get(&id).map_or(base, |(_, v)| Xf { x: v[0], y: v[1], rot: v[2], sx: v[3], sy: v[4], alpha: 1.0 })
}
fn att_local(doc: &Doc, p: &Pose, id: Id) -> Option<[f32; 5]> {
    let at = doc.attach_of(id)?;
    let b = p.bones.get(&at.bone)?;
    let d = decompose(&mul(&inv(&b.world), &p.nodes[id].world));
    Some([d.x, d.y, d.rot, d.sx, d.sy])
}
fn differs(a: &Option<[f32; 5]>, b: &Option<[f32; 5]>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x.iter().zip(y).any(|(p, q)| (p - q).abs() > 1e-3),
        _ => false,
    }
}

pub fn psd_layers(g: &Gpu, doc: &Doc) -> Result<(Vec<u8>, String)> {
    fn walk(g: &Gpu, doc: &Doc, ids: &[Id], skipped: &mut usize) -> Vec<crate::psd::Node> {
        ids.iter()
            .rev()
            .filter_map(|&id| {
                let n = &doc.nodes[id];
                match &n.kind {
                    Kind::Group { children } => Some(crate::psd::Node::Group {
                        name: n.name.clone(),
                        children: walk(g, doc, children, skipped),
                        open: true,
                        hidden: n.hidden,
                        opacity: n.xf.alpha,
                        blend: None,
                    }),
                    Kind::Layer(l) => {
                        if doc.fx.is_effect(id) {
                            *skipped += 1;
                            return None;
                        }
                        let px = g.read_tex(&l.color, 4);
                        Some(crate::psd::Node::Layer {
                            name: n.name.clone(),
                            x: l.src[0].round() as i32,
                            y: l.src[1].round() as i32,
                            w: l.color.w,
                            h: l.color.h,
                            rgba: px,
                            opacity: n.xf.alpha,
                            hidden: n.hidden,
                            blend: l.blend,
                        })
                    }
                }
            })
            .collect()
    }
    let mut skipped = 0;
    let items = walk(g, doc, &doc.roots, &mut skipped);
    let bytes = crate::psd::write(doc.width.max(1), doc.height.max(1), &items, None);
    Ok((bytes, if skipped > 0 { crate::pl(format!("{skipped} effect layer(s) left out (no pixels)")) } else { String::new() }))
}
pub fn glb(g: &Gpu, doc: &Doc, ppu: f32, cutout: bool) -> Result<(String, Vec<u8>, String)> {
    glb_for(g, doc, ppu, cutout, true)
}
pub fn glb_plain(g: &Gpu, doc: &Doc, ppu: f32, cutout: bool) -> Result<(String, Vec<u8>, String)> {
    glb_for(g, doc, ppu, cutout, false)
}

use crc32fast::hash as crc32;

#[cfg(test)]
#[path = "../../tests/unit/formats/export/deform_godot.rs"]
pub(crate) mod deform_godot;

#[cfg(test)]
#[path = "../../tests/unit/formats/export/fx_script_tests.rs"]
mod fx_script_tests;
