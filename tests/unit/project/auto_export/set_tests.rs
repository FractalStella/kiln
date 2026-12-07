use super::ForgeFile;
#[test]
fn a_set_opens_into_its_files_and_keeps_its_errors() {
    let files = ForgeFile::expand(vec![
        ForgeFile::set("meshes", || Ok(vec![("a.glb".into(), vec![1]), ("a.tscn".into(), vec![2])])),
        ForgeFile::new("sfx", "b.wav", vec![3]),
    ])
    .unwrap();
    assert_eq!(
        files.iter().map(|f| (f.kind, f.name.as_str())).collect::<Vec<_>>(),
        [("meshes", "a.glb"), ("meshes", "a.tscn"), ("sfx", "b.wav")]
    );
    assert!(ForgeFile::expand(vec![ForgeFile::set("meshes", || Err(anyhow::anyhow!("no")))]).is_err());
}
