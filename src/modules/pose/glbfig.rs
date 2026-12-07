use super::*;
use serde_json::{Value, json};

pub(crate) const BONES: [&str; 17] = [
    "Hips",
    "Spine",
    "Chest",
    "Neck",
    "Head",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
];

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
        normalized: bool,
    ) -> usize {
        let bv = self.view(bytes, target);
        let mut a = json!({"bufferView": bv, "componentType": comp, "count": count, "type": ty});
        if normalized {
            a["normalized"] = json!(true);
        }
        if let Some((lo, hi)) = minmax {
            a["min"] = json!(lo);
            a["max"] = json!(hi);
        }
        self.accs.push(a);
        self.accs.len() - 1
    }
    fn f32s(&mut self, v: &[f32], target: Option<u32>, count: usize, ty: &str, mm: Option<([f32; 3], [f32; 3])>) -> usize {
        let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.acc(&b, target, 5126, count, ty, mm, false)
    }
}
fn lin(c: [f32; 3]) -> [f32; 3] {
    c.map(|x| x.powf(2.2))
}
fn bounds(v: &[Vec3]) -> ([f32; 3], [f32; 3]) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in v {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    (lo.into(), hi.into())
}

struct Prim {
    name: String,
    v: Vec<Vec3>,
    n: Vec<Vec3>,
    col: Option<Vec<[f32; 3]>>,
    base: [f32; 3],
    w: Vec<[(u8, f32); 3]>,
    idx: Option<Vec<u32>>,
    double: bool,
    uv: Option<Vec<[f32; 2]>>,
    picture: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ExportOptions {
    pub bake: bool,
    pub fps: u32,
    pub smooth: bool,
    pub collision: bool,
    pub author: String,
    pub licence_url: String,
    pub avatar: String,
    pub commercial: String,
    pub modification: String,
    pub credit: bool,
    pub redistribute: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        ExportOptions {
            bake: false,
            fps: 30,
            smooth: false,
            collision: true,
            author: String::new(),
            licence_url: String::new(),
            avatar: "onlyAuthor".into(),
            commercial: "personalNonProfit".into(),
            modification: "prohibited".into(),
            credit: true,
            redistribute: false,
        }
    }
}

fn options_file() -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("pose").join("export.json"))
}

pub fn options() -> ExportOptions {
    options_file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn set_options(o: &ExportOptions) {
    if let Some(f) = options_file() {
        let _ = std::fs::create_dir_all(f.parent().unwrap_or(std::path::Path::new(".")));
        let _ = crate::util::files::save_file(f, serde_json::to_string_pretty(o).unwrap_or_default());
    }
}

/// A skinned glTF (GLB bytes) of the figure: skeleton, body, clothes, hair. The figure is exported in a T-pose with its proportions baked in, standing on the floor.
pub fn build(p: &Prop, vrm: bool, name: &str) -> Result<Vec<u8>, String> {
    build_inner(p, vrm, name, None, &options())
}

/// The figure with its current pose as a one-frame animation named "Pose".
pub fn build_pose(p: &Prop, vrm: bool, name: &str) -> Result<Vec<u8>, String> {
    let mut pose = p.pose.clone();
    pose.resize(17, [0.0; 3]);
    build_inner(p, vrm, name, Some(("Pose", vec![(0.0, pose)])), &options())
}

/// The same figure with an animation: one rotation channel per bone (and hips translation) sampled from the keyframed poses.
pub fn build_clip(p: &Prop, vrm: bool, name: &str, clip_name: &str, keys: &clips::Keys) -> Result<Vec<u8>, String> {
    let k = clips::clean(keys);
    if k.is_empty() {
        return Err("Add at least one key first".into());
    }
    build_inner(p, vrm, name, Some((clip_name, k)), &options())
}

fn build_inner(p: &Prop, vrm: bool, name: &str, clip: Option<(&str, clips::Keys)>, opts: &ExportOptions) -> Result<Vec<u8>, String> {
    let clip = clip.map(|(n, k)| (n, if opts.bake && k.len() > 1 { clips::sample(&k, opts.fps, opts.smooth) } else { k }));
    let h = body_of(p).ok_or("This figure has no body to export")?;
    let mut q = p.clone();
    q.pos = [0.0; 3];
    q.rot = [0.0; 3];
    q.pose = vec![[0.0; 3]; 17];
    for (j, e) in preset(2) {
        q.pose[j] = e;
    }
    let (wp, m) = human_mats(&q, h);
    let rest = bulged(&q, h);
    let skin_v = |x: &Vec3, w: &[(u8, f32); 3]| {
        w.iter().filter(|a| a.1 > 0.0).fold(Vec3::ZERO, |acc, (b, wt)| acc + m[*b as usize].transform_point3(*x) * *wt)
    };
    let skin_n = |x: &Vec3, w: &[(u8, f32); 3]| {
        w.iter().filter(|a| a.1 > 0.0).fold(Vec3::ZERO, |acc, (b, wt)| acc + Mat3::from_mat4(m[*b as usize]) * *x * *wt).normalize_or_zero()
    };
    let body_v: Vec<Vec3> = rest.iter().enumerate().map(|(i, x)| skin_v(x, &h.w[i])).collect();
    let body_n = normals(&body_v, &h.t);
    let dy = -body_v.iter().map(|v| v.y).fold(f32::MAX, f32::min);
    let shift = Mat4::from_translation(Vec3::new(0.0, dy, 0.0));
    let base = rgbf(q.color);
    let plain = q.color == [255, 255, 255];
    let mut prims: Vec<Prim> = vec![];
    {
        let own = h.cols.is_some();
        let mut vc: Vec<([f32; 3], f32)> = vec![([0.0; 3], 0.0); rest.len()];
        if let Some(cols) = &h.cols {
            for (k, t) in h.t.iter().enumerate() {
                let b0 = {
                    let o = rgbf(cols[k]);
                    if plain { o } else { [0, 1, 2].map(|i| o[i] * base[i]) }
                };
                for i in t {
                    let e = &mut vc[*i as usize];
                    for a in 0..3 {
                        e.0[a] += b0[a];
                    }
                    e.1 += 1.0;
                }
            }
        }
        let v: Vec<Vec3> = body_v.iter().map(|x| *x + Vec3::new(0.0, dy, 0.0)).collect();
        let col = if own { Some(vc.iter().map(|(c, n)| lin(if *n > 0.0 { c.map(|x| x / n) } else { base })).collect()) } else { None };
        prims.push(Prim {
            name: "body".into(),
            v,
            n: body_n.clone(),
            col,
            base: if own { [1.0; 3] } else { lin(base) },
            w: h.w.clone(),
            idx: Some(h.t.iter().enumerate().filter(|(k, _)| !look::detail::replaces(&q.look, h, *k)).flat_map(|(_, t)| *t).collect()),
            double: false,
            uv: None,
            picture: None,
        });
    }
    if let Some(painted) = look::skin::picture(&q.look.skin_image)
        && let Some(body) = prims.last_mut().filter(|p| p.name == "body")
    {
        let shown: Vec<[u32; 3]> = body.idx.as_deref().unwrap_or_default().chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
        let (source, uv, made) = look::skin::unwrap_body(&rest, &shown, h.h);
        body.v = source.iter().map(|i| body.v[*i]).collect();
        body.n = source.iter().map(|i| body.n[*i]).collect();
        body.w = source.iter().map(|i| body.w[*i]).collect();
        body.col = None;
        body.base = [1.0; 3];
        body.idx = Some(made.into_iter().flatten().collect());
        body.uv = Some(uv);
        let mut bytes = std::io::Cursor::new(vec![]);
        look::skin::flattened(&painted, q.color).write_to(&mut bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        body.picture = Some(bytes.into_inner());
    }
    for pc in look::pieces(&q, h, &rest) {
        let v: Vec<Vec3> = pc.v.iter().zip(&pc.w).map(|(x, w)| skin_v(x, w) + Vec3::new(0.0, dy, 0.0)).collect();
        let n: Vec<Vec3> = pc.n.iter().zip(&pc.w).map(|(x, w)| skin_n(x, w)).collect();
        prims.push(Prim {
            name: pc.name.into(),
            v,
            n,
            col: None,
            base: lin(pc.color),
            w: pc.w,
            idx: Some(pc.t.iter().flatten().copied().collect()),
            double: pc.double,
            uv: None,
            picture: None,
        });
    }
    let w_final: Vec<Mat4> = wp.iter().map(|w| shift * *w).collect();
    let extras = add_extras(&mut prims, &w_final, q.body.bust, h.h);
    let mut bin = Bin { data: vec![], views: vec![], accs: vec![] };
    let mut primitives = vec![];
    let mut materials = vec![];
    let mut images = vec![];
    for (mi, pr) in prims.iter().enumerate() {
        let n = pr.v.len();
        let pos: Vec<f32> = pr.v.iter().flat_map(|p| p.to_array()).collect();
        let nor: Vec<f32> = pr.n.iter().flat_map(|p| p.to_array()).collect();
        let a_pos = bin.f32s(&pos, Some(34962), n, "VEC3", Some(bounds(&pr.v)));
        let a_nor = bin.f32s(&nor, Some(34962), n, "VEC3", None);
        let mut attrs = json!({"POSITION": a_pos, "NORMAL": a_nor});
        if let Some(c) = &pr.col {
            let cv: Vec<f32> = c.iter().flat_map(|x| [x[0], x[1], x[2], 1.0]).collect();
            attrs["COLOR_0"] = json!(bin.f32s(&cv, Some(34962), n, "VEC4", None));
        }
        let mut jb = vec![];
        let mut wb = vec![];
        for w in &pr.w {
            let mut ws = [0.0f32; 4];
            let mut js = [0u8; 4];
            let mut tot = 0.0;
            for (k, (b, wt)) in w.iter().enumerate() {
                if *wt > 0.0 {
                    js[k] = *b;
                    ws[k] = *wt;
                    tot += wt;
                }
            }
            if tot <= 0.0 {
                ws[0] = 1.0;
            } else {
                for x in &mut ws {
                    *x /= tot;
                }
            }
            jb.extend_from_slice(&js);
            wb.extend(ws);
        }
        attrs["JOINTS_0"] = json!(bin.acc(&jb, Some(34962), 5121, n, "VEC4", None, false));
        attrs["WEIGHTS_0"] = json!(bin.f32s(&wb, Some(34962), n, "VEC4", None));
        let mut prim = json!({"attributes": attrs, "material": mi});
        if let Some(ix) = &pr.idx {
            let ib: Vec<u8> = ix.iter().flat_map(|i| i.to_le_bytes()).collect();
            prim["indices"] = json!(bin.acc(&ib, Some(34963), 5125, ix.len(), "SCALAR", None, false));
        }
        if let Some(uv) = &pr.uv {
            let flat: Vec<f32> = uv.iter().flatten().copied().collect();
            prim["attributes"]["TEXCOORD_0"] = json!(bin.f32s(&flat, Some(34962), n, "VEC2", None));
        }
        if !extras.morphs.is_empty() {
            let targets: Vec<Value> = extras
                .morphs
                .iter()
                .map(|(_, deltas)| {
                    let mine: Vec<Vec3> = if mi == 0 { deltas.clone() } else { vec![Vec3::ZERO; n] };
                    let flat: Vec<f32> = mine.iter().flat_map(|d| d.to_array()).collect();
                    json!({"POSITION": bin.f32s(&flat, Some(34962), n, "VEC3", Some(bounds(&mine)))})
                })
                .collect();
            prim["targets"] = json!(targets);
        }
        primitives.push(prim);
        let mut material = json!({"name": pr.name, "pbrMetallicRoughness": {"baseColorFactor": [pr.base[0], pr.base[1], pr.base[2], 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.85}, "doubleSided": pr.double});
        if let Some(bytes) = &pr.picture {
            let view = bin.view(bytes, None);
            material["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": images.len()});
            images.push(json!({"bufferView": view, "mimeType": "image/png"}));
        }
        materials.push(material);
    }
    let joints = 17 + extras.list.len();
    let mut world: Vec<Mat4> = w_final.clone();
    let mut parents: Vec<i32> = (0..17).map(|j| J[j].0 as i32).collect();
    let mut names: Vec<String> = BONES.iter().map(|b| b.to_string()).collect();
    for e in &extras.list {
        let (_, r, _) = world[e.parent].to_scale_rotation_translation();
        world.push(Mat4::from_rotation_translation(r, e.at));
        parents.push(e.parent as i32);
        names.push(e.name.to_string());
    }
    let mut nodes: Vec<Value> = vec![];
    let mut kids: Vec<Vec<usize>> = vec![vec![]; joints];
    for (j, par) in parents.iter().enumerate() {
        if *par >= 0 {
            kids[*par as usize].push(j);
        }
    }
    for j in 0..joints {
        let local = if parents[j] < 0 { world[j] } else { world[parents[j] as usize].inverse() * world[j] };
        let (s, r, t) = local.to_scale_rotation_translation();
        let mut nd = json!({"name": names[j], "translation": t.to_array(), "rotation": [r.x, r.y, r.z, r.w], "scale": s.to_array()});
        if !kids[j].is_empty() {
            nd["children"] = json!(kids[j]);
        }
        nodes.push(nd);
    }
    let ibm: Vec<f32> = world.iter().flat_map(|w| w.inverse().to_cols_array()).collect();
    let a_ibm = bin.f32s(&ibm, None, joints, "MAT4", None);
    nodes.push(json!({"name": if name.is_empty() { "Character" } else { name }, "mesh": 0, "skin": 0}));
    let mut scene_nodes = vec![0, joints];
    let tall = prims[0].v.iter().map(|v| v.y).fold(0.0f32, f32::max);
    if opts.collision && tall > 0.0 {
        nodes.push(json!({"name": "Collider", "translation": [0.0, tall / 2.0, 0.0], "extensions": {"OMI_physics_body": {"collider": {"shape": 0}}}}));
        scene_nodes.push(nodes.len() - 1);
    }
    let mut animations = vec![];
    if let Some((cname, keys)) = &clip {
        let times: Vec<f32> = keys.iter().map(|k| k.0).collect();
        let t_acc = bin.f32s(&times, None, times.len(), "SCALAR", Some(([times[0], 0.0, 0.0], [*times.last().unwrap(), 0.0, 0.0])));
        let locals: Vec<Vec<(Quat, Vec3)>> = keys
            .iter()
            .map(|(_, pose)| {
                let mut qk = q.clone();
                qk.pose = pose.clone();
                qk.pose.resize(17, [0.0; 3]);
                let (wk, _) = human_mats(&qk, h);
                let wf: Vec<Mat4> = wk.iter().map(|w| shift * *w).collect();
                (0..17)
                    .map(|j| {
                        let l = if J[j].0 < 0 { wf[j] } else { wf[J[j].0 as usize].inverse() * wf[j] };
                        let (_, r, t) = l.to_scale_rotation_translation();
                        (r, t)
                    })
                    .collect()
            })
            .collect();
        let mut samplers = vec![];
        let mut channels = vec![];
        for j in 0..17 {
            let mut qs: Vec<Quat> = locals.iter().map(|l| l[j].0).collect();
            for i in 1..qs.len() {
                if qs[i].dot(qs[i - 1]) < 0.0 {
                    qs[i] = -qs[i];
                }
            }
            let vals: Vec<f32> = qs.iter().flat_map(|r| [r.x, r.y, r.z, r.w]).collect();
            let a = bin.f32s(&vals, None, qs.len(), "VEC4", None);
            samplers.push(json!({"input": t_acc, "output": a, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": j, "path": "rotation"}}));
        }
        let tv: Vec<f32> = locals.iter().flat_map(|l| l[0].1.to_array()).collect();
        let ta = bin.f32s(&tv, None, locals.len(), "VEC3", None);
        samplers.push(json!({"input": t_acc, "output": ta, "interpolation": "LINEAR"}));
        channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": 0, "path": "translation"}}));
        animations.push(json!({"name": if cname.is_empty() { "Clip" } else { *cname }, "samplers": samplers, "channels": channels}));
    }
    let mut mesh = json!({"name": "Body", "primitives": primitives});
    if !extras.morphs.is_empty() {
        mesh["weights"] = json!(vec![0.0; extras.morphs.len()]);
        mesh["extras"] = json!({"targetNames": extras.morphs.iter().map(|m| m.0).collect::<Vec<_>>()});
    }
    let mut doc = json!({"asset": {"version": "2.0", "generator": "Kiln"}, "scene": 0, "scenes": [{"nodes": scene_nodes}], "nodes": nodes, "meshes": [mesh], "materials": materials,
        "skins": [{"name": "Armature", "joints": (0..joints).collect::<Vec<_>>(), "inverseBindMatrices": a_ibm, "skeleton": 0}], "accessors": bin.accs, "bufferViews": bin.views, "buffers": [{"byteLength": bin.data.len()}]});
    if opts.collision && tall > 0.0 {
        let radius = (tall * 0.16).min(0.4);
        doc["extensions"] = json!({"OMI_physics_shape": {"shapes": [{"type": "capsule", "capsule": {"radius": radius, "height": tall}}]}});
        doc["extensionsUsed"] = json!(["OMI_physics_shape", "OMI_physics_body"]);
    }
    if !images.is_empty() {
        doc["textures"] = Value::Array((0..images.len()).map(|k| json!({"source": k})).collect());
        doc["images"] = Value::Array(images);
        doc["bufferViews"] = json!(bin.views);
        doc["buffers"] = json!([{"byteLength": bin.data.len()}]);
    }
    if !animations.is_empty() {
        doc["animations"] = json!(animations);
    }
    let mut js = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
    while js.len() % 4 != 0 {
        js.push(b' ');
    }
    let mut bd = bin.data;
    while bd.len() % 4 != 0 {
        bd.push(0);
    }
    let mut out = Vec::with_capacity(28 + js.len() + bd.len());
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&((12 + 8 + js.len() + 8 + bd.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&js);
    out.extend_from_slice(&(bd.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bd);
    if vrm {
        return to_vrm(&out, name, opts, &extras, &world);
    }
    Ok(out)
}

fn to_vrm(glb: &[u8], name: &str, opts: &ExportOptions, extras: &Extras, world: &[Mat4]) -> Result<Vec<u8>, String> {
    let meta = crate::export::vrm::Meta {
        title: if name.is_empty() { "Character".into() } else { name.into() },
        author: if opts.author.trim().is_empty() { "Kiln".into() } else { opts.author.clone() },
        licence_url: opts.licence_url.clone(),
        avatar_permission: opts.avatar.clone(),
        commercial: opts.commercial.clone(),
        modification: opts.modification.clone(),
        credit: opts.credit,
        redistribution: opts.redistribute,
    };
    let role = |bone: &str| -> Option<(u8, i8)> {
        match bone {
            "Hips" => Some((0, 0)),
            "Spine" => Some((1, 0)),
            "Chest" => Some((1, 0)),
            "Neck" => Some((2, 0)),
            "Head" => Some((3, 0)),
            "Jaw" => Some((12, 0)),
            _ => {
                let (side, rest) = if let Some(r) = bone.strip_prefix("Left") {
                    (1, r)
                } else if let Some(r) = bone.strip_prefix("Right") {
                    (-1, r)
                } else {
                    return None;
                };
                let r = match rest {
                    "UpperArm" => 4,
                    "LowerArm" => 5,
                    "Hand" => 6,
                    "UpperLeg" => 7,
                    "LowerLeg" => 8,
                    "Foot" => 9,
                    "Toes" => 10,
                    "Eye" => 13,
                    "Thumb" => 14,
                    "Fingers" => 15,
                    _ => return None,
                };
                Some((r, side))
            }
        }
    };
    let head = world[4].w_axis.truncate();
    let range = |out: f32| json!({"inputMaxValue": 90.0, "outputScale": out});
    let extra = json!({
        "lookAt": {"type": "bone", "offsetFromHeadBone": (extras.eye - head).to_array(), "rangeMapHorizontalInner": range(10.0), "rangeMapHorizontalOuter": range(10.0), "rangeMapVerticalDown": range(10.0), "rangeMapVerticalUp": range(10.0)},
        "firstPerson": {"meshAnnotations": [{"node": 17 + extras.list.len(), "type": "auto"}]},
    });
    let colliders: Vec<Value> = extras
        .colliders
        .iter()
        .map(|(bone, at, radius)| {
            let local = world[*bone].inverse().transform_point3(*at);
            json!({"node": bone, "shape": {"sphere": {"offset": local.to_array(), "radius": radius}}})
        })
        .collect();
    let chain = |names: &[&str]| -> Vec<Value> {
        names
            .iter()
            .filter_map(|n| extras.list.iter().position(|e| e.name == *n).map(|i| json!({"node": 17 + i, "hitRadius": 0.02, "stiffness": 1.0, "gravityPower": 0.2, "gravityDir": [0.0, -1.0, 0.0], "dragForce": 0.4})))
            .collect()
    };
    let mut springs = vec![];
    for (label, names) in [("Hair", &["Hair1", "Hair2", "Hair3"][..]), ("LeftBust", &["LeftBust"][..]), ("RightBust", &["RightBust"][..])] {
        let joints = chain(names);
        if !joints.is_empty() {
            springs.push(json!({"name": label, "joints": joints, "colliderGroups": [0]}));
        }
    }
    let spring = if springs.is_empty() {
        Value::Null
    } else {
        json!({"specVersion": "1.0", "colliders": colliders, "colliderGroups": [{"name": "Body", "colliders": (0..extras.colliders.len()).collect::<Vec<_>>()}], "springs": springs})
    };
    crate::export::vrm::wrap_with(glb, &meta, &role, extra, spring)
}

struct Extra {
    name: &'static str,
    parent: usize,
    at: Vec3,
}

struct Extras {
    list: Vec<Extra>,
    morphs: Vec<(&'static str, Vec<Vec3>)>,
    eye: Vec3,
    colliders: Vec<(usize, Vec3, f32)>,
}

fn dominant(w: &[(u8, f32); 3]) -> u8 {
    w.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0).unwrap_or(0)
}

fn bbox(points: &[Vec3]) -> (Vec3, Vec3) {
    points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)))
}

/// Jaw, eyes, toes, thumbs, fingers, hair chain and bust bones, with weights moved onto them, plus mouth shapes.
fn add_extras(prims: &mut [Prim], w_final: &[Mat4], bust: f32, figure_h: f32) -> Extras {
    let pos = |j: usize| w_final[j].w_axis.truncate();
    let mut out = Extras { list: vec![], morphs: vec![], eye: pos(4), colliders: vec![] };
    let Some(body) = prims.iter().position(|p| p.name == "body") else { return out };
    let of =
        |prims: &[Prim], bone: u8| -> Vec<usize> { (0..prims[body].v.len()).filter(|i| dominant(&prims[body].w[*i]) == bone).collect() };
    let foot = of(prims, 13);
    let front = if foot.is_empty() {
        1.0
    } else {
        let mz = foot.iter().map(|i| prims[body].v[*i].z).sum::<f32>() / foot.len() as f32;
        if mz >= pos(13).z { 1.0 } else { -1.0 }
    };
    let head = of(prims, 4);
    let mut next: u8 = 17;
    let mut push = |out: &mut Extras, name: &'static str, parent: usize, at: Vec3| -> u8 {
        out.list.push(Extra { name, parent, at });
        next += 1;
        next - 1
    };
    if head.len() > 10 {
        let pts: Vec<Vec3> = head.iter().map(|i| prims[body].v[*i]).collect();
        let (lo, hi) = bbox(&pts);
        let c = (lo + hi) / 2.0;
        let (hh, width, depth) = (hi.y - lo.y, hi.x - lo.x, hi.z - lo.z);
        let front_z = if front > 0.0 { hi.z } else { lo.z };
        let mouth = Vec3::new(c.x, lo.y + 0.30 * hh, front_z);
        let jaw = push(&mut out, "Jaw", 4, Vec3::new(c.x, lo.y + 0.42 * hh, c.z));
        for i in &head {
            let v = prims[body].v[*i];
            if (v.z - c.z) * front > 0.0 && v.y < mouth.y {
                let t = ((mouth.y - v.y) / (0.06 * hh).max(1e-4)).clamp(0.0, 1.0);
                prims[body].w[*i] = if t >= 1.0 { [(jaw, 1.0), (0, 0.0), (0, 0.0)] } else { [(jaw, t), (4, 1.0 - t), (0, 0.0)] };
            }
        }
        let eye_y = lo.y + 0.58 * hh;
        let eye_z = c.z + front * 0.30 * depth;
        push(&mut out, "LeftEye", 4, Vec3::new(c.x + front * 0.17 * width, eye_y, eye_z));
        push(&mut out, "RightEye", 4, Vec3::new(c.x - front * 0.17 * width, eye_y, eye_z));
        out.eye = Vec3::new(c.x, eye_y, eye_z);
        let shapes: [(&'static str, f32, f32, f32); 6] = [
            ("aa", 0.09, 0.0, 0.0),
            ("ih", 0.025, 0.22, 0.0),
            ("ou", 0.03, -0.38, 0.05),
            ("ee", 0.04, 0.32, 0.0),
            ("oh", 0.065, -0.22, 0.03),
            ("mouth_open", 0.07, 0.0, 0.0),
        ];
        let (wide, tall) = ((0.22 * width).max(1e-4), (0.13 * hh).max(1e-4));
        for (shape, open, widen, forward) in shapes {
            let deltas: Vec<Vec3> = prims[body]
                .v
                .iter()
                .zip(&prims[body].w)
                .map(|(v, w)| {
                    let d = dominant(w);
                    if (d != 4 && d != jaw) || (v.z - c.z) * front <= 0.0 {
                        return Vec3::ZERO;
                    }
                    let (dx, dy) = ((v.x - mouth.x) / wide, (v.y - mouth.y) / tall);
                    let f = (1.0 - (dx * dx + dy * dy)).max(0.0);
                    if f == 0.0 {
                        return Vec3::ZERO;
                    }
                    let lift = if v.y < mouth.y { -open * hh * f } else { open * 0.15 * hh * f };
                    Vec3::new((v.x - mouth.x) * widen * f, lift, front * forward * depth * f)
                })
                .collect();
            out.morphs.push((shape, deltas));
        }
        out.colliders.push((4, c, 0.5 * width.max(depth)));
    }
    for (foot_bone, name) in [(13u8, "LeftToes"), (16u8, "RightToes")] {
        let list = of(prims, foot_bone);
        if list.len() < 8 {
            continue;
        }
        let pts: Vec<Vec3> = list.iter().map(|i| prims[body].v[*i]).collect();
        let (lo, hi) = bbox(&pts);
        let (qmin, qmax) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.z * front), b.max(p.z * front)));
        let split = qmin + 0.62 * (qmax - qmin);
        let band = 0.08 * (qmax - qmin).max(1e-4);
        let mean_x = pts.iter().map(|p| p.x).sum::<f32>() / pts.len() as f32;
        let toe = push(&mut out, name, foot_bone as usize, Vec3::new(mean_x, lo.y + 0.25 * (hi.y - lo.y), split * front));
        for i in &list {
            let q = prims[body].v[*i].z * front;
            if q > split - band {
                let t = ((q - (split - band)) / (2.0 * band)).clamp(0.0, 1.0);
                prims[body].w[*i] = [(toe, t), (foot_bone, 1.0 - t), (0, 0.0)];
            }
        }
    }
    for (hand, arm, thumb_name, finger_name) in [(7usize, 6usize, "LeftThumb", "LeftFingers"), (10, 9, "RightThumb", "RightFingers")] {
        let list = of(prims, hand as u8);
        let axis = (pos(hand) - pos(arm)).normalize_or_zero();
        if list.len() < 12 || axis == Vec3::ZERO {
            continue;
        }
        let along = |v: Vec3| (v - pos(hand)).dot(axis);
        let ahead = |v: Vec3| (v.z - pos(hand).z) * front;
        let pmax = list.iter().map(|i| along(prims[body].v[*i])).fold(0.0f32, f32::max);
        let fmax = list.iter().map(|i| ahead(prims[body].v[*i])).fold(0.0f32, f32::max);
        if pmax <= 0.0 {
            continue;
        }
        let thumbs: Vec<usize> = list
            .iter()
            .copied()
            .filter(|i| along(prims[body].v[*i]) > 0.1 * pmax && fmax > 0.0 && ahead(prims[body].v[*i]) > 0.45 * fmax)
            .collect();
        let fingers: Vec<usize> = list.iter().copied().filter(|i| along(prims[body].v[*i]) > 0.45 * pmax && !thumbs.contains(i)).collect();
        if fingers.len() >= 6 {
            let bone = push(&mut out, finger_name, hand, pos(hand) + axis * 0.45 * pmax);
            for i in &fingers {
                let t = ((along(prims[body].v[*i]) - 0.45 * pmax) / (0.1 * pmax)).clamp(0.0, 1.0);
                prims[body].w[*i] = [(bone, t.max(0.5)), (hand as u8, 1.0 - t.max(0.5)), (0, 0.0)];
            }
        }
        if thumbs.len() >= 4 {
            let centre = thumbs.iter().map(|i| prims[body].v[*i]).sum::<Vec3>() / thumbs.len() as f32;
            let bone = push(&mut out, thumb_name, hand, (pos(hand) + centre) / 2.0);
            for i in &thumbs {
                prims[body].w[*i] = [(bone, 1.0), (0, 0.0), (0, 0.0)];
            }
        }
    }
    if let Some(hair) = prims.iter().position(|p| p.name == "hair").filter(|i| prims[*i].v.len() > 8) {
        let (lo, hi) = bbox(&prims[hair].v);
        let c = (lo + hi) / 2.0;
        let depth = (hi.z - lo.z).max(1e-4);
        let y0 = hi.y - 0.15 * (hi.y - lo.y);
        let bottom = lo.y;
        let mut chain: Vec<u8> = vec![4];
        let mut parent = 4usize;
        for (k, name) in ["Hair1", "Hair2", "Hair3"].into_iter().enumerate() {
            let y = y0 + (bottom - y0) * k as f32 / 3.0;
            let z = c.z - front * (0.25 + 0.15 * k as f32) * depth;
            let bone = push(&mut out, name, parent, Vec3::new(c.x, y, z));
            parent = bone as usize;
            chain.push(bone);
        }
        let span = (y0 - bottom).max(1e-4);
        for i in 0..prims[hair].v.len() {
            let s = ((y0 - prims[hair].v[i].y) / span).clamp(0.0, 1.0) * 3.0;
            let idx = (s.floor() as usize).min(2);
            let frac = s - idx as f32;
            prims[hair].w[i] = [(chain[idx], 1.0 - frac), (chain[idx + 1], frac), (0, 0.0)];
        }
    }
    if bust > 0.4 {
        let list = of(prims, 2);
        let cp = pos(2);
        let fmax = list.iter().map(|i| (prims[body].v[*i].z - cp.z) * front).fold(0.0f32, f32::max);
        for (name, side) in [("LeftBust", front), ("RightBust", -front)] {
            let sel: Vec<usize> = list
                .iter()
                .copied()
                .filter(|i| {
                    let v = prims[body].v[*i];
                    (v.z - cp.z) * front > 0.55 * fmax && (v.x - cp.x) * side > 0.0
                })
                .collect();
            if sel.len() < 6 {
                continue;
            }
            let centre = sel.iter().map(|i| prims[body].v[*i]).sum::<Vec3>() / sel.len() as f32;
            let bone = push(&mut out, name, 2, centre - Vec3::new(0.0, 0.0, front * 0.25 * fmax));
            for i in &sel {
                prims[body].w[*i] = [(bone, 0.6), (2, 0.4), (0, 0.0)];
            }
        }
    }
    out.colliders.push((2, pos(2), 0.09 * figure_h));
    out.colliders.push((5, pos(5), 0.04 * figure_h));
    out.colliders.push((8, pos(8), 0.04 * figure_h));
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/pose/glbfig/clip_tests.rs"]
mod clip_tests;

#[cfg(test)]
#[path = "../../../tests/unit/modules/pose/glbfig/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/modules/pose/glbfig/sample.rs"]
mod sample;

#[cfg(test)]
#[path = "../../../tests/unit/modules/pose/glbfig/debug_counts.rs"]
mod debug_counts;

#[cfg(test)]
#[path = "../../../tests/unit/modules/pose/glbfig/clip_sample.rs"]
mod clip_sample;

pub fn godot_companions(glb: &std::path::Path) -> Result<bool, String> {
    let Some(root) = glb.ancestors().skip(1).find(|a| a.join("project.godot").is_file()) else { return Ok(false) };
    let import = std::path::PathBuf::from(format!("{}.import", glb.display()));
    if import.exists() {
        return Ok(false);
    }
    let stem = glb.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let map = glb.with_file_name(format!("{stem}_bonemap.tres"));
    let inside = map.strip_prefix(root).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
    let bones: String = BONES.iter().map(|b| format!("bone_map/{b} = &\"{b}\"\n")).collect();
    let tres = format!(
        "[gd_resource type=\"BoneMap\" load_steps=2 format=3]\n\n[sub_resource type=\"SkeletonProfileHumanoid\" id=\"profile\"]\n\n[resource]\nprofile = SubResource(\"profile\")\n{bones}"
    );
    std::fs::write(&map, tres).map_err(|e| e.to_string())?;
    let settings = format!(
        "[remap]\n\nimporter=\"scene\"\ntype=\"PackedScene\"\n\n[params]\n\n_subresources={{\n\"nodes\": {{\n\"PATH:Skeleton3D\": {{\n\"retarget/bone_map\": Resource(\"res://{inside}\")\n}}\n}}\n}}\n"
    );
    std::fs::write(import, settings).map_err(|e| e.to_string())?;
    Ok(true)
}
