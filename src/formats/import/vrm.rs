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

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/vrm/tests.rs"]
mod tests;
