use super::*;
#[test]
fn exports_every_format() {
    let set: Vec<Brush> = PRESETS.iter().map(|p| model::preset(p)).collect();
    for b in &set {
        assert!(procreate::brush(b).starts_with(b"PK"));
        assert!(sut::write(b).unwrap().starts_with(b"SQLite"));
    }
    assert!(procreate::brushset("Test", &set).starts_with(b"PK"));
    assert_eq!(&abr::write(&set)[..4], &[0, 6, 0, 2]);
    let b = &set[1];
    assert_eq!(Brush::from_zip(&b.to_zip()).as_ref(), Some(b));
}
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn dump_exports() {
    let Ok(d) = std::env::var("KILN_BRUSH_DUMP") else { return };
    let d = std::path::PathBuf::from(d);
    let set: Vec<Brush> = PRESETS.iter().map(|p| model::preset(p)).collect();
    std::fs::write(d.join("pencil.brush"), procreate::brush(&set[1])).unwrap();
    std::fs::write(d.join("set.brushset"), procreate::brushset("Set", &set)).unwrap();
    std::fs::write(d.join("set.abr"), abr::write(&set)).unwrap();
    std::fs::write(d.join("pen.sut"), sut::write(&set[0]).unwrap()).unwrap();
}
