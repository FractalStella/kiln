use super::*;

#[test]
fn both_vrm_versions_of_mtoon_are_read() {
    let new = serde_json::json!({"materials": [{"extensions": {"VRMC_materials_mtoon": {"shadeColorFactor": [1.0, 0.0, 0.0]}}}]});
    assert_eq!(read(&new, 0).unwrap().shade, Some([1.0, 0.0, 0.0]));
    let old = serde_json::json!({"materials": [{}], "extensions": {"VRM": {"materialProperties": [
        {"shader": "VRM/MToon", "vectorProperties": {"_Color": [0.2, 0.4, 0.6, 1.0]}, "floatProperties": {"_BlendMode": 1.0, "_CullMode": 0.0}}]}}});
    let toon = read(&old, 0).unwrap();
    assert_eq!(toon.color, Some([0.2, 0.4, 0.6]));
    assert!(toon.cutout && toon.double_sided);
    assert_eq!(read(&serde_json::json!({"materials": [{}]}), 0), None);
}
