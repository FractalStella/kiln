//! glTF / GLB 2D rigs (Moho and similar): joint nodes become bones, every textured mesh primitive a skinned contour-mesh layer, node animations bone clips.
//! The picture is 2D, so only X / Y, the rotation about Z and the X / Y scale of each node are used. Layers keep their texture at native resolution;
//! each vertex sits at its UV position in the image (`rest`) and the glTF position is stored as the rest offset (`off`), so any UV layout works.
use crate::model::{ImpDoc, ImportOpts};
use crate::rig::{Chan, Ease};
use anyhow::{anyhow, bail, Result};
use glam::{Mat4, Quat, Vec3};
use std::{collections::HashMap, path::Path};

pub struct RigLayer { pub name: String, pub w: u32, pub h: u32, pub rgba: Vec<u8>, pub rest: Vec<f32>, pub off: Vec<f32>, pub tris: Vec<u32>, pub bind: Option<RigBind> }
/// Per-vertex skin: `bones` index into `GltfRig::bones`; `idx` are indices into `bones` (4 per vertex).
pub struct RigBind { pub bones: Vec<usize>, pub idx: Vec<u8>, pub wt: Vec<f32> }
pub struct RigBone { pub name: String, pub parent: Option<usize>, pub x: f32, pub y: f32, pub rot: f32, pub sx: f32, pub sy: f32, pub len: f32 }
pub struct RigClip { pub name: String, pub length: f32, pub tracks: Vec<(usize, Chan, Vec<(f32, f32, Ease)>)> }
#[derive(Default)]
pub struct GltfRig { pub width: u32, pub height: u32, pub layers: Vec<RigLayer>, pub bones: Vec<RigBone>, pub clips: Vec<RigClip>, pub notes: Vec<String> }

#[cfg(test)] pub fn z_deg_pub(q: Quat) -> f32 { z_deg(q) }
fn z_deg(q: Quat) -> f32 { let (x, y, z, w) = (q.x, q.y, q.z, q.w); (2.0 * (w * z + x * y)).atan2(1.0 - 2.0 * (y * y + z * z)).to_degrees() }
fn wrap(a: f32) -> f32 { ((a + 540.0) % 360.0) - 180.0 }
fn rot2(v: [f32; 2], deg: f32) -> [f32; 2] { let (s, c) = deg.to_radians().sin_cos(); [v[0] * c - v[1] * s, v[0] * s + v[1] * c] }

struct Prim { node: usize, name: String, pos: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, tris: Vec<u32>, image: Option<(u32, u32, Vec<u8>)>, color: [f32; 4], joints: Vec<[u16; 4]>, weights: Vec<[f32; 4]>, skin: Option<usize> }

pub fn read(path: &Path, _opts: &ImportOpts) -> Result<ImpDoc> {
    let bytes = std::fs::read(path)?; let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let rig = read_bytes(&bytes, path.parent(), &stem)?;
    Ok(ImpDoc { width: rig.width, height: rig.height, nodes: vec![], notes: rig.notes.clone(), rig: Some(rig) })
}

pub fn read_bytes(bytes: &[u8], base: Option<&Path>, stem: &str) -> Result<GltfRig> {
    let g = gltf::Gltf::from_slice(bytes)?; let doc = &g.document; let mut rig = GltfRig::default();
    let mut bufs: Vec<Vec<u8>> = vec![];
    for b in doc.buffers() { bufs.push(match b.source() { gltf::buffer::Source::Bin => g.blob.clone().ok_or_else(|| anyhow!("missing BIN chunk"))?, gltf::buffer::Source::Uri(u) => crate::tabs::build::import::load_uri(u, base)? }); }
    // node hierarchy + world matrices
    let n = doc.nodes().len(); let mut parent: Vec<Option<usize>> = vec![None; n]; let mut world = vec![Mat4::IDENTITY; n]; let mut order: Vec<usize> = vec![];
    fn walk(node: gltf::Node, par: Option<usize>, pm: Mat4, parent: &mut [Option<usize>], world: &mut [Mat4], order: &mut Vec<usize>) {
        let i = node.index(); parent[i] = par; world[i] = pm * Mat4::from_cols_array_2d(&node.transform().matrix()); order.push(i);
        for c in node.children() { walk(c, Some(i), world[i], parent, world, order); } }
    match doc.default_scene().or_else(|| doc.scenes().next()) { Some(sc) => for nd in sc.nodes() { walk(nd, None, Mat4::IDENTITY, &mut parent, &mut world, &mut order); }, None => bail!("the file has no scene") }
    // primitives (images decoded once)
    let mut img_cache: HashMap<usize, Option<(u32, u32, Vec<u8>)>> = HashMap::new(); let mut prims: Vec<Prim> = vec![];
    for &ni in &order { let node = doc.nodes().nth(ni).unwrap(); let Some(mesh) = node.mesh() else { continue };
        for (pi, p) in mesh.primitives().enumerate() {
            let r = p.reader(|b| bufs.get(b.index()).map(|v| v.as_slice())); let Some(pos) = r.read_positions() else { continue }; let pos: Vec<[f32; 3]> = pos.collect();
            let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_default(); if uv.len() != pos.len() { rig.notes.push(format!("{}: mesh without UVs skipped", node.name().unwrap_or("mesh"))); continue; }
            let idx: Vec<u32> = r.read_indices().map(|i| i.into_u32().collect()).unwrap_or_else(|| (0..pos.len() as u32).collect());
            let tris: Vec<u32> = match p.mode() { gltf::mesh::Mode::Triangles => idx, gltf::mesh::Mode::TriangleStrip => (0..idx.len().saturating_sub(2)).flat_map(|i| if i % 2 == 0 { [idx[i], idx[i + 1], idx[i + 2]] } else { [idx[i + 1], idx[i], idx[i + 2]] }).collect(), gltf::mesh::Mode::TriangleFan => (1..idx.len().saturating_sub(1)).flat_map(|i| [idx[0], idx[i], idx[i + 1]]).collect(), _ => continue };
            let pbr = p.material().pbr_metallic_roughness(); let color = pbr.base_color_factor();
            let image = pbr.base_color_texture().and_then(|t| { let ii = t.texture().source().index(); img_cache.entry(ii).or_insert_with(|| {
                let im = doc.images().nth(ii)?; let data = match im.source() { gltf::image::Source::View { view, .. } => bufs.get(view.buffer().index()).and_then(|b| b.get(view.offset()..view.offset() + view.length())).map(|s| s.to_vec()), gltf::image::Source::Uri { uri, .. } => crate::tabs::build::import::load_uri(uri, base).ok() }?;
                let r = image::load_from_memory(&data).ok()?.to_rgba8(); Some((r.width(), r.height(), r.into_raw())) }).clone() });
            let (joints, weights): (Vec<[u16; 4]>, Vec<[f32; 4]>) = match (r.read_joints(0), r.read_weights(0)) { (Some(j), Some(w)) => (j.into_u16().collect(), w.into_f32().collect()), _ => (vec![], vec![]) };
            let name = match (node.name(), mesh.primitives().len()) { (Some(nm), 1) => nm.to_string(), (Some(nm), _) => format!("{nm} {pi}"), (None, _) => format!("{stem} layer {}", prims.len() + 1) };
            prims.push(Prim { node: ni, name, pos, uv, tris, image, color, joints, weights, skin: node.skin().map(|s| s.index()) }); } }
    // px per glTF unit: the median of (image-pixel length / position length) over triangle edges
    let mut ratios: Vec<f32> = vec![];
    for p in &prims { let Some((w, h, _)) = &p.image else { continue }; for t in p.tris.chunks_exact(3).take(400) { for (a, b) in [(t[0], t[1]), (t[1], t[2])] { let (a, b) = (a as usize, b as usize); if a >= p.pos.len() || b >= p.pos.len() { continue; }
        let dp = (p.pos[a][0] - p.pos[b][0]).hypot(p.pos[a][1] - p.pos[b][1]); let du = ((p.uv[a][0] - p.uv[b][0]) * *w as f32).hypot((p.uv[a][1] - p.uv[b][1]) * *h as f32); if dp > 1e-6 && du > 1e-3 { ratios.push(du / dp); } } } }
    ratios.sort_by(|a, b| a.total_cmp(b)); let s = ratios.get(ratios.len() / 2).copied().filter(|v| v.is_finite() && *v > 1e-6).unwrap_or(100.0);
    // bones: every joint node, parents first
    let mut is_joint = vec![false; n]; for sk in doc.skins() { for j in sk.joints() { is_joint[j.index()] = true; } }
    // helper bones between skin joints (not in the skin, no weights) still carry transforms and animation: they become bones too, so the chain is exact
    { let skin_joints = is_joint.clone(); for j in 0..n { if !skin_joints[j] { continue; } let mut path = vec![]; let mut a = parent[j];
        while let Some(q) = a { if skin_joints[q] || is_joint[q] { for x in path.drain(..) { is_joint[x] = true; } break; } path.push(q); a = parent[q]; } } }
    let mut bone_of: HashMap<usize, usize> = HashMap::new(); let mut bone_nodes: Vec<usize> = vec![];
    for &ni in &order { if is_joint[ni] { bone_of.insert(ni, bone_nodes.len()); bone_nodes.push(ni); } }
    let jparent = |ni: usize| { let mut p = parent[ni]; while let Some(q) = p { if is_joint[q] { return Some(q); } p = parent[q]; } None };
    let wpos = |ni: usize| [world[ni].w_axis.x * s, world[ni].w_axis.y * s];
    let _wrot = |ni: usize| z_deg(Quat::from_mat4(&world[ni]));
    let first_child: Vec<Option<usize>> = bone_nodes.iter().map(|&ni| bone_nodes.iter().copied().find(|&c| jparent(c) == Some(ni))).collect();
    // bones keep the exported frames: re-aiming them at their children shears any bone that animates scale (Moho rigs do), so the animation would no longer match
    let aim: Vec<f32> = vec![0.0; bone_nodes.len()];
    let mut pre: Vec<Mat4> = vec![Mat4::IDENTITY; bone_nodes.len()];   // transform of the non-joint ancestors above a root bone
    for (b, &ni) in bone_nodes.iter().enumerate() {
        let jp = jparent(ni).map(|q| bone_of[&q]); let ap = jp.map_or(0.0, |p| aim[p]);
        let (t, r, sc) = if jp.is_some() { let (sc, r, t) = Mat4::from_cols_array_2d(&doc.nodes().nth(ni).unwrap().transform().matrix()).to_scale_rotation_translation(); (t, r, sc) } else { let (sc, r, t) = world[ni].to_scale_rotation_translation(); pre[b] = parent[ni].map_or(Mat4::IDENTITY, |p| world[p]); (t, r, sc) };
        let p = rot2([t.x * s, t.y * s], -ap);
        let len = match first_child[b] { Some(c) => { let (a, d) = (wpos(ni), wpos(c)); (a[0] - d[0]).hypot(a[1] - d[1]) } None => 0.0 };
        rig.bones.push(RigBone { name: doc.nodes().nth(ni).and_then(|x| x.name().map(|s| s.to_string())).unwrap_or_else(|| format!("bone{}", b + 1)), parent: jp, x: p[0], y: p[1], rot: wrap(z_deg(r) + aim[b] - ap), sx: sc.x, sy: sc.y, len });
    }
    let avg = { let v: Vec<f32> = rig.bones.iter().map(|b| b.len).filter(|l| *l > 1.0).collect(); if v.is_empty() { 40.0 } else { v.iter().sum::<f32>() / v.len() as f32 } };
    for b in rig.bones.iter_mut() { if b.len < 1.0 { b.len = (avg * 0.6).max(8.0); } }
    // layers
    let (mut mx, mut my) = (64.0f32, 64.0f32);
    // draw order (first = bottom): further back (lower z) first; at equal depth the file's node order decides - Moho lists layers front to back
    // (node 0 = the top layer), whatever bone or group a layer is nested under, so a higher node index is drawn first. Not the tree walk: a layer
    // parented to a bone would land wherever that bone's branch happens to be.
    let mut z_of: Vec<usize> = (0..prims.len()).collect();
    z_of.sort_by(|&a, &b| world[prims[a].node].w_axis.z.total_cmp(&world[prims[b].node].w_axis.z).then(prims[b].node.cmp(&prims[a].node)).then(a.cmp(&b)));
    for k in z_of { let p = &prims[k];
        let (w, h, rgba) = match &p.image { Some((w, h, px)) => (*w, *h, px.clone()), None => (4, 4, (0..16).flat_map(|_| p.color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8)).collect()) };
        let skinned = p.skin.is_some(); let nw = world[p.node];
        let (mut rest, mut off) = (Vec::with_capacity(p.pos.len() * 2), Vec::with_capacity(p.pos.len() * 2));
        for (v, uv) in p.pos.iter().zip(&p.uv) {
            let wp = if skinned { Vec3::from(*v) } else { nw.transform_point3(Vec3::from(*v)) }; let (wx, wy) = (wp.x * s, wp.y * s); mx = mx.max(wx.abs()); my = my.max(wy.abs());
            let r = [uv[0] * w as f32 - w as f32 / 2.0, h as f32 / 2.0 - uv[1] * h as f32]; rest.extend_from_slice(&r); off.extend_from_slice(&[wx - r[0], wy - r[1]]); }
        let tris: Vec<u32> = p.tris.chunks_exact(3).filter(|t| t.iter().all(|i| (*i as usize) < p.pos.len())).flatten().copied().collect(); if tris.len() < 3 { continue; }
        let bind = if let (Some(si), true) = (p.skin, p.joints.len() == p.pos.len() && p.weights.len() == p.pos.len()) {
            let sk = doc.skins().nth(si).unwrap(); let joints: Vec<usize> = sk.joints().map(|j| j.index()).collect();
            if joints.len() > 250 { rig.notes.push(format!("{}: more than 250 joints, imported without a skin", p.name)); None } else {
                let bones: Vec<usize> = joints.iter().filter_map(|j| bone_of.get(j).copied()).collect();
                let (mut idx, mut wt) = (Vec::with_capacity(p.pos.len() * 4), Vec::with_capacity(p.pos.len() * 4));
                for (j, w) in p.joints.iter().zip(&p.weights) { let tot: f32 = w.iter().sum::<f32>().max(1e-6); for q in 0..4 { idx.push((j[q] as usize).min(bones.len().saturating_sub(1)) as u8); wt.push(w[q] / tot); } }
                Some(RigBind { bones, idx, wt }) }
        } else if !skinned { let mut a = parent[p.node]; let mut hit = None; while let Some(q) = a { if is_joint[q] { hit = bone_of.get(&q).copied(); break; } a = parent[q]; }
            hit.map(|b| { let nv = p.pos.len(); RigBind { bones: vec![b], idx: vec![0; nv * 4], wt: (0..nv).flat_map(|_| [1.0, 0.0, 0.0, 0.0]).collect() } }) } else { None };
        rig.layers.push(RigLayer { name: p.name.clone(), w, h, rgba, rest, off, tris, bind });
    }
    // animations on joint nodes
    for (ai, an) in doc.animations().enumerate() {
        let mut clip = RigClip { name: an.name().map(|s| s.to_string()).unwrap_or_else(|| format!("Anim {}", ai + 1)), length: 0.0, tracks: vec![] }; let mut skipped = 0;
        // translation + rotation per bone are combined (a translation key needs the parent's aim to be re-expressed)
        for ch in an.channels() {
            let ni = ch.target().node().index(); let Some(&b) = bone_of.get(&ni) else { skipped += 1; continue };
            let r = ch.reader(|bf| bufs.get(bf.index()).map(|v| v.as_slice())); let Some(times) = r.read_inputs().map(|t| t.collect::<Vec<f32>>()) else { continue }; let Some(outs) = r.read_outputs() else { continue };
            use gltf::animation::{util::ReadOutputs, Interpolation};
            let interp = ch.sampler().interpolation(); let ease = if interp == Interpolation::Step { Ease::Step } else { Ease::Linear };
            let pick = |len: usize| -> Vec<usize> { if interp == Interpolation::CubicSpline { (0..times.len()).map(|i| i * 3 + 1).filter(|k| *k < len).collect() } else { (0..times.len().min(len)).collect() } };
            let jp = jparent(ni).map(|q| bone_of[&q]); let ap = jp.map_or(0.0, |p| aim[p]); let ab = aim[b]; let pm = pre[b];
            match outs {
                ReadOutputs::Translations(it) => { let v: Vec<[f32; 3]> = it.collect(); let ix = pick(v.len()); let (mut xs, mut ys) = (vec![], vec![]);
                    for (k, &i) in ix.iter().enumerate() { let t = times[k.min(times.len() - 1)]; let loc = if jp.is_none() { let q = pm.transform_point3(Vec3::from(v[i])); [q.x * s, q.y * s] } else { [v[i][0] * s, v[i][1] * s] }; let p = rot2(loc, -ap); xs.push((t, p[0], ease)); ys.push((t, p[1], ease)); }
                    clip.tracks.push((b, Chan::X, xs)); clip.tracks.push((b, Chan::Y, ys)); }
                ReadOutputs::Rotations(rr) => { let v: Vec<[f32; 4]> = rr.into_f32().collect(); let ix = pick(v.len()); let pre_rot = if jp.is_none() { z_deg(Quat::from_mat4(&pm)) } else { 0.0 };
                    let mut prev: Option<f32> = None; let mut ks = vec![];
                    for (k, &i) in ix.iter().enumerate() { let t = times[k.min(times.len() - 1)]; let mut a = z_deg(Quat::from_xyzw(v[i][0], v[i][1], v[i][2], v[i][3])) + pre_rot + ab - ap; if let Some(pv) = prev { while a - pv > 180.0 { a -= 360.0; } while a - pv < -180.0 { a += 360.0; } } prev = Some(a); ks.push((t, a, ease)); }
                    clip.tracks.push((b, Chan::Rot, ks)); }
                ReadOutputs::Scales(it) => { let v: Vec<[f32; 3]> = it.collect(); let ix = pick(v.len()); let (mut xs, mut ys) = (vec![], vec![]);
                    for (k, &i) in ix.iter().enumerate() { let t = times[k.min(times.len() - 1)]; xs.push((t, v[i][0], ease)); ys.push((t, v[i][1], ease)); }
                    clip.tracks.push((b, Chan::Sx, xs)); clip.tracks.push((b, Chan::Sy, ys)); }
                _ => { skipped += 1; }
            }
        }
        clip.length = clip.tracks.iter().flat_map(|t| t.2.last().map(|k| k.0)).fold(0.0f32, f32::max);
        if skipped > 0 { rig.notes.push(crate::pl(format!("{}: {skipped} channel(s) that do not drive a bone (morph targets, object transforms) were skipped", clip.name))); }
        if !clip.tracks.is_empty() && clip.length > 0.0 { rig.clips.push(clip); }
    }
    if rig.layers.is_empty() { bail!("no textured meshes found in the file"); }
    if rig.bones.is_empty() { rig.notes.push("no skeleton in the file: layers were imported without bones".into()); }
    let (cw, ch) = (((mx * 2.0 + 64.0).ceil() as u32).clamp(64, 8192), ((my * 2.0 + 64.0).ceil() as u32).clamp(64, 8192)); rig.width = cw + cw % 2; rig.height = ch + ch % 2;
    Ok(rig)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Reference skinning exactly as glTF viewers do it (joint world x inverse bind x position), against the rig document built from the same file.
    #[test] fn matches_reference_skinning() {
        let p = std::path::Path::new("/home/fractal/Projects/godot/projects/Halloween2026SV/assets/game/external/rigs/cg_witch.gltf"); if !p.exists() { return; }
        let Some(g) = crate::gpu::blend_test::test_gpu() else { return };
        let bytes = std::fs::read(p).unwrap(); let rig = read_bytes(&bytes, p.parent(), "w").unwrap(); let doc = crate::doc::Doc::from_gltf_rig(&g, rig);
        let gl = gltf::Gltf::from_slice(&bytes).unwrap(); let d = &gl.document; let blob = crate::tabs::build::import::load_uri(match d.buffers().next().unwrap().source() { gltf::buffer::Source::Uri(u) => u, _ => panic!() }, p.parent()).unwrap(); let bufs = vec![blob];
        let n = d.nodes().len(); let mut parent = vec![None; n]; for nd in d.nodes() { for c in nd.children() { parent[c.index()] = Some(nd.index()); } }
        let rest: Vec<(Vec3, Quat, Vec3)> = d.nodes().map(|nd| { let (t, r, s) = nd.transform().decomposed(); (Vec3::from(t), Quat::from_array(r), Vec3::from(s)) }).collect();
        let skin = d.skins().next().unwrap(); let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
        let ibm: Vec<Mat4> = skin.reader(|b| bufs.get(b.index()).map(|v| v.as_slice())).read_inverse_bind_matrices().unwrap().map(|m| Mat4::from_cols_array_2d(&m)).collect();
        let an = d.animations().find(|a| a.name() == Some("Idle")).unwrap();
        for (label, frame) in [("rest", None), ("idle k3", Some(3usize)), ("idle k20", Some(20))] {
            let mut loc = rest.clone(); let mut tt = 0.0f32;
            if let Some(f) = frame { for ch in an.channels() { let r = ch.reader(|b| bufs.get(b.index()).map(|v| v.as_slice())); let times: Vec<f32> = r.read_inputs().unwrap().collect(); let ni = ch.target().node().index(); tt = times[f.min(times.len() - 1)];
                match r.read_outputs().unwrap() { gltf::animation::util::ReadOutputs::Translations(it) => loc[ni].0 = Vec3::from(it.collect::<Vec<_>>()[f.min(times.len() - 1)]), gltf::animation::util::ReadOutputs::Rotations(rr) => loc[ni].1 = Quat::from_array(rr.into_f32().collect::<Vec<_>>()[f.min(times.len() - 1)]), gltf::animation::util::ReadOutputs::Scales(it) => loc[ni].2 = Vec3::from(it.collect::<Vec<_>>()[f.min(times.len() - 1)]), _ => {} } } }
            let mut world: Vec<Option<Mat4>> = vec![None; n];
            fn w(i: usize, parent: &[Option<usize>], loc: &[(Vec3, Quat, Vec3)], world: &mut Vec<Option<Mat4>>) -> Mat4 { if let Some(m) = world[i] { return m; } let l = Mat4::from_scale_rotation_translation(loc[i].2, loc[i].1, loc[i].0); let m = match parent[i] { Some(p) => w(p, parent, loc, world) * l, None => l }; world[i] = Some(m); m }
            let jm: Vec<Mat4> = joints.iter().enumerate().map(|(k, &j)| w(j, &parent, &loc, &mut world) * ibm[k]).collect();
            let anim = frame.map(|_| doc.anims.iter().find(|a| a.name == "Idle").unwrap().clone()); let t = if frame.is_some() { tt } else { 1e-5 };
            let pose = doc.eval_pose(anim.as_ref(), t); let mut worst: (f32, String, usize) = (0.0, String::new(), 0); let mut scale = 0.0f32;
            for nd in d.nodes().filter(|nd| nd.skin().is_some()) { let m = nd.mesh().unwrap(); let pr = m.primitives().next().unwrap(); let r = pr.reader(|b| bufs.get(b.index()).map(|v| v.as_slice()));
                let pos: Vec<[f32; 3]> = r.read_positions().unwrap().collect(); let jj: Vec<[u16; 4]> = r.read_joints(0).unwrap().into_u16().collect(); let ww: Vec<[f32; 4]> = r.read_weights(0).unwrap().into_f32().collect();
                let Some(id) = doc.nodes.iter().position(|x| Some(x.name.as_str()) == nd.name()) else { continue }; let dv = doc.deform(id, anim.as_ref(), t, &pose, false).world;
                scale = 1197.0;
                for k in 0..pos.len().min(dv.len()) { let mut acc = Vec3::ZERO; for q in 0..4 { acc += ww[k][q] * jm[jj[k][q] as usize].transform_point3(Vec3::from(pos[k])); }
                    let e = ((acc.x * scale - dv[k][0]).powi(2) + (acc.y * scale - dv[k][1]).powi(2)).sqrt(); if e > worst.0 { worst = (e, nd.name().unwrap_or("").to_string(), k); } } }
            { let sc = 1197.0f32; let mut rows: Vec<(f32, String, f32, f32)> = vec![];
                for b in &doc.bones { let Some(ni) = d.nodes().find(|nd| nd.name() == Some(b.name.as_str())) else { continue }; let ni = ni.index(); let wm = w(ni, &parent, &loc, &mut world); let bp = pose.bones[&b.id].world;
                    let e = ((wm.w_axis.x * sc - bp[4]).powi(2) + (wm.w_axis.y * sc - bp[5]).powi(2)).sqrt(); let (rz, _) = (crate::import::gltf_rig::z_deg_pub(Quat::from_mat4(&wm)), 0); let br = bp[1].atan2(bp[0]).to_degrees(); rows.push((e, b.name.clone(), rz, br)); }
                rows.sort_by(|a, b| b.0.total_cmp(&a.0)); for r in rows.iter().take(3) { eprintln!("  {label}: bone {} position error {:.1}px  ref rot {:.1} ours {:.1}", r.1, r.0, r.2, r.3); }
                if label == "rest" { for nm in ["B|B52", "B|B69"] { let mut cur = doc.bones.iter().find(|b| b.name == nm); let mut chain = vec![]; while let Some(b) = cur { chain.push(format!("{}(rot {:.0}, x {:.0}, y {:.0})", b.name, b.rot, b.x, b.y)); cur = b.parent.and_then(|p| doc.bones.iter().find(|x| x.id == p)); } eprintln!("  OURS chain {}", chain.join(" <- "));
                    let mut j = d.nodes().find(|x| x.name() == Some(nm)).map(|x| x.index()); let mut rc = vec![]; while let Some(i) = j { rc.push(format!("{}(rot {:.0})", d.nodes().nth(i).unwrap().name().unwrap_or(""), z_deg(loc[i].1))); j = parent[i]; } eprintln!("  FILE chain {}", rc.join(" <- ")); } }
                let first = doc.bones.iter().find(|b| b.parent.is_none()); if let Some(b) = first { eprintln!("  root bone {} rest ({:.1},{:.1}) rot {:.1}", b.name, b.x, b.y, b.rot); } }
            eprintln!("{label}: px/unit ~{scale:.1}, worst vertex error {:.2} px in '{}' vertex {}", worst.0, worst.1, worst.2);
        }
    }
}

#[cfg(test)]
mod export_fixture {
    use super::*; use image::ImageEncoder;
    /// `KILN_FX_OUT=/dir cargo test --release write_godot_fixture -- --ignored`: the witch rig with a few effect layers, exported like the Rig 2D export does (for checking in a real Godot).
    /// Layers come in the source's stacking order even when one is nested under a bone (the witch's "Hand Back"): Moho names end in the PSD layer number.
    #[test] fn moho_layer_order() {
        let dir = std::path::Path::new("/home/fractal/Projects/godot/projects/Halloween2026SV/assets/game/external/rigs");
        for f in ["cg_witch.gltf", "cg_ghost.gltf", "cg_voodoopriestess.gltf"] { let p = dir.join(f); if !p.exists() { continue; }
            let rig = read_bytes(&std::fs::read(&p).unwrap(), p.parent(), "r").unwrap();
            let nums: Vec<u32> = rig.layers.iter().filter_map(|l| l.name.rsplit("__").next().and_then(|n| n.parse().ok())).collect();
            assert!(nums.len() == rig.layers.len() && nums.windows(2).all(|w| w[0] < w[1]), "{f}: {:?}", rig.layers.iter().map(|l| l.name.clone()).collect::<Vec<_>>()); }
    }
    #[test] #[ignore] fn write_godot_fixture() {
        let Ok(out) = crate::dev_env("KILN_FX_OUT") else { return };
        let p = std::path::Path::new("/home/fractal/Projects/godot/projects/Halloween2026SV/assets/game/external/rigs/cg_witch.gltf"); if !p.exists() { return; }
        let g = crate::gpu::blend_test::test_gpu().expect("gpu");
        // KILN_DOC=<file.kiln>: a saved project's rig (with its own effect layers) instead of the witch
        let kdoc = crate::dev_env("KILN_DOC").ok().map(|f| { let all = crate::project::read_zip(std::path::Path::new(&f)).unwrap();
            let pre = all.keys().find_map(|k| k.strip_suffix("doc.json")).expect("no rig in project").to_string();
            let mine: std::collections::HashMap<String, Vec<u8>> = all.iter().filter_map(|(k, v)| k.strip_prefix(&pre).map(|r| (r.to_string(), v.clone()))).collect();
            crate::project::from_entries(&g, &mine).unwrap() });
        let from_kiln = kdoc.is_some();
        let mut doc = match kdoc { Some(d) => d, None => { let bytes = std::fs::read(p).unwrap(); let rig = read_bytes(&bytes, p.parent(), "w").unwrap(); crate::doc::Doc::from_gltf_rig(&g, rig) } };
        // KILN_SFX=1: a short generated tone placed at 0.1 s on every clip (Godot sound playback check)
        if crate::dev_env("KILN_SFX").is_ok() { let pcm = crate::sfx::Pcm { data: (0..4410).map(|i| (i as f32 * 0.06).sin() * 0.5).collect(), rate: 44100.0 }; let sid = crate::sfx::bank().add_pcm("beep", &pcm);
            for a in doc.anims.iter_mut() { a.sfx.push(crate::sfx::SfxEvent { id: 1, t: 0.1, sound: sid, vol: 1.0, pitch: 0.0, rand: 0.0 }); } }
        if crate::dev_env("KILN_SNAPTIME").is_ok() { let t = std::time::Instant::now(); let s = doc.snapshot(); let a = t.elapsed(); let t = std::time::Instant::now(); doc.restore(&g, &s); eprintln!("SNAP {} MB: snapshot {:?}, restore {:?}", s.len() / 1_000_000, a, t.elapsed()); return; }
        // KILN_ONLY=<node id>: hide every other layer (debugging one layer)
        if let Some(only) = crate::dev_env("KILN_ONLY").ok().and_then(|v| v.parse::<usize>().ok()) { for i in 0..doc.nodes.len() { if i != only && doc.layer(i).is_some() { doc.nodes[i].hidden = true; } } }
        let tpls: Vec<&str> = crate::dev_env("KILN_FX_TPL").unwrap_or("vignette,aurora".into()).leak().split(',').collect();
        if !from_kiln && !tpls.is_empty() && tpls[0] != "none" {
            use crate::{doc::*, gpu::*, model::Blend, rig::*}; let id = doc.nodes.len();
            let ld = LayerData { w: 1, h: 1, pivot: [0.5, 0.5], src: [0.0, 0.0, 1.0, 1.0], blend: Blend::Normal, tint: [1.0; 3], color: GpuTex::rgba8(&g, 1, 1, &[0, 0, 0, 0]), geo: LayerGeo::new(&g, 1, 1), masks: vec![], clip: None, mesh: Mesh { cols: 1, rows: 1, ..Default::default() }, bind: None, fx: vec![], pick: PickMask::from_rgba(1, 1, &[0, 0, 0, 0]) };
            doc.nodes.push(Node { name: "Effects".into(), parent: None, hidden: false, xf: Xf::default(), kind: Kind::Layer(ld) }); doc.roots.push(id);
            let mut st = crate::screenfx::FxStack::new("fx"); for t in &tpls { st.add(t); } doc.fx.effect_layers.insert(id, crate::screenfx::rigdoc::EffectLayer { stack: st, alpha_mask: false });
        }
        let (name, bytes, note) = crate::export::glb(&g, &doc, 100.0, false).unwrap(); eprintln!("exported {name}: {} MB; {note}", bytes.len() / 1_000_000);
        // KILN_NAME / KILN_RES: file stem and res:// folder (default rig, res://)
        let stem = crate::dev_env("KILN_NAME").unwrap_or("rig".into()); let res = crate::dev_env("KILN_RES").unwrap_or("res://".into());
        let fx = crate::export::glb_needs_script(&bytes); std::fs::write(format!("{out}/{stem}.glb"), &bytes).unwrap();
        for (n, b) in crate::export::sfx_files(&doc) { let p = std::path::Path::new(&out).join(n); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); }
        if fx { std::fs::write(format!("{out}/kiln_fx.gd"), crate::export::KILN_FX_SCRIPT).unwrap(); }
        std::fs::write(format!("{out}/{stem}.tscn"), crate::export::godot_scene(&format!("{stem}.glb"), &res, fx)).unwrap();
        // the same picture through Kiln's own compositor (effects included) at the Godot test window size, over Kiln's background colour
        { let (w, h) = (1130u32, 665u32); let k = w as f32 / doc.width as f32; let (dw, dh) = (doc.width as f32, doc.height as f32); let mut c = crate::gpu::Compositor::new(&g); c.resize(w, h);
          let (list, _) = doc.draw_list(None, 1e-5, true, &|p: crate::rig::V2| [(p[0] + dw / 2.0) * k, (dh / 2.0 - p[1]) * k]); c.compose(&list, [0.078, 0.067, 0.055], false); let px = c.read_display();
          let mut o = Vec::new(); image::codecs::png::PngEncoder::new(&mut o).write_image(&px, w, h, image::ExtendedColorType::Rgba8).unwrap(); std::fs::write(format!("{out}/kiln.png"), o).unwrap(); }
        eprintln!("canvas {}x{} fx={fx}", doc.width, doc.height);
    }
}
