use super::*;

fn glb(json: &Value) -> Vec<u8> {
    let mut text = serde_json::to_vec(json).unwrap();
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend(((20 + text.len()) as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out
}

#[test]
fn a_humanoid_skeleton_gets_the_vrm_extension_and_a_partial_one_is_refused() {
    let nodes: Vec<Value> = REQUIRED.iter().map(|n| json!({"name": n})).chain([json!({"name": "face", "mesh": 0})]).collect();
    let file = json!({"asset": {"version": "2.0"}, "nodes": nodes, "meshes": [{"extras": {"targetNames": ["Happy", "wink thing"]}}]});
    let role = |name: &str| -> Option<(u8, i8)> {
        let at = REQUIRED.iter().position(|b| *b == name)?;
        Some(
            [(0, 0), (1, 0), (3, 0), (4, 1), (5, 1), (6, 1), (4, -1), (5, -1), (6, -1), (7, 1), (8, 1), (9, 1), (7, -1), (8, -1), (9, -1)]
                [at],
        )
    };
    let made = wrap(&glb(&file), "Hero", "", &role).unwrap();
    let (back, _) = glb::split(&made).unwrap();
    assert_eq!(back["extensions"]["VRMC_vrm"]["humanoid"]["humanBones"]["leftHand"]["node"], 5);
    assert!(back["extensions"]["VRMC_vrm"]["expressions"]["preset"]["happy"].is_object());
    assert!(back["extensions"]["VRMC_vrm"]["expressions"]["custom"]["wink thing"].is_object());
    let partial = json!({"asset": {"version": "2.0"}, "nodes": [{"name": "hips"}]});
    assert!(format!("{:#}", wrap(&glb(&partial), "Hero", "", &role).unwrap_err()).contains("leftHand"));
}
