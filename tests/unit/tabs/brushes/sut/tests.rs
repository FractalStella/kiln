#[test]
fn writes_a_sqlite_sub_tool() {
    let b = super::super::model::preset("Inking pen");
    let bytes = super::write(&b).unwrap();
    assert!(bytes.starts_with(b"SQLite format 3\0"));
    let p = std::env::temp_dir().join("kiln-sut-test.sut");
    std::fs::write(&p, &bytes).unwrap();
    let c = rusqlite::Connection::open(&p).unwrap();
    let (size, show): (f64, Vec<u8>) =
        c.query_row("SELECT BrushSize, VariantShowParam FROM Variant", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(size, 10.0);
    assert_eq!(&show[..4], &12u32.to_be_bytes());
    let eff: Vec<u8> = c.query_row("SELECT BrushSizeEffector FROM Variant", [], |r| r.get(0)).unwrap();
    assert_eq!(u32::from_be_bytes(eff[8..12].try_into().unwrap()), 0x10);
    let _ = std::fs::remove_file(p);
}
