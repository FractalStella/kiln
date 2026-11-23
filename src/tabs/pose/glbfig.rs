use super::*;
use serde_json::{json, Value};

const BONES: [&str; 17] = ["Hips", "Spine", "Chest", "Neck", "Head", "LeftUpperArm", "LeftLowerArm", "LeftHand", "RightUpperArm", "RightLowerArm", "RightHand", "LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot"];
const VRM_BONES: [&str; 17] = ["hips", "spine", "chest", "neck", "head", "leftUpperArm", "leftLowerArm", "leftHand", "rightUpperArm", "rightLowerArm", "rightHand", "leftUpperLeg", "leftLowerLeg", "leftFoot", "rightUpperLeg", "rightLowerLeg", "rightFoot"];

struct Bin { data: Vec<u8>, views: Vec<Value>, accs: Vec<Value> }
impl Bin {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize { while self.data.len() % 4 != 0 { self.data.push(0); } let off = self.data.len(); self.data.extend_from_slice(bytes); let mut v = json!({"buffer": 0, "byteOffset": off, "byteLength": bytes.len()}); if let Some(t) = target { v["target"] = json!(t); } self.views.push(v); self.views.len() - 1 }
    fn acc(&mut self, bytes: &[u8], target: Option<u32>, comp: u32, count: usize, ty: &str, minmax: Option<([f32; 3], [f32; 3])>, normalized: bool) -> usize {
        let bv = self.view(bytes, target); let mut a = json!({"bufferView": bv, "componentType": comp, "count": count, "type": ty}); if normalized { a["normalized"] = json!(true); }
        if let Some((lo, hi)) = minmax { a["min"] = json!(lo); a["max"] = json!(hi); } self.accs.push(a); self.accs.len() - 1
    }
    fn f32s(&mut self, v: &[f32], target: Option<u32>, count: usize, ty: &str, mm: Option<([f32; 3], [f32; 3])>) -> usize { let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect(); self.acc(&b, target, 5126, count, ty, mm, false) }
}
fn lin(c: [f32; 3]) -> [f32; 3] { c.map(|x| x.powf(2.2)) }
fn bounds(v: &[Vec3]) -> ([f32; 3], [f32; 3]) { let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)); for p in v { lo = lo.min(*p); hi = hi.max(*p); } (lo.into(), hi.into()) }

struct Prim { name: String, v: Vec<Vec3>, n: Vec<Vec3>, col: Option<Vec<[f32; 3]>>, base: [f32; 3], w: Vec<[(u8, f32); 3]>, idx: Option<Vec<u32>>, double: bool }

/// A skinned glTF (GLB bytes) of the figure: skeleton, body, clothes, hair. The figure is exported in a T-pose with its proportions baked in, standing on the floor.
pub fn build(p: &Prop, vrm: bool, name: &str) -> Result<Vec<u8>, String> { build_inner(p, vrm, name, None) }

/// The same figure with an animation: one rotation channel per bone (and hips translation) sampled from the keyframed poses.
pub fn build_clip(p: &Prop, vrm: bool, name: &str, clip_name: &str, keys: &clips::Keys) -> Result<Vec<u8>, String> {
    let k = clips::clean(keys); if k.is_empty() { return Err("Add at least one key first".into()); } build_inner(p, vrm, name, Some((clip_name, k)))
}

fn build_inner(p: &Prop, vrm: bool, name: &str, clip: Option<(&str, clips::Keys)>) -> Result<Vec<u8>, String> {
    let h = body_of(p).ok_or("This figure has no body to export")?;
    let mut q = p.clone(); q.pos = [0.0; 3]; q.rot = [0.0; 3]; q.pose = vec![[0.0; 3]; 17]; for (j, e) in preset(2) { q.pose[j] = e; }
    let (wp, m) = human_mats(&q, h); let rest = bulged(&q, h);
    let skin_v = |x: &Vec3, w: &[(u8, f32); 3]| w.iter().filter(|a| a.1 > 0.0).fold(Vec3::ZERO, |acc, (b, wt)| acc + m[*b as usize].transform_point3(*x) * *wt);
    let skin_n = |x: &Vec3, w: &[(u8, f32); 3]| w.iter().filter(|a| a.1 > 0.0).fold(Vec3::ZERO, |acc, (b, wt)| acc + Mat3::from_mat4(m[*b as usize]) * *x * *wt).normalize_or_zero();
    let body_v: Vec<Vec3> = rest.iter().enumerate().map(|(i, x)| skin_v(x, &h.w[i])).collect(); let body_n = normals(&body_v, &h.t);
    let dy = -body_v.iter().map(|v| v.y).fold(f32::MAX, f32::min); let shift = Mat4::from_translation(Vec3::new(0.0, dy, 0.0));
    let base = rgbf(q.color); let plain = q.color == [255, 255, 255];
    let mut prims: Vec<Prim> = vec![];
    { let own = h.cols.is_some(); let mut vc: Vec<([f32; 3], f32)> = vec![([0.0; 3], 0.0); rest.len()];
      if let Some(cols) = &h.cols { for (k, t) in h.t.iter().enumerate() { let b0 = { let o = rgbf(cols[k]); if plain { o } else { [0, 1, 2].map(|i| o[i] * base[i]) } }; for i in t { let e = &mut vc[*i as usize]; for a in 0..3 { e.0[a] += b0[a]; } e.1 += 1.0; } } }
      let v: Vec<Vec3> = body_v.iter().map(|x| *x + Vec3::new(0.0, dy, 0.0)).collect(); let col = if own { Some(vc.iter().map(|(c, n)| lin(if *n > 0.0 { c.map(|x| x / n) } else { base })).collect()) } else { None };
      prims.push(Prim { name: "body".into(), v, n: body_n.clone(), col, base: if own { [1.0; 3] } else { lin(base) }, w: h.w.clone(), idx: Some(h.t.iter().flatten().copied().collect()), double: false }); }
    for pc in look::pieces(&q, h, &rest) {
        let v: Vec<Vec3> = pc.v.iter().zip(&pc.w).map(|(x, w)| skin_v(x, w) + Vec3::new(0.0, dy, 0.0)).collect(); let n: Vec<Vec3> = pc.n.iter().zip(&pc.w).map(|(x, w)| skin_n(x, w)).collect();
        prims.push(Prim { name: pc.name.into(), v, n, col: None, base: lin(pc.color), w: pc.w, idx: Some(pc.t.iter().flatten().copied().collect()), double: pc.double });
    }
    let mut bin = Bin { data: vec![], views: vec![], accs: vec![] }; let mut primitives = vec![]; let mut materials = vec![];
    for (mi, pr) in prims.iter().enumerate() {
        let n = pr.v.len(); let pos: Vec<f32> = pr.v.iter().flat_map(|p| p.to_array()).collect(); let nor: Vec<f32> = pr.n.iter().flat_map(|p| p.to_array()).collect();
        let a_pos = bin.f32s(&pos, Some(34962), n, "VEC3", Some(bounds(&pr.v))); let a_nor = bin.f32s(&nor, Some(34962), n, "VEC3", None);
        let mut attrs = json!({"POSITION": a_pos, "NORMAL": a_nor});
        if let Some(c) = &pr.col { let cv: Vec<f32> = c.iter().flat_map(|x| [x[0], x[1], x[2], 1.0]).collect(); attrs["COLOR_0"] = json!(bin.f32s(&cv, Some(34962), n, "VEC4", None)); }
        let mut jb = vec![]; let mut wb = vec![]; for w in &pr.w { let mut ws = [0.0f32; 4]; let mut js = [0u8; 4]; let mut tot = 0.0; for (k, (b, wt)) in w.iter().enumerate() { if *wt > 0.0 { js[k] = *b; ws[k] = *wt; tot += wt; } } if tot <= 0.0 { ws[0] = 1.0; } else { for x in &mut ws { *x /= tot; } } jb.extend_from_slice(&js); wb.extend(ws); }
        attrs["JOINTS_0"] = json!(bin.acc(&jb, Some(34962), 5121, n, "VEC4", None, false)); attrs["WEIGHTS_0"] = json!(bin.f32s(&wb, Some(34962), n, "VEC4", None));
        let mut prim = json!({"attributes": attrs, "material": mi});
        if let Some(ix) = &pr.idx { let ib: Vec<u8> = ix.iter().flat_map(|i| i.to_le_bytes()).collect(); prim["indices"] = json!(bin.acc(&ib, Some(34963), 5125, ix.len(), "SCALAR", None, false)); }
        primitives.push(prim); materials.push(json!({"name": pr.name, "pbrMetallicRoughness": {"baseColorFactor": [pr.base[0], pr.base[1], pr.base[2], 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.85}, "doubleSided": pr.double}));
    }
    let w_final: Vec<Mat4> = wp.iter().map(|w| shift * *w).collect();
    let mut nodes: Vec<Value> = vec![]; let mut kids: Vec<Vec<usize>> = vec![vec![]; 17];
    for j in 0..17 { let par = J[j].0; if par >= 0 { kids[par as usize].push(j); } }
    for j in 0..17 { let local = if J[j].0 < 0 { w_final[j] } else { w_final[J[j].0 as usize].inverse() * w_final[j] }; let (s, r, t) = local.to_scale_rotation_translation();
        let mut nd = json!({"name": BONES[j], "translation": t.to_array(), "rotation": [r.x, r.y, r.z, r.w], "scale": s.to_array()}); if !kids[j].is_empty() { nd["children"] = json!(kids[j]); } nodes.push(nd); }
    let ibm: Vec<f32> = w_final.iter().flat_map(|w| w.inverse().to_cols_array()).collect(); let a_ibm = bin.f32s(&ibm, None, 17, "MAT4", None);
    nodes.push(json!({"name": if name.is_empty() { "Character" } else { name }, "mesh": 0, "skin": 0}));
    let mut animations = vec![];
    if let Some((cname, keys)) = &clip {
        let times: Vec<f32> = keys.iter().map(|k| k.0).collect(); let t_acc = bin.f32s(&times, None, times.len(), "SCALAR", Some(([times[0], 0.0, 0.0], [*times.last().unwrap(), 0.0, 0.0])));
        let locals: Vec<Vec<(Quat, Vec3)>> = keys.iter().map(|(_, pose)| { let mut qk = q.clone(); qk.pose = pose.clone(); qk.pose.resize(17, [0.0; 3]); let (wk, _) = human_mats(&qk, h); let wf: Vec<Mat4> = wk.iter().map(|w| shift * *w).collect();
            (0..17).map(|j| { let l = if J[j].0 < 0 { wf[j] } else { wf[J[j].0 as usize].inverse() * wf[j] }; let (_, r, t) = l.to_scale_rotation_translation(); (r, t) }).collect() }).collect();
        let mut samplers = vec![]; let mut channels = vec![];
        for j in 0..17 {
            let mut qs: Vec<Quat> = locals.iter().map(|l| l[j].0).collect(); for i in 1..qs.len() { if qs[i].dot(qs[i - 1]) < 0.0 { qs[i] = -qs[i]; } }
            let vals: Vec<f32> = qs.iter().flat_map(|r| [r.x, r.y, r.z, r.w]).collect(); let a = bin.f32s(&vals, None, qs.len(), "VEC4", None);
            samplers.push(json!({"input": t_acc, "output": a, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": j, "path": "rotation"}}));
        }
        let tv: Vec<f32> = locals.iter().flat_map(|l| l[0].1.to_array()).collect(); let ta = bin.f32s(&tv, None, locals.len(), "VEC3", None);
        samplers.push(json!({"input": t_acc, "output": ta, "interpolation": "LINEAR"})); channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": 0, "path": "translation"}}));
        animations.push(json!({"name": if cname.is_empty() { "Clip" } else { *cname }, "samplers": samplers, "channels": channels}));
    }
    let mut doc = json!({"asset": {"version": "2.0", "generator": "Kiln"}, "scene": 0, "scenes": [{"nodes": [0, 17]}], "nodes": nodes, "meshes": [{"name": "Body", "primitives": primitives}], "materials": materials,
        "skins": [{"name": "Armature", "joints": (0..17).collect::<Vec<_>>(), "inverseBindMatrices": a_ibm, "skeleton": 0}], "accessors": bin.accs, "bufferViews": bin.views, "buffers": [{"byteLength": bin.data.len()}]});
    if !animations.is_empty() { doc["animations"] = json!(animations); }
    if vrm {
        let mut hb = serde_json::Map::new(); for (i, b) in VRM_BONES.iter().enumerate() { hb.insert((*b).to_string(), json!({"node": i})); }
        doc["extensionsUsed"] = json!(["VRMC_vrm"]);
        doc["extensions"] = json!({"VRMC_vrm": {"specVersion": "1.0", "meta": {"name": if name.is_empty() { "Character" } else { name }, "version": "1.0", "authors": ["Kiln"], "licenseUrl": "https://vrm.dev/licenses/1.0/", "avatarPermission": "onlyAuthor", "commercialUsage": "personalNonProfit", "creditNotation": "required", "modification": "prohibited"}, "humanoid": {"humanBones": Value::Object(hb)}}});
    }
    let mut js = serde_json::to_vec(&doc).map_err(|e| e.to_string())?; while js.len() % 4 != 0 { js.push(b' '); } let mut bd = bin.data; while bd.len() % 4 != 0 { bd.push(0); }
    let mut out = Vec::with_capacity(28 + js.len() + bd.len()); out.extend_from_slice(b"glTF"); out.extend_from_slice(&2u32.to_le_bytes()); out.extend_from_slice(&((12 + 8 + js.len() + 8 + bd.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes()); out.extend_from_slice(b"JSON"); out.extend_from_slice(&js); out.extend_from_slice(&(bd.len() as u32).to_le_bytes()); out.extend_from_slice(b"BIN\0"); out.extend_from_slice(&bd);
    Ok(out)
}

#[cfg(test)]
mod clip_tests {
    use super::*;
    #[test] fn animated_export_has_one_clip_with_moving_arms() {
        let p = figure_prop(1, 0.0, 0.0); let mut a = vec![[0.0f32; 3]; 17]; let mut b = a.clone(); for (j, e) in preset(2) { a[j] = e; } b[5] = [0.0, 0.0, 5.0]; b[8] = [0.0, 0.0, -5.0];
        let keys: clips::Keys = vec![(0.0, a), (1.5, b)]; let g = build_clip(&p, false, "T", "wave", &keys).expect("export"); let gl = gltf::Gltf::from_slice(&g).expect("loads again"); let blob = gl.blob.clone().unwrap(); let doc = gl.document;
        assert_eq!(doc.animations().count(), 1); let an = doc.animations().next().unwrap(); assert_eq!(an.name(), Some("wave")); assert_eq!(an.channels().count(), 18);
        let ch = an.channels().find(|c| c.target().node().name() == Some("LeftUpperArm") && matches!(c.target().property(), gltf::animation::Property::Rotation)).unwrap(); let r = ch.reader(|_| Some(&blob[..])); let t: Vec<f32> = r.read_inputs().unwrap().collect(); assert_eq!(t, vec![0.0, 1.5]);
        let gltf::animation::util::ReadOutputs::Rotations(rot) = r.read_outputs().unwrap() else { panic!("rotations") }; let q: Vec<[f32; 4]> = rot.into_f32().collect(); let d: f32 = q[0].iter().zip(&q[1]).map(|(x, y)| (x - y).abs()).sum(); assert!(d > 0.2, "the arm must move: {d} {:?}", q);
        assert!(build_clip(&p, false, "T", "x", &vec![]).is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn exports_a_valid_skinned_glb_and_vrm() {
        for fig in [1u8, 2, 3] {
            let mut p = figure_prop(fig, 0.0, 0.0); p.look.hair_style = 4; p.look.eyes_on = true; p.look.top = 3; p.look.bottom = 3; p.look.shoes = 2;
            let g = build(&p, true, "Test").expect("export"); let gl = gltf::Gltf::from_slice(&g).expect("the exported glb must load again"); let blob = gl.blob.clone().expect("bin chunk"); let doc = gl.document;
            assert_eq!(doc.skins().count(), 1); assert_eq!(doc.skins().next().unwrap().joints().count(), 17); let prims: usize = doc.meshes().map(|m| m.primitives().count()).sum(); assert!(prims >= 6, "figure {fig}: {prims} primitives");
            let mut verts = 0; for m in doc.meshes() { for pr in m.primitives() { let r = pr.reader(|_| Some(&blob[..])); verts += r.read_positions().map(|p| p.count()).unwrap_or(0); assert!(r.read_joints(0).is_some() && r.read_weights(0).is_some()); } } assert!(verts > 2000, "{verts}");
            let txt = std::str::from_utf8(&g[20..20 + u32::from_le_bytes(g[12..16].try_into().unwrap()) as usize]).unwrap(); assert!(txt.contains("VRMC_vrm") && txt.contains("\"leftUpperArm\"") && txt.contains("\"rightFoot\""));
        }
    }
}

#[cfg(test)]
mod sample {
    use super::*;
    #[test] #[ignore] fn write_sample() {
        let Ok(dir) = std::env::var("KILN_EXPORT_OUT") else { return };
        for (fig, name, hair, top, bottom, shoes) in [(1u8, "woman", 4u8, 3u8, 3u8, 2u8), (2, "man", 2, 1, 2, 1)] { let mut p = figure_prop(fig, 0.0, 0.0); p.look.hair_style = hair; p.look.hair = [120, 70, 40]; p.look.eyes_on = true; p.look.top = top; p.look.bottom = bottom; p.look.shoes = shoes; std::fs::write(format!("{dir}/{name}.glb"), build(&p, true, name).unwrap()).unwrap(); }
    }
}

#[cfg(test)]
mod debug_counts {
    use super::*;
    #[test] #[ignore] fn counts() {
        let mut p = figure_prop(1, 0.0, 0.0); p.look.top = 3; p.look.bottom = 2; p.look.shoes = 2; p.look.hair_style = 4;
        let h = body_of(&p).unwrap(); let rest = bulged(&p, h);
        let mut hist = [0usize; 17]; for d in &h.dom { hist[*d as usize] += 1; } eprintln!("dom histogram {:?} verts {} tris {}", hist, h.v.len(), h.t.len());
        eprintln!("jy {:?}", (0..17).map(|j| (j, (h.inv_bind[j].inverse().w_axis.y * 100.0).round() / 100.0)).collect::<Vec<_>>());
        for pc in look::pieces(&p, h, &rest) { eprintln!("{} tris {}", pc.name, pc.t.len()); }
    }
}

#[cfg(test)]
mod clip_sample {
    use super::*;
    #[test] #[ignore] fn write_clip_sample() { let Ok(d) = std::env::var("KILN_DUMP") else { return }; let p = figure_prop(1, 0.0, 0.0); let mut a = vec![[0.0f32; 3]; 17]; for (j, e) in preset(2) { a[j] = e; } let mut b = vec![[0.0f32; 3]; 17]; b[5] = [0.0, 0.0, 5.0]; b[8] = [0.0, 0.0, -5.0]; let g = build_clip(&p, false, "T", "lower", &vec![(0.0, a), (1.0, b)]).unwrap(); std::fs::create_dir_all(&d).unwrap(); std::fs::write(format!("{d}/clip.glb"), g).unwrap(); }
}
