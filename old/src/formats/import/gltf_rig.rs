use crate::gfx::rig2d::model::{ImpDoc, ImportOpts};
use crate::gfx::rig2d::rig::{Chan, Ease};
use anyhow::{Result, anyhow, bail};
use glam::{Mat4, Quat, Vec3};
use std::{collections::HashMap, path::Path};

pub struct RigLayer {
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub rest: Vec<f32>,
    pub off: Vec<f32>,
    pub tris: Vec<u32>,
    pub bind: Option<RigBind>,
}
pub struct RigBind {
    pub bones: Vec<usize>,
    pub idx: Vec<u8>,
    pub wt: Vec<f32>,
}
pub struct RigBone {
    pub name: String,
    pub parent: Option<usize>,
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
    pub len: f32,
}
pub struct RigClip {
    pub name: String,
    pub length: f32,
    pub tracks: Vec<(usize, Chan, Vec<(f32, f32, Ease)>)>,
}
#[derive(Default)]
pub struct GltfRig {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<RigLayer>,
    pub bones: Vec<RigBone>,
    pub clips: Vec<RigClip>,
    pub notes: Vec<String>,
}

/// The animations in a .glb or .gltf file, by name. One without a name is called after its place.
pub fn animation_names(path: &Path) -> Vec<String> {
    let doc: serde_json::Value = description(path).and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default();
    let named =
        |(index, animation): (usize, &serde_json::Value)| animation["name"].as_str().map_or(format!("animation_{index}"), String::from);
    doc["animations"].as_array().map(|list| list.iter().enumerate().map(named).collect()).unwrap_or_default()
}

/// The JSON that says what is in a model file. The points and pictures after it in a .glb are left unread.
fn description(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    // A .glb starts with 12 bytes about the file, then the length and the kind of its first part, 4 bytes each.
    let mut head = [0u8; 20];
    let mut file = std::fs::File::open(path).ok()?;
    if file.read_exact(&mut head).is_err() || !head.starts_with(b"glTF") {
        return std::fs::read(path).ok();
    }
    let length = u32::from_le_bytes([head[12], head[13], head[14], head[15]]);
    let mut json = vec![];
    file.take(length.into()).read_to_end(&mut json).ok()?;
    Some(json)
}

#[cfg(test)]
pub fn z_deg_pub(q: Quat) -> f32 {
    z_deg(q)
}
fn z_deg(q: Quat) -> f32 {
    let (x, y, z, w) = (q.x, q.y, q.z, q.w);
    (2.0 * (w * z + x * y)).atan2(1.0 - 2.0 * (y * y + z * z)).to_degrees()
}
fn wrap(a: f32) -> f32 {
    ((a + 540.0) % 360.0) - 180.0
}
fn rot2(v: [f32; 2], deg: f32) -> [f32; 2] {
    let (s, c) = deg.to_radians().sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

struct Prim {
    node: usize,
    name: String,
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    tris: Vec<u32>,
    image: Option<(u32, u32, Vec<u8>)>,
    color: [f32; 4],
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    skin: Option<usize>,
}

pub fn read(path: &Path, _opts: &ImportOpts) -> Result<ImpDoc> {
    let bytes = std::fs::read(path)?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let rig = read_bytes(&bytes, path.parent(), &stem)?;
    Ok(ImpDoc { width: rig.width, height: rig.height, nodes: vec![], notes: rig.notes.clone(), rig: Some(rig) })
}

pub fn read_bytes(bytes: &[u8], base: Option<&Path>, stem: &str) -> Result<GltfRig> {
    let g = gltf::Gltf::from_slice(bytes)?;
    let doc = &g.document;
    let mut rig = GltfRig::default();
    let mut bufs: Vec<Vec<u8>> = vec![];
    for b in doc.buffers() {
        bufs.push(match b.source() {
            gltf::buffer::Source::Bin => g.blob.clone().ok_or_else(|| anyhow!("missing BIN chunk"))?,
            gltf::buffer::Source::Uri(u) => crate::gfx::scene3d::import::load_uri(u, base)?,
        });
    }
    let n = doc.nodes().len();
    let mut parent: Vec<Option<usize>> = vec![None; n];
    let mut world = vec![Mat4::IDENTITY; n];
    let mut order: Vec<usize> = vec![];
    fn walk(node: gltf::Node, par: Option<usize>, pm: Mat4, parent: &mut [Option<usize>], world: &mut [Mat4], order: &mut Vec<usize>) {
        let i = node.index();
        parent[i] = par;
        world[i] = pm * Mat4::from_cols_array_2d(&node.transform().matrix());
        order.push(i);
        for c in node.children() {
            walk(c, Some(i), world[i], parent, world, order);
        }
    }
    match doc.default_scene().or_else(|| doc.scenes().next()) {
        Some(sc) => {
            for nd in sc.nodes() {
                walk(nd, None, Mat4::IDENTITY, &mut parent, &mut world, &mut order);
            }
        }
        None => bail!("the file has no scene"),
    }
    let mut img_cache: HashMap<usize, Option<(u32, u32, Vec<u8>)>> = HashMap::new();
    let mut prims: Vec<Prim> = vec![];
    for &ni in &order {
        let node = doc.nodes().nth(ni).unwrap();
        let Some(mesh) = node.mesh() else { continue };
        for (pi, p) in mesh.primitives().enumerate() {
            let r = p.reader(|b| bufs.get(b.index()).map(|v| v.as_slice()));
            let Some(pos) = r.read_positions() else { continue };
            let pos: Vec<[f32; 3]> = pos.collect();
            let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_default();
            if uv.len() != pos.len() {
                rig.notes.push(format!("{}: mesh without UVs skipped", node.name().unwrap_or("mesh")));
                continue;
            }
            let idx: Vec<u32> = r.read_indices().map(|i| i.into_u32().collect()).unwrap_or_else(|| (0..pos.len() as u32).collect());
            let tris: Vec<u32> = match p.mode() {
                gltf::mesh::Mode::Triangles => idx,
                gltf::mesh::Mode::TriangleStrip => (0..idx.len().saturating_sub(2))
                    .flat_map(|i| if i % 2 == 0 { [idx[i], idx[i + 1], idx[i + 2]] } else { [idx[i + 1], idx[i], idx[i + 2]] })
                    .collect(),
                gltf::mesh::Mode::TriangleFan => (1..idx.len().saturating_sub(1)).flat_map(|i| [idx[0], idx[i], idx[i + 1]]).collect(),
                _ => continue,
            };
            let pbr = p.material().pbr_metallic_roughness();
            let color = pbr.base_color_factor();
            let image = pbr.base_color_texture().and_then(|t| {
                let ii = t.texture().source().index();
                img_cache
                    .entry(ii)
                    .or_insert_with(|| {
                        let im = doc.images().nth(ii)?;
                        let data = match im.source() {
                            gltf::image::Source::View { view, .. } => bufs
                                .get(view.buffer().index())
                                .and_then(|b| b.get(view.offset()..view.offset() + view.length()))
                                .map(|s| s.to_vec()),
                            gltf::image::Source::Uri { uri, .. } => crate::gfx::scene3d::import::load_uri(uri, base).ok(),
                        }?;
                        let r = crate::imgfmt::load(&data).ok()?.to_rgba8();
                        Some((r.width(), r.height(), r.into_raw()))
                    })
                    .clone()
            });
            let (joints, weights): (Vec<[u16; 4]>, Vec<[f32; 4]>) = match (r.read_joints(0), r.read_weights(0)) {
                (Some(j), Some(w)) => (j.into_u16().collect(), w.into_f32().collect()),
                _ => (vec![], vec![]),
            };
            let name = match (node.name(), mesh.primitives().len()) {
                (Some(nm), 1) => nm.to_string(),
                (Some(nm), _) => format!("{nm} {pi}"),
                (None, _) => format!("{stem} layer {}", prims.len() + 1),
            };
            prims.push(Prim { node: ni, name, pos, uv, tris, image, color, joints, weights, skin: node.skin().map(|s| s.index()) });
        }
    }
    let mut ratios: Vec<f32> = vec![];
    for p in &prims {
        let Some((w, h, _)) = &p.image else { continue };
        for t in p.tris.chunks_exact(3).take(400) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2])] {
                let (a, b) = (a as usize, b as usize);
                if a >= p.pos.len() || b >= p.pos.len() {
                    continue;
                }
                let dp = (p.pos[a][0] - p.pos[b][0]).hypot(p.pos[a][1] - p.pos[b][1]);
                let du = ((p.uv[a][0] - p.uv[b][0]) * *w as f32).hypot((p.uv[a][1] - p.uv[b][1]) * *h as f32);
                if dp > 1e-6 && du > 1e-3 {
                    ratios.push(du / dp);
                }
            }
        }
    }
    ratios.sort_by(|a, b| a.total_cmp(b));
    let s = ratios.get(ratios.len() / 2).copied().filter(|v| v.is_finite() && *v > 1e-6).unwrap_or(100.0);
    let mut is_joint = vec![false; n];
    for sk in doc.skins() {
        for j in sk.joints() {
            is_joint[j.index()] = true;
        }
    }
    {
        let skin_joints = is_joint.clone();
        for j in 0..n {
            if !skin_joints[j] {
                continue;
            }
            let mut path = vec![];
            let mut a = parent[j];
            while let Some(q) = a {
                if skin_joints[q] || is_joint[q] {
                    for x in path.drain(..) {
                        is_joint[x] = true;
                    }
                    break;
                }
                path.push(q);
                a = parent[q];
            }
        }
    }
    let mut bone_of: HashMap<usize, usize> = HashMap::new();
    let mut bone_nodes: Vec<usize> = vec![];
    for &ni in &order {
        if is_joint[ni] {
            bone_of.insert(ni, bone_nodes.len());
            bone_nodes.push(ni);
        }
    }
    let jparent = |ni: usize| {
        let mut p = parent[ni];
        while let Some(q) = p {
            if is_joint[q] {
                return Some(q);
            }
            p = parent[q];
        }
        None
    };
    let wpos = |ni: usize| [world[ni].w_axis.x * s, world[ni].w_axis.y * s];
    let _wrot = |ni: usize| z_deg(Quat::from_mat4(&world[ni]));
    let first_child: Vec<Option<usize>> =
        bone_nodes.iter().map(|&ni| bone_nodes.iter().copied().find(|&c| jparent(c) == Some(ni))).collect();
    let aim: Vec<f32> = vec![0.0; bone_nodes.len()];
    let mut pre: Vec<Mat4> = vec![Mat4::IDENTITY; bone_nodes.len()];
    for (b, &ni) in bone_nodes.iter().enumerate() {
        let jp = jparent(ni).map(|q| bone_of[&q]);
        let ap = jp.map_or(0.0, |p| aim[p]);
        let (t, r, sc) = if jp.is_some() {
            let (sc, r, t) = Mat4::from_cols_array_2d(&doc.nodes().nth(ni).unwrap().transform().matrix()).to_scale_rotation_translation();
            (t, r, sc)
        } else {
            let (sc, r, t) = world[ni].to_scale_rotation_translation();
            pre[b] = parent[ni].map_or(Mat4::IDENTITY, |p| world[p]);
            (t, r, sc)
        };
        let p = rot2([t.x * s, t.y * s], -ap);
        let len = match first_child[b] {
            Some(c) => {
                let (a, d) = (wpos(ni), wpos(c));
                (a[0] - d[0]).hypot(a[1] - d[1])
            }
            None => 0.0,
        };
        rig.bones.push(RigBone {
            name: doc.nodes().nth(ni).and_then(|x| x.name().map(|s| s.to_string())).unwrap_or_else(|| format!("bone{}", b + 1)),
            parent: jp,
            x: p[0],
            y: p[1],
            rot: wrap(z_deg(r) + aim[b] - ap),
            sx: sc.x,
            sy: sc.y,
            len,
        });
    }
    let avg = {
        let v: Vec<f32> = rig.bones.iter().map(|b| b.len).filter(|l| *l > 1.0).collect();
        if v.is_empty() { 40.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
    };
    for b in rig.bones.iter_mut() {
        if b.len < 1.0 {
            b.len = (avg * 0.6).max(8.0);
        }
    }
    let (mut mx, mut my) = (64.0f32, 64.0f32);
    let mut z_of: Vec<usize> = (0..prims.len()).collect();
    z_of.sort_by(|&a, &b| {
        world[prims[a].node].w_axis.z.total_cmp(&world[prims[b].node].w_axis.z).then(prims[b].node.cmp(&prims[a].node)).then(a.cmp(&b))
    });
    for k in z_of {
        let p = &prims[k];
        let (w, h, rgba) = match &p.image {
            Some((w, h, px)) => (*w, *h, px.clone()),
            None => (4, 4, (0..16).flat_map(|_| p.color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8)).collect()),
        };
        let skinned = p.skin.is_some();
        let nw = world[p.node];
        let (mut rest, mut off) = (Vec::with_capacity(p.pos.len() * 2), Vec::with_capacity(p.pos.len() * 2));
        for (v, uv) in p.pos.iter().zip(&p.uv) {
            let wp = if skinned { Vec3::from(*v) } else { nw.transform_point3(Vec3::from(*v)) };
            let (wx, wy) = (wp.x * s, wp.y * s);
            mx = mx.max(wx.abs());
            my = my.max(wy.abs());
            let r = [uv[0] * w as f32 - w as f32 / 2.0, h as f32 / 2.0 - uv[1] * h as f32];
            rest.extend_from_slice(&r);
            off.extend_from_slice(&[wx - r[0], wy - r[1]]);
        }
        let tris: Vec<u32> = p.tris.chunks_exact(3).filter(|t| t.iter().all(|i| (*i as usize) < p.pos.len())).flatten().copied().collect();
        if tris.len() < 3 {
            continue;
        }
        let bind = if let (Some(si), true) = (p.skin, p.joints.len() == p.pos.len() && p.weights.len() == p.pos.len()) {
            let sk = doc.skins().nth(si).unwrap();
            let joints: Vec<usize> = sk.joints().map(|j| j.index()).collect();
            if joints.len() > 250 {
                rig.notes.push(format!("{}: more than 250 joints, imported without a skin", p.name));
                None
            } else {
                let mut bones: Vec<usize> = vec![];
                // A joint outside the scene has no bone: its share goes to the others.
                let place: Vec<Option<u8>> = joints
                    .iter()
                    .map(|j| {
                        bones.push(*bone_of.get(j)?);
                        Some((bones.len() - 1) as u8)
                    })
                    .collect();
                let (mut idx, mut wt) = (Vec::with_capacity(p.pos.len() * 4), Vec::with_capacity(p.pos.len() * 4));
                for (j, w) in p.joints.iter().zip(&p.weights) {
                    let at = |q: usize| place.get(j[q] as usize).copied().flatten();
                    let tot: f32 = (0..4).filter(|q| at(*q).is_some()).map(|q| w[q]).sum::<f32>().max(1e-6);
                    for q in 0..4 {
                        idx.push(at(q).unwrap_or(0));
                        wt.push(at(q).map_or(0.0, |_| w[q] / tot));
                    }
                }
                Some(RigBind { bones, idx, wt })
            }
        } else if !skinned {
            let mut a = parent[p.node];
            let mut hit = None;
            while let Some(q) = a {
                if is_joint[q] {
                    hit = bone_of.get(&q).copied();
                    break;
                }
                a = parent[q];
            }
            hit.map(|b| {
                let nv = p.pos.len();
                RigBind { bones: vec![b], idx: vec![0; nv * 4], wt: (0..nv).flat_map(|_| [1.0, 0.0, 0.0, 0.0]).collect() }
            })
        } else {
            None
        };
        rig.layers.push(RigLayer { name: p.name.clone(), w, h, rgba, rest, off, tris, bind });
    }
    for (ai, an) in doc.animations().enumerate() {
        let mut clip =
            RigClip { name: an.name().map(|s| s.to_string()).unwrap_or_else(|| format!("Anim {}", ai + 1)), length: 0.0, tracks: vec![] };
        let mut skipped = 0;
        for ch in an.channels() {
            let ni = ch.target().node().index();
            let Some(&b) = bone_of.get(&ni) else {
                skipped += 1;
                continue;
            };
            let r = ch.reader(|bf| bufs.get(bf.index()).map(|v| v.as_slice()));
            let Some(times) = r.read_inputs().map(|t| t.collect::<Vec<f32>>()) else { continue };
            let Some(outs) = r.read_outputs() else { continue };
            use gltf::animation::{Interpolation, util::ReadOutputs};
            let interp = ch.sampler().interpolation();
            let ease = if interp == Interpolation::Step { Ease::Step } else { Ease::Linear };
            let pick = |len: usize| -> Vec<usize> {
                if interp == Interpolation::CubicSpline {
                    (0..times.len()).map(|i| i * 3 + 1).filter(|k| *k < len).collect()
                } else {
                    (0..times.len().min(len)).collect()
                }
            };
            let jp = jparent(ni).map(|q| bone_of[&q]);
            let ap = jp.map_or(0.0, |p| aim[p]);
            let ab = aim[b];
            let pm = pre[b];
            match outs {
                ReadOutputs::Translations(it) => {
                    let v: Vec<[f32; 3]> = it.collect();
                    let ix = pick(v.len());
                    let (mut xs, mut ys) = (vec![], vec![]);
                    for (k, &i) in ix.iter().enumerate() {
                        let t = times[k.min(times.len() - 1)];
                        let loc = if jp.is_none() {
                            let q = pm.transform_point3(Vec3::from(v[i]));
                            [q.x * s, q.y * s]
                        } else {
                            [v[i][0] * s, v[i][1] * s]
                        };
                        let p = rot2(loc, -ap);
                        xs.push((t, p[0], ease));
                        ys.push((t, p[1], ease));
                    }
                    clip.tracks.push((b, Chan::X, xs));
                    clip.tracks.push((b, Chan::Y, ys));
                }
                ReadOutputs::Rotations(rr) => {
                    let v: Vec<[f32; 4]> = rr.into_f32().collect();
                    let ix = pick(v.len());
                    let pre_rot = if jp.is_none() { z_deg(Quat::from_mat4(&pm)) } else { 0.0 };
                    let mut prev: Option<f32> = None;
                    let mut ks = vec![];
                    for (k, &i) in ix.iter().enumerate() {
                        let t = times[k.min(times.len() - 1)];
                        let mut a = z_deg(Quat::from_xyzw(v[i][0], v[i][1], v[i][2], v[i][3])) + pre_rot + ab - ap;
                        if let Some(pv) = prev {
                            while a - pv > 180.0 {
                                a -= 360.0;
                            }
                            while a - pv < -180.0 {
                                a += 360.0;
                            }
                        }
                        prev = Some(a);
                        ks.push((t, a, ease));
                    }
                    clip.tracks.push((b, Chan::Rot, ks));
                }
                ReadOutputs::Scales(it) => {
                    let v: Vec<[f32; 3]> = it.collect();
                    let ix = pick(v.len());
                    let (mut xs, mut ys) = (vec![], vec![]);
                    for (k, &i) in ix.iter().enumerate() {
                        let t = times[k.min(times.len() - 1)];
                        xs.push((t, v[i][0], ease));
                        ys.push((t, v[i][1], ease));
                    }
                    clip.tracks.push((b, Chan::Sx, xs));
                    clip.tracks.push((b, Chan::Sy, ys));
                }
                _ => {
                    skipped += 1;
                }
            }
        }
        clip.length = clip.tracks.iter().flat_map(|t| t.2.last().map(|k| k.0)).fold(0.0f32, f32::max);
        if skipped > 0 {
            rig.notes.push(crate::pl(format!(
                "{}: {skipped} channel(s) that do not drive a bone (morph targets, object transforms) were skipped",
                clip.name
            )));
        }
        if !clip.tracks.is_empty() && clip.length > 0.0 {
            rig.clips.push(clip);
        }
    }
    if rig.layers.is_empty() {
        bail!("no textured meshes found in the file");
    }
    if rig.bones.is_empty() {
        rig.notes.push("no skeleton in the file: layers were imported without bones".into());
    }
    let (cw, ch) = (((mx * 2.0 + 64.0).ceil() as u32).clamp(64, 8192), ((my * 2.0 + 64.0).ceil() as u32).clamp(64, 8192));
    rig.width = cw + cw % 2;
    rig.height = ch + ch % 2;
    Ok(rig)
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/gltf_rig/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/gltf_rig/export_fixture.rs"]
mod export_fixture;
