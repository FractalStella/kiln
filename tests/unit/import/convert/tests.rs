    use super::*;
    #[test] #[ignore] fn converts_a_blender_fbx() {
        let (Ok(_), Ok(fbx)) = (std::env::var("KILN_GODOT"), std::env::var("KILN_TEST_FBX")) else { return };
        let out = fbx_to_glb(Path::new(&fbx)).expect("convert"); let bytes = std::fs::read(&out).unwrap(); assert_eq!(&bytes[0..4], b"glTF");
        let gl = gltf::Gltf::from_slice(&bytes).expect("valid glb"); assert!(gl.document.meshes().count() >= 1); let _ = std::fs::remove_file(out);
    }
