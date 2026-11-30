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
