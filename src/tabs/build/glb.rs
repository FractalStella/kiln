//! GLB export (meshes grouped per material, auto-projected UVs, smooth normals, vertex colours, shape keys, skins, lights, cameras, bones as named nodes, collision suffixes,
//! custom props as extras) and the Godot bundle (.glb + textures + environment + .tscn + post-import script).
use super::{emesh::*, model::*, render::lin3};
use crate::tabs::Shared;
use anyhow::Result;
use glam::Vec3;
use rayon::prelude::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub fn slug(s: &str) -> String { let r: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect(); let t = r.trim_matches('_'); if t.is_empty() { "unnamed".into() } else { t.to_string() } }
/// Unique glTF node names per object (collision suffix appended to meshes). Names are unique without the suffix too,
/// because Godot drops the suffix on import ("Door-col" and "Door" would clash).
pub fn export_names(scene: &BuildScene) -> HashMap<ObjId, String> {
    let mut used: HashSet<String> = ["Skeleton3D", "AnimationPlayer"].map(String::from).into(); let mut m = HashMap::new();
    for o in &scene.objects { let base = slug(&o.name); let mut n = base.clone(); let mut i = 1; while !used.insert(n.clone()) { i += 1; n = format!("{base}_{i}"); } m.insert(o.id, n + if o.is_mesh() { o.collision.suffix() } else { "" }); }
    m
}
/// A glTF node name without its Godot collision suffix: the name the node has after Godot's import.
pub fn godot_name(n: &str) -> &str { ["-convcolonly", "-colonly", "-convcol", "-col"].iter().find_map(|s| n.strip_suffix(s)).unwrap_or(n) }
/// Collision meshes with children get a plain parent node holding the transform: Godot renames "-col" nodes on import but
/// does not fix the animation tracks of their children, and replaces "-colonly" nodes with a body.
fn wrapped(scene: &BuildScene, o: &Object) -> bool { o.is_mesh() && !o.mesh.faces.is_empty() && o.collision != Collision::None && scene.objects.iter().any(|c| c.parent == Some(o.id)) }
/// Shape key name as exported (Godot keeps it as the blend shape name; ':' and '/' would break animation track paths).
pub fn morph_name(n: &str) -> String { let t = n.trim().replace([':', '/', '\\', '"'], "_"); if t.is_empty() { "key".into() } else { t } }
/// Joints of the exported skins, expanded like Godot does (nodes between joints become bones too).
fn skin_joints(scene: &BuildScene) -> HashSet<ObjId> {
    let mut j: HashSet<ObjId> = scene.objects.iter().filter_map(|o| o.valid_skin().filter(|_| !o.mesh.faces.is_empty())).filter(|s| s.joints.iter().all(|x| scene.obj(*x).is_some())).flat_map(|s| s.joints.iter().copied()).collect();
    loop { let mut add = vec![];
        for &x in &j { let mut chain = vec![]; let mut p = scene.obj(x).and_then(|o| o.parent); let mut g = 0; while let Some(q) = p { if g > 256 { break; } g += 1; if j.contains(&q) { add.extend(chain.iter().copied()); break; } chain.push(q); p = scene.obj(q).and_then(|o| o.parent); } }
        let n = j.len(); j.extend(add); if j.len() == n { return j; } }
}
/// Where each object ends up in Godot's imported scene, as a path below the .glb root (meshes: the MeshInstance3D). Bones have none.
/// Godot turns joints into a Skeleton3D placed under the root bone's parent, moves skinned meshes under it, and puts non-bone children
/// of bones under a BoneAttachment3D.
pub fn godot_paths(scene: &BuildScene) -> HashMap<ObjId, String> {
    let names = export_names(scene); let joints = skin_joints(scene); let parent = |id: ObjId| scene.obj(id).and_then(|o| o.parent).filter(|p| scene.obj(*p).is_some());
    let root_of = |mut id: ObjId| { let mut g = 0; while let Some(p) = parent(id).filter(|p| joints.contains(p)) { id = p; g += 1; if g > 256 { break; } } id };
    // each skeleton is a "Skeleton3D" under its root bone's parent; one BoneAttachment3D per bone (named after it) holds the bone's other children
    let skel_name: HashMap<ObjId, String> = scene.objects.iter().filter(|o| joints.contains(&o.id) && !parent(o.id).is_some_and(|p| joints.contains(&p))).map(|o| (o.id, "Skeleton3D".to_string())).collect();
    let mut node: HashMap<ObjId, String> = HashMap::new(); // path of each object's transform node
    fn join(a: &str, b: &str) -> String { if a.is_empty() { b.to_string() } else { format!("{a}/{b}") } }
    let mut out = HashMap::new();
    for _ in 0..64 { let mut changed = false;
        for o in &scene.objects { if node.contains_key(&o.id) && (joints.contains(&o.id) || out.contains_key(&o.id)) { continue; }
            let own = godot_name(&names[&o.id]).to_string();
            let skel_path = |b: ObjId| -> Option<String> { let r = root_of(b); let base = match parent(r) { Some(p) => node.get(&p)?.clone(), None => String::new() }; Some(join(&base, &skel_name[&r])) };
            if joints.contains(&o.id) { if let Some(sp) = skel_path(o.id) { node.insert(o.id, sp); changed = true; } continue; }
            let skinned = o.valid_skin().filter(|s| !o.mesh.faces.is_empty() && s.joints.iter().all(|x| scene.obj(*x).is_some())).and_then(|s| s.joints.first().copied());
            let base = if let Some(j0) = skinned { match skel_path(j0) { Some(p) => p, None => continue } } else { match parent(o.id) {
                None => String::new(), Some(p) if joints.contains(&p) => match skel_path(p) { Some(sp) => join(&sp, godot_name(&names[&p])), None => continue },
                Some(p) => match node.get(&p) { Some(x) => x.clone(), None => continue } } };
            let me = join(&base, &own); let mesh = if wrapped(scene, o) { join(&me, &own) } else { me.clone() };
            node.insert(o.id, me); out.insert(o.id, mesh); changed = true; }
        if !changed { break; } }
    out
}
pub(super) fn png(w: u32, h: u32, px: &[u8]) -> Result<Vec<u8>> { use image::ImageEncoder; let mut o = Vec::new(); image::codecs::png::PngEncoder::new(&mut o).write_image(px, w, h, image::ExtendedColorType::Rgba8)?; Ok(o) }

struct Bin { data: Vec<u8>, views: Vec<Value>, accs: Vec<Value> }
impl Bin {
    fn view(&mut self, bytes: &[u8]) -> usize { while self.data.len() % 4 != 0 { self.data.push(0); } let off = self.data.len(); self.data.extend_from_slice(bytes); self.views.push(json!({"buffer": 0, "byteOffset": off, "byteLength": bytes.len()})); self.views.len() - 1 }
    fn f32s(&mut self, v: &[f32], ty: &str, count: usize, mm: Option<([f32; 3], [f32; 3])>) -> usize {
        let bv = self.view(bytemuck::cast_slice(v)); let mut a = json!({"bufferView": bv, "componentType": 5126, "count": count, "type": ty}); if let Some((mn, mx)) = mm { a["min"] = json!(mn); a["max"] = json!(mx); } self.accs.push(a); self.accs.len() - 1
    }
}

/// Build a binary glTF for the whole scene. Returns the .glb bytes.
/// The Godot flavour: collision hints in node names ("-col", "-convcol"...), "-loop" clip names and the Kiln_SFX sound table.
pub fn export_glb(scene: &BuildScene, shared: &Shared) -> Result<Vec<u8>> { export_glb_for(scene, shared, true) }
/// A plain glTF binary for any 3D app: no engine naming hints and no Kiln marker nodes (collision-only meshes are named "<name>_collision").
pub fn export_glb_plain(scene: &BuildScene, shared: &Shared) -> Result<Vec<u8>> { export_glb_for(scene, shared, false) }
fn plain_names(scene: &BuildScene) -> HashMap<ObjId, String> {
    let mut used = HashSet::new(); let mut m = HashMap::new();
    for o in &scene.objects { let base = slug(&o.name) + if o.is_mesh() && matches!(o.collision, Collision::ColOnly | Collision::ConvColOnly) { "_collision" } else { "" };
        let mut n = base.clone(); let mut i = 1; while !used.insert(n.clone()) { i += 1; n = format!("{base}_{i}"); } m.insert(o.id, n); }
    m
}
pub fn export_glb_for(scene: &BuildScene, shared: &Shared, godot: bool) -> Result<Vec<u8>> {
    if let Some(s) = scene.with_modifiers(true) { return export_glb_for(&s, shared, godot); }
    if let Some(s) = without_fog(scene) { return export_glb_for(&s, shared, godot); }
    let names = if godot { export_names(scene) } else { plain_names(scene) }; let mut bin = Bin { data: vec![], views: vec![], accs: vec![] };
    let mut nodes: Vec<Value> = vec![]; let mut meshes = vec![]; let mut materials: Vec<Value> = vec![]; let mut textures: Vec<Value> = vec![]; let mut images: Vec<Value> = vec![]; let mut lights: Vec<Value> = vec![]; let mut cameras: Vec<Value> = vec![];
    // textures (PNG encode in parallel) + materials
    let used_tex: Vec<u32> = { let mut v: Vec<u32> = scene.materials.iter().filter_map(|m| m.tex).filter(|t| shared.texture(*t).is_some()).collect(); v.sort_unstable(); v.dedup(); v };
    let pngs: Vec<Vec<u8>> = used_tex.par_iter().map(|t| { let s = shared.texture(*t).unwrap(); png(s.w, s.h, &s.rgba).unwrap_or_default() }).collect();
    let mut tex_index: HashMap<u32, usize> = HashMap::new();
    for (k, t) in used_tex.iter().enumerate() { let bv = bin.view(&pngs[k]); images.push(json!({"bufferView": bv, "mimeType": "image/png", "name": slug(&shared.texture(*t).unwrap().name)})); textures.push(json!({"source": k, "sampler": 0})); tex_index.insert(*t, k); }
    let mut mat_index: HashMap<MatId, usize> = HashMap::new(); let (mut unlit, mut strength) = (false, false);
    for m in &scene.materials {
        let c = lin3(m.color); let mut pbr = json!({"baseColorFactor": [c[0], c[1], c[2], 1.0], "metallicFactor": m.metallic, "roughnessFactor": m.roughness});
        if let Some(i) = m.tex.and_then(|t| tex_index.get(&t)) { pbr["baseColorTexture"] = json!({"index": i}); }
        let mut j = json!({"name": slug(&m.name), "pbrMetallicRoughness": pbr, "doubleSided": m.double_sided, "alphaMode": match m.alpha { AlphaMode::Opaque => "OPAQUE", AlphaMode::Cutout => "MASK", AlphaMode::Blend => "BLEND" }});
        if m.alpha == AlphaMode::Cutout { j["alphaCutoff"] = json!(m.cutoff); }
        let e = lin3(m.emissive); let mut ext = serde_json::Map::new();
        if e.iter().any(|v| *v > 0.0) && m.emissive_strength > 0.0 { j["emissiveFactor"] = json!(e.map(|v| v.min(1.0))); if (m.emissive_strength - 1.0).abs() > 1e-4 { ext.insert("KHR_materials_emissive_strength".into(), json!({"emissiveStrength": m.emissive_strength})); strength = true; } }
        if m.unlit { ext.insert("KHR_materials_unlit".into(), json!({})); unlit = true; }
        if !ext.is_empty() { j["extensions"] = Value::Object(ext); }
        mat_index.insert(m.id, materials.len()); materials.push(j);
    }
    let default_mat = materials.len(); materials.push(json!({"name": "default", "pbrMetallicRoughness": {"baseColorFactor": [0.8, 0.8, 0.8, 1.0], "metallicFactor": 0.0, "roughnessFactor": 1.0}}));
    // auto-UV faces are projected exactly like the viewport does (texture size of the face's material, scene texel density)
    let tex_dims: HashMap<MatId, (u32, u32)> = scene.materials.iter().filter_map(|m| m.tex.and_then(|t| shared.texture(t)).map(|t| (m.id, (t.w, t.h)))).collect();
    let size_fn = |m: Option<u32>| m.and_then(|m| tex_dims.get(&m).copied()).unwrap_or((64, 64));
    // nodes
    let mut node_of: HashMap<ObjId, usize> = HashMap::new(); let mut skinned: Vec<(usize, ObjId)> = vec![];
    for o in &scene.objects {
        let mut n = json!({"name": names[&o.id]}); let q = o.quat();
        if o.pos != [0.0; 3] { n["translation"] = json!(o.pos); } if o.rot != [0.0; 3] { n["rotation"] = json!([q.x, q.y, q.z, q.w]); } if o.scl != [1.0; 3] { n["scale"] = json!(o.scl); }
        let mut extras = serde_json::Map::new(); for (k, v) in &o.props { extras.insert(k.clone(), json!(v)); }
        match o.kind {
            ObjKind::Mesh if !o.mesh.faces.is_empty() => {
                let (mesh, morph_names) = build_mesh_json(o, &mut bin, &mat_index, default_mat, &size_fn, scene.texel, &scene.world_of(o.id)); if o.valid_skin().is_some() { skinned.push((nodes.len(), o.id)); } meshes.push(mesh); n["mesh"] = json!(meshes.len() - 1);
                if !morph_names.is_empty() { meshes.last_mut().unwrap()["extras"] = json!({"targetNames": morph_names}); }
            }
            ObjKind::Light => { let l = o.light.clone().unwrap_or_default(); let c = lin3(l.color);
                let mut lj = json!({"name": names[&o.id], "color": c, "intensity": l.energy, "type": match l.kind { LightKind::Omni => "point", LightKind::Spot => "spot", LightKind::Dir => "directional" }});
                if l.kind != LightKind::Dir { lj["range"] = json!(l.range); } if l.kind == LightKind::Spot { lj["spot"] = json!({"innerConeAngle": l.angle.to_radians() * 0.8, "outerConeAngle": l.angle.to_radians()}); }
                lights.push(lj); n["extensions"] = json!({"KHR_lights_punctual": {"light": lights.len() - 1}}); }
            ObjKind::Camera => { let c = o.cam.clone().unwrap_or_default(); cameras.push(json!({"type": "perspective", "perspective": {"yfov": c.fov.to_radians(), "znear": c.near, "zfar": c.far, "aspectRatio": 16.0 / 9.0}})); n["camera"] = json!(cameras.len() - 1); }
            ObjKind::Bone => { extras.insert("kiln_class".into(), json!("bone")); extras.insert("kiln_length".into(), json!(o.length)); }
            ObjKind::Spawn | ObjKind::Empty => { extras.entry("kiln_class").or_insert(json!(o.props.get("class").cloned().unwrap_or_else(|| o.kind.label().into()))); }
            _ => {}
        }
        if !extras.is_empty() { n["extras"] = Value::Object(extras); }
        if godot && wrapped(scene, o) { // the transform on a plain parent named without the suffix, the collision mesh under it
            let mut w = json!({"name": godot_name(&names[&o.id])}); for k in ["translation", "rotation", "scale"] { if let Some(v) = n.as_object_mut().and_then(|m| m.remove(k)) { w[k] = v; } }
            let wi = nodes.len(); w["children"] = json!([wi + 1]); if let Some(sk) = skinned.last_mut().filter(|s| s.1 == o.id) { sk.0 = wi + 1; }
            node_of.insert(o.id, wi); nodes.push(w); nodes.push(n); continue; }
        node_of.insert(o.id, nodes.len()); nodes.push(n);
    }
    let mut roots = vec![];
    for (i, o) in scene.objects.iter().enumerate() {
        let me = node_of[&o.id]; let ok = o.parent.filter(|p| scene.obj(*p).is_some() && !scene.obj(*p).is_some_and(|po| scene.is_descendant(po, o.id)));
        match ok { Some(p) => { let pn = node_of[&p]; nodes[pn]["children"].as_array_mut().map(|a| a.push(json!(me))).unwrap_or_else(|| nodes[pn]["children"] = json!([me])); } None => roots.push(me) } let _ = i;
    }
    // skins: joints by node, inverse bind matrices (the skinned node's own transform is ignored by glTF, as in the viewport)
    let mut skins: Vec<Value> = vec![];
    for (ni, oid) in skinned { let Some(sk) = scene.obj(oid).and_then(|o| o.valid_skin()) else { continue };
        if sk.joints.iter().any(|j| !node_of.contains_key(j)) { continue; }
        let ibm: Vec<f32> = (0..sk.joints.len()).flat_map(|k| sk.ibm.get(k).copied().unwrap_or(glam::Mat4::IDENTITY.to_cols_array())).collect();
        let acc = bin.f32s(&ibm, "MAT4", sk.joints.len(), None);
        skins.push(json!({"joints": sk.joints.iter().map(|j| node_of[j]).collect::<Vec<_>>(), "inverseBindMatrices": acc})); nodes[ni]["skin"] = json!(skins.len() - 1); }
    // ANIMATE clip sounds: a marker node whose extras hold the event table (kiln_fx.gd in the bundle plays it)
    let (mut nodes, mut roots) = (nodes, roots);
    if !godot { } else if let Some((t, _)) = crate::sfx::godot_table(&sfx_clips(scene), &sfx_folder(scene)) { let me = nodes.len(); nodes.push(json!({"name": "Kiln_SFX", "extras": {"kiln_sfx": t}})); roots.push(me); }
    let mut root = json!({"asset": {"version": "2.0", "generator": "Kiln"}, "scene": 0, "scenes": [{"name": slug(&scene.name), "nodes": roots}], "nodes": nodes, "buffers": [{"byteLength": bin.data.len()}], "bufferViews": bin.views, "accessors": bin.accs, "materials": materials});
    if !meshes.is_empty() { root["meshes"] = json!(meshes); } if !textures.is_empty() { root["textures"] = json!(textures); root["images"] = json!(images); root["samplers"] = json!([{"magFilter": 9728, "minFilter": 9728, "wrapS": 10497, "wrapT": 10497}]); }
    if !cameras.is_empty() { root["cameras"] = json!(cameras); } if !skins.is_empty() { root["skins"] = json!(skins); }
    // ANIMATE tab clips -> glTF animations (see animate/export.rs; eased segments are baked, looping clips get the `-loop` suffix)
    let clips = crate::tabs::animate::export::clips_out(scene, &|o| if o.is_mesh() && !o.mesh.faces.is_empty() { o.morphs.iter().filter(|mo| mo.verts.len() == o.mesh.verts.len()).map(|mo| (mo.name.clone(), mo.weight)).collect() } else { vec![] });
    if !clips.is_empty() {
        let mut anims = vec![];
        for c in &clips { let (mut samplers, mut chans) = (vec![], vec![]);
            for ch in &c.channels { let n = ch.times.len(); let tmax = ch.times.iter().cloned().fold(0.0f32, f32::max);
                let input = { let bv = bin.view(bytemuck::cast_slice(&ch.times)); bin.accs.push(json!({"bufferView": bv, "componentType": 5126, "count": n, "type": "SCALAR", "min": [ch.times.first().copied().unwrap_or(0.0)], "max": [tmax]})); bin.accs.len() - 1 };
                let output = bin.f32s(&ch.values, match (ch.path, ch.stride) { ("weights", _) => "SCALAR", (_, 4) => "VEC4", _ => "VEC3" }, ch.values.len() / match ch.path { "weights" => 1, _ => ch.stride }, None);
                samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
                chans.push(json!({"sampler": samplers.len() - 1, "target": {"node": node_of[&ch.obj], "path": ch.path}})); }
            anims.push(json!({"name": if godot { c.name.clone() } else { c.name.trim_end_matches("-loop").to_string() }, "samplers": samplers, "channels": chans})); }
        root["animations"] = json!(anims); root["accessors"] = json!(bin.accs); root["bufferViews"] = json!(bin.views); root["buffers"] = json!([{"byteLength": bin.data.len()}]); // refresh: animation data was appended after `root` was built
    }
    let mut used = vec![]; if !lights.is_empty() { root["extensions"] = json!({"KHR_lights_punctual": {"lights": lights}}); used.push("KHR_lights_punctual"); } if unlit { used.push("KHR_materials_unlit"); } if strength { used.push("KHR_materials_emissive_strength"); }
    if !used.is_empty() { root["extensionsUsed"] = json!(used); }
    let mut js = serde_json::to_vec(&root)?; while js.len() % 4 != 0 { js.push(b' '); } let mut b = bin.data; while b.len() % 4 != 0 { b.push(0); }
    let total = 12 + 8 + js.len() + 8 + b.len(); let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF"); out.extend_from_slice(&2u32.to_le_bytes()); out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes()); out.extend_from_slice(b"JSON"); out.extend_from_slice(&js);
    out.extend_from_slice(&(b.len() as u32).to_le_bytes()); out.extend_from_slice(b"BIN\0"); out.extend_from_slice(&b); Ok(out)
}

fn build_mesh_json(o: &Object, bin: &mut Bin, mat_index: &HashMap<MatId, usize>, default_mat: usize, size_fn: &dyn Fn(Option<u32>) -> (u32, u32), texel: f32, world: &glam::Mat4) -> (Value, Vec<String>) {
    let m = &*o.mesh; let mut order: Vec<usize> = (0..m.faces.len()).collect(); order.sort_by_key(|&f| m.faces[f].m.map(|x| x as i64).unwrap_or(-1));
    let morphs: Vec<&Morph> = o.morphs.iter().filter(|mo| mo.verts.len() == m.verts.len()).collect();
    let sm = if o.smooth { Some(SmoothNormals::with_cos(&m.verts, m, o.smooth_cos)) } else { None }; let skin = o.valid_skin();
    let mut prims = vec![]; let mut i = 0;
    while i < order.len() {
        let mt = m.faces[order[i]].m; let mut j = i; while j < order.len() && m.faces[order[j]].m == mt { j += 1; }
        let (mut pos, mut nrm, mut uv, mut col): (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) = (vec![], vec![], vec![], vec![]); let mut corner: Vec<u32> = vec![];
        for &fi in &order[i..j] { let f = &m.faces[fi]; let n = m.face_normal(f).to_array();
            let fuv = if f.tx.auto { let (w, h) = size_fn(f.m); super::emesh::project_face_w(m, f, o.scl, Some(world), w, h, texel) } else { f.uv.clone() };
            let mut push = |c: usize| { pos.extend_from_slice(&m.verts[f.v[c] as usize]); nrm.extend_from_slice(&match &sm { Some(s) => s.corner(fi, f.v[c], n), None => n });
                let u = fuv.get(c).copied().unwrap_or([0.0; 2]); uv.extend_from_slice(&[u[0], 1.0 - u[1]]); col.extend_from_slice(&f.c.as_ref().map(|c2| c2[c]).unwrap_or([1.0; 3])); corner.push(f.v[c]); };
            for k in 1..f.v.len().saturating_sub(1) { for c in [0, k, k + 1] { push(c); } } }
        let count = pos.len() / 3; let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]); for p in pos.chunks(3) { for c in 0..3 { mn[c] = mn[c].min(p[c]); mx[c] = mx[c].max(p[c]); } }
        let mut attrs = json!({"POSITION": bin.f32s(&pos, "VEC3", count, Some((mn, mx))), "NORMAL": bin.f32s(&nrm, "VEC3", count, None), "TEXCOORD_0": bin.f32s(&uv, "VEC2", count, None), "COLOR_0": bin.f32s(&col, "VEC3", count, None)});
        if let Some(sk) = skin { // JOINTS_0 (u16) / WEIGHTS_0 per corner, weights normalised, unused slots zeroed
            let nj = sk.joints.len() as u16; let (mut jv, mut wv): (Vec<u16>, Vec<f32>) = (Vec::with_capacity(count * 4), Vec::with_capacity(count * 4));
            for &v in &corner { let (jj, ww) = (sk.j[v as usize], sk.w[v as usize]); let ok = |k: usize| ww[k] > 0.0 && jj[k] < nj; let t: f32 = (0..4).filter(|&k| ok(k)).map(|k| ww[k]).sum();
                for k in 0..4 { let on = ok(k) && t > 0.0; jv.push(if on { jj[k] } else { 0 }); wv.push(if on { ww[k] / t } else if t <= 0.0 && k == 0 { 1.0 } else { 0.0 }); } }
            let bv = bin.view(bytemuck::cast_slice(&jv)); bin.accs.push(json!({"bufferView": bv, "componentType": 5123, "count": count, "type": "VEC4"})); attrs["JOINTS_0"] = json!(bin.accs.len() - 1);
            attrs["WEIGHTS_0"] = json!(bin.f32s(&wv, "VEC4", count, None)); }
        let mut prim = json!({"attributes": attrs, "material": mt.and_then(|x| mat_index.get(&x).copied()).unwrap_or(default_mat), "mode": 4});
        if !morphs.is_empty() { let t: Vec<Value> = morphs.iter().map(|mo| { let d: Vec<f32> = corner.iter().flat_map(|&v| { let (a, b) = (mo.verts[v as usize], m.verts[v as usize]); [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }).collect(); json!({"POSITION": bin.f32s(&d, "VEC3", count, None)}) }).collect(); prim["targets"] = json!(t); }
        prims.push(prim); i = j;
    }
    let mut mesh = json!({"name": slug(&o.name), "primitives": prims}); if !morphs.is_empty() { mesh["weights"] = json!(morphs.iter().map(|m| m.weight).collect::<Vec<_>>()); }
    (mesh, morphs.iter().map(|m| morph_name(&m.name)).collect())
}

fn num(v: f32) -> String { format!("{}", (v * 100000.0).round() / 100000.0) }
fn col(c: [f32; 3]) -> String { format!("Color({}, {}, {}, 1)", num(c[0]), num(c[1]), num(c[2])) }
/// In Godot's depth fog, `fog_density` is the strength reached at `fog_depth_end`, so it stays 1 like Kiln's preview; only exponential fog uses Kiln's density.
/// The environment resource with its texture settings; the textures join `files`.
pub fn env_tres_files(e: &Env, shared: &Shared, res: &str, files: &mut Vec<(String, Vec<u8>)>) -> String {
    let mut s = env_tres(e); let mut ext = vec![];
    let cls = if e.sky_panorama { "PanoramaSkyMaterial" } else if e.sky_physical { "PhysicalSkyMaterial" } else { "ProceduralSkyMaterial" };
    let sky = crate::unity::godot_links(&[cls], &e.links, shared, res, files, &mut ext); if let Some(j) = s.find("\n\n[sub_resource type=\"Sky\"") { s.insert_str(j, &format!("\n{}", sky.trim_end())); }
    s += &crate::unity::godot_links(&["Environment"], &e.links, shared, res, files, &mut ext); crate::unity::with_ext(s, &ext)
}
pub fn env_tres(e: &Env) -> String {
    let tone = match e.tonemap.as_str() { "linear" => 0, "reinhard" => 1, "filmic" => 2, _ => 3 };
    let mut s = format!("[gd_resource type=\"Environment\" load_steps=3 format=3]\n\n[sub_resource type=\"ProceduralSkyMaterial\" id=\"sky_mat\"]\nsky_top_color = {}\nsky_horizon_color = {}\nsky_curve = 0.15\nground_bottom_color = {}\nground_horizon_color = {}\nground_curve = 0.05\n\n[sub_resource type=\"Sky\" id=\"sky\"]\nsky_material = SubResource(\"sky_mat\")\n\n[resource]\nbackground_mode = 2\nsky = SubResource(\"sky\")\nambient_light_source = 2\nambient_light_color = {}\nambient_light_energy = {}\ntonemap_mode = {}\nfog_enabled = {}\nfog_mode = {}\nfog_light_color = {}\nfog_density = {}\nfog_depth_begin = {}\nfog_depth_end = {}\nglow_enabled = {}\nglow_intensity = {}\n",
        col(e.sky.top), col(e.sky.horizon), col(e.sky.ground), col(e.sky.horizon), col(e.ambient), num(e.ambient_energy), tone, e.fog.on, if e.fog.exp { 0 } else { 1 }, col(e.fog.color), num(if e.fog.exp { e.fog.density } else { e.fog.strength }), num(e.fog.near), num(e.fog.far), e.glow, num(e.glow_intensity));
    // the sky: extra settings go last, and in these text resources a later line wins
    let (i, j) = (s.find("[sub_resource type=\"ProceduralSkyMaterial\"").unwrap_or(0), s.find("\n\n[sub_resource type=\"Sky\"").unwrap_or(0));
    if e.sky_panorama || e.sky_physical { let c = if e.sky_panorama { "PanoramaSkyMaterial" } else { "PhysicalSkyMaterial" }; s.replace_range(i..j, &format!("[sub_resource type=\"{c}\" id=\"sky_mat\"]\n{}", crate::unity::godot_lines(&[c], &e.extra).trim_end())); }
    else { s.insert_str(j, &format!("\n{}", crate::unity::godot_lines(&["ProceduralSkyMaterial"], &e.extra).trim_end())); }
    let (f, v) = (&e.fog, &e.vol);
    s += &format!("fog_light_energy = {}\nfog_sun_scatter = {}\nfog_aerial_perspective = {}\nfog_sky_affect = {}\nfog_height = {}\nfog_height_density = {}\nfog_depth_curve = {}\n", num(f.light_energy), num(f.sun_scatter), num(f.aerial), num(f.sky_affect), num(f.height), num(f.height_density), num(f.curve));
    if v.on { s += &format!("volumetric_fog_enabled = true\nvolumetric_fog_density = {}\nvolumetric_fog_albedo = {}\nvolumetric_fog_emission = {}\nvolumetric_fog_emission_energy = {}\nvolumetric_fog_gi_inject = {}\nvolumetric_fog_anisotropy = {}\nvolumetric_fog_length = {}\nvolumetric_fog_detail_spread = {}\nvolumetric_fog_ambient_inject = {}\nvolumetric_fog_sky_affect = {}\nvolumetric_fog_temporal_reprojection_enabled = {}\nvolumetric_fog_temporal_reprojection_amount = {}\n",
        num(v.density), col(v.albedo), col(v.emission), num(v.emission_energy), num(v.gi_inject), num(v.anisotropy), num(v.length), num(v.detail_spread), num(v.ambient_inject), num(v.sky_affect), v.temporal, num(v.temporal_amount)); }
    s += &crate::unity::godot_lines(&["Environment"], &e.extra);
    s
}
const POST_IMPORT: &str = "@tool\n# KILN post-import script: gives plain materials a crisp PSX-style nearest filter.\n# Use: select the .glb in FileSystem > Import dock > Advanced... > Root Script, and pick this file.\nextends EditorScenePostImport\n\nfunc _post_import(scene: Node) -> Object:\n\t_walk(scene)\n\treturn scene\n\nfunc _walk(n: Node) -> void:\n\tif n is MeshInstance3D and n.mesh:\n\t\tfor s in n.mesh.get_surface_count():\n\t\t\tvar m: Material = n.mesh.surface_get_material(s)\n\t\t\tif m is BaseMaterial3D:\n\t\t\t\tm.texture_filter = BaseMaterial3D.TEXTURE_FILTER_NEAREST_WITH_MIPMAPS\n\tfor c in n.get_children():\n\t\t_walk(c)\n";
/// How a material is rendered in Godot beyond plain glTF: a SHADERS-tab shader, or the animated texture of its texture.
pub enum CustomKind { Shader(crate::tabs::shaders::ShaderDef), Anim(crate::texgen::anim::Graph) }
pub fn custom_kind(m: &Material, shaders: &[crate::tabs::shaders::ShaderDef]) -> Option<CustomKind> {
    if let Some(sd) = m.shader_id.as_ref().and_then(|id| shaders.iter().find(|s| &s.id == id)) { return Some(CustomKind::Shader(sd.clone())); }
    m.tex.and_then(crate::texgen::anim::store_get).filter(|g| g.godot_shader("x").is_some()).map(CustomKind::Anim)
}
fn gd_value(v: &crate::tabs::shaders::GodotValue) -> String {
    use crate::tabs::shaders::GodotValue as V; match v { V::Float(f) => num(*f as f32), V::Int(i) => i.to_string(), V::Vec2(a) => format!("Vector2({}, {})", num(a[0] as f32), num(a[1] as f32)), V::Color(c) => format!("Color({}, {}, {}, {})", num(c[0] as f32), num(c[1] as f32), num(c[2] as f32), num(c[3] as f32)) }
}
/// Unique file stems for the exported materials and textures (two materials called "Glass" must not share one .tres).
pub fn mat_stems(scene: &BuildScene) -> HashMap<MatId, String> { let mut used = HashSet::new(); scene.materials.iter().map(|m| { let b = slug(&m.name); let mut n = b.clone(); let mut i = 1; while !used.insert(n.to_lowercase()) { i += 1; n = format!("{b}_{i}"); } (m.id, n) }).collect() }
pub fn tex_stems(scene: &BuildScene, shared: &Shared) -> HashMap<u32, String> {
    let mut ids: Vec<u32> = scene.materials.iter().filter_map(|m| m.tex).filter(|t| shared.texture(*t).is_some()).collect(); ids.sort_unstable(); ids.dedup(); let mut used = HashSet::new();
    ids.into_iter().map(|t| { let b = slug(&shared.texture(t).unwrap().name); let mut n = b.clone(); let mut i = 1; while !used.insert(n.to_lowercase()) { i += 1; n = format!("{b}_{i}"); } (t, n) }).collect()
}
/// Godot `.tres` text of ONE material plus the extra files it needs (shader, linked resources), paths relative to the bundle folder `res`:
/// a ShaderMaterial for SHADERS-tab shaders and animated textures (honouring the material's cull / unshaded / cutout / blend / emission),
/// otherwise a StandardMaterial3D with the engine settings and links. `tex` = the texture's path (relative), `stem` = unique file stem.
/// `anim` = the texture's animation when the caller has it (else the global store is asked).
pub fn material_godot(m: &Material, shared: &Shared, shaders: &[crate::tabs::shaders::ShaderDef], res: &str, tex: Option<&str>, stem: &str, anim: Option<&crate::texgen::anim::Graph>) -> (String, Vec<(String, Vec<u8>)>) {
    use crate::tabs::shaders::{generate_godot_shader, godot_uniforms};
    let mut files = vec![];
    let kind = match (m.shader_id.as_ref().and_then(|id| shaders.iter().find(|s| &s.id == id)), anim.filter(|g| g.godot_shader("x").is_some())) { (Some(sd), _) => Some(CustomKind::Shader(sd.clone())), (None, Some(g)) => Some(CustomKind::Anim(g.clone())), _ => custom_kind(m, shaders) };
    let Some(kind) = kind else {
        let mut lext = vec![]; let lk = crate::unity::godot_links(&["BaseMaterial3D"], &m.links, shared, res, &mut files, &mut lext);
        let body = format!("{}{}{lk}", crate::tabs::library::export::material_tres(m, res, tex, None), crate::unity::godot_lines(&["BaseMaterial3D"], &m.engine));
        return (crate::unity::with_ext(body, &lext), files);
    };
    let (shader_path, uniforms) = match &kind {
        CustomKind::Shader(sd) => { let p = format!("shaders/{}.gdshader", slug(&sd.name)); files.push((p.clone(), generate_godot_shader(sd).into_bytes())); (p, godot_uniforms(sd).iter().map(|(n, v)| format!("shader_parameter/{n} = {}\n", gd_value(v))).collect::<String>()) }
        CustomKind::Anim(g) => { let p = format!("shaders/{stem}_anim.gdshader"); let look = crate::texgen::anim::GodotLook { cull_off: m.double_sided, unshaded: m.unlit, alpha: match m.alpha { AlphaMode::Opaque => 0, AlphaMode::Cutout => 1, AlphaMode::Blend => 2 } };
            files.push((p.clone(), g.godot_shader_look(&m.name, Some(&look)).unwrap_or_default().into_bytes()));
            let gl = [g.glow[0] as f32 / 255.0, g.glow[1] as f32 / 255.0, g.glow[2] as f32 / 255.0];
            (p, format!("shader_parameter/glow_color = {}\nshader_parameter/flip_cols = {}\nshader_parameter/flip_rows = {}\nshader_parameter/alpha_cutoff = {}\nshader_parameter/emission_color = {}\nshader_parameter/emission_energy = {}\nshader_parameter/roughness = {}\nshader_parameter/metallic = {}\n",
                col(gl), num(g.cols.max(1) as f32), num(g.rows.max(1) as f32), num(m.cutoff), col(m.emissive), num(m.emissive_strength), num(m.roughness), num(m.metallic))) } };
    let mut ext = vec![format!("[ext_resource type=\"Shader\" path=\"{res}/{shader_path}\" id=\"1\"]")];
    let mut body = format!("resource_name = \"{}\"\nshader = ExtResource(\"1\")\n", slug(&m.name));
    if let Some(t) = tex { ext.push(format!("[ext_resource type=\"Texture2D\" path=\"{res}/{t}\" id=\"2\"]")); body += "shader_parameter/albedo_tex = ExtResource(\"2\")\n"; }
    body += &format!("shader_parameter/albedo = {}\n", col(m.color)); body += &uniforms;
    (format!("[gd_resource type=\"ShaderMaterial\" load_steps={} format=3]\n\n{}\n\n[resource]\n{}", ext.len() + 1, ext.join("\n"), body), files)
}
/// Godot import settings written beside a new bundle (never over the user's own): the post-import script, textures embedded
/// uncompressed (no blurry VRAM compression of pixel textures, no extracted copies), and lossless pixel textures for the .tres files.
fn glb_import(res: &str, base: &str, lightmaps: bool) -> String { format!("[remap]\n\nimporter=\"scene\"\nimporter_version=1\ntype=\"PackedScene\"\n\n[deps]\n\nsource_file=\"{res}/{base}.glb\"\n\n[params]\n\nimport_script/path=\"{res}/kiln_post_import.gd\"\ngltf/embedded_image_handling=3\n{}", if lightmaps { "meshes/light_baking=2\nmeshes/lightmap_texel_size=0.25\n" } else { "" }) }
pub(super) fn png_import(res: &str, rel: &str) -> String { format!("[remap]\n\nimporter=\"texture\"\ntype=\"CompressedTexture2D\"\n\n[deps]\n\nsource_file=\"{res}/{rel}\"\n\n[params]\n\ncompress/mode=0\nmipmaps/generate=false\ndetect_3d/compress_to=0\n") }
/// Write bundle files into `dir`. `.import` files are only written when missing, so the user's own import settings stay.
pub fn write_files(dir: &std::path::Path, files: &[(String, Vec<u8>)]) -> std::io::Result<usize> {
    let mut n = 0; for (name, b) in files { let p = dir.join(name); if name.ends_with(".import") && p.exists() { continue; } if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; } std::fs::write(p, b)?; n += 1; } Ok(n)
}
/// Shape keys that an export loses (objects whose modifiers change the topology per key); empty when none. For the export message.
pub fn export_note(scene: &BuildScene) -> String { let l = scene.morphs_lost(true); if l.is_empty() { String::new() } else { format!(" - shape keys baked (modifiers change their shape): {}", l.join(", ")) } }
/// Surface index (glTF primitive order of `build_mesh_json`) of each material used by a mesh.
pub fn surface_of(m: &EMesh) -> HashMap<MatId, usize> { let mut ids: Vec<i64> = m.faces.iter().map(|f| f.m.map(|x| x as i64).unwrap_or(-1)).collect(); ids.sort_unstable(); ids.dedup(); ids.iter().enumerate().filter(|(_, i)| **i >= 0).map(|(k, i)| (*i as MatId, k)).collect() }

/// (exported animation name, sound events) of every ANIMATE clip.
fn sfx_clips(scene: &BuildScene) -> Vec<(String, &[crate::sfx::SfxEvent])> { scene.anims.iter().map(|a| (a.export_name(), a.sfx.as_slice())).collect() }
fn sfx_folder(scene: &BuildScene) -> String { format!("{}_sfx", slug(&scene.name)) }
/// Files of a Godot bundle: `<name>.glb`, textures/*.png, environment resource, scene, post-import script, plus `shaders/*.gdshader` and
/// `materials/*.tres` for shader / animated-texture materials (applied to the right surfaces in the `.tscn`). `res` = "res://levels/foo".
/// The scene minus fog walls and uncut hole shapes (children keep their world transform), or None if it has neither.
fn without_fog(scene: &BuildScene) -> Option<BuildScene> { without_fog_for(scene, false) }
/// `unity`: sprites and decals stay in the model as flat pictures (Unity gets no Sprite3D / Decal nodes).
fn without_fog_for(scene: &BuildScene, unity: bool) -> Option<BuildScene> {
    let ids: HashSet<ObjId> = scene.objects.iter().filter(|o| o.fog.is_some() || o.cutter || o.reference || (!unity && (o.sprite.is_some() || super::terrain::is_decal(o))) || super::entities::is_volume(o)).map(|o| o.id).collect(); if ids.is_empty() { return None; }
    let mut c = scene.clone(); c.delete_objects(&ids); Some(c)
}
/// Fog walls as .tscn text: (sub resources, nodes, number of sub resources). Hidden ones are left out.
fn fog_nodes(scene: &BuildScene) -> (String, String, usize) {
    let (world, vis) = (scene.world_matrices(), scene.effective_visible()); let mut used: HashSet<String> = ["Level", "Sun", "WorldEnvironment"].map(String::from).into();
    let (mut subs, mut nodes, mut k) = (String::new(), String::new(), 0usize);
    for (i, o) in scene.objects.iter().enumerate() { let Some(f) = &o.fog else { continue }; if !vis[i] || o.mesh.verts.is_empty() { continue; }
        let (mn, mx) = BuildScene::local_bounds(o); let (s, r, _) = world[i].to_scale_rotation_translation(); let size = ((mx - mn) * s).abs().max(Vec3::splat(0.01)); let at = world[i].transform_point3((mn + mx) * 0.5);
        let b = glam::Mat3::from_quat(r); let (x, y, z) = (b.x_axis, b.y_axis, b.z_axis); let basis = [x.x, y.x, z.x, x.y, y.y, z.y, x.z, y.z, z.z].map(num).join(", ");
        let v3 = format!("Vector3({}, {}, {})", num(size.x), num(size.y), num(size.z));
        let base = slug(&o.name); let (mut n, mut c) = (base.clone(), 1); while !used.insert(n.clone()) { c += 1; n = format!("{base}_{c}"); }
        if f.noise > 0.0 { subs += &format!("[sub_resource type=\"FastNoiseLite\" id=\"fog_n{k}\"]\nfrequency = {}\n\n[sub_resource type=\"NoiseTexture3D\" id=\"fog_t{k}\"]\nnoise = SubResource(\"fog_n{k}\")\nseamless = true\n\n", num(f.noise)); }
        subs += &format!("[sub_resource type=\"FogMaterial\" id=\"fog_m{k}\"]\ndensity = {}\nalbedo = {}\nemission = {}\nheight_falloff = {}\nedge_fade = {}\n{}\n[sub_resource type=\"BoxShape3D\" id=\"fog_s{k}\"]\nsize = {v3}\n\n", num(f.density), col(f.color), col(f.emission), num(f.height_falloff), num(f.edge), if f.noise > 0.0 { format!("density_texture = SubResource(\"fog_t{k}\")\n") } else { String::new() });
        nodes += &format!("\n[node name=\"{n}\" type=\"Area3D\" parent=\".\"]\ntransform = Transform3D({basis}, {}, {}, {})\n\n[node name=\"Shape\" type=\"CollisionShape3D\" parent=\"{n}\"]\nshape = SubResource(\"fog_s{k}\")\n\n[node name=\"Fog\" type=\"FogVolume\" parent=\"{n}\"]\nsize = {v3}\nshape = {}\nmaterial = SubResource(\"fog_m{k}\")\n", num(at.x), num(at.y), num(at.z), match f.kind() { 1 => 0, 2 => 2, 3 => 1, _ => 3 });
        if f.blocks { nodes += &format!("\n[node name=\"Body\" type=\"StaticBody3D\" parent=\"{n}\"]\n\n[node name=\"Shape\" type=\"CollisionShape3D\" parent=\"{n}/Body\"]\nshape = SubResource(\"fog_s{k}\")\n"); }
        k += 2;
    }
    (subs, nodes, k)
}
/// The environment for a Unity `.kiln.json`.
pub fn env_json(e: &Env) -> Value {
    let uf = e.unity_fog();
    json!({"skyTop": e.sky.top, "skyHorizon": e.sky.horizon, "skyGround": e.sky.ground, "ambient": e.ambient, "ambientEnergy": e.ambient_energy, "fog": uf.0, "fogMode": uf.1, "fogColor": uf.2, "fogNear": e.fog.near, "fogFar": e.fog.far, "fogDensity": uf.3,
        "sun": e.sun.on, "sunColor": e.sun.color, "sunEnergy": e.sun.energy, "sunDir": crate::unity::to_unity_pos(e.sun_dir())})
}
/// Environment only, for WORLD's own export button.
pub fn unity_env_doc(scene: &BuildScene, p: crate::unity::Pipeline) -> Value { json!({"kind": "environment", "name": format!("{}_env", slug(&scene.name)), "pipeline": p.key(), "hasEnv": true, "env": env_json(&scene.env), "settings": crate::unity::unity_props(&["RenderSettings"], &scene.env.extra), "volume": if p == crate::unity::Pipeline::Urp { crate::unity::unity_props(crate::unity::unity_table::VOLUME, &scene.env.extra) } else { vec![] }}) }
fn uniform_props(l: &[(String, crate::tabs::shaders::GodotValue)]) -> Vec<Value> {
    use crate::tabs::shaders::GodotValue as V;
    l.iter().map(|(n, v)| match v { V::Float(f) => json!({"name": n, "type": "float", "v": [f]}), V::Int(i) => json!({"name": n, "type": "int", "v": [i]}), V::Vec2(a) => json!({"name": n, "type": "vector", "v": a}), V::Color(c) => json!({"name": n, "type": "color", "v": c}) }).collect()
}
/// The Unity material description of a Build material. `shader` / `tex` are paths relative to the `.kiln.json`.
pub fn unity_material(m: &Material, tex: Option<&str>, shader: Option<&str>, props: Vec<Value>) -> Value {
    let alpha = match m.alpha { AlphaMode::Opaque => "opaque", AlphaMode::Cutout => "cutout", AlphaMode::Blend => "blend" };
    json!({"name": slug(&m.name), "shader": shader.unwrap_or(""), "tex": tex.unwrap_or(""), "color": m.color, "unlit": m.unlit, "alpha": alpha, "cutoff": m.cutoff, "doubleSided": m.double_sided, "emissive": [m.emissive[0], m.emissive[1], m.emissive[2], m.emissive_strength], "roughness": m.roughness, "metallic": m.metallic, "props": props})
}
pub fn anim_props(g: &crate::texgen::anim::Graph) -> Vec<Value> {
    vec![json!({"name": "glow_color", "type": "color", "v": [g.glow[0] as f32 / 255.0, g.glow[1] as f32 / 255.0, g.glow[2] as f32 / 255.0]}), json!({"name": "flip_cols", "type": "float", "v": [g.cols.max(1)]}), json!({"name": "flip_rows", "type": "float", "v": [g.rows.max(1)]})]
}
/// Files of a Unity bundle: `<name>.glb`, `<name>.kiln.json` (Kiln's editor scripts build `<name>.prefab` from it), shaders, textures and sounds.
pub fn unity_bundle(scene: &BuildScene, shared: &Shared, pipe: crate::unity::Pipeline) -> Result<Vec<(String, Vec<u8>)>> {
    if let Some(s) = scene.with_modifiers(true) { return unity_bundle(&s, shared, pipe); }
    use crate::tabs::shaders::{generate_godot_shader, godot_uniforms}; use crate::unity::{shader, to_unity_pos, to_unity_rot};
    // fog walls are read from the full scene; everything below works on the scene without them, like the .glb does
    let (world, vis) = (scene.world_matrices(), scene.effective_visible()); let mut used: HashSet<String> = HashSet::new(); let mut fogs = vec![];
    for (i, o) in scene.objects.iter().enumerate() { let Some(f) = &o.fog else { continue }; if !vis[i] || o.mesh.verts.is_empty() { continue; }
        let (mn, mx) = BuildScene::local_bounds(o); let (s, r, _) = world[i].to_scale_rotation_translation(); let size = ((mx - mn) * s).abs().max(Vec3::splat(0.01)); let at = world[i].transform_point3((mn + mx) * 0.5);
        let base = slug(&o.name); let (mut n, mut c) = (base.clone(), 1); while !used.insert(n.clone()) { c += 1; n = format!("{base}_{c}"); }
        fogs.push(json!({"name": n, "pos": to_unity_pos(at), "rot": to_unity_rot(r), "size": size.to_array(), "color": f.color, "density": f.density, "edge": f.edge, "shape": f.kind(), "emission": f.emission, "falloff": f.height_falloff, "blocks": f.blocks})); }
    let scene_full = scene; let names_full = plain_names(scene);
    let stripped = without_fog_for(scene, true); let scene = stripped.as_ref().unwrap_or(scene); let base = slug(&scene.name);
    let mut files = vec![(format!("{base}.glb"), export_glb_plain(scene, shared)?)]; let names = plain_names(scene);
    let colliders: Vec<Value> = scene.objects.iter().filter(|o| o.is_mesh() && o.collision != Collision::None && !o.mesh.faces.is_empty()).map(|o| json!({"node": names[&o.id], "convex": o.collision.convex(), "only": o.collision.role() == 2})).collect();
    let (_, shaders) = crate::tabs::shaders::published_shaders(); let mut mats = vec![]; let mut custom: HashSet<MatId> = HashSet::new(); let mut seen = HashSet::new();
    for m in &scene.materials { let Some(kind) = custom_kind(m, &shaders) else { continue }; custom.insert(m.id);
        let t = m.tex.and_then(|t| shared.texture(t)); let tex = t.map(|t| format!("textures/{}.png", slug(&t.name)));
        if let (Some(t), Some(p)) = (t, &tex) { if seen.insert(p.clone()) { files.push((p.clone(), png(t.w, t.h, &t.rgba)?)); } }
        let (path, props) = match &kind {
            CustomKind::Shader(sd) => { let n = slug(&sd.name); let p = format!("shaders/{n}.shader"); if seen.insert(p.clone()) { files.push((p.clone(), shader::spatial(&generate_godot_shader(sd), &n, pipe).into_bytes())); } (p, uniform_props(&godot_uniforms(sd))) }
            CustomKind::Anim(g) => { let n = format!("{}_anim", slug(&m.name)); let p = format!("shaders/{n}.shader"); if seen.insert(p.clone()) { files.push((p.clone(), shader::spatial(&g.godot_shader(&m.name).unwrap_or_default(), &n, pipe).into_bytes())); } (p, anim_props(g)) } };
        mats.push(unity_material(m, tex.as_deref(), Some(&path), props)); }
    // plain materials with extra settings become real materials too
    for m in &scene.materials { if custom.contains(&m.id) || (m.engine.is_empty() && m.links.is_empty()) { continue; } custom.insert(m.id); let t = m.tex.and_then(|t| shared.texture(t)); let tex = t.map(|t| format!("textures/{}.png", slug(&t.name)));
        if let (Some(t), Some(p)) = (t, &tex) { if seen.insert(p.clone()) { files.push((p.clone(), png(t.w, t.h, &t.rgba)?)); } }
        let props: Vec<Value> = crate::unity::unity_props(&["Material"], &m.engine).into_iter().map(|mut v| { v["type"] = json!("float"); v }).collect(); let mut props = props; props.extend(crate::unity::unity_links(&["Material"], &m.links, shared, &mut files)); mats.push(unity_material(m, tex.as_deref(), None, props)); }
    let mut node_props: Vec<Value> = vec![]; for o in &scene.objects { let n = names[&o.id].clone(); let mut l = crate::unity::unity_props(&["Light", "Camera", "Renderer"], &o.engine); l.extend(crate::unity::unity_links(&["Light"], &o.links, shared, &mut files)); for mut v in l { v["node"] = json!(n.clone()); node_props.push(v); } }
    let mut volume = if pipe == crate::unity::Pipeline::Urp { crate::unity::unity_props(crate::unity::unity_table::VOLUME, &scene.env.extra) } else { vec![] }; if pipe == crate::unity::Pipeline::Urp { volume.extend(crate::unity::unity_links(crate::unity::unity_table::VOLUME, &scene.env.links, shared, &mut files)); }
    let panorama = if scene.env.sky_panorama { crate::unity::unity_links(&["PanoramaSkyMaterial"], &scene.env.links, shared, &mut files).first().and_then(|v| v["path"].as_str().map(String::from)).unwrap_or_default() } else { String::new() };
    let mut overrides = vec![];
    for o in scene.objects.iter().filter(|o| o.is_mesh() && !o.mesh.faces.is_empty()) { for (mid, slot) in surface_of(&o.mesh) { if custom.contains(&mid) { if let Some(m) = scene.mat(mid) { overrides.push(json!({"node": names[&o.id], "slot": slot, "material": slug(&m.name)})); } } } }
    let table = crate::sfx::godot_table(&sfx_clips(scene), &sfx_folder(scene)); let clips: Vec<(String, bool)> = scene.anims.iter().map(|a| { let n = a.export_name(); (n.trim_end_matches("-loop").to_string(), n.ends_with("-loop")) }).collect();
    if let Some((_, sf)) = &table { files.extend(sf.iter().cloned()); }
    let mut ent_files = vec![]; let ents = super::entities::unity_records(scene_full, &names_full, &mut ent_files); files.extend(ent_files);
    let doc = json!({"kind": "level", "name": base, "pipeline": pipe.key(), "glb": format!("{base}.glb"), "sfxFolder": sfx_folder(scene), "hasEnv": scene.export_env, "env": env_json(&scene.env), "colliders": colliders, "materials": mats, "overrides": overrides, "fogs": fogs, "settings": if scene.export_env { crate::unity::unity_props(&["RenderSettings"], &scene.env.extra) } else { vec![] }, "volume": volume, "panorama": panorama, "nodeProps": node_props, "clips": crate::unity::clip_events(table.as_ref().map(|t| &t.0), &clips), "entities": ents, "bakeGI": scene_full.bake_gi});
    files.push((format!("{base}.kiln.json"), serde_json::to_vec_pretty(&doc)?));
    Ok(files)
}
/// The folder and engine a bundle export is for, as a Godot or Unity bundle.
pub fn engine_bundle(scene: &BuildScene, shared: &Shared, dir: &std::path::Path) -> Result<Vec<(String, Vec<u8>)>> {
    if let Some(s) = scene.with_modifiers(true) { return engine_bundle(&s, shared, dir); }
    match crate::unity::pipeline() { Some(p) => unity_bundle(scene, shared, p), None => godot_bundle(scene, shared, &crate::export::res_path(dir)) }
}
pub fn godot_bundle(scene: &BuildScene, shared: &Shared, res: &str) -> Result<Vec<(String, Vec<u8>)>> {
    if let Some(s) = scene.with_modifiers(true) { return godot_bundle(&s, shared, res); }
    let (fog_subs, fog_tscn, fog_n) = fog_nodes(scene); let full = scene; let (fog_subs_extra, extra_n); let stripped = without_fog(scene); let scene = stripped.as_ref().unwrap_or(scene);
    // the project root is "res://": joined as "res:/" + "/name" (a plain trim would give "res:///name")
    let res = { let r = res.trim_end_matches('/'); if r == "res:" { "res:/" } else { r } };
    let (mut sprite_files, mut sprite_ext) = (vec![], vec![]); let sprite_tscn = super::sprite::godot_nodes(full, shared, res, &mut sprite_files, &mut sprite_ext);
    let base = slug(&scene.name); let mut files = vec![(format!("{base}.glb"), export_glb(scene, shared)?)];
    let (_, shaders) = crate::tabs::shaders::published_shaders(); let (mstem, tstem) = (mat_stems(scene), tex_stems(scene, shared)); let mut seen_file = HashSet::new(); let mut custom_mats: Vec<&Material> = vec![];
    // materials on painted faces need a .tres too: Godot's glTF import never uses vertex colours as albedo
    let painted: HashSet<MatId> = scene.objects.iter().filter(|o| o.is_mesh()).flat_map(|o| o.mesh.faces.iter().filter(|f| f.c.as_ref().is_some_and(|c| c.iter().any(|v| v.iter().any(|x| (*x - 1.0).abs() > 1e-3)))).filter_map(|f| f.m)).collect();
    for m in &scene.materials { if custom_kind(m, &shaders).is_none() && m.engine.is_empty() && m.links.is_empty() && !painted.contains(&m.id) { continue; }
        let t = m.tex.and_then(|t| shared.texture(t).map(|x| (t, x))).map(|(id, x)| { let rel = format!("textures/{}.png", tstem[&id]); if seen_file.insert(rel.clone()) { files.push((rel.clone(), png(x.w, x.h, &x.rgba).unwrap_or_default())); files.push((format!("{rel}.import"), png_import(res, &rel).into_bytes())); } rel });
        let (tres, extra) = material_godot(m, shared, &shaders, res, t.as_deref(), &mstem[&m.id], None); for (n, b) in extra { if seen_file.insert(n.clone()) { files.push((n, b)); } }
        files.push((format!("materials/{}.tres", mstem[&m.id]), tres.into_bytes())); custom_mats.push(m); }
    // volumes only: global density 0 keeps the rest of the level clear
    let vol = if fog_n > 0 && !scene.env.vol.on { "\nvolumetric_fog_enabled = true\nvolumetric_fog_density = 0.0\n" } else { "" }; if scene.export_env { let t = env_tres_files(&scene.env, shared, res, &mut files); files.push((format!("{base}_env.tres"), format!("{t}{vol}").into_bytes())); } files.push(("kiln_post_import.gd".into(), POST_IMPORT.as_bytes().to_vec()));
    // clip sounds: the audio files plus the runtime script on the scene root (it finds the Kiln_SFX table and the AnimationPlayer)
    let sfx = crate::sfx::godot_table(&sfx_clips(scene), &sfx_folder(scene)).map(|t| t.1);
    if let Some(sf) = &sfx { files.extend(sf.iter().cloned()); files.push(("kiln_fx.gd".into(), crate::export::KILN_FX_SCRIPT.as_bytes().to_vec())); }
    let mut ext = vec![format!("[ext_resource type=\"PackedScene\" path=\"{res}/{base}.glb\" id=\"1\"]")]; if scene.export_env { ext.push(format!("[ext_resource type=\"Environment\" path=\"{res}/{base}_env.tres\" id=\"2\"]")); }
    let mut mat_ids: HashMap<MatId, String> = HashMap::new(); for (i, m) in custom_mats.iter().enumerate() { mat_ids.insert(m.id, format!("m{i}")); ext.push(format!("[ext_resource type=\"Material\" path=\"{res}/materials/{}.tres\" id=\"m{i}\"]", mstem[&m.id])); }
    if sfx.is_some() { ext.push(format!("[ext_resource type=\"Script\" path=\"{res}/kiln_fx.gd\" id=\"s\"]")); }
    let e = &scene.env; let mut nodes = format!("[node name=\"{base}\" type=\"Node3D\"]\n{}\n[node name=\"Level\" parent=\".\"{} instance=ExtResource(\"1\")]\n", if sfx.is_some() { "script = ExtResource(\"s\")\n" } else { "" }, if full.nav.is_some() { " groups=[\"kiln_nav\"]" } else { "" });
    let (mut overridden, mut editable) = (false, "");
    let gpaths = godot_paths(scene);
    for o in &scene.objects { if o.is_mesh() && (o.mesh.faces.is_empty() || o.collision == Collision::ColOnly || o.collision == Collision::ConvColOnly) { continue; }
        let props = crate::unity::godot_lines(match (&o.light, &o.cam) { (Some(l), _) => match l.kind { LightKind::Omni => &["Light3D", "OmniLight3D"][..], LightKind::Spot => &["Light3D", "SpotLight3D"][..], _ => &["Light3D", "DirectionalLight3D"][..] }, (_, Some(_)) => &["Camera3D"][..], _ => &["GeometryInstance3D"][..] }, &o.engine);
        let surf = surface_of(&o.mesh); let mut ov: Vec<String> = { let mut v: Vec<(usize, &String)> = surf.iter().filter_map(|(m, k)| mat_ids.get(m).map(|id| (*k, id))).collect(); v.sort(); v.into_iter().map(|(k, id)| format!("surface_material_override/{k} = ExtResource(\"{id}\")")).collect() };
        if !props.is_empty() { ov.push(props.trim_end().to_string()); }
        { let c: &[&str] = if o.light.is_some() { &["Light3D"] } else if o.cam.is_some() { &["Camera3D"] } else { &["GeometryInstance3D"] }; let l = crate::unity::godot_links(c, &o.links, shared, res, &mut files, &mut ext); if !l.is_empty() { ov.push(l.trim_end().to_string()); } }
        if ov.is_empty() { continue; }
        let Some(gp) = gpaths.get(&o.id) else { continue }; let (dir, leaf) = match gp.rsplit_once('/') { Some((d, l)) => (format!("Level/{d}"), l.to_string()), None => ("Level".to_string(), gp.clone()) };
        nodes += &format!("\n[node name=\"{leaf}\" parent=\"{dir}\"]\n{}\n", ov.join("\n")); overridden = true; }
    if overridden { editable = "\n[editable path=\"Level\"]\n"; }
    let cam_attr = crate::unity::godot_lines(&["CameraAttributesPractical"], &e.extra); let cam_sub = if scene.export_env && !cam_attr.is_empty() { format!("[sub_resource type=\"CameraAttributesPractical\" id=\"cam_attr\"]\n{cam_attr}\n") } else { String::new() };
    if scene.export_env { nodes += &format!("\n[node name=\"WorldEnvironment\" type=\"WorldEnvironment\" parent=\".\"]\nenvironment = ExtResource(\"2\")\n{}", if cam_sub.is_empty() { "" } else { "camera_attributes = SubResource(\"cam_attr\")\n" }); nodes += &crate::unity::godot_links(&["WorldEnvironment"], &e.links, shared, res, &mut files, &mut ext); }
    if scene.export_env && e.sun.on { let d = e.sun_dir(); let z = -d.normalize(); let x = Vec3::Y.cross(z).normalize_or_zero(); let y = z.cross(x);
        nodes += &format!("\n[node name=\"Sun\" type=\"DirectionalLight3D\" parent=\".\"]\ntransform = Transform3D({}, 0, 10, 0)\nlight_color = {}\nlight_energy = {}\nshadow_enabled = true\n{}", [x.x, y.x, z.x, x.y, y.y, z.y, x.z, y.z, z.z].map(num).join(", "), col(e.sun.color), num(e.sun.energy), format!("{}{}", crate::unity::godot_lines(&["Light3D", "DirectionalLight3D"], &e.extra), crate::unity::godot_links(&["Light3D"], &e.links, shared, res, &mut files, &mut ext))); }
    nodes += &fog_tscn;
    nodes += &sprite_tscn; files.extend(sprite_files); ext.extend(sprite_ext);
    // gameplay entities (triggers, doors, pickups...), decals, navigation and baked lighting
    { let (e_ext, e_nodes, e_files) = super::entities::godot(full, res, "ke"); if let Some(x) = e_ext { ext.push(x); } nodes += &e_nodes; files.extend(e_files); }
    { let (x_subs, x_nodes, x_n, x_files, x_ext) = super::terrain::godot_extras(full, shared, res); fog_subs_extra = x_subs; extra_n = x_n; nodes += &x_nodes; files.extend(x_files); ext.extend(x_ext); }
    nodes += editable;   // a scene that changes nodes inside an instance marks that instance's children editable
    files.push((format!("{base}.glb.import"), glb_import(res, &base, full.bake_gi).into_bytes()));
    files.push((format!("{base}.tscn"), format!("[gd_scene load_steps={} format=3]\n\n{}\n\n{fog_subs}{fog_subs_extra}{cam_sub}{nodes}", ext.len() + fog_n + extra_n + 1 + !cam_sub.is_empty() as usize, ext.join("\n")).into_bytes()));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// ANIMATE clip sounds go into the bundle: the audio file, the runtime script on the scene root, and the event table in the .glb.
    #[test] fn bundle_carries_clip_sounds() {
        let mut s = BuildScene::default(); s.name = "lvl".into(); let sh = Shared::default(); let id = s.add_mesh_object("Box", make_box(1.0, 1.0, 1.0));
        let sid = crate::sfx::bank().add_pcm("door", &crate::sfx::Pcm { data: vec![0.1; 441], rate: 44100.0 });
        let mut a = crate::tabs::animate::clip::Anim::new(1, "Open"); a.tracks.insert(id, Default::default()); a.sfx.push(crate::sfx::SfxEvent { id: 1, t: 0.5, sound: sid, vol: 1.0, pitch: 0.0, rand: 0.0 }); s.anims.push(a);
        let files = godot_bundle(&s, &sh, "res://levels/lvl").unwrap(); let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
        assert!(names.contains(&"kiln_fx.gd") && names.iter().any(|n| n.starts_with("lvl_sfx/door_")), "{names:?}");
        let tscn = String::from_utf8(files.iter().find(|f| f.0 == "lvl.tscn").unwrap().1.clone()).unwrap(); assert!(tscn.contains("script = ExtResource(\"s\")") && tscn.contains("res://levels/lvl/kiln_fx.gd"));
        assert!(crate::export::glb_needs_script(&files[0].1));
        // the plain glTF for other apps: no Kiln markers, no Godot naming hints
        { let o = s.obj_mut(id).unwrap(); o.collision = Collision::Trimesh; }
        let plain = export_glb_plain(&s, &sh).unwrap(); let txt = String::from_utf8_lossy(&plain);
        assert!(!crate::export::glb_needs_script(&plain), "kiln markers"); assert!(!txt.contains("-col"), "col hint"); assert!(!txt.contains("-loop"), "loop hint");
    }
    #[test] fn glb_roundtrip_parses() {
        let mut s = BuildScene::default(); let mut sh = Shared::default(); let t = sh.add_texture("chk", 2, 2, vec![255; 16]); let m = s.new_material("m", Some(t));
        let id = s.add_mesh_object("Floor", make_box(2.0, 1.0, 2.0)); { let o = s.obj_mut(id).unwrap(); for f in o.mesh_mut().faces.iter_mut() { f.m = Some(m); } o.collision = Collision::Trimesh; }
        let l = s.add_object("Lamp", ObjKind::Light); s.obj_mut(l).unwrap().light = Some(Light::default()); s.set_parent(l, Some(id));
        let c = s.add_object("Cam", ObjKind::Camera); s.obj_mut(c).unwrap().cam = Some(CameraData::default());
        let glb = export_glb(&s, &sh).unwrap(); assert_eq!(&glb[0..4], b"glTF"); let jl = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize; let j: Value = serde_json::from_slice(&glb[20..20 + jl]).unwrap();
        assert_eq!(j["nodes"][0]["name"], "Floor"); assert_eq!(j["nodes"][1]["name"], "Floor-col"); assert!(j["nodes"][1]["translation"].is_null(), "a collision mesh with children: the transform sits on a plain parent"); assert_eq!(j["meshes"][0]["primitives"].as_array().unwrap().len(), 1); assert_eq!(j["accessors"][0]["count"], 36); assert!(j["cameras"].is_array() && j["extensions"]["KHR_lights_punctual"]["lights"].is_array());
        assert_eq!(j["nodes"][0]["children"], json!([1, 2]));
    }
}
