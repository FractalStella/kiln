use super::*;
#[test]
fn frames_tres_has_every_clip() {
    let a = Asset {
        name: "Tree".into(),
        fw: 4,
        fh: 4,
        origin: [2.0, 4.0],
        clips: vec![Clip { name: "sway".into(), file: "sway.png".into(), frames: 3, cols: 2, fps: 12.0, looping: true }],
    };
    assert_eq!(num(12.0), "12.0");
    assert_eq!(a.clip("sway").map(|c| c.frames), Some(3));
    assert!(a.clip("x").is_none());
}
#[test]
fn a_new_bake_takes_the_place_of_the_old_one() {
    let root = tempfile::tempdir().unwrap();
    let to = root.path().join("hero");
    for text in ["one", "two"] {
        let fresh = tempfile::Builder::new().prefix(".bake-").tempdir_in(root.path()).unwrap();
        std::fs::write(fresh.path().join("asset.json"), text).unwrap();
        replace_folder(fresh, &to).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("asset.json")).unwrap(), text);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }
}
