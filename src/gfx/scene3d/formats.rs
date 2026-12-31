use super::{emesh::*, model::*};
use crate::formats::mesh::{self as file, Part, obj, ply, stl};
use crate::modules::Shared;
use anyhow::Context as _;
use glam::Vec3;
use std::collections::HashMap;

/// A mesh read from a file, for this engine.
pub(super) fn mesh_of(part: Part) -> EMesh {
    let mut m = EMesh { verts: part.points, ..Default::default() };
    let is_painted = !part.colours.is_empty();
    for face in part.faces {
        let mut f = Face::new(face.points, Some(face.material as u32).filter(|_| !part.materials.is_empty()));
        f.tx.auto = face.uvs.is_empty();
        if !f.tx.auto {
            f.uv = face.uvs;
        }
        f.c = is_painted.then(|| f.v.iter().map(|&v| part.colours[v as usize]).collect());
        m.faces.push(f);
    }
    for [a, b] in part.edges {
        m.add_wire(a, b);
    }
    if m.faces.is_empty() && m.wires.is_empty() {
        m.wires = (0..m.verts.len() as u32).map(|i| [i, i]).collect();
    }
    tidy_wires(&mut m);
    m
}
fn exported(scene: &BuildScene) -> Vec<(String, EMesh, glam::Mat4)> {
    let full = scene.with_modifiers(true);
    let scene = full.as_ref().unwrap_or(scene);
    let world = scene.world_matrices();
    let shown = scene.effective_visible();
    scene
        .objects
        .iter()
        .enumerate()
        .filter(|(i, o)| shown[*i] && o.is_mesh() && !o.mesh.faces.is_empty() && !o.reference && !o.cutter && o.fog.is_none())
        .map(|(i, o)| (o.name.clone(), (*o.mesh).clone(), world[i]))
        .collect()
}

pub struct ObjOut {
    pub obj: String,
    pub mtl: String,
    pub pictures: Vec<(String, Vec<u8>)>,
}

/// The meshes as they stand in the scene. `material` names what a face has.
fn parts(scene: &BuildScene, shared: &Shared, material: impl Fn(Option<MatId>) -> String) -> Vec<Part> {
    let dims: HashMap<MatId, (u32, u32)> =
        scene.materials.iter().filter_map(|m| m.tex.and_then(|t| shared.texture(t)).map(|t| (m.id, (t.w, t.h)))).collect();
    let part = |(name, mesh, world): (String, EMesh, glam::Mat4)| {
        let is_mirrored = world.determinant() < 0.0;
        let turn = world.inverse().transpose();
        let scale = world.to_scale_rotation_translation().0.to_array();
        let mut order: Vec<&Face> = mesh.faces.iter().collect();
        order.sort_by_key(|f| f.m.map_or(0, |m| m + 1));
        let mut slots: Vec<Option<MatId>> = order.iter().map(|f| f.m).collect();
        slots.dedup();
        let faces = order.into_iter().map(|f| {
            let uvs = if f.tx.auto {
                let (w, h) = f.m.and_then(|m| dims.get(&m).copied()).unwrap_or((64, 64));
                project_face(&mesh, f, scale, w, h, scene.texel)
            } else {
                f.uv.clone()
            };
            let normal = turn.transform_vector3(mesh.face_normal(f)).normalize_or_zero() * if is_mirrored { -1.0 } else { 1.0 };
            let material = slots.iter().position(|m| *m == f.m).unwrap_or_default();
            let mut face = file::Face { points: f.v.clone(), uvs, normals: vec![normal.to_array(); f.v.len()], material };
            if is_mirrored {
                face.points.reverse();
                face.uvs.reverse();
            }
            face
        });
        let faces = faces.collect();
        Part {
            name,
            points: mesh.verts.iter().map(|p| world.transform_point3(Vec3::from(*p)).to_array()).collect(),
            colours: super::vpaint::colours(&mesh),
            edges: mesh.wire_edges().into_iter().map(|e| [e.0, e.1]).collect(),
            faces,
            materials: slots.into_iter().map(&material).collect(),
        }
    };
    exported(scene).into_iter().map(part).collect()
}

pub fn obj_out(scene: &BuildScene, shared: &Shared, library: &str) -> ObjOut {
    let name = |id: Option<MatId>| id.and_then(|id| scene.mat(id)).map_or("default".into(), |m| format!("{}_{}", m.name, m.id));
    let parts = parts(scene, shared, name);
    let mut pictures: Vec<(String, Vec<u8>)> = vec![];
    let mut named: HashMap<u32, String> = HashMap::new();
    let mut picture = |id: u32| -> Option<String> {
        if let Some(n) = named.get(&id) {
            return Some(n.clone());
        }
        let t = shared.texture(id)?;
        let taken = |name: &str| pictures.iter().any(|p| p.0 == format!("{name}.png"));
        let file = format!("{}.png", crate::util::text::numbered_name(&obj::clean(&t.name), "_", taken));
        pictures.push((file.clone(), crate::imgfmt::png(t.w, t.h, &t.rgba, image::ExtendedColorType::Rgba8).unwrap_or_default()));
        named.insert(id, file.clone());
        Some(file)
    };
    let used = |id: Option<MatId>| parts.iter().any(|p| p.materials.contains(&name(id)));
    let plain = obj::Material { name: name(None), colour: Some([0.8; 3]), rough: Some(1.0), metal: Some(0.0), ..Default::default() };
    let mut materials: Vec<obj::Material> = used(None).then_some(plain).into_iter().collect();
    for m in scene.materials.iter().filter(|m| used(Some(m.id))) {
        let clear = m.coat.transmission > 0.0;
        let own = m.tex.and_then(&mut picture);
        materials.push(obj::Material {
            name: name(Some(m.id)),
            colour: Some(m.color),
            rough: Some(m.roughness),
            metal: Some(m.metallic),
            glow: m.emissive.iter().any(|c| *c > 0.0).then(|| m.emissive.map(|c| c * m.emissive_strength)),
            alpha: clear.then_some(1.0 - m.coat.transmission),
            bend: clear.then_some(m.coat.ior),
            alpha_picture: own.clone().filter(|_| m.alpha != AlphaMode::Opaque),
            picture: own,
            normal: m.normal_map().and_then(&mut picture),
            normal_strength: Some(m.normal_strength()),
            rough_picture: m.map(super::matmore::MapKind::Roughness).and_then(&mut picture),
            metal_picture: m.map(super::matmore::MapKind::Metal).and_then(&mut picture),
        });
    }
    ObjOut { obj: obj::write(&parts, library), mtl: obj::write_materials(&materials), pictures }
}

pub fn triangles_of(scene: &BuildScene) -> Vec<[Vec3; 3]> {
    let mut out = vec![];
    for (_, mesh, world) in exported(scene) {
        let flipped = world.determinant() < 0.0;
        for t in mesh.triangles() {
            let mut p = [t.1, t.2, t.3].map(|v| world.transform_point3(Vec3::from(mesh.verts[v as usize])));
            if flipped {
                p.swap(1, 2);
            }
            out.push(p);
        }
    }
    out
}
pub fn stl_out(scene: &BuildScene, scale: f32) -> Vec<u8> {
    stl::write(&triangles_of(scene), scale)
}
pub fn ply_out(scene: &BuildScene) -> Vec<u8> {
    ply::write(&parts(scene, &Shared::default(), |_| String::new()))
}

pub const CONVERTED: [&str; 6] = ["dae", "usd", "usda", "usdc", "usdz", "abc"];

fn run_converter(from: &std::path::Path, to: &std::path::Path) -> anyhow::Result<()> {
    let program = crate::platform::blender::find().ok_or(crate::platform::blender::MISSING).map_err(anyhow::Error::msg)?;
    let script = crate::platform::blender::script("kiln_convert.py").context("Kiln's Blender script is missing. Install Kiln again")?;
    let mut command = crate::quiet_command::quiet_command(program);
    command.args(["-b", "--factory-startup", "--python-exit-code", "1", "--python"]).arg(script).arg("--").arg(from).arg(to);
    let ran = command.output().map_err(|e| anyhow::anyhow!("Blender did not start: {e}"))?;
    if to.is_file() {
        return Ok(());
    }
    Err(anyhow::anyhow!("Blender could not convert it: {}", crate::platform::blender::why(&ran)))
}

pub fn convert_in(source: &std::path::Path) -> anyhow::Result<Vec<u8>> {
    let out = std::env::temp_dir().join(format!("kiln_convert_in_{}_{}.glb", std::process::id(), super::model::next_gen()));
    let done = run_converter(source, &out).and_then(|()| std::fs::read(&out).map_err(anyhow::Error::from));
    let _ = std::fs::remove_file(&out);
    done
}

pub fn convert_out(glb: &[u8], to: &std::path::Path) -> anyhow::Result<()> {
    let from = std::env::temp_dir().join(format!("kiln_convert_out_{}_{}.glb", std::process::id(), super::model::next_gen()));
    std::fs::write(&from, glb)?;
    let _ = std::fs::remove_file(to);
    let done = run_converter(&from, to);
    let _ = std::fs::remove_file(&from);
    done
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/formats/tests.rs"]
mod tests;
