// Humanoid figures: the standard bone names, which bone of an imported skeleton plays which role, and the
// saved pose and clip library. Used by Pose, Model and Forge's cutscenes.
use std::collections::HashMap;

pub mod clips;

pub const BONES: [&str; 17] = [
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

pub fn bone_words(name: &str) -> Vec<String> {
    let cs: Vec<char> = name.chars().collect();
    let mut out = vec![];
    let mut cur = String::new();
    for (i, ch) in cs.iter().enumerate() {
        if !ch.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if ch.is_uppercase() && i > 0 && cs[i - 1].is_lowercase() && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        cur.extend(ch.to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    const BODY: [&str; 15] = [
        "thigh", "upperarm", "forearm", "hand", "foot", "calf", "clavicle", "shin", "arm", "leg", "upleg", "toe", "shoulder", "knee",
        "elbow",
    ];
    out.into_iter()
        .flat_map(|t| {
            for pre in ["l", "r"] {
                if let Some(rest) = t.strip_prefix(pre) {
                    if BODY.contains(&rest) {
                        return vec![pre.to_string(), rest.to_string()];
                    }
                }
            }
            vec![t]
        })
        .collect()
}

pub static VRM_ROLES: std::sync::LazyLock<std::sync::Mutex<HashMap<String, (u8, i8)>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

pub fn bone_role(name: &str) -> Option<(u8, i8)> {
    if let Some(r) = VRM_ROLES.lock().ok().and_then(|g| g.get(name).copied()) {
        return Some(r);
    }
    let tk = bone_words(name);
    let has = |w: &str| tk.iter().any(|t| t == w);
    let pre = |w: &str| tk.iter().any(|t| t.starts_with(w));
    for bad in [
        "twist",
        "roll",
        "ik",
        "pole",
        "target",
        "end",
        "nub",
        "ctrl",
        "mch",
        "helper",
        "jiggle",
        "tweak",
        "socket",
        "adjust",
        "null",
        "offset",
        "weapon",
        "prop",
        "breast",
        "boob",
        "butt",
        "hair",
        "skirt",
        "tail",
        "thumb",
        "index",
        "middle",
        "ring",
        "pinky",
        "finger",
        "eye",
        "jaw",
        "tongue",
        "lip",
        "brow",
        "cheek",
        "ear",
        "nose",
        "teeth",
        "corrective",
        "piston",
        "dummy",
        "attach",
        "carpal",
        "metacarpal",
        "physics",
        "dyn",
        "cloth",
    ] {
        if tk.iter().any(|t| t == bad || (bad.len() > 3 && t.starts_with(bad))) {
            return None;
        }
    }
    let side = if has("l") || has("left") {
        1
    } else if has("r") || has("right") {
        -1
    } else {
        0
    };
    let (arm, leg) = (has("arm"), has("leg"));
    if pre("head") && !pre("headtop") {
        return Some((3, 0));
    }
    if pre("neck") {
        return Some((2, 0));
    }
    if side != 0 {
        let r = if has("clavicle") || has("collar") || has("collarbone") || has("shoulder") {
            11
        } else if has("forearm") || has("lowerarm") || (arm && (has("lower") || has("fore"))) || has("elbow") {
            5
        } else if has("upperarm") || has("uparm") || arm || has("bicep") {
            4
        } else if has("hand") || has("wrist") {
            6
        } else if has("thigh") || has("upleg") || has("upperleg") || (leg && (has("up") || has("upper"))) || has("femur") || has("hip") {
            7
        } else if has("shin") || has("calf") || has("knee") || has("lowerleg") || has("crus") || leg {
            8
        } else if has("foot") || has("ankle") {
            9
        } else if pre("toe") || has("ball") {
            10
        } else {
            return None;
        };
        return Some((r, side));
    }
    if has("pelvis") || has("hips") || has("hip") {
        return Some((0, 0));
    }
    if pre("spine") || pre("chest") || has("abdomen") || has("torso") || has("waist") || has("belly") || has("stomach") {
        return Some((1, 0));
    }
    None
}
