use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
pub struct VrmInfo { pub version: String, pub name: String, pub author: String, pub bones: HashMap<String, usize>, pub expressions: Vec<String> }

fn json_of(glb: &[u8]) -> Option<serde_json::Value> {
    if glb.len() < 20 || &glb[0..4] != b"glTF" { return serde_json::from_slice(glb).ok(); }
    let n = u32::from_le_bytes(glb[12..16].try_into().ok()?) as usize; serde_json::from_slice(glb.get(20..20 + n)?).ok()
}

/// Reads the VRM extension of a .vrm / .glb: humanoid bone names -> node index, expression names, title and author. VRM 0.x and 1.0.
pub fn parse(glb: &[u8]) -> Option<VrmInfo> {
    let j = json_of(glb)?; let ext = j.get("extensions")?; let mut info = VrmInfo::default();
    if let Some(v) = ext.get("VRMC_vrm") {
        info.version = v["specVersion"].as_str().unwrap_or("1.0").to_string(); info.name = v["meta"]["name"].as_str().unwrap_or("").to_string(); info.author = v["meta"]["authors"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        if let Some(hb) = v["humanoid"]["humanBones"].as_object() { for (k, b) in hb { if let Some(n) = b["node"].as_u64() { info.bones.insert(k.clone(), n as usize); } } }
        if let Some(e) = v["expressions"].as_object() { for g in ["preset", "custom"] { if let Some(m) = e[g].as_object() { info.expressions.extend(m.keys().cloned()); } } }
        return Some(info);
    }
    let v = ext.get("VRM")?; info.version = v["specVersion"].as_str().unwrap_or("0.0").to_string(); info.name = v["meta"]["title"].as_str().unwrap_or("").to_string(); info.author = v["meta"]["author"].as_str().unwrap_or("").to_string();
    if let Some(hb) = v["humanoid"]["humanBones"].as_array() { for b in hb { if let (Some(k), Some(n)) = (b["bone"].as_str(), b["node"].as_u64()) { info.bones.insert(k.to_string(), n as usize); } } }
    if let Some(g) = v["blendShapeMaster"]["blendShapeGroups"].as_array() { for x in g { if let Some(n) = x["name"].as_str() { info.expressions.push(n.to_string()); } } }
    Some(info)
}

/// Node name -> (role, side) in Pose's rig vocabulary, from the VRM humanoid map. Names are read from the glTF nodes.
pub fn roles(glb: &[u8], info: &VrmInfo) -> HashMap<String, (u8, i8)> {
    let mut out = HashMap::new(); let Some(j) = json_of(glb) else { return out }; let nodes = j["nodes"].as_array().cloned().unwrap_or_default();
    for (bone, idx) in &info.bones {
        let b = bone.as_str(); let side: i8 = if b.starts_with("left") { 1 } else if b.starts_with("right") { -1 } else { 0 }; let t = b.trim_start_matches("left").trim_start_matches("right").to_ascii_lowercase();
        let role = match t.as_str() { "hips" => 0, "spine" | "chest" | "upperchest" => 1, "neck" => 2, "head" => 3, "upperarm" => 4, "lowerarm" => 5, "hand" => 6, "upperleg" => 7, "lowerleg" => 8, "foot" => 9, "toes" => 10, "shoulder" => 11, _ => continue };
        if let Some(name) = nodes.get(*idx).and_then(|n| n["name"].as_str()) { out.insert(name.to_string(), (role, side)); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_vrm1_and_vrm0() {
        let v1 = serde_json::json!({"nodes": [{"name": "Hips"}, {"name": "Arm_L"}], "extensions": {"VRMC_vrm": {"specVersion": "1.0", "meta": {"name": "Mira", "authors": ["A", "B"]}, "humanoid": {"humanBones": {"hips": {"node": 0}, "leftUpperArm": {"node": 1}}}, "expressions": {"preset": {"happy": {}, "blink": {}}, "custom": {"wink": {}}}}}});
        let b = serde_json::to_vec(&v1).unwrap(); let i = parse(&b).unwrap(); assert_eq!((i.version.as_str(), i.name.as_str(), i.author.as_str()), ("1.0", "Mira", "A, B")); assert_eq!(i.bones.len(), 2); assert_eq!(i.expressions.len(), 3);
        let r = roles(&b, &i); assert_eq!(r.get("Hips"), Some(&(0, 0))); assert_eq!(r.get("Arm_L"), Some(&(4, 1)));
        let v0 = serde_json::json!({"nodes": [{"name": "J_Bip_C_Head"}], "extensions": {"VRM": {"specVersion": "0.0", "meta": {"title": "Old", "author": "Z"}, "humanoid": {"humanBones": [{"bone": "head", "node": 0}]}, "blendShapeMaster": {"blendShapeGroups": [{"name": "Joy"}]}}}});
        let b0 = serde_json::to_vec(&v0).unwrap(); let i0 = parse(&b0).unwrap(); assert_eq!(i0.name, "Old"); assert_eq!(roles(&b0, &i0).get("J_Bip_C_Head"), Some(&(3, 0))); assert_eq!(i0.expressions, vec!["Joy".to_string()]);
    }
}
