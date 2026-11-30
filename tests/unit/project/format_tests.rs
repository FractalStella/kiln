use super::*;
#[test]
fn zip_gets_a_manifest_and_old_files_still_load() {
    let d = std::env::temp_dir().join(format!("kiln-fmt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("a.kiln");
    write_zip(&p, &[("doc.json".into(), b"{}".to_vec()), ("manifest.json".into(), b"stale".to_vec())]).unwrap();
    let e = read_zip(&p).unwrap();
    assert_eq!(format_of(&e), 2);
    assert_eq!(e["doc.json"], b"{}".to_vec());
    assert_eq!(e.len(), 2);
    let old = d.join("old.kiln");
    {
        let f = std::fs::File::create(&old).unwrap();
        let mut z = zip::ZipWriter::new(f);
        z.start_file("doc.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"{}").unwrap();
        z.finish().unwrap();
    }
    assert_eq!(format_of(&read_zip(&old).unwrap()), 1);
    let _ = take_damage();
    let fut = d.join("fut.kiln");
    {
        let f = std::fs::File::create(&fut).unwrap();
        let mut z = zip::ZipWriter::new(f);
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(br#"{"format":9}"#).unwrap();
        z.finish().unwrap();
    }
    read_zip(&fut).unwrap();
    assert!(take_damage().iter().any(|m| m.contains("newer Kiln")));
    let _ = std::fs::remove_dir_all(&d);
}
