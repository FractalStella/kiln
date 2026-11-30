use super::*;
#[test]
fn reads_vrm1_and_vrm0() {
    let v1 = serde_json::json!({"nodes": [{"name": "Hips"}, {"name": "Arm_L"}], "extensions": {"VRMC_vrm": {"specVersion": "1.0", "meta": {"name": "Mira", "authors": ["A", "B"]}, "humanoid": {"humanBones": {"hips": {"node": 0}, "leftUpperArm": {"node": 1}}}, "expressions": {"preset": {"happy": {}, "blink": {}}, "custom": {"wink": {}}}}}});
    let b = serde_json::to_vec(&v1).unwrap();
    let i = parse(&b).unwrap();
    assert_eq!((i.version.as_str(), i.name.as_str(), i.author.as_str()), ("1.0", "Mira", "A, B"));
    assert_eq!(i.bones.len(), 2);
    assert_eq!(i.expressions.len(), 3);
    let r = roles(&b, &i);
    assert_eq!(r.get("Hips"), Some(&(0, 0)));
    assert_eq!(r.get("Arm_L"), Some(&(4, 1)));
    let v0 = serde_json::json!({"nodes": [{"name": "J_Bip_C_Head"}], "extensions": {"VRM": {"specVersion": "0.0", "meta": {"title": "Old", "author": "Z"}, "humanoid": {"humanBones": [{"bone": "head", "node": 0}]}, "blendShapeMaster": {"blendShapeGroups": [{"name": "Joy"}]}}}});
    let b0 = serde_json::to_vec(&v0).unwrap();
    let i0 = parse(&b0).unwrap();
    assert_eq!(i0.name, "Old");
    assert_eq!(roles(&b0, &i0).get("J_Bip_C_Head"), Some(&(3, 0)));
    assert_eq!(i0.expressions, vec!["Joy".to_string()]);
}

#[test]
fn expression_shapes_are_read_from_sparse_targets_and_follow_a_resized_mesh() {
    let mut bin = vec![];
    for p in [[0.0f32, 0.0, 0.0], [0.0, 2.0, 0.0], [1.0, 1.0, 0.0]] {
        bin.extend(p.iter().flat_map(|v| v.to_le_bytes()));
    }
    bin.extend([1u8, 0, 0, 0]);
    bin.extend([0.0f32, 0.1, 0.0].iter().flat_map(|v| v.to_le_bytes()));
    let json = serde_json::json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": bin.len()}],
        "bufferViews": [{"byteOffset": 0, "byteLength": 36}, {"byteOffset": 36, "byteLength": 4}, {"byteOffset": 40, "byteLength": 12}],
        "accessors": [
            {"bufferView": 0, "count": 3, "type": "VEC3", "componentType": 5126},
            {"count": 3, "type": "VEC3", "componentType": 5126,
             "sparse": {"count": 1, "indices": {"bufferView": 1, "componentType": 5121}, "values": {"bufferView": 2}}}
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "targets": [{"POSITION": 1}]}]}],
        "nodes": [{"mesh": 0}],
        "extensions": {"VRMC_vrm": {"expressions": {"preset": {"happy": {"morphTargetBinds": [{"node": 0, "index": 0, "weight": 0.5}]}}}}}
    });
    let mut text = serde_json::to_vec(&json).unwrap();
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut glb = b"glTF".to_vec();
    glb.extend(2u32.to_le_bytes());
    glb.extend(((28 + text.len() + bin.len()) as u32).to_le_bytes());
    glb.extend((text.len() as u32).to_le_bytes());
    glb.extend(b"JSON");
    glb.extend(&text);
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(&bin);
    let cloud = shapes(&glb);
    assert_eq!(cloud.len(), 3);
    let fitted = fit_shapes(&cloud, &[[0.0, 0.0, 0.0], [0.0, 4.0, 0.0], [2.0, 2.0, 0.0]]);
    assert_eq!(fitted.len(), 1);
    assert_eq!(fitted[0].0, "happy");
    assert_eq!(fitted[0].1.len(), 1);
    assert!((fitted[0].1[0].1[1] - 0.1).abs() < 1e-5, "{:?}", fitted[0].1);
}
