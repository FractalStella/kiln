use super::*;
#[test]
fn module_documents_are_not_counted() {
    let d = std::env::temp_dir().join(format!("kiln-budget2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    std::fs::write(d.join("kiln/a.kpixel"), vec![0u8; 5000]).unwrap();
    std::fs::write(d.join("x.png"), vec![0u8; 100]).unwrap();
    let b = measure(&d);
    assert_eq!(b.total, 100);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn sizes_are_grouped_and_oversized_files_warn() {
    let d = std::env::temp_dir().join(format!("kiln-budget-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("a")).unwrap();
    std::fs::create_dir_all(d.join(".godot")).unwrap();
    std::fs::write(d.join("a/big.wav"), vec![0u8; 4 * 1024 * 1024]).unwrap();
    std::fs::write(d.join("a/x.png"), vec![0u8; 1000]).unwrap();
    std::fs::write(d.join("a/x.png.import"), vec![0u8; 500]).unwrap();
    std::fs::write(d.join(".godot/cache"), vec![0u8; 9999]).unwrap();
    std::fs::write(d.join("m.gd"), "x").unwrap();
    let b = measure(&d);
    assert_eq!(b.kinds.iter().find(|k| k.0 == "Sounds").map(|k| k.1), Some(4 * 1024 * 1024));
    assert_eq!(b.kinds.iter().find(|k| k.0 == "Pictures").map(|k| k.1), Some(1000));
    assert!(b.total > 4 * 1024 * 1024 && b.total < 4 * 1024 * 1024 + 2000, "{}", b.total);
    assert!(b.warnings.iter().any(|w| w.contains("uncompressed sound")), "{:?}", b.warnings);
    assert_eq!(b.biggest[0].0, "a/big.wav");
    let _ = std::fs::remove_dir_all(&d);
}
