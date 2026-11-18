//! glTF / GLB import into the Build scene.
//!
//! * Meshes: every glTF mesh is built once (in parallel) into an [`EMesh`]; primitives become per-material faces, vertices are welded by
//!   position + morph deltas (so shape keys line up with the welded vertex list), UVs / vertex colours are kept per face corner.
//! * Nodes -> objects with their TRS and hierarchy; joints -> `Bone` objects; cameras, KHR lights, custom `extras` -> props.
//! * Materials: base colour factor + texture (decoded in parallel into `Shared`), alpha mode, emissive, unlit, double sided.
//! * Animations: translation / rotation / scale / morph weights -> `BuildScene::anims` (Animate clips). CUBICSPLINE is resampled at 30 fps.
//! Skins (joints, inverse bind matrices, JOINTS_0/WEIGHTS_0) are kept in `Object::skin` and deformed on the GPU by the renderer (compute pass, `shaders/skin.wgsl`). Smooth normals set `Object::smooth` (renderer averages corner normals). Not imported: sparse accessors beyond what `gltf` reads.
use super::{emesh::*, model::*};
use crate::tabs::{animate::clip::{self, Anim, Chan, Ease, Key}, Shared};
use anyhow::{anyhow, Result};
use glam::{Mat4, Quat, Vec3};
use rayon::prelude::*;
use std::{collections::HashMap, path::Path, sync::Arc};

#[derive(Default, Debug, Clone)]
pub struct Report { pub objects: usize, pub meshes: usize, pub materials: usize, pub textures: usize, pub anims: usize, pub cameras: usize, pub lights: usize, pub bones: usize, pub morphs: usize, pub tris: usize, pub warnings: Vec<String> }
impl Report { pub fn summary(&self) -> String { format!("{} objects, {} meshes ({} tris), {} materials, {} textures, {} bones, {} lights, {} cameras, {} shape keys, {} clips", self.objects, self.meshes, self.tris, self.materials, self.textures, self.bones, self.lights, self.cameras, self.morphs, self.anims) } }

pub fn srgb_enc(c: f32) -> f32 { let c = c.clamp(0.0, 1.0); if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 } }
fn enc3(c: [f32; 3]) -> [f32; 3] { [srgb_enc(c[0]), srgb_enc(c[1]), srgb_enc(c[2])] }

fn b64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4); let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() { let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, b'=' | b'\r' | b'\n' | b' ' => continue, _ => return None } as u32;
        acc = acc << 6 | v; bits += 6; if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8); acc &= (1 << bits) - 1; } }
    Some(out)
}
pub(crate) fn load_uri(uri: &str, base: Option<&Path>) -> Result<Vec<u8>> {
    if let Some(rest) = uri.strip_prefix("data:") { let (_, data) = rest.split_once(',').ok_or_else(|| anyhow!("bad data uri"))?; return b64(data).ok_or_else(|| anyhow!("bad base64")); }
    let dec: String = { let mut o = String::new(); let b = uri.as_bytes(); let mut i = 0; while i < b.len() { if b[i] == b'%' && i + 2 < b.len() { if let Ok(v) = u8::from_str_radix(&uri[i + 1..i + 3], 16) { o.push(v as char); i += 3; continue; } } o.push(b[i] as char); i += 1; } o };
    let p = base.ok_or_else(|| anyhow!("external file {uri} needs a path"))?.join(dec); Ok(std::fs::read(&p).map_err(|e| anyhow!("{}: {e}", p.display()))?)
}

struct Built { mesh: Arc<EMesh>, morphs: Vec<(String, Vec<P3>)>, weights: Vec<f32>, /** per welded vertex: joint indices + weights (empty when no primitive is skinned) */ vskin: Vec<([u16; 4], [f32; 4])>, /** source had smooth (non-face-flat) normals */ smooth: bool }

fn build_mesh(m: gltf::Mesh, bufs: &[Vec<u8>], mat_map: &HashMap<usize, MatId>) -> Built {
    let mut e = EMesh::default(); let mut weld: HashMap<[u32; 3], Vec<(Vec<u32>, u32)>> = HashMap::new();
    let ntargets = m.primitives().map(|p| p.morph_targets().len()).max().unwrap_or(0); let mut deltas_abs: Vec<Vec<P3>> = vec![vec![]; ntargets]; let mut vskin: Vec<([u16; 4], [f32; 4])> = vec![]; let mut any_skin = false; let mut smooth = false;
    for prim in m.primitives() {
        let r = prim.reader(|b| bufs.get(b.index()).map(|v| v.as_slice())); let Some(pos) = r.read_positions() else { continue }; let pos: Vec<[f32; 3]> = pos.collect();
        let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_default(); let col: Vec<[f32; 3]> = r.read_colors(0).map(|c| c.into_rgb_f32().collect()).unwrap_or_default();
        let idx: Vec<u32> = r.read_indices().map(|i| i.into_u32().collect()).unwrap_or_else(|| (0..pos.len() as u32).collect());
        let jw: Vec<([u16; 4], [f32; 4])> = match (r.read_joints(0), r.read_weights(0)) { (Some(j), Some(w)) => { any_skin = true; j.into_u16().zip(w.into_f32()).collect() } _ => vec![] };
        let nrm: Vec<[f32; 3]> = r.read_normals().map(|n| n.collect()).unwrap_or_default();
        let tg: Vec<Vec<[f32; 3]>> = r.read_morph_targets().map(|(p, _, _)| p.map(|i| i.collect()).unwrap_or_default()).collect();
        let tris: Vec<[u32; 3]> = match prim.mode() {
            gltf::mesh::Mode::Triangles => idx.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
            gltf::mesh::Mode::TriangleStrip => (0..idx.len().saturating_sub(2)).map(|i| if i % 2 == 0 { [idx[i], idx[i + 1], idx[i + 2]] } else { [idx[i + 1], idx[i], idx[i + 2]] }).collect(),
            gltf::mesh::Mode::TriangleFan => (1..idx.len().saturating_sub(1)).map(|i| [idx[0], idx[i], idx[i + 1]]).collect(),
            _ => continue };
        if !smooth && !nrm.is_empty() { smooth = tris.iter().any(|t| { let g = |i: u32| glam::Vec3::from(pos[i as usize]); let fnm = (g(t[1]) - g(t[0])).cross(g(t[2]) - g(t[0])).normalize_or_zero(); t.iter().any(|&i| nrm.get(i as usize).is_some_and(|n| glam::Vec3::from(*n).dot(fnm) < 0.99)) }); }
        let mat = prim.material().index().and_then(|i| mat_map.get(&i).copied());
        let mut map: HashMap<u32, u32> = HashMap::new();
        let mut vert = |i: u32, e: &mut EMesh, deltas_abs: &mut Vec<Vec<P3>>| -> u32 {
            if let Some(&v) = map.get(&i) { return v; }
            let p = pos[i as usize]; let sk = jw.get(i as usize).copied().unwrap_or(([0; 4], [0.0; 4])); let mut d: Vec<u32> = tg.iter().flat_map(|t| t.get(i as usize).map(|v| v.map(f32::to_bits)).unwrap_or([0; 3])).collect();
            d.extend(sk.0.iter().map(|&x| x as u32)); d.extend(sk.1.iter().map(|x| x.to_bits()));
            let key = [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()]; let bucket = weld.entry(key).or_default();
            let v = if let Some((_, v)) = bucket.iter().find(|(dd, _)| *dd == d) { *v } else { let v = e.verts.len() as u32; e.verts.push(p); vskin.push(sk);
                for (k, da) in deltas_abs.iter_mut().enumerate() { let dv = tg.get(k).and_then(|t| t.get(i as usize)).copied().unwrap_or([0.0; 3]); da.push([p[0] + dv[0], p[1] + dv[1], p[2] + dv[2]]); }
                bucket.push((d, v)); v };
            map.insert(i, v); v };
        for t in tris {
            if t.iter().any(|&i| i as usize >= pos.len()) { continue; }
            let vs: Vec<u32> = t.iter().map(|&i| vert(i, &mut e, &mut deltas_abs)).collect();
            if vs[0] == vs[1] || vs[1] == vs[2] || vs[0] == vs[2] { continue; }
            let mut f = Face::new(vs, mat); f.tx.auto = false;
            for (c, &i) in t.iter().enumerate() { let u = uv.get(i as usize).copied().unwrap_or([0.0; 2]); f.uv[c] = [u[0], 1.0 - u[1]]; }
            if !col.is_empty() { f.c = Some(t.iter().map(|&i| col.get(i as usize).copied().unwrap_or([1.0; 3])).collect()); }
            e.faces.push(f);
        }
    }
    let names: Vec<String> = m.extras().as_ref().and_then(|x| serde_json::from_str::<serde_json::Value>(x.get()).ok()).and_then(|v| v.get("targetNames").cloned()).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    let morphs = deltas_abs.into_iter().enumerate().filter(|(_, d)| d.len() == e.verts.len() && !d.is_empty()).map(|(k, d)| (names.get(k).cloned().unwrap_or_else(|| format!("Key{}", k + 1)), d)).collect();
    Built { mesh: Arc::new(e), morphs, weights: m.weights().map(|w| w.to_vec()).unwrap_or_default(), vskin: if any_skin { vskin } else { vec![] }, smooth }
}

fn extras_props(x: &Option<Box<serde_json::value::RawValue>>) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    if let Some(v) = x.as_ref().and_then(|x| serde_json::from_str::<serde_json::Value>(x.get()).ok()) { if let Some(o) = v.as_object() { for (k, v) in o { out.insert(k.clone(), match v { serde_json::Value::String(s) => s.clone(), o => o.to_string() }); } } }
    out
}

/// Import a `.glb` / `.gltf` (bytes) and append it to `scene`. `base` = directory of external files (for `.gltf`). Returns the report and root object ids.
pub fn import_into(scene: &mut BuildScene, shared: &mut Shared, bytes: &[u8], base: Option<&Path>, stem: &str) -> Result<(Report, Vec<ObjId>)> {
    let g = gltf::Gltf::from_slice(bytes)?; let doc = &g.document; let mut rep = Report::default();
    // buffers
    let mut bufs: Vec<Vec<u8>> = vec![];
    for b in doc.buffers() { bufs.push(match b.source() { gltf::buffer::Source::Bin => g.blob.clone().ok_or_else(|| anyhow!("missing BIN chunk"))?, gltf::buffer::Source::Uri(u) => load_uri(u, base)? }); }
    // images (parallel decode) for the textures referenced as base colour / emissive
    let mut used_img: Vec<usize> = doc.materials().filter_map(|m| m.pbr_metallic_roughness().base_color_texture().map(|t| t.texture().source().index())).collect(); used_img.sort_unstable(); used_img.dedup();
    let imgs: Vec<(usize, Result<(u32, u32, Vec<u8>)>)> = used_img.par_iter().map(|&i| {
        let im = doc.images().nth(i).unwrap();
        let data = match im.source() { gltf::image::Source::View { view, .. } => bufs.get(view.buffer().index()).and_then(|b| b.get(view.offset()..view.offset() + view.length())).map(|s| s.to_vec()).ok_or_else(|| anyhow!("bad image view")), gltf::image::Source::Uri { uri, .. } => load_uri(uri, base) };
        (i, data.and_then(|d| { let r = image::load_from_memory(&d)?.to_rgba8(); Ok((r.width(), r.height(), r.into_raw())) })) }).collect();
    let mut tex_of: HashMap<usize, u32> = HashMap::new();
    for (i, r) in imgs { match r { Ok((w, h, px)) => { let name = doc.images().nth(i).and_then(|m| m.name().map(|s| s.to_string())).unwrap_or_else(|| format!("{stem}_tex{i}")); tex_of.insert(i, shared.add_texture(&name, w, h, px)); rep.textures += 1; } Err(e) => rep.warnings.push(format!("image {i}: {e}")) } }
    // materials
    let mut mat_map: HashMap<usize, MatId> = HashMap::new();
    for m in doc.materials() { let Some(mi) = m.index() else { continue };
        let pbr = m.pbr_metallic_roughness(); let tex = pbr.base_color_texture().and_then(|t| tex_of.get(&t.texture().source().index()).copied());
        let id = scene.new_material(m.name().unwrap_or(&format!("{stem}_mat{mi}")), tex); let bc = pbr.base_color_factor();
        let mt = scene.mat_mut(id).unwrap(); mt.color = enc3([bc[0], bc[1], bc[2]]); mt.roughness = pbr.roughness_factor(); mt.metallic = pbr.metallic_factor();
        mt.alpha = match m.alpha_mode() { gltf::material::AlphaMode::Opaque => AlphaMode::Opaque, gltf::material::AlphaMode::Mask => AlphaMode::Cutout, gltf::material::AlphaMode::Blend => AlphaMode::Blend }; mt.cutoff = m.alpha_cutoff().unwrap_or(0.5);
        mt.double_sided = m.double_sided(); mt.unlit = m.unlit(); let em = m.emissive_factor(); mt.emissive = enc3(em); mt.emissive_strength = m.emissive_strength().unwrap_or(1.0);
        mat_map.insert(mi, id); rep.materials += 1; }
    // meshes (parallel)
    let meshes: Vec<Built> = doc.meshes().collect::<Vec<_>>().into_par_iter().map(|m| build_mesh(m, &bufs, &mat_map)).collect();
    // nodes
    let joints: std::collections::HashSet<usize> = doc.skins().flat_map(|s| s.joints().map(|j| j.index()).collect::<Vec<_>>()).collect();
    let mut node_obj: HashMap<usize, ObjId> = HashMap::new(); let mut roots = vec![];
    fn make(n: gltf::Node, parent: Option<ObjId>, scene: &mut BuildScene, meshes: &[Built], joints: &std::collections::HashSet<usize>, node_obj: &mut HashMap<usize, ObjId>, rep: &mut Report) -> ObjId {
        let raw0 = n.name().map(|s| s.to_string()).unwrap_or_else(|| format!("Node{}", n.index()));
        // Kiln's Godot export puts a collision mesh that has children under a plain parent "<name>" -> "<name>-col": one object again
        let inner = if n.mesh().is_none() && n.camera().is_none() && n.light().is_none() { n.children().find(|c| c.mesh().is_some() && c.skin().is_none() && c.children().count() == 0 && c.transform().decomposed() == ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
            && Collision::ALL.iter().any(|k| !k.suffix().is_empty() && c.name() == Some(format!("{raw0}{}", k.suffix()).as_str()))) } else { None };
        let mn = inner.clone().unwrap_or_else(|| n.clone());
        let raw = mn.name().map(|s| s.to_string()).unwrap_or(raw0); let props = extras_props(mn.extras());
        let (mut name, mut col) = (raw.clone(), Collision::None);
        for c in Collision::ALL { let s = c.suffix(); if !s.is_empty() && raw.ends_with(s) && mn.mesh().is_some() { name = raw[..raw.len() - s.len()].to_string(); col = c; } }
        let kind = if mn.mesh().is_some() { ObjKind::Mesh } else if n.camera().is_some() { ObjKind::Camera } else if n.light().is_some() { ObjKind::Light } else if joints.contains(&n.index()) || props.get("kiln_class").is_some_and(|c| c == "bone") { ObjKind::Bone }
            else if props.get("kiln_class").is_some_and(|c| c == "spawn") { ObjKind::Spawn } else { ObjKind::Empty };
        let id = scene.add_object(&name, kind); let (t, r, s) = n.transform().decomposed(); let q = Quat::from_xyzw(r[0], r[1], r[2], r[3]).normalize(); let e = q.to_euler(glam::EulerRot::XYZ);
        { let o = scene.obj_mut(id).unwrap(); o.pos = t; o.rot = [e.0, e.1, e.2]; o.scl = s; o.parent = parent; o.collision = col;
            o.props = props.into_iter().filter(|(k, _)| !k.starts_with("kiln_")).collect(); }
        if let Some(m) = mn.mesh() { let b = &meshes[m.index()]; rep.tris += b.mesh.tri_count(); rep.meshes += 1; let o = scene.obj_mut(id).unwrap(); o.mesh = b.mesh.clone(); o.smooth = b.smooth;
            o.morphs = b.morphs.iter().enumerate().map(|(i, (nm, v))| Morph { name: nm.clone(), weight: b.weights.get(i).copied().unwrap_or(0.0), verts: v.clone() }).collect(); rep.morphs += o.morphs.len(); }
        if let Some(c) = n.camera() { if let gltf::camera::Projection::Perspective(p) = c.projection() { scene.obj_mut(id).unwrap().cam = Some(CameraData { fov: p.yfov().to_degrees(), near: p.znear(), far: p.zfar().unwrap_or(100.0) }); }
            else { scene.obj_mut(id).unwrap().cam = Some(CameraData::default()); } rep.cameras += 1; }
        if let Some(l) = n.light() { use gltf::khr_lights_punctual::Kind; let (kind, angle) = match l.kind() { Kind::Directional => (LightKind::Dir, 40.0), Kind::Point => (LightKind::Omni, 40.0), Kind::Spot { outer_cone_angle, .. } => (LightKind::Spot, outer_cone_angle.to_degrees()) };
            scene.obj_mut(id).unwrap().light = Some(Light { kind, color: enc3(l.color()), energy: l.intensity(), range: l.range().unwrap_or(8.0), angle }); rep.lights += 1; }
        if kind == ObjKind::Bone { rep.bones += 1; let len = n.children().filter(|c| joints.contains(&c.index())).map(|c| Vec3::from(c.transform().decomposed().0).length() * Vec3::from(s).max_element().max(1e-4)).next().unwrap_or(0.2); scene.obj_mut(id).unwrap().length = len.max(0.02); }
        node_obj.insert(n.index(), id); node_obj.insert(mn.index(), id); rep.objects += 1;
        for c in n.children() { if c.index() == mn.index() { continue; } make(c, Some(id), scene, meshes, joints, node_obj, rep); }
        id
    }
    let root_nodes: Vec<gltf::Node> = match doc.default_scene().or_else(|| doc.scenes().next()) { Some(s) => s.nodes().collect(), None => { let kids: std::collections::HashSet<usize> = doc.nodes().flat_map(|n| n.children().map(|c| c.index()).collect::<Vec<_>>()).collect(); doc.nodes().filter(|n| !kids.contains(&n.index())).collect() } };
    for n in root_nodes { roots.push(make(n, None, scene, &meshes, &joints, &mut node_obj, &mut rep)); }
    // skins: joint objects, inverse bind matrices and per-vertex weights of every skinned mesh node
    for n in doc.nodes() {
        let (Some(m), Some(sk)) = (n.mesh(), n.skin()) else { continue }; let (Some(&oid), b) = (node_obj.get(&n.index()), &meshes[m.index()]) else { continue };
        if b.vskin.is_empty() || b.vskin.len() != b.mesh.verts.len() { rep.warnings.push(format!("{}: skin weights not imported", n.name().unwrap_or("mesh"))); continue; }
        let joints: Vec<ObjId> = sk.joints().filter_map(|j| node_obj.get(&j.index()).copied()).collect();
        if joints.len() != sk.joints().count() { rep.warnings.push(format!("{}: skin skipped ({} of {} joints are not in the imported scene)", n.name().unwrap_or("mesh"), sk.joints().count() - joints.len(), sk.joints().count())); continue; }
        let ibm: Vec<[f32; 16]> = match sk.reader(|b| bufs.get(b.index()).map(|v| v.as_slice())).read_inverse_bind_matrices() { Some(it) => it.map(|m| { let mut o = [0.0; 16]; for c in 0..4 { for r in 0..4 { o[c * 4 + r] = m[c][r]; } } o }).collect(), None => vec![Mat4::IDENTITY.to_cols_array(); joints.len()] };
        scene.obj_mut(oid).unwrap().skin = Some(Skin { joints, ibm, j: b.vskin.iter().map(|v| v.0).collect(), w: b.vskin.iter().map(|v| v.1).collect() });
    }
    scene.reindex();
    // animations
    for (ai, a) in doc.animations().enumerate() {
        let mut anim = Anim::new(scene.anims.iter().map(|x| x.id + 1).max().unwrap_or(1), a.name().unwrap_or(&format!("{stem}_anim{ai}"))); anim.looped = false; let mut len = 0.0f32;
        for ch in a.channels() {
            let Some(&oid) = node_obj.get(&ch.target().node().index()) else { continue };
            let r = ch.reader(|b| bufs.get(b.index()).map(|v| v.as_slice())); let Some(times) = r.read_inputs().map(|i| i.collect::<Vec<f32>>()) else { continue }; let Some(out) = r.read_outputs() else { continue };
            if times.is_empty() { continue; } len = len.max(*times.last().unwrap());
            let interp = ch.sampler().interpolation(); use gltf::animation::util::ReadOutputs as RO; use gltf::animation::Interpolation as I;
            let (dim, flat): (usize, Vec<f32>) = match out { RO::Translations(t) => (3, t.flatten().collect()), RO::Scales(t) => (3, t.flatten().collect()), RO::Rotations(t) => (4, t.into_f32().flatten().collect()), RO::MorphTargetWeights(w) => (0, w.into_f32().collect()) };
            let dim_eff = if dim == 0 { scene.obj(oid).map(|o| o.morphs.len()).unwrap_or(0).max(1) } else { dim };
            let per = if interp == I::CubicSpline { 3 } else { 1 }; let n = times.len(); if flat.len() < n * per * dim_eff { rep.warnings.push(format!("{}: short sampler output", anim.name)); continue; }
            // value at key i, component set
            let val = |i: usize| -> &[f32] { let s = (i * per + (per / 3)) * dim_eff; &flat[s..s + dim_eff] };
            let tan = |i: usize, out_t: bool| -> &[f32] { let s = (i * 3 + if out_t { 2 } else { 0 }) * dim_eff; &flat[s..s + dim_eff] };
            // sampled keys (time, value-vector, ease)
            let mut keys: Vec<(f32, Vec<f32>, Ease)> = vec![];
            if interp == I::CubicSpline && n > 1 {
                let step = 1.0 / 30.0; let mut t = times[0];
                while t <= times[n - 1] + 1e-5 { let tt = t.min(times[n - 1]); let k = times.partition_point(|x| *x <= tt).clamp(1, n - 1) - 1; let (t0, t1) = (times[k], times[k + 1]); let h = (t1 - t0).max(1e-9); let u = ((tt - t0) / h).clamp(0.0, 1.0);
                    let (u2, u3) = (u * u, u * u * u); let (h00, h10, h01, h11) = (2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, -2.0 * u3 + 3.0 * u2, u3 - u2);
                    let v: Vec<f32> = (0..dim_eff).map(|c| h00 * val(k)[c] + h10 * h * tan(k, true)[c] + h01 * val(k + 1)[c] + h11 * h * tan(k + 1, false)[c]).collect(); keys.push((tt, v, Ease::Linear)); t += step; }
                if keys.last().map(|k| k.0 < times[n - 1] - 1e-4).unwrap_or(true) { keys.push((times[n - 1], val(n - 1).to_vec(), Ease::Linear)); }
            } else { for i in 0..n { keys.push((times[i], val(i).to_vec(), if interp == I::Step { Ease::Step } else { Ease::Linear })); } }
            let tr = anim.tracks.entry(oid).or_default();
            match ch.target().property() {
                gltf::animation::Property::Translation => { *tr.chan_mut(&Chan::Pos) = keys.iter().map(|(t, v, e)| Key { t: *t, v: [v[0], v[1], v[2]], e: *e }).collect(); }
                gltf::animation::Property::Scale => { *tr.chan_mut(&Chan::Scl) = keys.iter().map(|(t, v, e)| Key { t: *t, v: [v[0], v[1], v[2]], e: *e }).collect(); }
                gltf::animation::Property::Rotation => { *tr.chan_mut(&Chan::Rot) = keys.iter().map(|(t, v, e)| Key { t: *t, v: clip::euler_of(Quat::from_xyzw(v[0], v[1], v[2], v[3]).normalize()), e: *e }).collect(); }
                gltf::animation::Property::MorphTargetWeights => {
                    let names: Vec<String> = scene.obj(oid).map(|o| o.morphs.iter().map(|m| m.name.clone()).collect()).unwrap_or_default();
                    for (k, nm) in names.iter().enumerate() { if k < dim_eff { *tr.chan_mut(&Chan::Morph(nm.clone())) = keys.iter().map(|(t, v, e)| Key { t: *t, v: [v[k], 0.0, 0.0], e: *e }).collect(); } } }
            }
        }
        anim.length = len.max(0.1); anim.prune(); if anim.tracks.is_empty() { continue; } scene.anims.push(anim); rep.anims += 1;
    }
    if rep.tris == 0 && rep.objects == 0 { return Err(anyhow!("no content in file")); }
    scene.touch(); Ok((rep, roots))
}

/// Read a file from disk and import it. `.glb` and `.gltf` (with external buffers / images next to it) are supported.
pub fn import_file(scene: &mut BuildScene, shared: &mut Shared, p: &Path) -> Result<(Report, Vec<ObjId>)> {
    let bytes = std::fs::read(p)?; let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("import").to_string(); import_into(scene, shared, &bytes, p.parent(), &stem)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabs::build::glb;
    #[test] fn roundtrip_export_import() {
        let mut s = BuildScene::default(); let mut sh = Shared::default(); let t = sh.add_texture("chk", 4, 4, (0..64).map(|i| (i * 4) as u8).collect()); let m = s.new_material("stone", Some(t)); s.mat_mut(m).unwrap().color = [0.8, 0.5, 0.2];
        let id = s.add_mesh_object("Floor", make_box(2.0, 1.0, 2.0)); { let o = s.obj_mut(id).unwrap(); o.pos = [1.0, 2.0, 3.0]; for f in o.mesh_mut().faces.iter_mut().take(3) { f.m = Some(m); } o.collision = Collision::Trimesh;
            let v: Vec<P3> = o.mesh.verts.iter().map(|p| [p[0], p[1] + 0.5, p[2]]).collect(); o.morphs.push(Morph { name: "Up".into(), weight: 0.25, verts: v }); }
        let l = s.add_object("Lamp", ObjKind::Light); s.obj_mut(l).unwrap().light = Some(Light::default()); s.set_parent(l, Some(id));
        let c = s.add_object("Cam", ObjKind::Camera); s.obj_mut(c).unwrap().cam = Some(CameraData::default());
        let mut a = Anim::new(1, "Walk"); let tr = a.tracks.entry(id).or_default(); tr.pos = vec![Key { t: 0.0, v: [0.0; 3], e: Ease::Linear }, Key { t: 1.0, v: [1.0, 0.0, 0.0], e: Ease::Linear }]; tr.morph.insert("Up".into(), vec![Key { t: 0.0, v: [0.0; 3], e: Ease::Linear }, Key { t: 1.0, v: [1.0, 0.0, 0.0], e: Ease::Linear }]); a.length = 1.0; s.anims.push(a);
        let glb = glb::export_glb(&s, &sh).unwrap();
        let mut s2 = BuildScene::default(); let mut sh2 = Shared::default(); let (rep, roots) = import_into(&mut s2, &mut sh2, &glb, None, "t").unwrap();
        println!("{}", rep.summary()); assert_eq!(rep.objects, 3); assert_eq!(roots.len(), 2);
        let f = s2.objects.iter().find(|o| o.name == "Floor").unwrap(); assert_eq!(f.collision, Collision::Trimesh); assert_eq!(f.pos, [1.0, 2.0, 3.0]); assert_eq!(f.morphs.len(), 1); assert_eq!(f.morphs[0].name, "Up"); assert!((f.morphs[0].weight - 0.25).abs() < 1e-5);
        assert_eq!(f.mesh.verts.len(), 8, "welded"); assert_eq!(f.mesh.faces.len(), 12); assert_eq!(f.morphs[0].verts.len(), 8);
        assert_eq!(s2.materials.len(), 2, "stone + default"); assert_eq!(sh2.textures.len(), 1); let sm = s2.materials.iter().find(|m| m.name == "stone").unwrap(); assert!((sm.color[0] - 0.8).abs() < 0.01); assert!(sm.tex.is_some());
        assert!(s2.objects.iter().any(|o| o.kind == ObjKind::Light && o.parent == Some(f.id))); assert!(s2.objects.iter().any(|o| o.kind == ObjKind::Camera));
        assert_eq!(s2.anims.len(), 1); let tr = s2.anims[0].tracks.get(&f.id).unwrap(); assert_eq!(tr.pos.len(), 2); assert_eq!(tr.morph["Up"].len(), 2);
        assert!((Vec3::from(f.mesh.bounds().max) - Vec3::new(1.0, 0.5, 1.0)).length() < 1e-4);
    }
}
