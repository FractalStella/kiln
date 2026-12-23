use super::*;
#[test]
fn store_art_is_checked_by_size() {
    let d = std::env::temp_dir().join(format!("kiln-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("store/steam")).unwrap();
    std::fs::create_dir_all(d.join("store/itch")).unwrap();
    image::RgbaImage::new(460, 215).save(d.join("store/steam/header.png")).unwrap();
    image::RgbaImage::new(100, 100).save(d.join("store/steam/capsule_small.png")).unwrap();
    image::RgbaImage::new(640, 520).save(d.join("store/itch/cover.png")).unwrap();
    let s = check(&d, STEAM);
    assert!(s[0].1 && !s[1].1 && s[1].2.contains("needs 231 × 87") && !s[2].1 && s[2].2.contains("missing"));
    let i = check(&d, ITCH);
    assert!(i[0].1 && !i[1].1);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn dates_format() {
    assert_eq!(fmt_time(0), "1970-01-01 00:00");
    assert_eq!(fmt_time(1_700_000_000), "2023-11-14 22:13");
}
