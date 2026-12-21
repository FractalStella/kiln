use super::*;
#[test]
fn every_bin_item_has_a_way_to_make_its_preview() {
    for id in ids() {
        assert!(drawn(&id).is_some() || command(&id, "a.png", "b.png").is_some(), "{id}");
    }
    assert_eq!(drawn("anim:zoomin").unwrap().dimensions(), (W * FRAMES as u32, H));
}
#[test]
#[ignore = "needs ffmpeg"]
fn ffmpeg_makes_every_preview() {
    let dir = std::env::temp_dir().join(format!("kiln-cut-thumbtest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.png"), dir.join("b.png"));
    sample(false).save(&a).unwrap();
    sample(true).save(&b).unwrap();
    let bad: Vec<String> = ids()
        .into_iter()
        .filter(|id| make(id, &a.display().to_string(), &b.display().to_string()).is_none_or(|i| i.dimensions() != (W * FRAMES as u32, H)))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
    let _ = std::fs::remove_dir_all(dir);
}
