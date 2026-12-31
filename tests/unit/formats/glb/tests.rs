use super::*;

#[test]
fn a_file_comes_back_as_it_was_packed() {
    let mut bin = Bin::default();
    assert_eq!(bin.view(b"abc"), 0);
    let places = bin.f32s(&[1.0, 2.0, 3.0, 4.0], "VEC2", 2, Some(([1.0, 2.0, 0.0], [3.0, 4.0, 0.0])));
    let times = bin.f32s(&[0.5], "SCALAR", 1, Some(([0.5; 3], [0.5; 3])));
    let indices = bin.indices(&[0, 1, 0]);
    let file = bin.pack(json!({"asset": {"version": "2.0"}})).unwrap();
    assert_eq!(file.len() % 4, 0);
    assert_eq!(file[8..12], (file.len() as u32).to_le_bytes());

    let (root, rest) = split(&file).unwrap();
    assert_eq!(root["asset"]["version"], "2.0");
    assert_eq!(&rest[4..8], b"BIN\0");
    let data = &rest[8..];
    assert_eq!(root["buffers"][0]["byteLength"], data.len());
    let bytes = |accessor: usize| {
        let view = &root["bufferViews"][root["accessors"][accessor]["bufferView"].as_u64().unwrap() as usize];
        let at = view["byteOffset"].as_u64().unwrap() as usize;
        assert_eq!(at % 4, 0, "numbers start at a multiple of their size");
        &data[at..at + view["byteLength"].as_u64().unwrap() as usize]
    };
    assert_eq!(bytes(places), bytemuck::cast_slice::<f32, u8>(&[1.0, 2.0, 3.0, 4.0]));
    assert_eq!(bytes(indices), bytemuck::cast_slice::<u32, u8>(&[0, 1, 0]));
    assert_eq!(root["accessors"][places]["max"], json!([3.0, 4.0]));
    assert_eq!(root["accessors"][times]["min"], json!([0.5]));
    assert_eq!(join(&root, rest).unwrap(), file);
}

#[test]
fn a_file_without_numbers_has_no_part_for_them() {
    let file = Bin::default().pack(json!({"asset": {}})).unwrap();
    let (root, rest) = split(&file).unwrap();
    assert!(rest.is_empty() && root["buffers"].is_null());
}

#[test]
fn what_is_no_glb_is_refused_and_a_gltf_is_plain_json() {
    let file = Bin::default().pack(json!({"asset": {}})).unwrap();
    assert!(split(&file[..15]).is_none() && split(&file[..22]).is_none() && split(b"{\"asset\": 1, \"nodes\": []}").is_none());
    assert_eq!(json_of(&file), json_of(b"{\"asset\": {}}"));
    assert_eq!(json_of(b"no"), None);
}
