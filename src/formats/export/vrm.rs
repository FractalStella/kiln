use anyhow::Context as _;
use serde_json::{Value, json};

const PRESETS: [&str; 18] = [
    "happy",
    "angry",
    "sad",
    "relaxed",
    "surprised",
    "aa",
    "ih",
    "ou",
    "ee",
    "oh",
    "blink",
    "blinkLeft",
    "blinkRight",
    "lookUp",
    "lookDown",
    "lookLeft",
    "lookRight",
    "neutral",
];
const REQUIRED: [&str; 15] = [
    "hips",
    "spine",
    "head",
    "leftUpperArm",
    "leftLowerArm",
    "leftHand",
    "rightUpperArm",
    "rightLowerArm",
    "rightHand",
    "leftUpperLeg",
    "leftLowerLeg",
    "leftFoot",
    "rightUpperLeg",
    "rightLowerLeg",
    "rightFoot",
];

fn parts(glb: &[u8]) -> Option<(Value, &[u8])> {
    if glb.len() < 20 || &glb[0..4] != b"glTF" {
        return None;
    }
    let n = u32::from_le_bytes(glb[12..16].try_into().ok()?) as usize;
    Some((serde_json::from_slice(glb.get(20..20 + n)?).ok()?, glb.get(20 + n..)?))
}

fn bone_name(role: u8, side: i8) -> Option<String> {
    let sided = |name: &str| {
        if side == 0 { None } else { Some(format!("{}{name}", if side > 0 { "left" } else { "right" })) }
    };
    match role {
        0 => Some("hips".into()),
        1 => Some("spine".into()),
        2 => Some("neck".into()),
        3 => Some("head".into()),
        4 => sided("UpperArm"),
        5 => sided("LowerArm"),
        6 => sided("Hand"),
        7 => sided("UpperLeg"),
        8 => sided("LowerLeg"),
        9 => sided("Foot"),
        10 => sided("Toes"),
        11 => sided("Shoulder"),
        12 => Some("jaw".into()),
        13 => sided("Eye"),
        14 => sided("ThumbMetacarpal"),
        15 => sided("MiddleProximal"),
        16 => Some("upperChest".into()),
        _ => None,
    }
}

/// Turns a skinned GLB into a VRM 1.0: humanoid bones by role, expressions from morph target names, the meta block with
/// the strictest permissions.
pub fn wrap(glb: &[u8], title: &str, author: &str, role: &dyn Fn(&str) -> Option<(u8, i8)>) -> anyhow::Result<Vec<u8>> {
    let (mut j, tail) = parts(glb).context("The model could not be read back as glTF")?;
    let nodes = j["nodes"].as_array().cloned().unwrap_or_default();
    let mut bones = serde_json::Map::new();
    let mut spines = vec![];
    for (i, node) in nodes.iter().enumerate() {
        let Some((r, side)) = node["name"].as_str().and_then(role) else { continue };
        if r == 1 {
            spines.push(i);
        } else if let Some(name) = bone_name(r, side) {
            bones.entry(name).or_insert_with(|| json!({"node": i}));
        }
    }
    for (name, node) in ["spine", "chest", "upperChest"].into_iter().zip(spines) {
        bones.insert(name.into(), json!({"node": node}));
    }
    let missing: Vec<&str> = REQUIRED.into_iter().filter(|b| !bones.contains_key(*b)).collect();
    if !missing.is_empty() {
        return Err(anyhow::anyhow!("A VRM needs a humanoid skeleton. No bone was found for: {}", missing.join(", ")));
    }
    let (mut preset, mut custom) = (serde_json::Map::new(), serde_json::Map::new());
    for (i, node) in nodes.iter().enumerate() {
        let Some(mesh) = node["mesh"].as_u64() else { continue };
        let mesh = &j["meshes"][mesh as usize];
        let names = mesh["extras"]["targetNames"].as_array().or_else(|| mesh["primitives"][0]["extras"]["targetNames"].as_array());
        for (index, name) in names.into_iter().flatten().enumerate() {
            let Some(name) = name.as_str() else { continue };
            let known = PRESETS.iter().find(|p| p.eq_ignore_ascii_case(name));
            let slot = if known.is_some() { &mut preset } else { &mut custom };
            let entry = slot.entry(known.map_or(name, |p| p)).or_insert_with(|| json!({"morphTargetBinds": []}));
            if let Some(binds) = entry["morphTargetBinds"].as_array_mut() {
                binds.push(json!({"node": i, "index": index, "weight": 1.0}));
            }
        }
    }
    let author = if author.trim().is_empty() { "Unknown" } else { author };
    let extension = json!({
        "specVersion": "1.0",
        "meta": {
            "name": if title.is_empty() { "Character" } else { title },
            "version": "1.0",
            "authors": [author],
            "licenseUrl": "https://vrm.dev/licenses/1.0/",
            "avatarPermission": "onlyAuthor",
            "commercialUsage": "personalNonProfit",
            "creditNotation": "unnecessary",
            "allowRedistribution": false,
            "modification": "prohibited",
        },
        "humanoid": {"humanBones": bones},
        "expressions": {"preset": preset, "custom": custom},
    });
    j["extensions"]["VRMC_vrm"] = extension;
    let mut used = j["extensionsUsed"].as_array().cloned().unwrap_or_default();
    if !used.iter().any(|u| u == "VRMC_vrm") {
        used.push(json!("VRMC_vrm"));
    }
    j["extensionsUsed"] = Value::Array(used);
    let mut text = serde_json::to_vec(&j)?;
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend(((20 + text.len() + tail.len()) as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend(tail);
    Ok(out)
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/export/vrm/tests.rs"]
mod tests;
