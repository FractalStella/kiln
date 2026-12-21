use super::*;
#[test]
#[ignore = "needs Blender, an FBX (KILN_TEST_FBX) and the patched engine (KILN_GODOT)"]
fn converts_a_blender_fbx() {
    let (Ok(_), Ok(fbx)) = (std::env::var("KILN_GODOT"), std::env::var("KILN_TEST_FBX")) else { return };
    let out = fbx_to_glb(Path::new(&fbx)).expect("convert");
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(&bytes[0..4], b"glTF");
    let gl = gltf::Gltf::from_slice(&bytes).expect("valid glb");
    assert!(gl.document.meshes().count() >= 1);
    let _ = std::fs::remove_file(out);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_collada_file_is_read_by_the_engine_without_blender() {
    if crate::platform::engine::binary().is_none() {
        return;
    }
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/triangle.dae");
    let out = to_glb(&sample).expect("convert");
    let gl = gltf::Gltf::from_slice(&std::fs::read(&out).unwrap()).expect("valid glb");
    assert_eq!(gl.document.meshes().count(), 1);
    let _ = std::fs::remove_file(out);
}
