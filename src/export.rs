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
    fn acc(&mut self, bytes: &[u8], target: Option<u32>, comp: u32, count: usize, ty: &str, minmax: Option<([f32; 3], [f32; 3])>, _norm: bool) -> usize {
        let bv = self.view(bytes, target); let mut a = json!({"bufferView": bv, "componentType": comp, "count": count, "type": ty});
        if let Some((mn, mx)) = minmax { let nc = match ty { "SCALAR" => 1, "VEC2" => 2, _ => 3 }; a["min"] = json!(&mn[..nc]); a["max"] = json!(&mx[..nc]); }   // one entry per component (glTF validators reject extras) if norm { a["normalized"] = json!(true); }
        self.accs.push(a); self.accs.len() - 1
    }
    fn f32s(&mut self, v: &[f32], ty: &str, count: usize, minmax: Option<([f32; 3], [f32; 3])>) -> usize { self.acc(bytemuck::cast_slice(v), None, 5126, count, ty, minmax, false) }
}
pub fn slug(s: &str) -> String { let r: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect(); if r.is_empty() { "unnamed".into() } else { r } }
/// Layer effects that only change colour / opacity (no shape): baked into the material colour track, not into morph targets.
fn color_fx(ty: &str) -> bool { matches!(ty, "flicker" | "tint") }
/// sRGB -> linear (glTF colour factors are linear; Godot converts them back to its sRGB albedo_color).
fn lin(c: f32) -> f32 { let c = c.clamp(0.0, 1.0); if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }
/// Would Godot's importer loop (and maybe rename) a clip of this name? (GLTFDocument: starts / ends with loop / cycle; the scene importer: "_loop" / "-cycle"... suffixes)
fn godot_loops_name(n: &str) -> bool {
    let l = n.to_lowercase(); let t = l.trim_end_matches(|c: char| c.is_ascii_digit() || c <= ' ' || c == '_');
    ["loop", "cycle"].iter().any(|w| l.starts_with(w) || l.ends_with(w) || t.ends_with(w) || l.contains(&format!("${w}")))
}
/// The clip names as they end up in Godot / Unity: slugs made unique ("a_b", "a_b_2"), in clip order.
pub fn clip_names(doc: &Doc) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    doc.anims.iter().map(|a| { let b = slug(&a.name); let mut n = b.clone(); let mut i = 2; while !seen.insert(n.clone()) { n = format!("{b}_{i}"); i += 1; } n }).collect()
}
/// The glTF animation name of a clip: Godot's importer turns a "-loop" suffix into looping (and strips it); a non-looping clip whose name Godot would loop gets
/// "-once", which kiln_rig_import.gd strips again (and sets no loop).
fn clip_gltf_name(name: &str, looping: bool, godot: bool) -> String { if !godot { name.into() } else if looping { format!("{name}-loop") } else if godot_loops_name(name) { format!("{name}-once") } else { name.into() } }
/// Godot material blend mode for a Kiln layer blend (encoded in the material name, applied by kiln_rig_import.gd); None = no Godot equivalent.
fn godot_blend_suffix(b: crate::model::Blend) -> Option<&'static str> { use crate::model::Blend as B; match b { B::Normal => Some(""), B::Multiply => Some("__kiln_mul"), B::LinearDodge => Some("__kiln_add"), B::Subtract => Some("__kiln_sub"), _ => None } }

/// rest transform of an attached node relative to its bone node (translation, rotation, scale) + that bone's glTF node index
type AttMap = std::collections::HashMap<Id, (usize, [f32; 5])>;
fn att_xf(att: &AttMap, id: Id, base: Xf) -> Xf { att.get(&id).map_or(base, |(_, v)| Xf { x: v[0], y: v[1], rot: v[2], sx: v[3], sy: v[4], alpha: 1.0 }) }
/// local transform of an attached node in its bone's frame at one pose (None when not attached)
fn att_local(doc: &Doc, p: &Pose, id: Id) -> Option<[f32; 5]> { let at = doc.attach_of(id)?; let b = p.bones.get(&at.bone)?; let d = decompose(&mul(&inv(&b.world), &p.nodes[id].world)); Some([d.x, d.y, d.rot, d.sx, d.sy]) }
fn differs(a: &Option<[f32; 5]>, b: &Option<[f32; 5]>) -> bool { match (a, b) { (Some(x), Some(y)) => x.iter().zip(y).any(|(p, q)| (p - q).abs() > 1e-3), _ => false } }

/// Baked effects: per clip, every frame is composed twice (as it looks with all screen effects / liquids, and without the screen effects) and the difference is
/// stored as a transparent overlay, so a plane in front of the plain model reproduces the final picture: `plane over model = model * (1 - a) + c * a` is solved
/// per pixel and channel (premultiplied). That also recreates effects that only alter the picture (grade, vignette, bloom, CRT), not just the ones that draw light / particles.
/// The Godot flavour: live screen effects (Kiln_FX), clip sounds (Kiln_SFX) and "-loop" clip names, read by kiln_fx.gd / Godot's importer.
/// The rig's source layers as a layered PSD (folders, names, opacity, visibility, blend modes) at their canvas positions: round-trips
/// into Clip Studio / Photoshop and back through live source sync. Effect layers are skipped (they have no pixels).
pub fn psd_layers(g: &Gpu, doc: &Doc) -> Result<(Vec<u8>, String)> {
    fn walk(g: &Gpu, doc: &Doc, ids: &[Id], skipped: &mut usize) -> Vec<crate::psd::Node> {
        ids.iter().rev().filter_map(|&id| { let n = &doc.nodes[id]; match &n.kind {
            Kind::Group { children } => Some(crate::psd::Node::Group { name: n.name.clone(), children: walk(g, doc, children, skipped), open: true, hidden: n.hidden, opacity: n.xf.alpha, blend: None }),
            Kind::Layer(l) => { if doc.fx.is_effect(id) { *skipped += 1; return None; }
                let px = g.read_tex(&l.color, 4);
                Some(crate::psd::Node::Layer { name: n.name.clone(), x: l.src[0].round() as i32, y: l.src[1].round() as i32, w: l.color.w, h: l.color.h, rgba: px, opacity: n.xf.alpha, hidden: n.hidden, blend: l.blend }) } } }).collect()
    }
    let mut skipped = 0; let items = walk(g, doc, &doc.roots, &mut skipped);
    let bytes = crate::psd::write(doc.width.max(1), doc.height.max(1), &items, None);
    Ok((bytes, if skipped > 0 { crate::pl(format!("{skipped} effect layer(s) left out (no pixels)")) } else { String::new() }))
}
pub fn glb(g: &Gpu, doc: &Doc, ppu: f32, cutout: bool) -> Result<(String, Vec<u8>, String)> { glb_for(g, doc, ppu, cutout, true) }
/// A plain glTF binary for any 3D app (Blender, Unity, Unreal, three.js...): meshes, skin, cameras and clips only, no Kiln marker nodes.
pub fn glb_plain(g: &Gpu, doc: &Doc, ppu: f32, cutout: bool) -> Result<(String, Vec<u8>, String)> { glb_for(g, doc, ppu, cutout, false) }
pub fn glb_for(g: &Gpu, doc: &Doc, ppu: f32, cutout: bool, godot: bool) -> Result<(String, Vec<u8>, String)> {
    let k = 1.0 / ppu.max(1.0); let mut bin = Bin { data: vec![], views: vec![], accs: vec![] };
    let mut rest = doc.eval_pose(None, 0.0);
    // every clip's poses (also tell which nodes are ever visible: switch options / visibility keys are baked, see below)
    let mut anim_poses: Vec<Vec<Pose>> = doc.anims.iter().map(|a| { let nf = a.frames(); (0..nf).into_par_iter().map(|f| doc.eval_pose(Some(a), f as f32 / a.fps)).collect() }).collect();
    // opacity: glTF has no node opacity, so a layer at (near) 0 opacity is exported as hidden (works everywhere, e.g. layers swapped with opacity keys),
    // and fades in between animate the material's baseColorFactor alpha through KHR_animation_pointer (Godot 4.5+)
    // The same material factor carries the layer's tint and its colour effects (flicker / tint): an sRGB [r, g, b, a] per node and frame.
    // Multiply layers have their tint baked into the texture (Godot's multiply blend ignores alpha, see `pngs`), so their factor stays white.
    const A0: f32 = 0.004; let nn = doc.nodes.len();
    let mul_layer = |i: usize| doc.layer(i).is_some_and(|l| l.blend == crate::model::Blend::Multiply);
    let fac = |i: usize, p: &Pose, a: Option<&Anim>, t: f32| -> [f32; 4] {
        let Some(l) = doc.layer(i) else { return [1.0, 1.0, 1.0, p.nodes[i].eff_alpha.clamp(0.0, 1.0)] };
        let (al, c) = if l.fx.iter().any(|f| f.on && color_fx(&f.ty)) { let (_, al, tn) = doc.deform_local(i, a, t, true); let mut c = [1.0f32; 3]; if let Some((col, amt)) = tn { for k in 0..3 { c[k] = 1.0 + (col[k] - 1.0) * amt; } } (al, c) } else { (1.0, [1.0; 3]) };
        let tn = if godot && mul_layer(i) { [1.0; 3] } else { l.tint };
        [tn[0] * c[0], tn[1] * c[1], tn[2] * c[2], (p.nodes[i].eff_alpha * al).clamp(0.0, 1.0)] };
    let fac_rest: Vec<[f32; 4]> = (0..nn).map(|i| fac(i, &rest, None, 0.0)).collect();
    let fac_anim: Vec<Vec<Vec<[f32; 4]>>> = doc.anims.iter().zip(&anim_poses).map(|(a, ps)| ps.par_iter().enumerate().map(|(f, p)| (0..nn).map(|i| fac(i, p, Some(a), f as f32 / a.fps)).collect()).collect()).collect();
    // the material's own factor: the rest colour (a layer that starts hidden gets its brightest visible opacity)
    let base_fac: Vec<[f32; 4]> = (0..nn).map(|i| { let mut b = fac_rest[i]; if rest.nodes[i].eff_alpha <= A0 {
        b[3] = anim_poses.iter().zip(&fac_anim).flat_map(|(ps, fs)| ps.iter().zip(fs)).filter(|(p, _)| p.nodes[i].eff_alpha > A0).map(|(_, f)| f[i][3]).fold(0.0f32, f32::max).max(A0).min(1.0); } b }).collect();
    let alpha_ptr: Vec<bool> = (0..nn).map(|i| anim_poses.iter().zip(&fac_anim).flat_map(|(ps, fs)| ps.iter().zip(fs)).any(|(p, f)| p.nodes[i].eff_alpha > A0 && (0..4).any(|c| (f[i][c] - base_fac[i][c]).abs() > 1e-3))).collect();
    for n in rest.nodes.iter_mut().chain(anim_poses.iter_mut().flatten().flat_map(|p| p.nodes.iter_mut())) { if n.eff_alpha <= A0 { n.hidden = true; } }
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
    struct MeshInfo { node: usize, id: Id, bound: bool, name: String, tnames: Vec<String>, ranges: Vec<(u32, usize, usize)>, hide: Option<usize>, mat: usize }
    let mut infos: Vec<MeshInfo> = vec![]; let mut warnings: Vec<String> = vec![]; let (mut blend_lost, mut mul_fade, mut shade_lost): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]); let mut order = 0f32;
    fn flat(doc: &Doc, ids: &[Id], out: &mut Vec<Id>) { for &i in ids { match &doc.nodes[i].kind { Kind::Group { children } => flat(doc, children, out), Kind::Layer(_) => if !doc.fx.is_effect(i) { out.push(i) } } } }
    let mut layer_ids = vec![]; flat(doc, &doc.roots, &mut layer_ids); let cnames = clip_names(doc);
    // encode all layer textures in parallel
    doc.bake_liquids_static(); let mut bake_notes: Vec<String> = vec![];
    let pngs: Vec<Option<Vec<u8>>> = layer_ids.iter().map(|&i| { let l = doc.layer(i).unwrap(); let mut px = g.read_tex(&l.color, 4);
        if let Some(animated) = doc.bake_masks(g, i, &mut px) { if animated { bake_notes.push(format!("'{}': animated mask exported as its rest-pose shape (use sprite sheet / GIF / video for the animated cut)", doc.nodes[i].name)); } }
        if doc.ext.liquids.contains_key(&i) { bake_notes.push(format!("'{}': liquid exported as one developed still (glTF cannot play procedural drips; use sprite sheet / GIF / video)", doc.nodes[i].name)); }
        // painted layer masks and the clipping base: both are looked up in document px through the layer's original rect (layer.wgsl `mask_at` / clip), so they never move against the layer
        if ever[i] && (!l.masks.is_empty() || l.clip.is_some()) && px.len() >= (l.w * l.h * 4) as usize {
            let (sx, sy) = (l.src[2] / l.w.max(1) as f32, l.src[3] / l.h.max(1) as f32); let lw = l.w as usize;
            let at = |x: usize, y: usize| [l.src[0] + (x as f32 + 0.5) * sx, l.src[1] + (y as f32 + 0.5) * sy];
            let mut cover = vec![1.0f32; lw * l.h as usize];
            for m in &l.masks { let mt = g.read_tex(&m.tex, 1); let (mw, mh) = (m.tex.w as i64, m.tex.h as i64); if mt.len() < (mw * mh) as usize { continue; }
                for (j, c) in cover.iter_mut().enumerate() { let d = at(j % lw, j / lw); let (qx, qy) = ((d[0] - m.x as f32).floor() as i64, (d[1] - m.y as f32).floor() as i64);
                    *c *= if qx < 0 || qy < 0 || qx >= mw || qy >= mh { m.init } else { mt[(qy * mw + qx) as usize] as f32 / 255.0 }; } }
            if let Some(b) = l.clip.and_then(|c| doc.layer(c)) { let bt = g.read_tex(&b.color, 4); let (bw, bh) = (b.w as i64, b.h as i64);
                if bt.len() >= (bw * bh * 4) as usize { for (j, c) in cover.iter_mut().enumerate() { let d = at(j % lw, j / lw); let (qx, qy) = ((d[0] - b.src[0]).floor() as i64, (d[1] - b.src[1]).floor() as i64);
                    *c *= if qx < 0 || qy < 0 || qx >= bw || qy >= bh { 0.0 } else { bt[((qy * bw + qx) * 4 + 3) as usize] as f32 / 255.0 }; } } }
            for (p, c) in px.chunks_mut(4).zip(&cover) { p[3] = (p[3] as f32 * c.clamp(0.0, 1.0)).round() as u8; } }
        // multiply: Godot's BLEND_MODE_MUL ignores alpha, so transparent texels must be white (no change) and the tint is baked in
        if godot && ever[i] && l.blend == crate::model::Blend::Multiply { for p in px.chunks_mut(4) { let a = p[3] as f32 / 255.0 * base_fac[i][3]; for c in 0..3 { p[c] = (255.0 - (255.0 - p[c] as f32 * l.tint[c]) * a).round().clamp(0.0, 255.0) as u8; } } }
        if ever[i] && (l.w > 16384 || l.h > 16384) { bake_notes.push(format!("'{}': texture {}x{} px is over Godot's 16384 px limit (Godot will fail to import it; scale the layer down)", doc.nodes[i].name, l.w, l.h)); }
        (ever[i], px, l.w, l.h) }).collect::<Vec<_>>().into_par_iter().map(|(on, px, w, h)| if !on { None } else { png(w, h, &px).ok() }).collect();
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
        let deforms = l.fx.iter().any(|f| f.on && !color_fx(&f.ty)) || doc.anims.iter().any(|a| a.nodes.get(&id).is_some_and(|t| !t.ffd.is_empty())) || doc.ext.rigx.touches_deform(id) || doc.ext.bends_touch(doc, id);
        let (mut targets, mut tnames, mut ranges) = (vec![], vec![], vec![]);
        if deforms {
            // only clips where this layer can change shape are baked (mesh-deform keys in that clip, or effects / drives / bends that act in every clip)
            let always = l.fx.iter().any(|f| f.on && !color_fx(&f.ty)) || doc.ext.rigx.touches_deform(id) || doc.ext.bends_touch(doc, id);
            let used = |a: &Anim| always || a.nodes.get(&id).is_some_and(|t| !t.ffd.is_empty());
            let total: usize = doc.anims.iter().filter(|a| used(a)).map(|a| a.frames()).sum();
            if total > 480 { warnings.push(format!("'{}': effects not baked ({total} frames over the 480 limit)", doc.nodes[id].name)); } else {
                for (ai, a) in doc.anims.iter().enumerate() { if !used(a) { ranges.push((a.id, tnames.len(), 0)); continue; } ranges.push((a.id, tnames.len(), a.frames()));
                    let fr: Vec<Vec<f32>> = (0..a.frames()).into_par_iter().map(|f| { let (mut dv, _, _) = doc.deform_local(id, Some(a), f as f32 / a.fps, true); doc.ext.bend_local(doc, id, Some(a), f as f32 / a.fps, anim_poses[ai].get(f), Some(&rest), &mut dv);
                        dv.iter().zip(&v).flat_map(|(p, q)| { let (mut dx, mut dy) = (p[0] - q[0], p[1] - q[1]); if bound { let t = dx; dx = m0[0] * dx + m0[2] * dy; dy = m0[1] * t + m0[3] * dy; } [dx * k, dy * k, 0.0] }).collect() }).collect();
                    for (f, d) in fr.iter().enumerate() { targets.push(json!({"POSITION": bin.f32s(d, "VEC3", n, None)})); tnames.push(format!("{}_{f}", cnames[ai])); } } } }
        // a skinned layer ignores its node's scale: its visibility is baked into a far-away morph target instead
        let mut hide_ix: Option<usize> = None;
        if bound && (hid_rest[id] || anim_poses.iter().any(|ps| ps.iter().any(|p| p.nodes[id].hidden))) { let off: Vec<f32> = (0..n).flat_map(|_| [1.0e5f32, 1.0e5, 0.0]).collect(); hide_ix = Some(tnames.len()); targets.push(json!({"POSITION": bin.f32s(&off, "VEC3", n, None)})); tnames.push("hide".to_string()); }
        let mut prim = json!({"attributes": attrs, "indices": ia, "material": materials.len(), "mode": 4}); if !targets.is_empty() { prim["targets"] = json!(targets); }
        let mut mesh = json!({"primitives": [prim]}); if !tnames.is_empty() { let mut w0 = vec![0.0; tnames.len()]; if let (Some(h), true) = (hide_ix, hid_rest[id]) { w0[h] = 1.0; } mesh["weights"] = json!(w0); mesh["extras"] = json!({"targetNames": tnames}); }
        let Some(pngb) = &pngs[li] else { continue };
        let bv = bin.view(pngb, None); images.push(json!({"bufferView": bv, "mimeType": "image/png", "name": slug(&doc.nodes[id].name)})); textures.push(json!({"source": images.len() - 1, "sampler": 0}));
        // blend mode: encoded in the material name, kiln_rig_import.gd sets Godot's blend mode and strips it; Hard edges (cutout) only where the layer is fully opaque all the time
        let suffix = if godot { godot_blend_suffix(l.blend) } else { (l.blend == crate::model::Blend::Normal).then_some("") };
        if suffix.is_none() { blend_lost.push(format!("{} ({})", doc.nodes[id].name, l.blend.label())); } else if godot && l.blend == crate::model::Blend::Multiply && (base_fac[id][3] < 0.999 || alpha_ptr[id]) { mul_fade.push(doc.nodes[id].name.clone()); }
        let hard = cutout && base_fac[id][3] >= 0.999 && !alpha_ptr[id] && l.blend == crate::model::Blend::Normal;
        let mut mat = json!({"name": format!("{}{}", slug(&doc.nodes[id].name), suffix.unwrap_or("")), "pbrMetallicRoughness": {"baseColorTexture": {"index": textures.len() - 1}, "metallicFactor": 0.0, "roughnessFactor": 1.0}, "doubleSided": true, "alphaMode": if hard { "MASK" } else { "BLEND" }, "extensions": {"KHR_materials_unlit": {}}});
        if hard { mat["alphaCutoff"] = json!(0.5); }
        { let f = base_fac[id]; if f.iter().any(|c| *c < 0.999) { mat["pbrMetallicRoughness"]["baseColorFactor"] = json!([lin(f[0]), lin(f[1]), lin(f[2]), f[3]]); } }   // tint + opacity (rest, or the visible opacity when it starts hidden); changes: see alpha_ptr
        if l.mesh.shade.on && l.mesh.shade.strength > 0.0 { shade_lost.push(doc.nodes[id].name.clone()); }
        materials.push(mat);
        meshes.push(mesh);
        let nm = uniq(&doc.nodes[id].name); let me = nodes.len(); let mut node = json!({"name": nm, "mesh": meshes.len() - 1, "children": []});
        if let Some(s) = skin_ix { node["skin"] = json!(s); }
        if !bound { let x = att_xf(&att, id, doc.nodes[id].xf); let h = x.rot.to_radians() / 2.0; node["translation"] = json!([x.x * k, x.y * k, 0.0]); node["rotation"] = json!([0.0, 0.0, h.sin(), h.cos()]); node["scale"] = if hid_rest[id] { json!([0.0, 0.0, 0.0]) } else { json!([x.sx, x.sy, 1.0]) }; }
        nodes.push(node);
        match if bound { None } else { att.get(&id).map(|a| a.0).or_else(|| doc.nodes[id].parent.and_then(|p| node_of.get(&p).copied())) } { Some(p) => nodes[p]["children"].as_array_mut().unwrap().push(json!(me)), None => scene_roots.push(me) }
        node_of.insert(id, me); infos.push(MeshInfo { node: me, id, bound, name: nm, tnames, ranges, hide: hide_ix, mat: materials.len() - 1 });
    }
    if !blend_lost.is_empty() { warnings.push(format!("blend mode exported as Normal (no {} equivalent): {}", if godot { "Godot" } else { "glTF" }, blend_lost.join(", "))); }
    if !mul_fade.is_empty() { warnings.push(format!("Multiply layers keep their rest opacity in Godot (its multiply blend has no opacity, fades do not play): {}", mul_fade.join(", "))); }
    if !shade_lost.is_empty() { warnings.push(format!("mesh shading is not exported: {}", shade_lost.join(", "))); }
    { let lost: Vec<String> = doc.ext.groups.iter().filter(|(id, _)| **id < doc.nodes.len() && ever[**id]).filter_map(|(&id, gp)| {
        let fades = rest.nodes[id].eff_alpha < 0.999 || anim_poses.iter().flatten().any(|p| p.nodes[id].eff_alpha < 0.999);
        let multi = matches!(&doc.nodes[id].kind, Kind::Group { children } if children.len() > 1);
        (gp.blend() != crate::model::Blend::Normal || (gp.isolated && fades && multi)).then(|| doc.nodes[id].name.clone()) }).collect();
      if !lost.is_empty() { warnings.push(format!("group blend mode / isolated group opacity not exported (opacity goes on each layer, overlaps show through): {}", lost.join(", "))); } }
    if godot && infos.len() > 256 { warnings.push(format!("{} layers: Godot's render priority covers 256, the rest are ordered by depth only (merge layers if the order looks wrong)", infos.len())); }
    // cameras: orthographic glTF cameras looking down -Z at the XY plane (the layers sit at small +z), active camera first
    let mut cams_json: Vec<Value> = vec![]; let mut cam_nodes: Vec<(Id, usize, usize)> = vec![]; let mut uses_pointer = false;
    { let mut cids: Vec<Id> = doc.ext.scene.cameras.keys().copied().filter(|i| doc.is_live(*i)).collect(); if let Some(ac) = doc.active_camera() { cids.sort_by_key(|i| if *i == ac { 0 } else { 1 }); }
      for cid in cids { let cam = &doc.ext.scene.cameras[&cid]; let v = doc.camera_view_in(&rest, cid, cam, None, 0.0); let d = decompose(&v.world); let nm = uniq(&doc.nodes[cid].name); let me = nodes.len(); let h = d.rot.to_radians() / 2.0;
        cams_json.push(json!({"type": "orthographic", "name": nm, "orthographic": {"xmag": v.w * k / 2.0, "ymag": v.h * k / 2.0, "znear": 0.1, "zfar": 100.0}}));
        nodes.push(json!({"name": nm, "camera": cams_json.len() - 1, "translation": [d.x * k, d.y * k, 10.0], "rotation": [0.0, 0.0, h.sin(), h.cos()], "extras": {"kiln_resolution": [cam.w, cam.h], "kiln_active": doc.active_camera() == Some(cid)}}));
        scene_roots.push(me); cam_nodes.push((cid, me, cams_json.len() - 1)); } }
    // live screen effects: ONE full-screen quad whose extras carry the chained Godot shader of every active effect layer (paint order, the whole-picture filter on top).
    // kiln_fx.gd (Root Script of the import) turns it into a ShaderMaterial; without the script the quad is fully transparent and harmless.
    let fx_note = if !godot { if doc.fx.effect_layers.values().any(|e| e.stack.any_active()) { " · screen effects are not in a plain glTF (use the Godot export, or bake to a sheet / GIF)".to_string() } else { String::new() } } else {
        let mut order: Vec<usize> = vec![]; let mut st: Vec<usize> = doc.roots.iter().rev().copied().collect();
        while let Some(i) = st.pop() { if i >= doc.nodes.len() { continue; } order.push(i); for c in doc.children(i).iter().rev() { st.push(*c); } }
        let mut groups: Vec<crate::screenfx::lang::SpatialGroup> = vec![]; let mut layer_shaders = 0; let mut mask_layers: Vec<usize> = vec![]; let mut dropped_masks = 0; let mut group_ids: Vec<usize> = vec![];
        for &id in &order { if !doc.is_live(id) || doc.nodes[id].hidden { continue; }
            if let Some(e) = doc.fx.effect_layers.get(&id) { let act: Vec<_> = e.stack.items.iter().filter(|i| i.active()).filter_map(|i| i.template().map(|t| (t, i))).collect(); if act.is_empty() { continue; }
                // an effect layer with masks: they go into one channel of the shared mask image (red / green / blue = up to three masked effect layers)
                let masked = !doc.ext.chain_defs(doc, id).is_empty(); let ch = if masked { if mask_layers.len() < 3 { mask_layers.push(id); Some(mask_layers.len() - 1) } else { dropped_masks += 1; None } } else { None };
                // how Kiln composites the layer: its opacity and blend mode (the effects only run at full strength when both are at their defaults)
                let (opacity, blend) = (rest.nodes[id].eff_alpha.clamp(0.0, 1.0), doc.layer(id).map_or(0, |l| crate::screenfx::lang::blend_from_layer(l.blend.index())));
                groups.push(crate::screenfx::lang::SpatialGroup { items: act, mask: ch, opacity, blend, alpha_mask: e.alpha_mask }); group_ids.push(id); }
            if doc.fx.layer_stacks.get(&id).is_some_and(|s| s.any_active()) { layer_shaders += 1; } }
        let n_items: usize = groups.iter().map(|g| g.items.len()).sum();
        let mut note = String::new();
        if n_items > 0 {
            // an effect layer only changes what is painted below it: the layers between two effect layers are one "slice" (kiln_slice on the mesh node), rendered on its own and laid
            // over the result after the effect layer below it ran, exactly like Kiln's compositor
            let mut slice = 0usize; let mut used = vec![false; groups.len() + 1];
            for &id in &order { if group_ids.contains(&id) { slice += 1; continue; }
                if let Some(&n) = node_of.get(&id) && doc.layer(id).is_some() && !doc.fx.is_effect(id) && nodes[n].get("mesh").is_some() {
                    used[slice] = true; let o = nodes[n].as_object_mut().unwrap(); let e = o.entry("extras").or_insert(json!({})); e["kiln_slice"] = json!(slice); } }
            let mut passes: Vec<Value> = vec![];
            for (n, g) in groups.iter().enumerate() {
                for (t, item) in &g.items { passes.push(json!({"t": "fx", "shader": crate::screenfx::lang::godot_pass(t, item, &format!("{} (layer {})", t.label, n + 1))})); }
                passes.push(json!({"t": "grp", "shader": crate::screenfx::lang::godot_group_pass(g.opacity, g.blend, g.alpha_mask, g.mask, &format!("layer {}", n + 1))}));
                if used[n + 1] { passes.push(json!({"t": "over", "slice": n + 1})); } }
            let extras = json!({"kiln_fx": {"passes": passes, "canvas_units": [doc.width as f32 * k, doc.height as f32 * k], "canvas_px": [doc.width, doc.height], "effects": n_items, "slices": groups.len() + 1}});
            let pos = [-1.0f32, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, 1.0, 0.0]; let pa = bin.f32s(&pos, "VEC3", 4, Some(([-1.0, -1.0, 0.0], [1.0, 1.0, 0.0]))); let idx: [u16; 6] = [0, 1, 2, 0, 2, 3]; let ia = bin.acc(bytemuck::cast_slice(&idx), None, 5123, 6, "SCALAR", None, false);
            let mut mat = json!({"name": "kiln_fx_hidden", "pbrMetallicRoughness": {"baseColorFactor": [1.0, 1.0, 1.0, 0.0], "metallicFactor": 0.0, "roughnessFactor": 1.0}, "doubleSided": true, "alphaMode": "BLEND", "extensions": {"KHR_materials_unlit": {}}});
            if !mask_layers.is_empty() {   // masks drawn in Kiln, rasterised at rest (stage coordinates, as the exported camera frames them), downscaled and packed into R / G / B
                let (dw, dh) = (doc.width.max(1) as f32, doc.height.max(1) as f32); let to_px = move |p: V2| [p[0] + dw / 2.0, dh / 2.0 - p[1]]; let (sw, sh) = (doc.width.max(1) as usize, doc.height.max(1) as usize);
                let kk = (1024.0 / sw as f32).min(1.0); let (mw, mh) = (((sw as f32 * kk) as usize).max(1), ((sh as f32 * kk) as usize).max(1)); let mut img = vec![255u8; mw * mh * 4];
                for (ch, &id) in mask_layers.iter().enumerate() { let Some(m) = doc.ext.rt_masks_stage(doc, id, &rest, &to_px).into_iter().next() else { continue }; let full = g.read_tex(&m.tex, 1); if full.len() < sw * sh { continue; }
                    for y in 0..mh { for x in 0..mw { let (x0, x1, y0, y1) = (x * sw / mw, ((x + 1) * sw / mw).max(x * sw / mw + 1).min(sw), y * sh / mh, ((y + 1) * sh / mh).max(y * sh / mh + 1).min(sh)); let (mut acc, mut n) = (0u32, 0u32);
                        for yy in y0..y1 { for xx in x0..x1 { acc += full[yy * sw + xx] as u32; n += 1; } } img[(y * mw + x) * 4 + ch] = (acc / n.max(1)) as u8; } } }
                if let Ok(pngb) = png(mw as u32, mh as u32, &img) { let bv = bin.view(&pngb, None); images.push(json!({"bufferView": bv, "mimeType": "image/png", "name": "kiln_fx_masks"})); textures.push(json!({"source": images.len() - 1, "sampler": 0}));
                    mat["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": textures.len() - 1}); } }
            materials.push(mat);
            meshes.push(json!({"primitives": [{"attributes": {"POSITION": pa}, "indices": ia, "material": materials.len() - 1, "mode": 4}]}));
            let me = nodes.len(); nodes.push(json!({"name": "Kiln_FX", "mesh": meshes.len() - 1, "extras": extras})); scene_roots.push(me);
            note.push_str(&crate::pl(format!(" · {} screen effect(s) as a live Godot shader (drag the saved .tscn into your scene){}", n_items, if mask_layers.is_empty() { String::new() } else { format!(" · {} effect mask(s) included (positioned for the exported camera)", mask_layers.len()) }))); if dropped_masks > 0 { note.push_str(&crate::pl(format!(" · {dropped_masks} more masked effect layer(s) exported without a mask (3 maximum)"))); } }
        if n_items > 0 && (doc.anims.iter().any(|a| !a.params.is_empty()) || group_ids.iter().any(|&id| anim_poses.iter().flatten().any(|p| (p.nodes[id].eff_alpha - rest.nodes[id].eff_alpha).abs() > 1e-3))) {
            note.push_str(" · animated screen-effect settings and effect-layer opacity play at their rest values in Godot (bake to a sheet / GIF / video for those)"); }
        if layer_shaders > 0 { note.push_str(&crate::pl(format!(" · {layer_shaders} per-layer shader(s) cannot be exported")));} note
    };
    // animations (everything baked at the clip fps)
    let mut anims: Vec<Value> = vec![];
    for (ai, a) in doc.anims.iter().enumerate() {
        let nf = a.frames(); let times: Vec<f32> = (0..nf).map(|f| f as f32 / a.fps).collect(); let poses: &Vec<Pose> = &anim_poses[ai];
        let t_acc = bin.f32s(&times, "SCALAR", nf, Some(([0.0; 3], [a.length, 0.0, 0.0])));
        let (mut samplers, mut channels): (Vec<Value>, Vec<Value>) = (vec![], vec![]);
        // `get` -> (x, y, rot, sx, sy, hidden); a hidden node has scale 0
        let mut trs_channels = |bin: &mut Bin, node: usize, get: &dyn Fn(&Pose) -> (f32, f32, f32, f32, f32, bool)| {
            let (mut p, mut r, mut s, mut hid) = (vec![], vec![], vec![], vec![]);
            for pose in poses { let (x, y, rot, sx, sy, h) = get(pose); p.extend_from_slice(&[x * k, y * k, 0.0]); let h2 = rot.to_radians() / 2.0; r.extend_from_slice(&[0.0, 0.0, h2.sin(), h2.cos()]); s.extend_from_slice(&[sx, sy, 1.0]); hid.push(h); }
            for (path, data, ty) in [("translation", p, "VEC3"), ("rotation", r, "VEC4")] { let o = bin.f32s(&data, ty, nf, None); samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": path}})); }
            // scale: a visibility switch holds the previous value until just before its frame, so the layer pops instead of shrinking over one frame
            let input = if hid.windows(2).all(|w| w[0] == w[1]) { t_acc } else {
                let (mut st, mut sv) = (vec![], vec![]); for f in 0..nf { if f > 0 && hid[f] != hid[f - 1] { st.push(times[f] - (times[f] - times[f - 1]).min(1.0) * 0.01); sv.extend_from_slice(&s[(f - 1) * 3..f * 3]); } st.push(times[f]); sv.extend_from_slice(&s[f * 3..f * 3 + 3]); }
                s = sv; let n = st.len(); bin.f32s(&st, "SCALAR", n, Some(([st[0], 0.0, 0.0], [st[n - 1], 0.0, 0.0]))) };
            let cnt = s.len() / 3; let o = bin.f32s(&s, "VEC3", cnt, None); samplers.push(json!({"input": input, "output": o, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": "scale"}})); };
        for b in &doc.bones { if a.bones.get(&b.id).is_some_and(|t| t.animates_trs()) || b.phys.active() || doc.ext.rigx.touches_bone(b.id) { let id = b.id; trs_channels(&mut bin, bone_node[&id], &|p: &Pose| { let b = &p.bones[&id]; (b.x, b.y, b.rot, b.sx, b.sy, false) }); } }
        for (&nid, &gn) in node_of.iter() { let vis_chg = poses.iter().any(|p| p.nodes[nid].hidden != hid_rest[nid]); let att_moves = att.contains_key(&nid) && { let r0 = att_local(doc, &rest, nid); poses.iter().any(|p| differs(&att_local(doc, p, nid), &r0)) }; let animated = a.nodes.get(&nid).is_some_and(|t| t.animates_trs()) || doc.ext.rigx.touches_node(nid) || vis_chg || att_moves; let is_bound_mesh = infos.iter().any(|m| m.id == nid && m.bound); if animated && !is_bound_mesh { trs_channels(&mut bin, gn, &|p: &Pose| { let x = &p.nodes[nid].xf; let h = p.nodes[nid].hidden; let (px, py, pr, psx, psy) = match att_local(doc, p, nid) { Some(v) => (v[0], v[1], v[2], v[3], v[4]), None => (x.x, x.y, x.rot, x.sx, x.sy) }; (px, py, pr, if h { 0.0 } else { psx }, if h { 0.0 } else { psy }, h) }); } }
        for m in &infos { if m.tnames.is_empty() { continue; } let (at, cnt) = m.ranges.iter().find(|r| r.0 == a.id).map_or((0, 0), |r| (r.1, r.2)); let tn = m.tnames.len();
            let mut w = vec![0f32; nf * tn]; for f in 0..cnt.min(nf) { w[f * tn + at + f] = 1.0; }
            if let Some(h) = m.hide { for f in 0..nf { if poses[f].nodes[m.id].hidden { w[f * tn + h] = 1.0; } } }
            let o = bin.f32s(&w, "SCALAR", nf * tn, None); samplers.push(json!({"input": t_acc, "output": o, "interpolation": "STEP"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": m.node, "path": "weights"}})); }
        for m in &infos { if !alpha_ptr[m.id] { continue; } uses_pointer = true;
            // glTF wants linear colour here, but Godot (4.7) copies pointer values into albedo_color as they are (sRGB), unlike the material's own factor
            let cv = |c: f32| if godot { c.clamp(0.0, 1.0) } else { lin(c) };
            let data: Vec<f32> = fac_anim[ai].iter().flat_map(|f| { let c = f[m.id]; [cv(c[0]), cv(c[1]), cv(c[2]), c[3]] }).collect(); let o = bin.f32s(&data, "VEC4", nf, None);
            samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"path": "pointer", "extensions": {"KHR_animation_pointer": {"pointer": format!("/materials/{}/pbrMetallicRoughness/baseColorFactor", m.mat)}}}})); }
        for &(cid, cn, ci) in &cam_nodes { let cam = &doc.ext.scene.cameras[&cid]; let views: Vec<CamView> = (0..nf).map(|f| doc.camera_view_in(&poses[f], cid, cam, Some(a), f as f32 / a.fps)).collect(); let r0 = &views[0];
            let moves = views.iter().any(|v| (v.world[4] - r0.world[4]).abs() > 1e-3 || (v.world[5] - r0.world[5]).abs() > 1e-3 || (v.world[0] - r0.world[0]).abs() > 1e-5 || (v.world[1] - r0.world[1]).abs() > 1e-5);
            if moves { let (mut p, mut r) = (vec![], vec![]); for v in &views { let d = decompose(&v.world); p.extend_from_slice(&[d.x * k, d.y * k, 10.0]); let h = d.rot.to_radians() / 2.0; r.extend_from_slice(&[0.0, 0.0, h.sin(), h.cos()]); }
                for (path, data, ty) in [("translation", p, "VEC3"), ("rotation", r, "VEC4")] { let o = bin.f32s(&data, ty, nf, None); samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": cn, "path": path}})); } }
            if views.iter().any(|v| (v.w - r0.w).abs() > 1e-3) { uses_pointer = true;   // zoom: the orthographic size is animated through KHR_animation_pointer (viewers without it just see the rest zoom)
                // Godot maps both xmag and ymag onto Camera3D.size (they would add up): its flavour gets ymag only, which kiln_rig_import.gd turns into the size (x2)
                for (axis, get) in [("xmag", (|v: &CamView| v.w) as fn(&CamView) -> f32), ("ymag", |v: &CamView| v.h)].into_iter().filter(|(ax, _)| !godot || *ax == "ymag") { let data: Vec<f32> = views.iter().map(|v| get(v) * k / 2.0).collect(); let o = bin.f32s(&data, "SCALAR", nf, None);
                    samplers.push(json!({"input": t_acc, "output": o, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"path": "pointer", "extensions": {"KHR_animation_pointer": {"pointer": format!("/cameras/{ci}/orthographic/{axis}")}}}})); } } }
        let _ = gname.len(); let _ = &names;
        if !channels.is_empty() { anims.push(json!({"name": clip_gltf_name(&cnames[ai], a.looping, godot), "samplers": samplers, "channels": channels})); }
    }
    for n in nodes.iter_mut() { if n["children"].as_array().is_some_and(|c| c.is_empty()) { n.as_object_mut().unwrap().remove("children"); } }
    // sounds: a marker node whose extras hold the event table (kiln_fx.gd plays it); `sfx_files` writes the audio next to the .glb
    let sfx_note = if !godot { String::new() } else { match crate::sfx::godot_table(&sfx_clips(doc), "rig2d_sfx") { Some((t, files)) => { let me = nodes.len(); nodes.push(json!({"name": "Kiln_SFX", "extras": {"kiln_sfx": t}})); scene_roots.push(me); crate::pl(format!(" · {} sound file(s) in rig2d_sfx/", files.len())) } None => String::new() } };
    let mut root = json!({"asset": {"version": "2.0", "generator": "Kiln"}, "scene": 0, "scenes": [{"nodes": scene_roots}], "nodes": nodes, "meshes": meshes, "materials": materials, "bufferViews": bin.views, "accessors": bin.accs, "buffers": [{"byteLength": bin.data.len()}], "extensionsUsed": ["KHR_materials_unlit"]});
    if !cams_json.is_empty() { root["cameras"] = json!(cams_json); } if uses_pointer { root["extensionsUsed"].as_array_mut().unwrap().push(json!("KHR_animation_pointer")); }
    if !images.is_empty() { root["images"] = json!(images); root["textures"] = json!(textures); root["samplers"] = json!([{"magFilter": 9729, "minFilter": 9729, "wrapS": 33071, "wrapT": 33071}]); }
    if !skins.is_empty() { root["skins"] = json!(skins); } if !anims.is_empty() { root["animations"] = json!(anims); }
    let mut js = serde_json::to_vec(&root)?; while js.len() % 4 != 0 { js.push(b' '); } while bin.data.len() % 4 != 0 { bin.data.push(0); }
    let total = 12 + 8 + js.len() + 8 + bin.data.len(); let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF"); out.extend_from_slice(&2u32.to_le_bytes()); out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes()); out.extend_from_slice(b"JSON"); out.extend_from_slice(&js);
    out.extend_from_slice(&(bin.data.len() as u32).to_le_bytes()); out.extend_from_slice(b"BIN\0"); out.extend_from_slice(&bin.data);
    Ok(("rig2d.glb".into(), out, sfx_note + &crate::pl(format!("{} bones, {} meshes, {} clip(s){}{}{}", doc.bones.len(), meshes.len(), anims.len(), if cam_nodes.is_empty() { String::new() } else { format!(" · {} orthographic camera(s){}", cam_nodes.len(), if uses_pointer { " (zoom animated via KHR_animation_pointer)" } else { "" }) }, if vis_baked == 0 { String::new() } else { format!(" · {vis_baked} node(s) with switch / visibility changes baked as scale 0 (skinned layers: far-away morph target); KHR_node_visibility is not used because engines ignore it") }, if warnings.is_empty() { String::new() } else { format!(" · {}", warnings.join("; ")) })) + &fx_note))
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
    if glb { return None; }   // screen effects travel inside the .glb as a live Godot shader (see glb())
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
pub fn render_frames(c: &mut Compositor, doc: &Doc, a: &Anim, scale: f32, frames: usize, sink: impl FnMut(usize, Vec<u8>) -> Result<()>) -> Result<(u32, u32)> { render_frames_at(c, doc, a, scale, frames, a.fps, None, sink) }
/// Progress of a running export (frames rendered of total), and a cancel switch checked between frames.
#[derive(Default)]
pub struct Progress { pub done: std::sync::atomic::AtomicUsize, pub total: std::sync::atomic::AtomicUsize, pub cancel: std::sync::atomic::AtomicBool, pub encoding: std::sync::atomic::AtomicBool }
/// Render `frames` frames sampled at `fps` (may differ from the clip's own rate).
pub fn render_frames_at(c: &mut Compositor, doc: &Doc, a: &Anim, scale: f32, frames: usize, fps: f32, prog: Option<&Progress>, sink: impl FnMut(usize, Vec<u8>) -> Result<()>) -> Result<(u32, u32)> {
    let Some(b) = anim_bounds(doc, a) else { bail!("nothing to render") }; render_frames_in(c, doc, a, scale, frames, fps, prog, b, sink)
}
/// Like `render_frames_at`, inside a fixed rectangle in rig coordinates (x0, y0, x1, y1): several clips rendered into one frame size line up.
#[allow(clippy::too_many_arguments)]
pub fn render_frames_in(c: &mut Compositor, doc: &Doc, a: &Anim, scale: f32, frames: usize, fps: f32, prog: Option<&Progress>, bounds: (f32, f32, f32, f32), mut sink: impl FnMut(usize, Vec<u8>) -> Result<()>) -> Result<(u32, u32)> {
    use std::sync::atomic::Ordering::Relaxed;
    let (x0, y0, x1, y1) = bounds;
    let (fw, fh) = (((x1 - x0) * scale).round().max(1.0) as u32, ((y1 - y0) * scale).round().max(1.0) as u32); let cam = export_camera(doc);
    c.resize(fw, fh); if let Some(p) = prog { p.total.store(frames, Relaxed); p.done.store(0, Relaxed); }
    for f in 0..frames {
        if prog.is_some_and(|p| p.cancel.load(Relaxed)) { c.size = (0, 0); bail!("cancelled"); }
        // through the camera at this frame's time (pan / zoom / rotate / shake / follow), or the fixed auto-bounds window
        let t = f as f32 / fps.max(0.1); let cv = cam.and_then(|c| doc.camera_view(c, Some(a), t)); let ow = fw as f32;
        let (list, _) = doc.draw_list(Some(a), t, true, &|p| match &cv { Some(v) => v.to_px(p, ow), None => [(p[0] - x0) * scale, (y1 - p[1]) * scale] });
        c.compose(&list, [0.0; 3], true); let mut px = c.read_display();
        px.par_chunks_mut(4).for_each(|p| { let al = p[3] as f32 / 255.0; if al > 0.0 { for k in 0..3 { p[k] = ((p[k] as f32 / al).min(255.0)) as u8; } } });   // premultiplied -> straight
        sink(f, px)?; if let Some(p) = prog { p.done.store(f + 1, Relaxed); }
    }
    c.size = (0, 0); Ok((fw, fh))
}
/// Export-window settings for animated output: frame rate (None = the clip's), GIF and video options.
#[derive(Clone, Copy, Default)]
pub struct AnimOpts { pub fps: Option<f32>, pub gif: crate::texgen::animenc::GifOpts, pub vid: crate::texgen::animenc::VideoOpts }
/// Highest GIF frame rate: GIF delays are whole hundredths and viewers slow anything under 2 down to 10.
pub const GIF_MAX_FPS: f32 = 50.0;
/// Frame rate and frame count an animated export will use.
pub fn anim_rate(a: &Anim, fmt: crate::texgen::animenc::Format, o: &AnimOpts) -> (f32, usize) {
    let mut fps = o.fps.unwrap_or(a.fps).clamp(1.0, a.fps.max(1.0)); if fmt == crate::texgen::animenc::Format::Gif { fps = fps.min(GIF_MAX_FPS); }
    let nf = ((a.length * fps).round() as usize + 1).max(1); (fps, if a.looping && nf > 1 { nf - 1 } else { nf })
}
/// Animated GIF / APNG of the clip (transparent background, frame delays from the clip fps).
pub fn anim_image(c: &mut Compositor, doc: &Doc, anim: Option<&Anim>, scale: f32, fmt: crate::texgen::animenc::Format) -> Result<(String, Vec<u8>, String)> { anim_image_with(c, doc, anim, scale, fmt, &AnimOpts::default(), None) }
pub fn anim_image_with(c: &mut Compositor, doc: &Doc, anim: Option<&Anim>, scale: f32, fmt: crate::texgen::animenc::Format, o: &AnimOpts, prog: Option<&Progress>) -> Result<(String, Vec<u8>, String)> {
    let Some(a) = anim else { bail!("create an animation first") }; let (fps, nf) = anim_rate(a, fmt, o);
    let mut frames = Vec::with_capacity(nf); let (fw, fh) = render_frames_at(c, doc, a, scale, nf, fps, prog, |_, px| { frames.push(px); Ok(()) })?;
    if fmt == crate::texgen::animenc::Format::Gif && (fw > 65535 || fh > 65535) { bail!("frame too large for GIF"); }
    if let Some(p) = prog { p.encoding.store(true, std::sync::atomic::Ordering::Relaxed); }
    let t0 = std::time::Instant::now(); let clip = crate::texgen::animenc::Clip::fixed_fps(fw, fh, frames, fps); let bytes = crate::texgen::animenc::encode_with(fmt, &clip, &o.gif, &o.vid)?;
    let base = slug(&a.name); let kb = bytes.len() / 1024; let size = if kb >= 1024 { format!("{:.1} MB", kb as f32 / 1024.0) } else { format!("{kb} KB") };
    let mut note = format!("{nf} frames of {fw}x{fh}px at {fps:.0} fps, {size}, encoded in {:.1} s", t0.elapsed().as_secs_f64());
    if let Some(n) = filter_note(doc, false) { note.push_str(" · "); note.push_str(&n); }
    Ok((format!("{base}.{}", if fmt == crate::texgen::animenc::Format::Apng { "apng" } else { fmt.ext() }), bytes, note))
}

pub fn sheet(g: &Gpu, c: &mut Compositor, doc: &Doc, anim: Option<&Anim>, scale: f32, frames_only: bool) -> Result<(String, Vec<u8>, String)> { sheet_p(g, c, doc, anim, scale, frames_only, None) }
pub fn sheet_p(g: &Gpu, c: &mut Compositor, doc: &Doc, anim: Option<&Anim>, scale: f32, frames_only: bool, prog: Option<&Progress>) -> Result<(String, Vec<u8>, String)> {
    let (base, files, note) = sheet_files_p(g, c, doc, anim, scale, frames_only, prog)?;
    Ok((format!("{base}_{}.zip", if frames_only { "frames" } else { "sheet" }), zip(&files), note))
}
/// Sprite sheet (png + json + Godot SpriteFrames .tres) or PNG frame sequence as separate files: (base name, files, note).
pub fn sheet_files(g: &Gpu, c: &mut Compositor, doc: &Doc, anim: Option<&Anim>, scale: f32, frames_only: bool) -> Result<(String, Vec<(String, Vec<u8>)>, String)> { sheet_files_p(g, c, doc, anim, scale, frames_only, None) }
pub fn sheet_files_p(g: &Gpu, c: &mut Compositor, doc: &Doc, anim: Option<&Anim>, scale: f32, frames_only: bool, prog: Option<&Progress>) -> Result<(String, Vec<(String, Vec<u8>)>, String)> {
    let Some(a) = anim else { bail!("create an animation first") }; let nf = a.frames(); let _ = g;
    let Some((x0, y0, x1, y1)) = anim_bounds(doc, a) else { bail!("nothing to render") };
    let (fw, fh) = (((x1 - x0) * scale).round().max(1.0) as u32, ((y1 - y0) * scale).round().max(1.0) as u32);
    let cols = (nf as f32).sqrt().ceil() as usize; let rows = (nf + cols - 1) / cols;
    if !frames_only && (cols as u32 * fw > 16384 || rows as u32 * fh > 16384) { bail!("sheet would be {}x{}px - lower the scale or fps", cols as u32 * fw, rows as u32 * fh); }
    let mut sheet_px = vec![0u8; if frames_only { 0 } else { cols * fw as usize * rows * fh as usize * 4 }]; let mut files: Vec<(String, Vec<u8>)> = vec![]; let base = slug(&a.name);
    let mut pending: Vec<(usize, Vec<u8>)> = vec![];
    let flush = |pending: &mut Vec<(usize, Vec<u8>)>, files: &mut Vec<(String, Vec<u8>)>| { let done: Vec<(String, Vec<u8>)> = std::mem::take(pending).into_par_iter().map(|(f, px)| (format!("{base}_{f:04}.png"), png(fw, fh, &px).unwrap_or_default())).collect(); files.extend(done); };
    render_frames_at(c, doc, a, scale, nf, a.fps, prog, |f, px| {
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
    let tres = sprite_frames_tres(&base, nf, cols, fw, fh, a.fps, a.looping);
    files.push((format!("{base}.png"), png(sw, sh, &sheet_px)?)); files.push((format!("{base}.json"), meta.into_bytes()));
    if let Some(p) = crate::unity::pipeline() {   // extract this anywhere under Assets: the editor scripts slice the sheet and build a prefab with an Animator
        let doc = json!({"kind": "sheet", "name": base, "pipeline": p.key(), "sheet": {"image": format!("{base}.png"), "frames": nf, "cols": cols, "rows": rows, "w": fw, "h": fh, "fps": a.fps, "loop": a.looping}});
        files.push((format!("{base}.kiln.json"), serde_json::to_vec_pretty(&doc)?)); files.extend(crate::unity::package_files("Kiln/"));
    } else { files.push((format!("{base}.tres"), tres.into_bytes())); }
    Ok((base, files, format!("{nf} frames of {fw}x{fh}px, sheet {sw}x{sh}{fnote}")))
}

/// A Godot SpriteFrames resource over a sheet next to it.
pub fn sprite_frames_tres(base: &str, nf: usize, cols: usize, fw: u32, fh: u32, fps: f32, looping: bool) -> String {
    let sub: String = (0..nf).map(|f| format!("[sub_resource type=\"AtlasTexture\" id=\"f{f}\"]\natlas = ExtResource(\"1\")\nregion = Rect2({}, {}, {fw}, {fh})\n\n", (f % cols) as u32 * fw, (f / cols) as u32 * fh)).collect();
    let list: Vec<String> = (0..nf).map(|f| format!("{{\n\"duration\": 1.0,\n\"texture\": SubResource(\"f{f}\")\n}}")).collect();
    format!("[gd_resource type=\"SpriteFrames\" load_steps={} format=3]\n\n[ext_resource type=\"Texture2D\" path=\"{base}.png\" id=\"1\"]\n\n{sub}[resource]\nanimations = [{{\n\"frames\": [{}],\n\"loop\": {},\n\"name\": &\"{base}\",\n\"speed\": {}\n}}]\n", nf + 2, list.join(", "), looping, { let v = format!("{:.4}", fps); let v = v.trim_end_matches('0'); if v.ends_with('.') { format!("{v}0") } else { v.to_string() } })
}
/// The helper script that turns the `Kiln_FX` quad of an exported .glb into live screen effects (written next to the .glb, set as its Root Script once).
pub const KILN_FX_SCRIPT: &str = r#"@tool
extends Node3D
# Kiln FX - the screen effects of a Kiln .glb, exactly as Kiln draws them. The <name>.tscn saved next to the .glb already has this script on its root: drag that scene into yours.
# How it works: a copy of the model is rendered on its own (with real transparency) into a SubViewport, every effect runs as one pass on that picture (each reads the pass before it,
# like Kiln's compositor), and the result is shown on a plane the size of the Kiln canvas where the model was. So the look does not depend on the camera angle, the sky or the lights.
# The original model stays in the scene (hidden) and drives the copy: every frame its final pose (bone poses, node transforms, visibility, blend shapes) is copied over,
# so anything that moves the original shows - AnimationPlayer blends and queues, AnimationTree, tweens, your own scripts. Material overrides (fades, tints) are copied too.
# Animate and edit the original as usual; never touch the copy under Kiln_FX_Render.

const MAX_WIDTH := 1920
var _model: Node3D = null
var _quad: Node3D = null
var _pairs: Array = []   # [original Node3D, copy Node3D]
var _skels: Array = []   # [original Skeleton3D, copy Skeleton3D]
var _meshes: Array = []   # [original MeshInstance3D, copy MeshInstance3D]

## Sounds placed on Kiln timelines play on this audio bus.
@export var sfx_bus: StringName = &"Master"
## Positional sounds (AudioStreamPlayer3D at this node) instead of flat ones.
@export var sfx_3d := false
## Also play the sounds while previewing animations in the editor.
@export var sfx_in_editor := false
var _sfx := {}   # clip name -> [[time, stream, volume, pitch semitones, random pitch]]
var _sfx_ap: AnimationPlayer = null
var _sfx_players: Array = []
var _sfx_next := 0
var _sfx_anim := ""
var _sfx_pos := -1.0

func _ready() -> void:
	process_priority = 1000   # after the animation players / trees of this frame
	_build()
	_build_sfx()

func _is_fx(n: Node) -> bool:
	if n is MeshInstance3D and n.has_meta("extras"):
		var ex = n.get_meta("extras")
		return typeof(ex) == TYPE_DICTIONARY and ex.has("kiln_fx")
	return false

func _find_fx(n: Node) -> Node:
	for c in n.get_children():
		if _is_fx(c):
			return c
		var r := _find_fx(c)
		if r != null:
			return r
	return null

# pair every node of the original with its twin in the copy (same names, same tree); the copy's own animation players / trees are switched off
func _pair(o: Node, c: Node) -> void:
	for oc in o.get_children():
		var cc := c.get_node_or_null(NodePath(oc.name))
		if cc == null:
			continue
		if cc is AnimationMixer:
			cc.active = false
		elif oc is Skeleton3D and cc is Skeleton3D:
			_skels.append([oc, cc])
			_pairs.append([oc, cc])
		elif oc is Node3D and cc is Node3D:
			_pairs.append([oc, cc])
			if oc is MeshInstance3D and cc is MeshInstance3D:
				_meshes.append([oc, cc])
		_pair(oc, cc)

func _build() -> void:
	var old := get_node_or_null("Kiln_FX_Render")
	if old != null:
		old.free()
	var fx := _find_fx(self)
	if fx == null:
		return
	var info: Dictionary = fx.get_meta("extras")["kiln_fx"]
	var cw := float(info["canvas_units"][0])
	var chh := float(info["canvas_units"][1])
	var sx := mini(int(info["canvas_px"][0]), MAX_WIDTH)
	var size := Vector2i(sx, maxi(int(round(float(sx) * chh / cw)), 8))
	var model: Node = fx
	while model.get_parent() != self:
		model = model.get_parent()
	var masks: Texture2D = null
	if fx.mesh != null:
		var mm = fx.mesh.surface_get_material(0)
		if mm is BaseMaterial3D and mm.albedo_texture != null:
			masks = mm.albedo_texture
	var holder := Node.new()
	holder.name = "Kiln_FX_Render"
	add_child(holder)
	# 1) the model, rendered alone with transparency: one picture per slice (the layers between two effect layers; an effect layer only changes what is below it)
	var n_slices := mini(int(info.get("slices", 1)), 20)
	var vp0 := _slice_view(holder, size, chh, 0, null)
	vp0.own_world_3d = true
	var copy := model.duplicate()
	if copy is Node3D:
		copy.transform = Transform3D.IDENTITY
	vp0.add_child(copy)
	if n_slices > 1:
		_set_slices(copy)
	var slices: Array[Texture2D] = [vp0.get_texture()]
	for k in range(1, n_slices):
		slices.append(_slice_view(holder, size, chh, k, vp0.find_world_3d()).get_texture())
	_pairs.clear()
	_skels.clear()
	_meshes.clear()
	_pair(model, copy)
	_model = model if model is Node3D else null
	_hide_original(model)
	# 2) the effects, one pass each
	var cur: Texture2D = slices[0]
	var base: Texture2D = cur
	for p in info["passes"]:
		var t := str(p["t"])
		if t == "over" and int(p["slice"]) >= n_slices:
			continue
		var vp := SubViewport.new()
		vp.size = size
		vp.transparent_bg = true
		vp.use_hdr_2d = true   # keeps values above 1 between passes, like Kiln's float targets
		vp.disable_3d = true
		vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		holder.add_child(vp)
		var cr := ColorRect.new()
		cr.size = Vector2(size)
		var sh := Shader.new()
		sh.code = OVER_SHADER if t == "over" else str(p["shader"])
		var mat := ShaderMaterial.new()
		mat.shader = sh
		if t == "over":
			mat.set_shader_parameter("fx_top", slices[int(p["slice"])])
		mat.set_shader_parameter("fx_screen", cur)
		mat.set_shader_parameter("fx_base", base)
		if masks != null:
			mat.set_shader_parameter("fx_masks", masks)
		cr.material = mat
		vp.add_child(cr)
		cur = vp.get_texture()
		if t != "fx":
			base = cur
	# 3) the result on a plane the size of the canvas, where the model is
	var quad := MeshInstance3D.new()
	quad.name = "Kiln_FX_Plane"
	var qm := QuadMesh.new()
	qm.size = Vector2(cw, chh)
	quad.mesh = qm
	# the passes work on display (sRGB) values like Kiln; Forward+ / Mobile render 3D in linear light, so the plane decodes them there
	var m := ShaderMaterial.new()
	var psh := Shader.new()
	psh.code = PLANE_SHADER.replace("DECODE", "true" if RenderingServer.get_current_rendering_method() != "gl_compatibility" else "false")
	m.shader = psh
	m.set_shader_parameter("tex", cur)
	quad.material_override = m
	quad.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	if model is Node3D:
		quad.transform = model.transform
	add_child(quad)
	_quad = quad

const PLANE_SHADER := "shader_type spatial;\nrender_mode unshaded, cull_disabled, blend_premul_alpha, depth_draw_never, shadows_disabled;\nuniform sampler2D tex : filter_linear, repeat_disable;\nvec3 lin(vec3 c) { return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c)); }\nvoid fragment() {\n\tvec4 c = texture(tex, UV);\n\tvec3 rgb = clamp(c.rgb / max(c.a, 0.0001), vec3(0.0), vec3(1.0));\n\tif (DECODE) { rgb = lin(max(rgb, vec3(0.0))); }\n\tALBEDO = rgb * c.a;\n\tALPHA = c.a;\n}\n"
const OVER_SHADER := "shader_type canvas_item;\nrender_mode blend_premul_alpha;\nuniform sampler2D fx_screen : repeat_disable, filter_linear;\nuniform sampler2D fx_top : repeat_disable, filter_linear;\nvoid fragment() {\n\tvec4 b = textureLod(fx_screen, UV, 0.0);\n\tvec4 t = textureLod(fx_top, UV, 0.0);\n\tCOLOR = t + b * (1.0 - t.a);\n}\n"

# one picture of the model copy: only the meshes of slice k (render layer k + 1)
func _slice_view(holder: Node, size: Vector2i, chh: float, k: int, world: World3D) -> SubViewport:
	var vp := SubViewport.new()
	vp.size = size
	vp.transparent_bg = true
	vp.msaa_3d = Viewport.MSAA_4X
	vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	if world != null:
		vp.world_3d = world
	holder.add_child(vp)
	var cam := Camera3D.new()
	cam.projection = Camera3D.PROJECTION_ORTHOGONAL
	cam.keep_aspect = Camera3D.KEEP_HEIGHT
	cam.size = chh
	cam.position = Vector3(0, 0, 10)
	cam.cull_mask = 1 << k
	vp.add_child(cam)
	cam.current = true
	return vp

func _set_slices(n: Node) -> void:
	if n is VisualInstance3D:
		var k := 0
		if n.has_meta("extras"):
			var ex = n.get_meta("extras")
			if typeof(ex) == TYPE_DICTIONARY and ex.has("kiln_slice"):
				k = mini(int(ex["kiln_slice"]), 19)
		n.layers = 1 << k
	for c in n.get_children():
		_set_slices(c)

# the original model keeps running (it is what the game moves and animates) but is not drawn: the plane shows it
func _hide_original(n: Node) -> void:
	if n is MeshInstance3D:
		RenderingServer.instance_set_visible(n.get_instance(), false)
	for c in n.get_children():
		_hide_original(c)

# ---- sounds: the Kiln_SFX node's table {folder, clips: {clip: [{t, file, vol, pitch, rand}]}}; files sit in <folder>/ next to this script.
# Played when the original model's AnimationPlayer passes their time (loops, clip changes and blends included).
func _find_meta(n: Node, key: String) -> Node:
	if n.has_meta("extras"):
		var ex = n.get_meta("extras")
		if typeof(ex) == TYPE_DICTIONARY and ex.has(key):
			return n
	for c in n.get_children():
		if c.name == "Kiln_FX_Render":
			continue
		var r := _find_meta(c, key)
		if r != null:
			return r
	return null

func _find_ap(n: Node) -> AnimationPlayer:
	if n is AnimationPlayer:
		return n
	for c in n.get_children():
		if c.name == "Kiln_FX_Render":
			continue
		var r := _find_ap(c)
		if r != null:
			return r
	return null

func _build_sfx() -> void:
	for p in _sfx_players:
		if is_instance_valid(p):
			p.queue_free()
	_sfx_players.clear()
	_sfx.clear()
	var m := _find_meta(self, "kiln_sfx")
	if m == null:
		return
	var info: Dictionary = m.get_meta("extras")["kiln_sfx"]
	var base: String = get_script().resource_path.get_base_dir() + "/" + str(info["folder"]) + "/"
	var streams := {}
	for clip in info["clips"]:
		var list := []
		for e in info["clips"][clip]:
			var f := str(e["file"])
			if not streams.has(f):
				streams[f] = load(base + f) if ResourceLoader.exists(base + f) else null
				if streams[f] == null:
					push_warning("Kiln: sound file missing: " + base + f)
			if streams[f] != null:
				list.append([float(e["t"]), streams[f], float(e["vol"]), float(e["pitch"]), float(e["rand"])])
		_sfx[str(clip).trim_suffix("-loop").trim_suffix("_loop")] = list   # Godot's importer drops the suffix from the animation's name
	_sfx_ap = _find_ap(self)
	for i in 8:
		var p: Node = AudioStreamPlayer3D.new() if sfx_3d else AudioStreamPlayer.new()
		p.bus = sfx_bus
		add_child(p)
		_sfx_players.append(p)

func _sfx_tick() -> void:
	if _sfx.is_empty() or _sfx_ap == null or not is_instance_valid(_sfx_ap):
		return
	if Engine.is_editor_hint() and not sfx_in_editor:
		return
	if not _sfx_ap.is_playing():
		_sfx_anim = ""
		return
	var a := String(_sfx_ap.current_animation)
	var pos := _sfx_ap.current_animation_position
	if a != _sfx_anim:   # a clip that just started also fires its sounds at time 0
		_sfx_anim = a
		_sfx_pos = pos - 0.0001 if pos < 0.1 else pos
	var list = _sfx.get(a, _sfx.get(a.trim_suffix("-once").trim_suffix("-loop").trim_suffix("_loop"), null))   # "-once": clips kiln_rig_import.gd did not rename
	if list != null and pos != _sfx_pos:
		for e in list:
			var t: float = e[0]
			var hit := (t > _sfx_pos and t <= pos) if pos >= _sfx_pos else (t > _sfx_pos or t <= pos)   # wrapped around the loop
			if hit:
				_sfx_play(e)
	_sfx_pos = pos

func _sfx_play(e: Array) -> void:
	var p = _sfx_players[_sfx_next % _sfx_players.size()]
	_sfx_next += 1
	p.stream = e[1]
	p.volume_db = linear_to_db(maxf(e[2], 0.0001))
	p.pitch_scale = pow(2.0, (e[3] + randf_range(-e[4], e[4])) / 12.0)
	p.play()

func _process(_d: float) -> void:
	_sfx_tick()
	for p in _pairs:
		var o: Node3D = p[0]
		var c: Node3D = p[1]
		if not is_instance_valid(o) or not is_instance_valid(c):
			continue
		c.transform = o.transform
		c.visible = o.visible
	for s in _skels:
		var o: Skeleton3D = s[0]
		var c: Skeleton3D = s[1]
		if not is_instance_valid(o) or not is_instance_valid(c):
			continue
		for i in mini(o.get_bone_count(), c.get_bone_count()):
			c.set_bone_pose_position(i, o.get_bone_pose_position(i))
			c.set_bone_pose_rotation(i, o.get_bone_pose_rotation(i))
			c.set_bone_pose_scale(i, o.get_bone_pose_scale(i))
	for m in _meshes:
		var o: MeshInstance3D = m[0]
		var c: MeshInstance3D = m[1]
		if not is_instance_valid(o) or not is_instance_valid(c):
			continue
		# blend shapes: mesh-deform keys, and the far-away "hide" shape that switches skinned layers off
		for i in mini(o.get_blend_shape_count(), c.get_blend_shape_count()):
			var w := o.get_blend_shape_value(i)
			if c.get_blend_shape_value(i) != w:
				c.set_blend_shape_value(i, w)
		if c.material_override != o.material_override:
			c.material_override = o.material_override
		for i in mini(o.get_surface_override_material_count(), c.get_surface_override_material_count()):
			var om := o.get_surface_override_material(i)
			if c.get_surface_override_material(i) != om:
				c.set_surface_override_material(i, om)
	if _quad != null and _model != null and is_instance_valid(_model):
		_quad.transform = _model.transform   # the plane follows the model when the game moves it
"#;
/// Does this .glb carry live screen effects (so the helper script is needed)?
pub fn glb_has_fx(bytes: &[u8]) -> bool { bytes.windows(7).any(|w| w == b"kiln_fx") }
/// The .glb needs the kiln_fx.gd runtime script: it carries screen effects or sounds.
/// Post-import script for Rig 2D .glb files. Godot's glTF importer turns every blended material into "Alpha + depth pre-pass", which drops layers whose
/// vertices move through blend shapes (mesh deform keys) and does not suit flat 2D layers: this switches them to plain Alpha and keeps Kiln's layer order with render priority.
pub const RIG_IMPORT_SCRIPT: &str = r#"# Kiln Rig 2D: makes the layers of a Kiln .glb use plain Alpha transparency (Godot imports them as depth pre-pass, which hides deformed layers),
# keeps Kiln's layer order, applies the layer blend modes, and repairs the clips (track paths, camera zoom, non-looping "-once" clips).
# Hooked up in <name>.glb.import (Import dock > Import Script); re-import the .glb after changing it.
@tool
extends EditorScenePostImport
func _post_import(scene):
	var meshes: Array = []
	_collect(scene, meshes)
	meshes.sort_custom(func(a, b): return a.mesh.get_aabb().get_center().z < b.mesh.get_aabb().get_center().z)
	for i in meshes.size():
		var mesh: Mesh = meshes[i].mesh
		for s in mesh.get_surface_count():
			var m = mesh.surface_get_material(s)
			if not (m is BaseMaterial3D): continue
			if m.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA_DEPTH_PRE_PASS:
				m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
				if meshes.size() <= 256: m.render_priority = i - 128
			_blend(m)
	_fix_tracks(scene)
	return scene
# Kiln layer blend modes travel in the material name ("<layer>__kiln_mul")
func _blend(m: BaseMaterial3D) -> void:
	var n: String = m.resource_name
	for pair in [["__kiln_mul", BaseMaterial3D.BLEND_MODE_MUL], ["__kiln_add", BaseMaterial3D.BLEND_MODE_ADD], ["__kiln_sub", BaseMaterial3D.BLEND_MODE_SUB]]:
		if n.ends_with(pair[0]):
			m.blend_mode = pair[1]
			m.resource_name = n.trim_suffix(pair[0])
# Godot names opacity (albedo_color) tracks from KHR_animation_pointer by the node's name only, which breaks for layers
# under the skeleton ("couldn't resolve track"): point them at the real node. The camera zoom (glTF ymag) arrives as Camera3D.size
# unscaled: size is the full height, so x2. Clips Kiln exports as "<name>-once" do not loop (Godot would loop them by their name).
func _fix_tracks(scene: Node) -> void:
	for ap in scene.find_children("*", "AnimationPlayer", true, false):
		var base: Node = ap.get_node_or_null(ap.root_node)
		if base == null: continue
		for lib_name in ap.get_animation_library_list():
			var lib = ap.get_animation_library(lib_name)
			var once: Array = []
			for an in lib.get_animation_list():
				var a: Animation = lib.get_animation(an)
				if str(an).ends_with("-once"): once.append(an)
				for t in a.get_track_count():
					var np: NodePath = a.track_get_path(t)
					var node_part := NodePath(str(np).get_slice(":", 0))
					if not base.has_node(node_part):
						var found = base.find_child(str(node_part).get_file(), true, false)
						if found == null: continue
						a.track_set_path(t, NodePath(str(base.get_path_to(found)) + str(np).substr(str(node_part).length())))
						np = a.track_get_path(t)
					if a.track_get_type(t) == Animation.TYPE_SCALE_3D: _hold_switches(a, t)
					var nd = base.get_node_or_null(NodePath(str(np).get_slice(":", 0)))
					if nd is Camera3D and str(np).ends_with(":size") and a.track_get_type(t) == Animation.TYPE_VALUE:
						for k in a.track_get_key_count(t): a.track_set_key_value(t, k, float(a.track_get_key_value(t, k)) * 2.0)
			for an in once:
				var a: Animation = lib.get_animation(an)
				a.loop_mode = Animation.LOOP_NONE
				var plain := str(an).trim_suffix("-once")
				if not lib.has_animation(plain): lib.rename_animation(an, plain)
# Kiln's visibility switches are scale-0 keys; Godot resamples clips at its import fps, which turns a switch into a shrink over one sample:
# hold the old scale until just before the switch
func _hold_switches(a: Animation, t: int) -> void:
	var adds: Array = []
	for k in range(1, a.track_get_key_count(t)):
		var p: Vector3 = a.track_get_key_value(t, k - 1)
		var q: Vector3 = a.track_get_key_value(t, k)
		if (Vector2(p.x, p.y).length() < 1e-6) != (Vector2(q.x, q.y).length() < 1e-6):
			var tk: float = a.track_get_key_time(t, k)
			adds.append([maxf(tk - 0.0005, (a.track_get_key_time(t, k - 1) + tk) * 0.5), p])
	for e in adds: a.scale_track_insert_key(t, e[0], e[1])
func _collect(n: Node, out: Array) -> void:
	if n is MeshInstance3D and n.mesh: out.append(n)
	for c in n.get_children(): _collect(c, out)
"#;
/// `<name>.glb.import` hooking up `script` (a res:// path): new when there is none, otherwise only an empty import script entry is filled in.
/// None = leave the existing file alone (it already runs another script).
pub fn rig_import_file(existing: Option<&str>, script: &str) -> Option<String> {
    let line = format!("import_script/path=\"{script}\"");
    match existing {
        None => Some(format!("[remap]\n\nimporter=\"scene\"\n\n[params]\n\n{line}\n")),
        Some(t) => { if t.contains(&line) { return None; }
            if let Some(l) = t.lines().find(|l| l.starts_with("import_script/path=")) { return (l.trim() == "import_script/path=\"\"").then(|| t.replacen(l, &line, 1)); }
            Some(if t.contains("[params]") { t.replacen("[params]\n", &format!("[params]\n\n{line}\n"), 1) } else { format!("{t}\n[params]\n\n{line}\n") }) }
    }
}
pub fn glb_needs_script(bytes: &[u8]) -> bool { glb_has_fx(bytes) || bytes.windows(8).any(|w| w == b"kiln_sfx") }
/// (exported clip name, sound events) of every Rig 2D clip; names match the glTF animations (the "-loop" suffix is dropped by Godot).
fn sfx_clips(doc: &Doc) -> Vec<(String, &[crate::sfx::SfxEvent])> { clip_names(doc).into_iter().zip(&doc.anims).map(|(n, a)| (n, a.sfx.as_slice())).collect() }
/// The audio files of the Rig 2D sound events (paths relative to the export folder, e.g. "rig2d_sfx/step_3.wav").
pub fn sfx_files(doc: &Doc) -> Vec<(String, Vec<u8>)> { crate::sfx::godot_table(&sfx_clips(doc), "rig2d_sfx").map(|t| t.1).unwrap_or_default() }

/// Unity data file of a Rig 2D model: Kiln's editor scripts build `<stem>.prefab` from it, with the clips' sounds and looping.
pub fn unity_model_doc(doc: &Doc, glb_name: &str, p: crate::unity::Pipeline) -> Vec<u8> {
    let table = crate::sfx::godot_table(&sfx_clips(doc), "rig2d_sfx"); let clips: Vec<(String, bool)> = clip_names(doc).into_iter().zip(&doc.anims).map(|(n, a)| (n, a.looping)).collect();
    serde_json::to_vec_pretty(&json!({"kind": "model", "name": glb_name.trim_end_matches(".glb"), "pipeline": p.key(), "glb": glb_name, "sfxFolder": "rig2d_sfx", "clips": crate::unity::clip_events(table.as_ref().map(|t| &t.0), &clips)})).unwrap_or_default()
}
/// `<name>.tscn`: the model with the helper script already attached, ready to drag into a scene. `res_dir` = the folder as a `res://` path.
pub fn godot_scene(name: &str, res_dir: &str, with_fx: bool) -> String {
    let stem = name.trim_end_matches(".glb"); let dir = res_dir.trim_end_matches('/'); let dir = if dir == "res:" { "res:/" } else { dir };   // the project root is "res://": "res:/" + "/name"
    let mut s = format!("[gd_scene load_steps={} format=3]\n\n[ext_resource type=\"PackedScene\" path=\"{dir}/{name}\" id=\"1_model\"]\n", if with_fx { 3 } else { 2 });
    if with_fx { s.push_str(&format!("[ext_resource type=\"Script\" path=\"{dir}/kiln_fx.gd\" id=\"2_fx\"]\n")); }
    s.push_str(&format!("\n[node name=\"{stem}\" type=\"Node3D\"]\n")); if with_fx { s.push_str("script = ExtResource(\"2_fx\")\n"); }
    s.push_str("\n[node name=\"Model\" parent=\".\" instance=ExtResource(\"1_model\")]\n"); s
}
/// The folder as a Godot `res://` path: relative to the nearest folder above it that holds a project.godot (else just its own name).
pub fn res_path(dir: &std::path::Path) -> String {
    match dir.ancestors().find(|a| a.join("project.godot").exists()) {
        Some(root) => { let rel = dir.strip_prefix(root).unwrap_or(std::path::Path::new("")).to_string_lossy().replace('\\', "/"); if rel.is_empty() { "res://".into() } else { format!("res://{rel}") } }
        None => format!("res://{}", dir.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string())) }
}

#[cfg(test)]
pub(crate) mod deform_godot {
    /// A small Rig 2D document exercising what the Godot export must carry over (checked by tests/godot_export/check.gd, folder rig2d/):
    /// layers "mul" (Multiply), "tinted" (tint 1, 0.5, 0.25, fading to 50%), "flick" (flicker effect), "clipped" (clipped to "base", whose right half is empty),
    /// "masked" (painted mask hiding its left half), "fade" (50% opacity), "solid", "swap" (hidden from frame 3 by a stepped visibility key),
    /// a camera zooming out 2x over each clip, and clips "Walk Cycle" (no loop), "a b" / "a_b" (loop), "jump" (no loop). 64x64 px layers, 10 fps, 1 s.
    pub fn rig_fixture(g: &crate::gpu::Gpu) -> crate::doc::Doc {
        use crate::{doc::*, gpu::*, model::Blend, rig::*, rig::scene::Cam};
        let mut doc = Doc { width: 400, height: 400, nodes: vec![], roots: vec![], notes: vec![], bones: vec![], anims: vec![], next_id: 100, ext: Default::default(), fx: Default::default() };
        let (w, h) = (64u32, 64u32);
        let add = |doc: &mut Doc, name: &str, px: Vec<u8>, f: &dyn Fn(&mut LayerData)| { let id = doc.nodes.len();
            let mut ld = LayerData { w, h, pivot: [0.5, 0.5], src: [0.0, 0.0, w as f32, h as f32], blend: Blend::Normal, tint: [1.0; 3], color: GpuTex::rgba8(g, w, h, &px), geo: LayerGeo::new(g, 2, 2), masks: vec![], clip: None,
                mesh: Mesh { cols: 2, rows: 2, ..Default::default() }, bind: None, fx: vec![], pick: PickMask::from_rgba(w, h, &px) };
            f(&mut ld); ld.rebuild_geo(g);
            doc.nodes.push(Node { name: name.into(), parent: None, hidden: false, xf: Xf { x: (id as f32 - 4.0) * 40.0, ..Default::default() }, kind: Kind::Layer(ld) }); doc.roots.push(id); id };
        let full = [180u8, 120, 60, 255].repeat((w * h) as usize);
        let half: Vec<u8> = (0..w * h).flat_map(|i| if i % w < w / 2 { [180u8, 120, 60, 255] } else { [0, 0, 0, 0] }).collect();
        add(&mut doc, "mul", full.clone(), &|l| l.blend = Blend::Multiply);
        let tinted = add(&mut doc, "tinted", [255u8; 4].repeat((w * h) as usize), &|l| l.tint = [1.0, 0.5, 0.25]);
        add(&mut doc, "flick", full.clone(), &|l| { let mut f = Fx::new(1, "flicker"); f.fade = 0.0; f.p.insert("amp".into(), 0.9); l.fx.push(f); });
        let base = add(&mut doc, "base", half, &|_| {});
        add(&mut doc, "clipped", full.clone(), &|l| l.clip = Some(base));
        add(&mut doc, "masked", full.clone(), &|l| l.masks.push(std::sync::Arc::new(GpuMask { tex: GpuTex::r8(g, w / 2, h, &vec![0u8; (w / 2 * h) as usize]), x: 0, y: 0, init: 1.0 })));
        let fade = add(&mut doc, "fade", full.clone(), &|_| {}); doc.nodes[fade].xf.alpha = 0.5;
        add(&mut doc, "solid", full.clone(), &|_| {});
        let swap = add(&mut doc, "swap", full, &|_| {});
        let cam = doc.nodes.len(); doc.nodes.push(Node { name: "Cam".into(), parent: None, hidden: false, xf: Xf::default(), kind: Kind::Group { children: vec![] } }); doc.roots.push(cam);
        doc.ext.scene.cameras.insert(cam, Cam { w: 400, h: 400, ..Default::default() }); doc.ext.scene.active_cam = Some(cam);
        for (i, (name, looping)) in [("Walk Cycle", false), ("a b", true), ("a_b", true), ("jump", false)].into_iter().enumerate() {
            let mut a = Anim::new(i as u32 + 1, name); a.length = 1.0; a.fps = 10.0; a.looping = looping;
            let ct = a.nodes.entry(cam).or_default(); ct.sx = vec![Key::new(0.0, 1.0, Ease::Linear), Key::new(1.0, 2.0, Ease::Linear)]; ct.sy = ct.sx.clone();
            a.nodes.entry(tinted).or_default().alpha = vec![Key::new(0.0, 1.0, Ease::Linear), Key::new(1.0, 0.5, Ease::Linear)];
            a.nodes.entry(swap).or_default().vis = vec![Key::new(0.0, 1.0, Ease::Step), Key::new(0.3, 0.0, Ease::Step)];
            doc.anims.push(a); }
        doc
    }
    /// Exports a real rig file ($KILN_RIG_IN, a .krig) for Godot into $KILN_RIG_OUT, like the Export window's Godot export (for checking a user's rig in headless Godot).
    #[test] #[ignore] fn export_rig_file() {
        let (Ok(inp), Ok(out)) = (std::env::var("KILN_RIG_IN"), std::env::var("KILN_RIG_OUT")) else { return };
        let g = crate::gpu::blend_test::test_gpu().expect("gpu");
        let e: std::collections::HashMap<String, Vec<u8>> = crate::project::read_zip(std::path::Path::new(&inp)).unwrap().into_iter().map(|(k, v)| (k.trim_start_matches("rig2d/").to_string(), v)).collect(); let doc = crate::project::from_entries(&g, &e).unwrap();
        let (name, bytes, note) = crate::export::glb(&g, &doc, 100.0, false).unwrap(); let dir = std::path::Path::new(&out); std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(&name), &bytes).unwrap(); let fx = crate::export::glb_needs_script(&bytes);
        std::fs::write(dir.join(format!("{}.tscn", name.trim_end_matches(".glb"))), crate::export::godot_scene(&name, &crate::export::res_path(dir), fx)).unwrap();
        if fx { std::fs::write(dir.join("kiln_fx.gd"), crate::export::KILN_FX_SCRIPT).unwrap(); }
        println!("wrote {name} - {note}");
    }
    /// Writes a tiny rig with mesh-deform (ffd) keys to $KILN_OUT/deform.glb (one free layer, one skinned layer) for the Godot check.
    #[test] #[ignore] fn dump_deform_glb() {
        use crate::{doc::*, gpu::*, model::Blend, rig::*};
        let Ok(out) = std::env::var("KILN_OUT") else { return };
        let g = crate::gpu::blend_test::test_gpu().expect("gpu");
        let mut doc = Doc { width: 400, height: 400, nodes: vec![], roots: vec![], notes: vec![], bones: vec![], anims: vec![], next_id: 100, ext: Default::default(), fx: Default::default() };
        doc.bones.push(Bone { id: 1, name: "b".into(), parent: None, x: -50.0, y: 0.0, rot: 0.0, sx: 1.0, sy: 1.0, len: 100.0, phys: Default::default() });
        for (i, name) in ["free", "skinned"].iter().enumerate() {
            let (w, h) = (64u32, 64u32); let px = vec![200u8; (w * h * 4) as usize];
            let mut ld = LayerData { w, h, pivot: [0.5, 0.5], src: [0.0, 0.0, w as f32, h as f32], blend: Blend::Normal, tint: [1.0; 3], color: GpuTex::rgba8(&g, w, h, &px), geo: LayerGeo::new(&g, 2, 2), masks: vec![], clip: None,
                mesh: Mesh { cols: 2, rows: 2, ..Default::default() }, bind: None, fx: vec![], pick: PickMask::from_rgba(w, h, &px) };
            ld.rebuild_geo(&g);
            doc.nodes.push(Node { name: name.to_string(), parent: None, hidden: false, xf: Xf { x: i as f32 * 100.0 - 50.0, ..Default::default() }, kind: Kind::Layer(ld) }); doc.roots.push(i);
        }
        doc.auto_bind(1, &[1], 2.0);
        let mut a = Anim::new(5, "wobble"); a.length = 1.0;
        for id in 0..2 { let n = 9 * 2; let tr = a.nodes.entry(id).or_default();
            tr.ffd = vec![VKey { t: 0.0, v: vec![0.0; n], e: Ease::Linear }, VKey { t: 0.5, v: (0..n).map(|k| if k == 8 { 40.0 } else { 0.0 }).collect(), e: Ease::Linear }, VKey { t: 1.0, v: vec![0.0; n], e: Ease::Linear }]; }
        doc.anims.push(a);
        let (_, bytes, note) = super::glb(&g, &doc, 100.0, false).unwrap(); eprintln!("{note}");
        std::fs::write(format!("{out}/deform.glb"), &bytes).unwrap();
    }
}
