//! Exporters: glTF (.glb: skeleton + skinned meshes + baked effect frames as morph targets + clips), sprite sheets (+ Godot SpriteFrames), PNG frames.
use crate::{doc::*, gpu::*, rig::{*, scene::CamView}};
use anyhow::{bail, Result};
use rayon::prelude::*;
use serde_json::{json, Value};

fn png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>> { let mut o = Vec::new(); image::codecs::png::PngEncoder::new(&mut o).write_image(rgba, w, h, image::ExtendedColorType::Rgba8)?; Ok(o) }
use image::ImageEncoder;

struct Bin { data: Vec<u8>, views: Vec<Value>, accs: Vec<Value> }
impl Bin {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while self.data.len() % 4 != 0 { self.data.push(0); }
        let off = self.data.len(); self.data.extend_from_slice(bytes);
        let mut v = json!({"buffer": 0, "byteOffset": off, "byteLength": bytes.len()}); if let Some(t) = target { v["target"] = json!(t); }
        self.views.push(v); self.views.len() - 1
    }
    fn acc(&mut self, bytes: &[u8], target: Option<u32>, comp: u32, count: usize, ty: &str, minmax: Option<([f32; 3], [f32; 3])>, norm: bool) -> usize {
        let bv = self.view(bytes, target); let mut a = json!({"bufferView": bv, "componentType": comp, "count": count, "type": ty});
        if let Some((mn, mx)) = minmax { let nc = match ty { "SCALAR" => 1, "VEC2" => 2, _ => 3 }; a["min"] = json!(&mn[..nc]); a["max"] = json!(&mx[..nc]); }   // one entry per component (glTF validators reject extras) if norm { a["normalized"] = json!(true); }
        self.accs.push(a); self.accs.len() - 1
    }
    fn f32s(&mut self, v: &[f32], ty: &str, count: usize, minmax: Option<([f32; 3], [f32; 3])>) -> usize { self.acc(bytemuck::cast_slice(v), None, 5126, count, ty, minmax, false) }
}
fn slug(s: &str) -> String { let r: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect(); if r.is_empty() { "unnamed".into() } else { r } }

/// rest transform of an attached node relative to its bone node (translation, rotation, scale) + that bone's glTF node index
type AttMap = std::collections::HashMap<Id, (usize, [f32; 5])>;
fn att_xf(att: &AttMap, id: Id, base: Xf) -> Xf { att.get(&id).map_or(base, |(_, v)| Xf { x: v[0], y: v[1], rot: v[2], sx: v[3], sy: v[4], alpha: 1.0 }) }
/// local transform of an attached node in its bone's frame at one pose (None when not attached)
fn att_local(doc: &Doc, p: &Pose, id: Id) -> Option<[f32; 5]> { let at = doc.attach_of(id)?; let b = p.bones.get(&at.bone)?; let d = decompose(&mul(&inv(&b.world), &p.nodes[id].world)); Some([d.x, d.y, d.rot, d.sx, d.sy]) }
fn differs(a: &Option<[f32; 5]>, b: &Option<[f32; 5]>) -> bool { match (a, b) { (Some(x), Some(y)) => x.iter().zip(y).any(|(p, q)| (p - q).abs() > 1e-3), _ => false } }

/// Baked effects: per clip, every frame is composed twice (as it looks with all screen effects / liquids, and without the screen effects) and the difference is
/// stored as a transparent overlay, so a plane in front of the plain model reproduces the final picture: `plane over model = model * (1 - a) + c * a` is solved
/// per pixel and channel (premultiplied). That also recreates effects that only alter the picture (grade, vignette, bloom, CRT), not just the ones that draw light / particles.
/// Effect quality (export menu): 0 = off, else the TOTAL texture budget of all baked effect frames of the file: 12 / 24 / 40 / 64 megapixels
/// (decoded RGBA: 48 / 96 / 160 / 256 MB of video memory in Godot). A per-clip budget made big rigs several GB and crashed Godot.
pub static FX_QUALITY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2);
fn fx_budget() -> f32 { [0.0, 12.0e6, 24.0e6, 40.0e6, 64.0e6][FX_QUALITY.load(std::sync::atomic::Ordering::Relaxed).min(4) as usize] }
/// One baked effect set: shared by every clip in `clips` (clips whose effects look the same), `fps` / `stride` give the time of each frame.
struct FxSet { clips: Vec<Option<usize>>, w: u32, h: u32, frames: Vec<Vec<u8>>, stride: usize, fps: f32 }
fn overlay_of(base: &[u8], fin: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; base.len()];
    out.par_chunks_mut(4).zip(base.par_chunks(4).zip(fin.par_chunks(4))).for_each(|(o, (b, f))| {
        let (b, f): ([f32; 4], [f32; 4]) = ([b[0] as f32 / 255.0, b[1] as f32 / 255.0, b[2] as f32 / 255.0, b[3] as f32 / 255.0], [f[0] as f32 / 255.0, f[1] as f32 / 255.0, f[2] as f32 / 255.0, f[3] as f32 / 255.0]);
        let mut a = 0.0f32; if b[3] < 0.999 { a = a.max((f[3] - b[3]) / (1.0 - b[3])); }
        for k in 0..3 { if b[k] > 1e-4 { a = a.max((b[k] - f[k]) / b[k]); } if b[k] < 0.999 { a = a.max((f[k] - b[k]) / (1.0 - b[k])); } }
        let a = a.clamp(0.0, 1.0); if a < 0.004 { return; }
        for k in 0..3 { let cp = (f[k] - b[k] * (1.0 - a)).clamp(0.0, a); o[k] = ((cp / a).clamp(0.0, 1.0) * 255.0).round() as u8; } o[3] = (a * 255.0).round() as u8; });
    out
}
/// Overlay of one frame at time `t` (as it looks with every screen effect / liquid vs. the plain model), `k` = canvas -> pixel scale.
fn overlay_at(c: &mut Compositor, doc: &Doc, a: Option<&Anim>, t: f32, k: f32, w: u32, h: u32) -> Vec<u8> {
    let (dw, dh) = (doc.width.max(1) as f32, doc.height.max(1) as f32); c.resize(w, h); let to_px = move |p: V2| [(p[0] + dw / 2.0) * k, (dh / 2.0 - p[1]) * k];
    let (fin_list, _) = doc.draw_list(a, t.max(1e-5), true, &to_px); c.compose(&fin_list, [0.0; 3], true); let fin = c.read_display(); drop(fin_list);
    let (list, _) = doc.draw_list(a, t.max(1e-5), true, &to_px);
    let base_list: Vec<DrawLayer> = list.into_iter().filter(|l| !l.fx.as_ref().is_some_and(|x| matches!(x.kind, crate::screenfx::PassKind::Adjust { .. }))).map(|mut l| { l.fx = None; l }).collect();
    c.compose(&base_list, [0.0; 3], true); let base = c.read_display(); overlay_of(&base, &fin)
}
fn mean_diff(a: &[u8], b: &[u8]) -> f32 { a.iter().zip(b).map(|(x, y)| (*x as f32 - *y as f32).abs()).sum::<f32>() / a.len().max(1) as f32 }
fn is_empty_overlay(f: &[u8]) -> bool { f.chunks(4).all(|p| p[3] < 3) }
/// Baked effects. Clips whose effects look the same (time-based effects such as rain, fog, vignette) share one set, baked once from the longest of them at a
/// higher resolution; clips that differ (effects reacting to the animated picture) get their own.
fn bake_fx(g: &Gpu, doc: &Doc) -> Vec<FxSet> {
    if fx_budget() <= 0.0 || (!doc.fx.any_effect_active(doc) && doc.ext.liquids.is_empty()) { return vec![]; }
    let clips: Vec<(Option<usize>, Option<&Anim>)> = if doc.anims.is_empty() { vec![(None, None)] } else { doc.anims.iter().enumerate().map(|(i, a)| (Some(i), Some(a))).collect() };
    let (dw, dh) = (doc.width.max(1) as f32, doc.height.max(1) as f32); let mut c = Compositor::new(g);
    // cheap signatures (small overlays at three moments) to find clips with the same effects
    let sk = (128.0 / dw).min(1.0); let (sw, sh) = (((dw * sk) as u32).max(8), ((dh * sk) as u32).max(8));
    let sigs: Vec<Vec<Vec<u8>>> = clips.iter().map(|(_, a)| { let len = a.map_or(0.0, |a| a.length); [0.0f32, 0.33, 0.66].iter().map(|f| overlay_at(&mut c, doc, *a, len * f, sk, sw, sh)).collect() }).collect();
    let same = |x: &[Vec<u8>], y: &[Vec<u8>]| x.iter().zip(y).all(|(p, q)| mean_diff(p, q) < 1.0);
    let mut classes: Vec<Vec<usize>> = vec![];
    for i in 0..clips.len() { if let Some(cl) = classes.iter_mut().find(|cl| same(&sigs[cl[0]], &sigs[i])) { cl.push(i); } else { classes.push(vec![i]); } }
    // plan first: the budget is shared by every frame of every set
    let mut plan: Vec<(Vec<usize>, usize, usize, usize, f32)> = vec![];   // (class members, representative, frames, stride, fps)
    for cl in classes {
        if sigs[cl[0]].iter().all(|f| is_empty_overlay(f)) { continue; }   // nothing of its own to show
        let rep = *cl.iter().max_by(|a, b| clips[**a].1.map_or(0.0, |x| x.length).total_cmp(&clips[**b].1.map_or(0.0, |x| x.length))).unwrap(); let a = clips[rep].1;
        let nf = a.map_or(1, |a| a.frames().max(1)); let fps = a.map_or(24.0, |a| a.fps.max(1.0)); let stride = nf.div_ceil(120).max(1); plan.push((cl, rep, nf.div_ceil(stride), stride, fps)); }
    let total: usize = plan.iter().map(|p| p.2).sum::<usize>().max(1);
    let k = ((fx_budget() / total as f32) / (dw * dh)).sqrt().min(2048.0 / dw).min(1.0); let (w, h) = (((dw * k) as u32).max(8), ((dh * k) as u32).max(8));
    let mut out = vec![];
    for (cl, rep, n, stride, fps) in plan {
        let a = clips[rep].1;
        let mut frames: Vec<Vec<u8>> = (0..n).map(|f| overlay_at(&mut c, doc, a, (f * stride) as f32 / fps, k, w, h)).collect();
        if frames.iter().all(|f| is_empty_overlay(f)) { continue; }
        if frames.len() > 1 && mean_diff(&frames[0], &frames[frames.len() / 2]) < 0.3 { frames.truncate(1); }
        out.push(FxSet { clips: cl.iter().map(|i| clips[*i].0).collect(), w, h, frames, stride, fps }); }
    out
}

pub fn glb(g: &Gpu, doc: &Doc, ppu: f32, cutout: bool) -> Result<(String, Vec<u8>, String)> {
    let k = 1.0 / ppu.max(1.0); let mut bin = Bin { data: vec![], views: vec![], accs: vec![] };
    let rest = doc.eval_pose(None, 0.0);
    // every clip's poses (also tell which nodes are ever visible: switch options / visibility keys are baked, see below)
    let anim_poses: Vec<Vec<Pose>> = doc.anims.iter().map(|a| { let nf = a.frames(); (0..nf).into_par_iter().map(|f| doc.eval_pose(Some(a), f as f32 / a.fps)).collect() }).collect();
    let hid_rest: Vec<bool> = rest.nodes.iter().map(|n| n.hidden).collect();
    let ever: Vec<bool> = (0..doc.nodes.len()).map(|i| !hid_rest[i] || anim_poses.iter().any(|ps| ps.iter().any(|p| !p.nodes[i].hidden))).collect();
    let vis_baked = (0..doc.nodes.len()).filter(|i| ever[*i] && (hid_rest[*i] || anim_poses.iter().any(|ps| ps.iter().any(|p| p.nodes[*i].hidden)))).count();
    let mut nodes: Vec<Value> = vec![]; let mut names = std::collections::HashSet::<String>::new();
    let mut uniq = |base: &str| { let b = slug(base); let mut n = b.clone(); let mut i = 2; while !names.insert(n.clone()) { n = format!("{b}_{i}"); i += 1; } n };
    let quat = |rot: f32| { let h = rot.to_radians() / 2.0; [0.0, 0.0, h.sin(), h.cos()] };
    // skeleton
    let skel = nodes.len(); nodes.push(json!({"name": "Skeleton2D", "children": []}));
    let mut bone_node = std::collections::HashMap::new(); let mut bone_name = std::collections::HashMap::new();
    for b in &doc.bones { let n = uniq(&b.name); bone_node.insert(b.id, nodes.len()); bone_name.insert(b.id, n.clone()); nodes.push(json!({"name": n, "translation": [b.x * k, b.y * k, 0.0], "rotation": quat(b.rot), "scale": [b.sx, b.sy, 1.0], "children": [], "extras": {"kiln_length": b.len * k}})); }
    for b in &doc.bones { let me = bone_node[&b.id]; let parent = b.parent.and_then(|p| bone_node.get(&p).copied()).unwrap_or(skel);
        nodes[parent]["children"].as_array_mut().unwrap().push(json!(me)); }
    // layers / groups attached to a bone become children of that bone's node (rigid, no skinning)
    let att: AttMap = (0..doc.nodes.len()).filter_map(|id| att_local(doc, &rest, id).map(|v| (id, (bone_node[&doc.attach_of(id).unwrap().bone], v)))).collect();
    // groups
    let mut node_of: std::collections::HashMap<Id, usize> = std::collections::HashMap::new(); let mut gname = std::collections::HashMap::new();
    fn walk(doc: &Doc, ids: &[Id], parent_node: Option<usize>, nodes: &mut Vec<Value>, node_of: &mut std::collections::HashMap<Id, usize>, gname: &mut std::collections::HashMap<Id, String>, uniq: &mut dyn FnMut(&str) -> String, k: f32, scene_roots: &mut Vec<usize>, ever: &[bool], hid: &[bool], att: &AttMap) {
        for &id in ids { if !ever[id] || doc.ext.scene.cameras.contains_key(&id) { continue; } if let Kind::Group { children } = &doc.nodes[id].kind {
            let x = att_xf(att, id, doc.nodes[id].xf); let n = uniq(&doc.nodes[id].name); let me = nodes.len(); let h = x.rot.to_radians() / 2.0;
            nodes.push(json!({"name": n, "translation": [x.x * k, x.y * k, 0.0], "rotation": [0.0, 0.0, h.sin(), h.cos()], "scale": if hid[id] { [0.0, 0.0, 0.0] } else { [x.sx, x.sy, 1.0] }, "children": []}));
            node_of.insert(id, me); gname.insert(id, n);
            match att.get(&id).map(|a| a.0).or(parent_node) { Some(p) => nodes[p]["children"].as_array_mut().unwrap().push(json!(me)), None => scene_roots.push(me) }
            walk(doc, children, Some(me), nodes, node_of, gname, uniq, k, scene_roots, ever, hid, att);
        } }
    }
    let mut scene_roots = vec![skel];
    walk(doc, &doc.roots, None, &mut nodes, &mut node_of, &mut gname, &mut uniq, k, &mut scene_roots, &ever, &hid_rest, &att);
    // layers
    let mut meshes: Vec<Value> = vec![]; let mut images: Vec<Value> = vec![]; let mut textures: Vec<Value> = vec![]; let mut materials: Vec<Value> = vec![]; let mut skins: Vec<Value> = vec![];
    struct MeshInfo { node: usize, id: Id, bound: bool, name: String, tnames: Vec<String>, ranges: Vec<(u32, usize, usize)>, hide: Option<usize> }
    let mut infos: Vec<MeshInfo> = vec![]; let mut warnings: Vec<String> = vec![]; let mut order = 0f32;
    fn flat(doc: &Doc, ids: &[Id], out: &mut Vec<Id>) { for &i in ids { match &doc.nodes[i].kind { Kind::Group { children } => flat(doc, children, out), Kind::Layer(_) => if !doc.fx.is_effect(i) { out.push(i) } } } }
    let mut layer_ids = vec![]; flat(doc, &doc.roots, &mut layer_ids);
    // encode all layer textures in parallel
    doc.bake_liquids_static(); let mut bake_notes: Vec<String> = vec![];
    let pngs: Vec<Option<Vec<u8>>> = layer_ids.iter().map(|&i| { let l = doc.layer(i).unwrap(); let mut px = g.read_tex(&l.color, 4);
        if let Some(animated) = doc.bake_masks(g, i, &mut px) { if animated { bake_notes.push(format!("'{}': animated mask exported as its rest-pose shape (use sprite sheet / GIF / video for the animated cut)", doc.nodes[i].name)); } }
        if doc.ext.liquids.contains_key(&i) { bake_notes.push(format!("'{}': liquid exported as one developed still (glTF cannot play procedural drips; use sprite sheet / GIF / video)", doc.nodes[i].name)); }
        (i, px, l.w, l.h) }).collect::<Vec<_>>().into_par_iter().map(|(_, px, w, h)| if rest.nodes[0].hidden && false { None } else { png(w, h, &px).ok() }).collect();
    warnings.extend(bake_notes); if let Some(n) = filter_note(doc, true) { warnings.push(n); }
    for (li, &id) in layer_ids.iter().enumerate() {
        if !ever[id] { continue; } let l = doc.layer(id).unwrap(); let z = order * 0.002; order += 1.0;
        let bound = doc.is_bound(id); let m0 = rest.nodes[id].world; let v = doc.rest_local(id); let n = v.len();
        let pos: Vec<f32> = v.iter().flat_map(|p| { let q = if bound { apply(&m0, p[0], p[1]) } else { *p }; [q[0] * k, q[1] * k, z] }).collect();
        let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]); for p in pos.chunks(3) { for c in 0..3 { mn[c] = mn[c].min(p[c]); mx[c] = mx[c].max(p[c]); } }
        let uv: Vec<f32> = l.uvs().into_owned(); let idx: Vec<u32> = l.tris().into_owned();
        let mut attrs = json!({}); attrs["POSITION"] = json!(bin.f32s(&pos, "VEC3", n, Some((mn, mx)))); attrs["TEXCOORD_0"] = json!(bin.f32s(&uv, "VEC2", n, None));
        let ia = bin.acc(bytemuck::cast_slice(&idx), Some(34963), 5125, idx.len(), "SCALAR", None, false);
        let mut skin_ix: Option<usize> = None;
        if bound { let bd = l.bind.as_ref().unwrap();
            attrs["JOINTS_0"] = json!(bin.acc(&bd.idx, None, 5121, n, "VEC4", None, false)); attrs["WEIGHTS_0"] = json!(bin.f32s(&bd.wt, "VEC4", n, None));
            let ibm: Vec<f32> = bd.bones.iter().flat_map(|b| { let w = rest.bones[b].world; let m = [w[0], w[1], 0.0, 0.0, w[2], w[3], 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, w[4] * k, w[5] * k, 0.0, 1.0]; // inverse of the bone's rest world matrix
                let iv = inv(&[w[0], w[1], w[2], w[3], w[4] * k, w[5] * k]); let _ = m; vec![iv[0], iv[1], 0.0, 0.0, iv[2], iv[3], 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, iv[4], iv[5], 0.0, 1.0] }).collect();
            let ibma = bin.f32s(&ibm, "MAT4", bd.bones.len(), None);
            skins.push(json!({"inverseBindMatrices": ibma, "joints": bd.bones.iter().map(|b| bone_node[b]).collect::<Vec<_>>(), "skeleton": skel})); skin_ix = Some(skins.len() - 1); }
        // baked deformation: one relative morph target per frame of every clip
        let deforms = !l.fx.is_empty() && l.fx.iter().any(|f| f.on) || doc.anims.iter().any(|a| a.nodes.get(&id).is_some_and(|t| !t.ffd.is_empty())) || doc.ext.rigx.touches_deform(id) || doc.ext.bends_touch(doc, id);
        let (mut targets, mut tnames, mut ranges) = (vec![], vec![], vec![]);
        if deforms { let total: usize = doc.anims.iter().map(|a| a.frames()).sum();
            if total > 480 { warnings.push(format!("'{}': effects not baked ({total} frames over the 480 limit)", doc.nodes[id].name)); } else {
                for (ai, a) in doc.anims.iter().enumerate() { ranges.push((a.id, tnames.len(), a.frames()));
                    let fr: Vec<Vec<f32>> = (0..a.frames()).into_par_iter().map(|f| { let (mut dv, _, _) = doc.deform_local(id, Some(a), f as f32 / a.fps, true); doc.ext.bend_local(doc, id, Some(a), f as f32 / a.fps, anim_poses[ai].get(f), Some(&rest), &mut dv);
                        dv.iter().zip(&v).flat_map(|(p, q)| { let (mut dx, mut dy) = (p[0] - q[0], p[1] - q[1]); if bound { let t = dx; dx = m0[0] * dx + m0[2] * dy; dy = m0[1] * t + m0[3] * dy; } [dx * k, dy * k, 0.0] }).collect() }).collect();
                    for (f, d) in fr.iter().enumerate() { targets.push(json!({"POSITION": bin.f32s(d, "VEC3", n, None)})); tnames.push(format!("{}_{f}", slug(&a.name))); } } } }
        // a skinned layer ignores its node's scale: its visibility is baked into a far-away morph target instead
        let mut hide_ix: Option<usize> = None;
        if bound && (hid_rest[id] || anim_poses.iter().any(|ps| ps.iter().any(|p| p.nodes[id].hidden))) { let off: Vec<f32> = (0..n).flat_map(|_| [1.0e5f32, 1.0e5, 0.0]).collect(); hide_ix = Some(tnames.len()); targets.push(json!({"POSITION": bin.f32s(&off, "VEC3", n, None)})); tnames.push("hide".to_string()); }
        let mut prim = json!({"attributes": attrs, "indices": ia, "material": materials.len(), "mode": 4}); if !targets.is_empty() { prim["targets"] = json!(targets); }
        let mut mesh = json!({"primitives": [prim]}); if !tnames.is_empty() { let mut w0 = vec![0.0; tnames.len()]; if let (Some(h), true) = (hide_ix, hid_rest[id]) { w0[h] = 1.0; } mesh["weights"] = json!(w0); mesh["extras"] = json!({"targetNames": tnames}); }
        let Some(pngb) = &pngs[li] else { continue };
        let bv = bin.view(pngb, None); images.push(json!({"bufferView": bv, "mimeType": "image/png", "name": slug(&doc.nodes[id].name)})); textures.push(json!({"source": images.len() - 1, "sampler": 0}));
        let mut mat = json!({"name": slug(&doc.nodes[id].name), "pbrMetallicRoughness": {"baseColorTexture": {"index": textures.len() - 1}, "metallicFactor": 0.0, "roughnessFactor": 1.0}, "doubleSided": true, "alphaMode": if cutout { "MASK" } else { "BLEND" }, "extensions": {"KHR_materials_unlit": {}}});
        if cutout { mat["alphaCutoff"] = json!(0.5); }
        { let al = rest.nodes[id].eff_alpha.clamp(0.0, 1.0); if al < 0.999 { mat["pbrMetallicRoughness"]["baseColorFactor"] = json!([1.0, 1.0, 1.0, al]); } }   // the layer's (rest) opacity; glTF cannot animate it
        materials.push(mat);
        meshes.push(mesh);
        let nm = uniq(&doc.nodes[id].name); let me = nodes.len(); let mut node = json!({"name": nm, "mesh": meshes.len() - 1, "children": []});
        if let Some(s) = skin_ix { node["skin"] = json!(s); }
        if !bound { let x = att_xf(&att, id, doc.nodes[id].xf); let h = x.rot.to_radians() / 2.0; node["translation"] = json!([x.x * k, x.y * k, 0.0]); node["rotation"] = json!([0.0, 0.0, h.sin(), h.cos()]); node["scale"] = if hid_rest[id] { json!([0.0, 0.0, 0.0]) } else { json!([x.sx, x.sy, 1.0]) }; }
        nodes.push(node);
        match (if bound { None } else { att.get(&id).map(|a| a.0).or_else(|| doc.nodes[id].parent.and_then(|p| node_of.get(&p).copied())) }) { Some(p) => nodes[p]["children"].as_array_mut().unwrap().push(json!(me)), None => scene_roots.push(me) }
        node_of.insert(id, me); infos.push(MeshInfo { node: me, id, bound, name: nm, tnames, ranges, hide: hide_ix });
    }
    // cameras: orthographic glTF cameras looking down -Z at the XY plane (the layers sit at small +z), active camera first
    let mut cams_json: Vec<Value> = vec![]; let mut cam_nodes: Vec<(Id, usize, usize)> = vec![]; let mut uses_pointer = false;
    { let mut cids: Vec<Id> = doc.ext.scene.cameras.keys().copied().filter(|i| doc.is_live(*i)).collect(); if let Some(ac) = doc.active_camera() { cids.sort_by_key(|i| if *i == ac { 0 } else { 1 }); }
      for cid in cids { let cam = &doc.ext.scene.cameras[&cid]; let v = doc.camera_view_in(&rest, cid, cam, None, 0.0); let d = decompose(&v.world); let nm = uniq(&doc.nodes[cid].name); let me = nodes.len(); let h = d.rot.to_radians() / 2.0;
        cams_json.push(json!({"type": "orthographic", "name": nm, "orthographic": {"xmag": v.w * k / 2.0, "ymag": v.h * k / 2.0, "znear": 0.1, "zfar": 100.0}}));
        nodes.push(json!({"name": nm, "camera": cams_json.len() - 1, "translation": [d.x * k, d.y * k, 10.0], "rotation": [0.0, 0.0, h.sin(), h.cos()], "extras": {"kiln_resolution": [cam.w, cam.h], "kiln_active": doc.active_camera() == Some(cid)}}));
        scene_roots.push(me); cam_nodes.push((cid, me, cams_json.len() - 1)); } }
    // baked effects: per clip a root node holding one transparent plane per baked frame (atlas texture); the planes are shown one after the other by scale keys
    let mut fx_roots: Vec<(Vec<Option<usize>>, usize, Vec<usize>, usize, f32)> = vec![]; let mut fx_total = 0usize; let mut fx_frame_px = 0usize;   // (clips, root node, plane nodes, stride, bake fps)
    for fc in bake_fx(g, doc) {
        let n = fc.frames.len(); let cols = n.min(8); let rows = n.div_ceil(cols); let (aw, ah) = (fc.w as usize * cols, fc.h as usize * rows); let mut atlas = vec![0u8; aw * ah * 4];
        for (f, px) in fc.frames.iter().enumerate() { let (cx, cy) = ((f % cols) * fc.w as usize, (f / cols) * fc.h as usize); for y in 0..fc.h as usize { let (s0, d0) = (y * fc.w as usize * 4, ((cy + y) * aw + cx) * 4); atlas[d0..d0 + fc.w as usize * 4].copy_from_slice(&px[s0..s0 + fc.w as usize * 4]); } }
        let Ok(pngb) = png(aw as u32, ah as u32, &atlas) else { continue }; let cname = match (&fc.clips[..], fc.clips.first().copied().flatten()) { ([_], Some(i)) => slug(&doc.anims[i].name), (c, _) if c.len() > 1 => if fx_roots.is_empty() { "shared".to_string() } else { format!("shared_{}", fx_roots.len() + 1) }, _ => "baked".to_string() };
        let bv = bin.view(&pngb, None); images.push(json!({"bufferView": bv, "mimeType": "image/png", "name": format!("fx_{cname}")})); textures.push(json!({"source": images.len() - 1, "sampler": 0}));
        materials.push(json!({"name": format!("fx_{cname}"), "pbrMetallicRoughness": {"baseColorTexture": {"index": textures.len() - 1}, "metallicFactor": 0.0, "roughnessFactor": 1.0}, "doubleSided": true, "alphaMode": "BLEND", "extensions": {"KHR_materials_unlit": {}}}));
        let mat = materials.len() - 1; let (hw, hh) = (doc.width as f32 * k / 2.0, doc.height as f32 * k / 2.0);
        let root = nodes.len(); let first = fx_roots.is_empty(); nodes.push(json!({"name": format!("FX_{cname}"), "translation": [0.0, 0.0, 5.0], "scale": if first { [1.0, 1.0, 1.0] } else { [0.0, 0.0, 0.0] }, "children": [], "extras": {"kiln_baked_effects": true}})); scene_roots.push(root);
        let mut planes = vec![];
        for f in 0..n { let (c0, r0) = ((f % cols) as f32, (f / cols) as f32); let (ex, ey) = (0.5 / aw as f32, 0.5 / ah as f32);   // half-texel inset: linear filtering must not pull in the neighbouring frame
            let (u0, u1, v0, v1) = (c0 / cols as f32 + ex, (c0 + 1.0) / cols as f32 - ex, r0 / rows as f32 + ey, (r0 + 1.0) / rows as f32 - ey);
            let pos = [-hw, hh, 0.0, hw, hh, 0.0, hw, -hh, 0.0, -hw, -hh, 0.0]; let uv = [u0, v0, u1, v0, u1, v1, u0, v1];
            let pa = bin.f32s(&pos, "VEC3", 4, Some(([-hw, -hh, 0.0], [hw, hh, 0.0]))); let ua = bin.f32s(&uv, "VEC2", 4, None); let idx: [u16; 6] = [0, 2, 1, 0, 3, 2]; let ia = bin.acc(bytemuck::cast_slice(&idx), None, 5123, 6, "SCALAR", None, false);
            meshes.push(json!({"primitives": [{"attributes": {"POSITION": pa, "TEXCOORD_0": ua}, "indices": ia, "material": mat, "mode": 4}]}));
            let me = nodes.len(); nodes.push(json!({"name": if n > 1 { format!("FX_{cname}_{f:02}") } else { format!("FX_{cname}_plane") }, "mesh": meshes.len() - 1, "scale": if f == 0 { [1.0, 1.0, 1.0] } else { [0.0, 0.0, 0.0] }}));
            nodes[root]["children"].as_array_mut().unwrap().push(json!(me)); planes.push(me); }
        fx_total += n; fx_frame_px = fc.w as usize * fc.h as usize; fx_roots.push((fc.clips.clone(), root, planes, fc.stride, fc.fps));
    }
    let fx_note = if fx_roots.is_empty() { if fx_budget() <= 0.0 && (doc.fx.any_effect_active(doc) || !doc.ext.liquids.is_empty()) { " · effects NOT exported (Effect quality is Off)".to_string() } else { String::new() } } else { format!(" · screen effects baked into {fx_total} transparent plane frame(s), about {} MB of video memory when decoded", (fx_total as f32 * fx_frame_px as f32 * 4.0 / 1.0e6) as u32) };
    let t1 = if fx_roots.is_empty() { 0 } else { bin.f32s(&[0.0], "SCALAR", 1, Some(([0.0; 3], [0.0, 0.0, 0.0]))) };
    // animations (everything baked at the clip fps)
    let mut anims: Vec<Value> = vec![];
    for (ai, a) in doc.anims.iter().enumerate() {
        let nf = a.frames(); let times: Vec<f32> = (0..nf).map(|f| f as f32 / a.fps).collect(); let poses: &Vec<Pose> = &anim_poses[ai];
        let t_acc = bin.f32s(&times, "SCALAR", nf, Some(([0.0; 3], [a.length, 0.0, 0.0])));
        let (mut samplers, mut channels): (Vec<Value>, Vec<Value>) = (vec![], vec![]);
        let mut trs_channels = |bin: &mut Bin, node: usize, get: &dyn Fn(&Pose) -> (f32, f32, f32, f32, f32)| {
            let (mut p, mut r, mut s) = (vec![], vec![], vec![]);
            for pose in poses { let (x, y, rot, sx, sy) = get(pose); p.extend_from_slice(&[x * k, y * k, 0.0]); let h = rot.to_radians() / 2.0; r.extend_from_slice(&[0.0, 0.0, h.sin(), h.cos()]); s.extend_from_slice(&[sx, sy, 1.0]); }
            for (path, data, ty) in [("translation", p, "VEC3"), ("rotation", r, "VEC4"), ("scale", s, "VEC3")] { let o = bin.f32s(&data, ty, nf, None); samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": path}})); } };
        for b in &doc.bones { if a.bones.get(&b.id).is_some_and(|t| t.animates_trs()) || b.phys.active() || doc.ext.rigx.touches_bone(b.id) { let id = b.id; trs_channels(&mut bin, bone_node[&id], &|p: &Pose| { let b = &p.bones[&id]; (b.x, b.y, b.rot, b.sx, b.sy) }); } }
        for (&nid, &gn) in node_of.iter() { let vis_chg = poses.iter().any(|p| p.nodes[nid].hidden != hid_rest[nid]); let att_moves = att.contains_key(&nid) && { let r0 = att_local(doc, &rest, nid); poses.iter().any(|p| differs(&att_local(doc, p, nid), &r0)) }; let animated = a.nodes.get(&nid).is_some_and(|t| t.animates_trs()) || doc.ext.rigx.touches_node(nid) || vis_chg || att_moves; let is_bound_mesh = infos.iter().any(|m| m.id == nid && m.bound); if animated && !is_bound_mesh { trs_channels(&mut bin, gn, &|p: &Pose| { let x = &p.nodes[nid].xf; let h = p.nodes[nid].hidden; let (px, py, pr, psx, psy) = match att_local(doc, p, nid) { Some(v) => (v[0], v[1], v[2], v[3], v[4]), None => (x.x, x.y, x.rot, x.sx, x.sy) }; (px, py, pr, if h { 0.0 } else { psx }, if h { 0.0 } else { psy }) }); } }
        for m in &infos { if m.tnames.is_empty() { continue; } let (at, cnt) = m.ranges.iter().find(|r| r.0 == a.id).map_or((0, 0), |r| (r.1, r.2)); let tn = m.tnames.len();
            let mut w = vec![0f32; nf * tn]; for f in 0..cnt.min(nf) { w[f * tn + at + f] = 1.0; }
            if let Some(h) = m.hide { for f in 0..nf { if poses[f].nodes[m.id].hidden { w[f * tn + h] = 1.0; } } }
            let o = bin.f32s(&w, "SCALAR", nf * tn, None); samplers.push(json!({"input": t_acc, "output": o, "interpolation": "STEP"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": m.node, "path": "weights"}})); }
        for &(cid, cn, ci) in &cam_nodes { let cam = &doc.ext.scene.cameras[&cid]; let views: Vec<CamView> = (0..nf).map(|f| doc.camera_view_in(&poses[f], cid, cam, Some(a), f as f32 / a.fps)).collect(); let r0 = &views[0];
            let moves = views.iter().any(|v| (v.world[4] - r0.world[4]).abs() > 1e-3 || (v.world[5] - r0.world[5]).abs() > 1e-3 || (v.world[0] - r0.world[0]).abs() > 1e-5 || (v.world[1] - r0.world[1]).abs() > 1e-5);
            if moves { let (mut p, mut r) = (vec![], vec![]); for v in &views { let d = decompose(&v.world); p.extend_from_slice(&[d.x * k, d.y * k, 10.0]); let h = d.rot.to_radians() / 2.0; r.extend_from_slice(&[0.0, 0.0, h.sin(), h.cos()]); }
                for (path, data, ty) in [("translation", p, "VEC3"), ("rotation", r, "VEC4")] { let o = bin.f32s(&data, ty, nf, None); samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": cn, "path": path}})); } }
            if views.iter().any(|v| (v.w - r0.w).abs() > 1e-3) { uses_pointer = true;   // zoom: the orthographic size is animated through KHR_animation_pointer (viewers without it just see the rest zoom)
                for (axis, get) in [("xmag", (|v: &CamView| v.w) as fn(&CamView) -> f32), ("ymag", |v: &CamView| v.h)] { let data: Vec<f32> = views.iter().map(|v| get(v) * k / 2.0).collect(); let o = bin.f32s(&data, "SCALAR", nf, None);
                    samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"path": "pointer", "extensions": {"KHR_animation_pointer": {"pointer": format!("/cameras/{ci}/orthographic/{axis}")}}}})); } } }
        for (clips, root, planes, stride, bfps) in &fx_roots {   // only the effect sets of this clip are visible while it plays; their planes take turns (by time, so clips at other frame rates stay in step)
            let mine = clips.contains(&Some(ai)) || clips.contains(&None); let on = if mine { 1.0f32 } else { 0.0 };
            let o = bin.f32s(&[on, on, on], "VEC3", 1, None); samplers.push(json!({"input": t1, "output": o, "interpolation": "STEP"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": root, "path": "scale"}}));
            if mine && planes.len() > 1 { let idx: Vec<usize> = (0..nf).map(|f| ((((f as f32 / a.fps) * bfps) + 1e-3) as usize / stride).min(planes.len() - 1)).collect();
                // two keys per frame (the value at the frame start and again just before the next frame) with LINEAR interpolation: a plane switches on / off within a
                // millisecond whether or not the importer honours STEP (blending between frames would stack several planes into a grey sheet)
                let times2: Vec<f32> = (0..nf).flat_map(|f| { let tf = f as f32 / a.fps; [tf, ((f + 1) as f32 / a.fps - 0.001).max(tf)] }).collect();
                let t_fx = bin.f32s(&times2, "SCALAR", times2.len(), Some(([0.0; 3], [*times2.last().unwrap_or(&0.0), 0.0, 0.0])));
                for (kf, &pn) in planes.iter().enumerate() { let data: Vec<f32> = idx.iter().flat_map(|i| { let v = if *i == kf { 1.0 } else { 0.0 }; [v, v, v, v, v, v] }).collect(); let o = bin.f32s(&data, "VEC3", times2.len(), None);
                    samplers.push(json!({"input": t_fx, "output": o, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": pn, "path": "scale"}})); } } }
        let _ = gname.len(); let _ = &names;
        if !channels.is_empty() { anims.push(json!({"name": format!("{}{}", slug(&a.name), if a.looping { "-loop" } else { "" }), "samplers": samplers, "channels": channels})); }
    }
    for n in nodes.iter_mut() { if n["children"].as_array().is_some_and(|c| c.is_empty()) { n.as_object_mut().unwrap().remove("children"); } }
    let mut root = json!({"asset": {"version": "2.0", "generator": "Kiln"}, "scene": 0, "scenes": [{"nodes": scene_roots}], "nodes": nodes, "meshes": meshes, "materials": materials, "bufferViews": bin.views, "accessors": bin.accs, "buffers": [{"byteLength": bin.data.len()}], "extensionsUsed": ["KHR_materials_unlit"]});
    if !cams_json.is_empty() { root["cameras"] = json!(cams_json); } if uses_pointer { root["extensionsUsed"].as_array_mut().unwrap().push(json!("KHR_animation_pointer")); }
    if !images.is_empty() { root["images"] = json!(images); root["textures"] = json!(textures); root["samplers"] = json!([{"magFilter": 9729, "minFilter": 9729, "wrapS": 33071, "wrapT": 33071}]); }
    if !skins.is_empty() { root["skins"] = json!(skins); } if !anims.is_empty() { root["animations"] = json!(anims); }
    let mut js = serde_json::to_vec(&root)?; while js.len() % 4 != 0 { js.push(b' '); } while bin.data.len() % 4 != 0 { bin.data.push(0); }
    let total = 12 + 8 + js.len() + 8 + bin.data.len(); let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF"); out.extend_from_slice(&2u32.to_le_bytes()); out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes()); out.extend_from_slice(b"JSON"); out.extend_from_slice(&js);
    out.extend_from_slice(&(bin.data.len() as u32).to_le_bytes()); out.extend_from_slice(b"BIN\0"); out.extend_from_slice(&bin.data);
    Ok(("rig2d.glb".into(), out, format!("{} bones, {} meshes, {} clip(s){}{}{}", doc.bones.len(), meshes.len(), anims.len(), if cam_nodes.is_empty() { String::new() } else { format!(" · {} orthographic camera(s){}", cam_nodes.len(), if uses_pointer { " (zoom animated via KHR_animation_pointer)" } else { "" }) }, if vis_baked == 0 { String::new() } else { format!(" · {vis_baked} node(s) with switch / visibility changes baked as scale 0 (skinned layers: far-away morph target); KHR_node_visibility is not used because engines ignore it") }, if warnings.is_empty() { String::new() } else { format!(" · {}", warnings.join("; ")) }) + &fx_note))
}

// ---------------------------------------------------------------- sprite sheets
fn crc32(data: &[u8]) -> u32 { let mut t = [0u32; 256]; for n in 0..256 { let mut c = n as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 }; } t[n] = c; } let mut c = 0xffffffffu32; for b in data { c = t[((c ^ *b as u32) & 255) as usize] ^ (c >> 8); } c ^ 0xffffffff }
fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in files { let off = out.len() as u32; let crc = crc32(data); let nb = name.as_bytes();
        out.extend_from_slice(&[0x50, 0x4b, 3, 4, 20, 0, 0, 8, 0, 0, 0, 0, 0, 0]); out.extend_from_slice(&crc.to_le_bytes()); out.extend_from_slice(&(data.len() as u32).to_le_bytes()); out.extend_from_slice(&(data.len() as u32).to_le_bytes()); out.extend_from_slice(&(nb.len() as u16).to_le_bytes()); out.extend_from_slice(&[0, 0]); out.extend_from_slice(nb); out.extend_from_slice(data);
        central.extend_from_slice(&[0x50, 0x4b, 1, 2, 20, 0, 20, 0, 0, 8, 0, 0, 0, 0, 0, 0]); central.extend_from_slice(&crc.to_le_bytes()); central.extend_from_slice(&(data.len() as u32).to_le_bytes()); central.extend_from_slice(&(data.len() as u32).to_le_bytes()); central.extend_from_slice(&(nb.len() as u16).to_le_bytes()); central.extend_from_slice(&[0; 12]); central.extend_from_slice(&off.to_le_bytes()); central.extend_from_slice(nb); }
    let cd = out.len() as u32; out.extend_from_slice(&central);
    out.extend_from_slice(&[0x50, 0x4b, 5, 6, 0, 0, 0, 0]); out.extend_from_slice(&(files.len() as u16).to_le_bytes()); out.extend_from_slice(&(files.len() as u16).to_le_bytes()); out.extend_from_slice(&(central.len() as u32).to_le_bytes()); out.extend_from_slice(&cd.to_le_bytes()); out.extend_from_slice(&[0, 0]); out
}

/// Note for the export status when a whole-picture filter (or another active effect layer) is in the document: frame exports render the whole
/// canvas (effects work in stage coordinates), glTF cannot carry it at all.
pub fn filter_note(doc: &Doc, glb: bool) -> Option<String> {
    let f = doc.ext.filter_layer.filter(|id| *id < doc.nodes.len() && doc.is_live(*id) && doc.fx.is_effect(*id)); let any = doc.fx.any_effect_active(doc);
    if glb { return (f.is_some() || any).then(|| "the whole-picture filter / effect layers are not part of glTF (screen effects only render in video / GIF / sprite exports)".to_string()); }
    if export_camera(doc).is_some() || !any { return None; }
    Some(if f.is_some() { "the whole-picture filter is on, so frames cover the full canvas instead of the animation's bounds (remove the filter or add a camera for tight frames)" } else { "effect layers are on, so frames cover the full canvas instead of the animation's bounds" }.to_string())
}
/// Stage rectangle (x0, y0, x1, y1 in world units, y up) covering every frame of `a`, padded; None when nothing is visible.
/// The camera every frame export renders through (the active camera, unless exports were switched back to auto bounds).
pub fn export_camera(doc: &Doc) -> Option<Id> { if doc.ext.scene.cam_export { doc.active_camera() } else { None } }
pub fn anim_bounds(doc: &Doc, a: &Anim) -> Option<(f32, f32, f32, f32)> {
    // with an active camera the frame is the camera's resolution (the rectangle's size is the output size at scale 1; the position is not used, see `render_frames`)
    if let Some(c) = export_camera(doc) { if let Some(cam) = doc.ext.scene.cameras.get(&c) { return Some((0.0, 0.0, cam.w as f32, cam.h as f32)); } }
    // Screen FX effect layers work in stage coordinates (light position, vignette...): render the whole document frame so they look as in the editor
    if doc.fx.any_effect_active(doc) { let (w, h) = (doc.width as f32, doc.height as f32); return Some((-w / 2.0, -h / 2.0, w / 2.0, h / 2.0)); }
    let nf = a.frames(); let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let _rs = doc.rest_scope();
    for f in 0..nf { let t = f as f32 / a.fps; let pose = doc.eval_pose(Some(a), t); for (id, n) in doc.nodes.iter().enumerate() { if matches!(n.kind, Kind::Layer(_)) && !pose.nodes[id].hidden { for p in doc.deform(id, Some(a), t, &pose, true).world { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); } } } }
    if x0 > x1 { return None; }
    let pad = 8.0; Some(((x0 - pad).floor(), (y0 - pad).floor(), (x1 + pad).ceil(), (y1 + pad).ceil()))
}
/// Largest scale <= `want` at which `frames` frames laid out in a grid stay within `max_sheet` px (use `frames = 1` to bound a single frame).
pub fn fit_scale(doc: &Doc, a: &Anim, want: f32, frames: usize, max_sheet: f32) -> f32 {
    let Some((x0, y0, x1, y1)) = anim_bounds(doc, a) else { return want };
    let cols = (frames as f32).sqrt().ceil().max(1.0); let rows = (frames as f32 / cols).ceil().max(1.0);
    want.min(max_sheet / (cols * (x1 - x0)).max(1.0)).min(max_sheet / (rows * (y1 - y0)).max(1.0))
}
/// The one frame renderer behind every Rig 2D animation export (sprite sheet, PNG frames, GIF, APNG): composites frame after frame on the GPU and hands each
/// straight-alpha RGBA frame (`fw x fh`) to `sink` (frame index, pixels). `frames` limits how many frames are rendered (looping clips drop the duplicate end frame for GIF/APNG).
pub fn render_frames(c: &mut Compositor, doc: &Doc, a: &Anim, scale: f32, frames: usize, mut sink: impl FnMut(usize, Vec<u8>) -> Result<()>) -> Result<(u32, u32)> {
    let Some((x0, y0, x1, y1)) = anim_bounds(doc, a) else { bail!("nothing to render") };
    let (fw, fh) = (((x1 - x0) * scale).round().max(1.0) as u32, ((y1 - y0) * scale).round().max(1.0) as u32); let cam = export_camera(doc);
    c.resize(fw, fh);
    for f in 0..frames {
        // through the camera at this frame's time (pan / zoom / rotate / shake / follow), or the fixed auto-bounds window
        let t = f as f32 / a.fps; let cv = cam.and_then(|c| doc.camera_view(c, Some(a), t)); let ow = fw as f32;
        let (list, _) = doc.draw_list(Some(a), t, true, &|p| match &cv { Some(v) => v.to_px(p, ow), None => [(p[0] - x0) * scale, (y1 - p[1]) * scale] });
        c.compose(&list, [0.0; 3], true); let mut px = c.read_display();
        px.par_chunks_mut(4).for_each(|p| { let al = p[3] as f32 / 255.0; if al > 0.0 { for k in 0..3 { p[k] = ((p[k] as f32 / al).min(255.0)) as u8; } } });   // premultiplied -> straight
        sink(f, px)?;
    }
    c.size = (0, 0); Ok((fw, fh))
}
/// Animated GIF / APNG of the clip (transparent background, frame delays from the clip fps).
pub fn anim_image(c: &mut Compositor, doc: &Doc, anim: Option<&Anim>, scale: f32, fmt: crate::texgen::animenc::Format) -> Result<(String, Vec<u8>, String)> {
    let Some(a) = anim else { bail!("create an animation first") }; let nf = a.frames(); let nf = if a.looping && nf > 1 { nf - 1 } else { nf };
    let mut frames = Vec::with_capacity(nf); let (fw, fh) = render_frames(c, doc, a, scale, nf, |_, px| { frames.push(px); Ok(()) })?;
    if fmt == crate::texgen::animenc::Format::Gif && (fw > 65535 || fh > 65535) { bail!("frame too large for GIF"); }
    let t0 = std::time::Instant::now(); let clip = crate::texgen::animenc::Clip::fixed_fps(fw, fh, frames, a.fps); let bytes = crate::texgen::animenc::encode(fmt, &clip)?;
    let base = slug(&a.name); let mut note = format!("{nf} frames of {fw}x{fh}px at {} fps, encoded in {:.0} ms ({} KB)", a.fps, t0.elapsed().as_secs_f64() * 1000.0, bytes.len() / 1024);
    if let Some(n) = filter_note(doc, false) { note.push_str(" · "); note.push_str(&n); }
    Ok((format!("{base}.{}", if fmt == crate::texgen::animenc::Format::Apng { "apng" } else { fmt.ext() }), bytes, note))
}

pub fn sheet(g: &Gpu, c: &mut Compositor, doc: &Doc, anim: Option<&Anim>, scale: f32, frames_only: bool) -> Result<(String, Vec<u8>, String)> {
    let (base, files, note) = sheet_files(g, c, doc, anim, scale, frames_only)?;
    Ok((format!("{base}_{}.zip", if frames_only { "frames" } else { "sheet" }), zip(&files), note))
}
/// Sprite sheet (png + json + Godot SpriteFrames .tres) or PNG frame sequence as separate files: (base name, files, note).
pub fn sheet_files(g: &Gpu, c: &mut Compositor, doc: &Doc, anim: Option<&Anim>, scale: f32, frames_only: bool) -> Result<(String, Vec<(String, Vec<u8>)>, String)> {
    let Some(a) = anim else { bail!("create an animation first") }; let nf = a.frames(); let _ = g;
    let Some((x0, y0, x1, y1)) = anim_bounds(doc, a) else { bail!("nothing to render") };
    let (fw, fh) = (((x1 - x0) * scale).round().max(1.0) as u32, ((y1 - y0) * scale).round().max(1.0) as u32);
    let cols = (nf as f32).sqrt().ceil() as usize; let rows = (nf + cols - 1) / cols;
    if !frames_only && (cols as u32 * fw > 16384 || rows as u32 * fh > 16384) { bail!("sheet would be {}x{}px - lower the scale or fps", cols as u32 * fw, rows as u32 * fh); }
    let mut sheet_px = vec![0u8; if frames_only { 0 } else { cols * fw as usize * rows * fh as usize * 4 }]; let mut files: Vec<(String, Vec<u8>)> = vec![]; let base = slug(&a.name);
    let mut pending: Vec<(usize, Vec<u8>)> = vec![];
    let mut flush = |pending: &mut Vec<(usize, Vec<u8>)>, files: &mut Vec<(String, Vec<u8>)>| { let done: Vec<(String, Vec<u8>)> = std::mem::take(pending).into_par_iter().map(|(f, px)| (format!("{base}_{f:04}.png"), png(fw, fh, &px).unwrap_or_default())).collect(); files.extend(done); };
    render_frames(c, doc, a, scale, nf, |f, px| {
        if frames_only { pending.push((f, px)); if pending.len() >= 16 { flush(&mut pending, &mut files); } }   // PNG-encode in parallel batches while the GPU keeps going
        else { let (cx, cy) = ((f % cols) * fw as usize, (f / cols) * fh as usize); for y in 0..fh as usize { let d = ((cy + y) * cols * fw as usize + cx) * 4; sheet_px[d..d + fw as usize * 4].copy_from_slice(&px[y * fw as usize * 4..(y + 1) * fw as usize * 4]); } }
        Ok(())
    })?;
    if frames_only { flush(&mut pending, &mut files); }
    let fnote = filter_note(doc, false).map_or(String::new(), |n| format!(" · {n}"));
    if frames_only { return Ok((base, files, format!("{nf} frames of {fw}x{fh}px{fnote}"))); }
    let (sw, sh) = (cols as u32 * fw, rows as u32 * fh);
    let frames: Vec<Value> = (0..nf).map(|f| json!({"name": format!("{base}_{f:04}"), "x": (f % cols) as u32 * fw, "y": (f / cols) as u32 * fh, "w": fw, "h": fh})).collect();
    let meta = serde_json::to_string_pretty(&json!({"frames": frames, "meta": {"image": format!("{base}.png"), "size": {"w": sw, "h": sh}, "fps": a.fps, "loop": a.looping, "frame": {"w": fw, "h": fh}}}))?;
    let sub: String = (0..nf).map(|f| format!("[sub_resource type=\"AtlasTexture\" id=\"f{f}\"]\natlas = ExtResource(\"1\")\nregion = Rect2({}, {}, {fw}, {fh})\n\n", (f % cols) as u32 * fw, (f / cols) as u32 * fh)).collect();
    let list: Vec<String> = (0..nf).map(|f| format!("{{\n\"duration\": 1.0,\n\"texture\": SubResource(\"f{f}\")\n}}")).collect();
    let tres = format!("[gd_resource type=\"SpriteFrames\" load_steps={} format=3]\n\n[ext_resource type=\"Texture2D\" path=\"res://assets/{base}.png\" id=\"1\"]\n\n{sub}[resource]\nanimations = [{{\n\"frames\": [{}],\n\"loop\": {},\n\"name\": &\"{base}\",\n\"speed\": {:.1}\n}}]\n", nf + 2, list.join(", "), a.looping, a.fps);
    files.push((format!("{base}.png"), png(sw, sh, &sheet_px)?)); files.push((format!("{base}.json"), meta.into_bytes())); files.push((format!("{base}.tres"), tres.into_bytes()));
    Ok((base, files, format!("{nf} frames of {fw}x{fh}px, sheet {sw}x{sh}{fnote}")))
}

#[cfg(test)]
mod overlay_tests {
    use super::overlay_of;
    /// plane over model (premultiplied, glTF straight-alpha blend) must give back the final picture
    #[test] fn overlay_reproduces_final() {
        let mut worst = 0f32; let cases: Vec<([u8; 4], [u8; 4])> = vec![
            ([200, 100, 50, 255], [100, 50, 25, 255]),      // darkened (vignette)
            ([40, 60, 80, 255], [200, 220, 255, 255]),      // brightened (glow)
            ([100, 100, 100, 255], [150, 80, 100, 255]),    // colour shift (grade)
            ([0, 0, 0, 0], [60, 60, 80, 120]),              // effect over an empty background (rain)
            ([90, 45, 30, 128], [120, 70, 60, 180]),        // partly transparent model
            ([120, 120, 120, 255], [120, 120, 120, 255])];  // unchanged
        for (b, f) in cases { let o = overlay_of(&b, &f); let a = o[3] as f32 / 255.0;
            for k in 0..3 { let out = b[k] as f32 * (1.0 - a) + o[k] as f32 * a; worst = worst.max((out - f[k] as f32).abs()); }
            let aout = b[3] as f32 * (1.0 - a) + 255.0 * a; worst = worst.max((aout - f[3] as f32).abs()); }
        eprintln!("worst reconstruction error {worst:.2} / 255"); assert!(worst < 4.0, "overlay reconstruction error {worst}");
    }
}
