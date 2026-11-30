use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
pub struct VrmInfo {
    pub version: String,
    pub name: String,
    pub author: String,
    pub bones: HashMap<String, usize>,
    pub expressions: Vec<String>,
}

fn json_of(glb: &[u8]) -> Option<serde_json::Value> {
    if glb.len() < 20 || &glb[0..4] != b"glTF" {
        return serde_json::from_slice(glb).ok();
    }
    let n = u32::from_le_bytes(glb[12..16].try_into().ok()?) as usize;
    serde_json::from_slice(glb.get(20..20 + n)?).ok()
}

/// Reads the VRM extension of a .vrm / .glb: humanoid bone names -> node index, expression names, title and author. VRM 0.x and 1.0.
pub fn parse(glb: &[u8]) -> Option<VrmInfo> {
    let j = json_of(glb)?;
    let ext = j.get("extensions")?;
    let mut info = VrmInfo::default();
    if let Some(v) = ext.get("VRMC_vrm") {
        info.version = v["specVersion"].as_str().unwrap_or("1.0").to_string();
        info.name = v["meta"]["name"].as_str().unwrap_or("").to_string();
        info.author =
            v["meta"]["authors"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        if let Some(hb) = v["humanoid"]["humanBones"].as_object() {
            for (k, b) in hb {
                if let Some(n) = b["node"].as_u64() {
                    info.bones.insert(k.clone(), n as usize);
                }
            }
        }
        if let Some(e) = v["expressions"].as_object() {
            for g in ["preset", "custom"] {
                if let Some(m) = e[g].as_object() {
                    info.expressions.extend(m.keys().cloned());
                }
            }
        }
        return Some(info);
    }
    let v = ext.get("VRM")?;
    info.version = v["specVersion"].as_str().unwrap_or("0.0").to_string();
    info.name = v["meta"]["title"].as_str().unwrap_or("").to_string();
    info.author = v["meta"]["author"].as_str().unwrap_or("").to_string();
    if let Some(hb) = v["humanoid"]["humanBones"].as_array() {
        for b in hb {
            if let (Some(k), Some(n)) = (b["bone"].as_str(), b["node"].as_u64()) {
                info.bones.insert(k.to_string(), n as usize);
            }
        }
    }
    if let Some(g) = v["blendShapeMaster"]["blendShapeGroups"].as_array() {
        for x in g {
            if let Some(n) = x["name"].as_str() {
                info.expressions.push(n.to_string());
            }
        }
    }
    Some(info)
}

pub type Cloud = Vec<([f32; 3], Vec<(String, [f32; 3])>)>;

fn chunks(glb: &[u8]) -> Option<(serde_json::Value, &[u8])> {
    if glb.len() < 20 || &glb[0..4] != b"glTF" {
        return None;
    }
    let n = u32::from_le_bytes(glb[12..16].try_into().ok()?) as usize;
    let json = serde_json::from_slice(glb.get(20..20 + n)?).ok()?;
    let rest = glb.get(20 + n..)?;
    let length = u32::from_le_bytes(rest.get(0..4)?.try_into().ok()?) as usize;
    Some((json, rest.get(8..8 + length)?))
}

fn view_bytes<'a>(j: &serde_json::Value, bin: &'a [u8], view: u64, offset: u64) -> Option<(&'a [u8], usize)> {
    let v = &j["bufferViews"][view as usize];
    let start = v["byteOffset"].as_u64().unwrap_or(0) as usize;
    let length = v["byteLength"].as_u64()? as usize;
    let all = bin.get(start..start.checked_add(length)?)?;
    Some((all.get(offset as usize..)?, v["byteStride"].as_u64().unwrap_or(0) as usize))
}

fn vec3s(j: &serde_json::Value, bin: &[u8], accessor: u64) -> Option<Vec<[f32; 3]>> {
    let a = &j["accessors"][accessor as usize];
    let count = a["count"].as_u64()? as usize;
    if a["type"] != "VEC3" || a["componentType"].as_u64() != Some(5126) || count > 2_000_000 {
        return None;
    }
    let read = |bytes: &[u8], at: usize| -> Option<[f32; 3]> {
        let mut out = [0.0f32; 3];
        for (k, v) in out.iter_mut().enumerate() {
            *v = f32::from_le_bytes(bytes.get(at + k * 4..at + k * 4 + 4)?.try_into().ok()?);
        }
        Some(out)
    };
    let mut out = vec![[0.0f32; 3]; count];
    if let Some(view) = a["bufferView"].as_u64() {
        let (bytes, stride) = view_bytes(j, bin, view, a["byteOffset"].as_u64().unwrap_or(0))?;
        let stride = if stride == 0 { 12 } else { stride };
        for (i, v) in out.iter_mut().enumerate() {
            *v = read(bytes, i * stride)?;
        }
    }
    let sparse = &a["sparse"];
    if let Some(changed) = sparse["count"].as_u64() {
        let kind = sparse["indices"]["componentType"].as_u64()?;
        let width = match kind {
            5121 => 1,
            5123 => 2,
            5125 => 4,
            _ => return None,
        };
        let (ids, _) = view_bytes(j, bin, sparse["indices"]["bufferView"].as_u64()?, sparse["indices"]["byteOffset"].as_u64().unwrap_or(0))?;
        let (values, _) = view_bytes(j, bin, sparse["values"]["bufferView"].as_u64()?, sparse["values"]["byteOffset"].as_u64().unwrap_or(0))?;
        for k in 0..changed as usize {
            let raw = ids.get(k * width..(k + 1) * width)?;
            let id = raw.iter().rev().fold(0usize, |acc, b| acc << 8 | *b as usize);
            *out.get_mut(id)? = read(values, k * 12)?;
        }
    }
    Some(out)
}

pub fn shapes(glb: &[u8]) -> Cloud {
    let Some((j, bin)) = chunks(glb) else { return vec![] };
    let mut named: Vec<(String, u64, u64, f32)> = vec![];
    let ext = &j["extensions"];
    if let Some(groups) = ext["VRMC_vrm"]["expressions"].as_object() {
        for group in ["preset", "custom"] {
            for (name, e) in groups.get(group).and_then(|g| g.as_object()).into_iter().flatten() {
                for bind in e["morphTargetBinds"].as_array().into_iter().flatten() {
                    let node = bind["node"].as_u64().unwrap_or(u64::MAX);
                    if let Some(mesh) = j["nodes"].get(node as usize).and_then(|n| n["mesh"].as_u64()) {
                        let weight = bind["weight"].as_f64().unwrap_or(1.0) as f32;
                        named.push((name.clone(), mesh, bind["index"].as_u64().unwrap_or(0), weight));
                    }
                }
            }
        }
    }
    for e in ext["VRM"]["blendShapeMaster"]["blendShapeGroups"].as_array().into_iter().flatten() {
        let Some(name) = e["name"].as_str() else { continue };
        for bind in e["binds"].as_array().into_iter().flatten() {
            let (Some(mesh), Some(index)) = (bind["mesh"].as_u64(), bind["index"].as_u64()) else { continue };
            named.push((name.to_string(), mesh, index, bind["weight"].as_f64().unwrap_or(100.0) as f32 / 100.0));
        }
    }
    if named.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    for (m, mesh) in j["meshes"].as_array().into_iter().flatten().enumerate() {
        for prim in mesh["primitives"].as_array().into_iter().flatten() {
            let Some(points) = prim["attributes"]["POSITION"].as_u64().and_then(|a| vec3s(&j, bin, a)) else { continue };
            let mut moves: Vec<Vec<(String, [f32; 3])>> = vec![vec![]; points.len()];
            for (name, mesh_id, index, weight) in named.iter().filter(|n| n.1 == m as u64) {
                let _ = mesh_id;
                let Some(deltas) = prim["targets"][*index as usize]["POSITION"].as_u64().and_then(|a| vec3s(&j, bin, a)) else {
                    continue;
                };
                for (i, d) in deltas.iter().enumerate().take(points.len()) {
                    if d.iter().any(|x| x.abs() > 1e-6) {
                        let scaled = d.map(|x| x * weight);
                        match moves[i].iter_mut().find(|q| q.0 == *name) {
                            Some(q) => q.1 = [0, 1, 2].map(|k| q.1[k] + scaled[k]),
                            None => moves[i].push((name.clone(), scaled)),
                        }
                    }
                }
            }
            out.extend(points.into_iter().zip(moves));
        }
    }
    out
}

pub fn fit_shapes(cloud: &Cloud, into: &[[f32; 3]]) -> Vec<(String, Vec<(u32, [f32; 3])>)> {
    if cloud.is_empty() || into.is_empty() {
        return vec![];
    }
    let bounds = |points: &mut dyn Iterator<Item = [f32; 3]>| {
        points.fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| {
            ([0, 1, 2].map(|k| lo[k].min(p[k])), [0, 1, 2].map(|k| hi[k].max(p[k])))
        })
    };
    let (from_lo, from_hi) = bounds(&mut cloud.iter().map(|c| c.0));
    let (to_lo, to_hi) = bounds(&mut into.iter().copied());
    let scale = (to_hi[1] - to_lo[1]) / (from_hi[1] - from_lo[1]).max(1e-6);
    let cell = ((to_hi[1] - to_lo[1]) * 0.004).max(1e-5);
    let key = |p: [f32; 3]| p.map(|x| (x / cell).floor() as i32);
    let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (i, p) in into.iter().enumerate() {
        grid.entry(key(*p)).or_default().push(i);
    }
    let nearest = |p: [f32; 3]| {
        let at = key(p);
        let mut best: Option<(f32, usize)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for i in grid.get(&[at[0] + dx, at[1] + dy, at[2] + dz]).into_iter().flatten() {
                        let far: f32 = (0..3).map(|k| (into[*i][k] - p[k]).powi(2)).sum();
                        if far <= cell * cell && best.is_none_or(|b| far < b.0) {
                            best = Some((far, *i));
                        }
                    }
                }
            }
        }
        best.map(|b| b.1)
    };
    let place = |p: [f32; 3], turn: f32| {
        [
            (p[0] - (from_lo[0] + from_hi[0]) * 0.5) * scale * turn + (to_lo[0] + to_hi[0]) * 0.5,
            (p[1] - from_lo[1]) * scale + to_lo[1],
            (p[2] - (from_lo[2] + from_hi[2]) * 0.5) * scale * turn + (to_lo[2] + to_hi[2]) * 0.5,
        ]
    };
    let hits = |turn: f32| cloud.iter().step_by((cloud.len() / 600).max(1)).filter(|c| nearest(place(c.0, turn)).is_some()).count();
    let turn = if hits(-1.0) > hits(1.0) { -1.0 } else { 1.0 };
    let mut found: Vec<(String, std::collections::BTreeMap<u32, [f32; 3]>)> = vec![];
    for (point, moves) in cloud {
        if moves.is_empty() {
            continue;
        }
        let Some(vertex) = nearest(place(*point, turn)) else { continue };
        for (name, d) in moves {
            let moved = [d[0] * scale * turn, d[1] * scale, d[2] * scale * turn];
            let slot = match found.iter().position(|f| f.0 == *name) {
                Some(k) => k,
                None => {
                    found.push((name.clone(), Default::default()));
                    found.len() - 1
                }
            };
            found[slot].1.insert(vertex as u32, moved);
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.into_iter().map(|(name, moves)| (name, moves.into_iter().collect())).collect()
}

/// Node name -> (role, side) in Pose's rig vocabulary, from the VRM humanoid map. Names are read from the glTF nodes.
pub fn roles(glb: &[u8], info: &VrmInfo) -> HashMap<String, (u8, i8)> {
    let mut out = HashMap::new();
    let Some(j) = json_of(glb) else { return out };
    let nodes = j["nodes"].as_array().cloned().unwrap_or_default();
    for (bone, idx) in &info.bones {
        let b = bone.as_str();
        let side: i8 = if b.starts_with("left") {
            1
        } else if b.starts_with("right") {
            -1
        } else {
            0
        };
        let t = b.trim_start_matches("left").trim_start_matches("right").to_ascii_lowercase();
        let role = match t.as_str() {
            "hips" => 0,
            "spine" | "chest" | "upperchest" => 1,
            "neck" => 2,
            "head" => 3,
            "upperarm" => 4,
            "lowerarm" => 5,
            "hand" => 6,
            "upperleg" => 7,
            "lowerleg" => 8,
            "foot" => 9,
            "toes" => 10,
            "shoulder" => 11,
            _ => continue,
        };
        if let Some(name) = nodes.get(*idx).and_then(|n| n["name"].as_str()) {
            out.insert(name.to_string(), (role, side));
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/vrm/tests.rs"]
mod tests;
