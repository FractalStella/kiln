use super::{ForgeFile, wait, write_to_folders};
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

#[test]
fn folder_target_survives_expand_and_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let files = vec![
        ForgeFile::new("scenes", "hero.glb", vec![1]).to_folder(dir.path()),
        ForgeFile::set("textures", || Ok(vec![("a.png".into(), vec![2]), ("b.png".into(), vec![3])])).to_folder(dir.path()),
        ForgeFile::new("scenes", "game_only.tscn", vec![4]),
    ];
    let out = ForgeFile::expand(files).unwrap();
    assert_eq!(out.iter().filter(|f| f.to.as_deref() == Some(dir.path())).count(), 3);
    assert!(out.iter().any(|f| f.name == "game_only.tscn" && f.to.is_none()));
    write_to_folders(out.into_iter().filter(|f| f.to.is_some()).collect(), false);
    wait();
    for (n, b) in [("hero.glb", 1u8), ("a.png", 2), ("b.png", 3)] {
        assert_eq!(std::fs::read(dir.path().join(n)).unwrap(), [b]);
    }
    assert!(!dir.path().join("game_only.tscn").exists());
}
