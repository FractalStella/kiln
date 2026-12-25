use super::*;

#[test]
fn files_are_sorted_into_preview_kinds() {
    assert_eq!(kind_of(Path::new("a.PNG")), Some(Kind::Image));
    assert_eq!(kind_of(Path::new("a.wav")), Some(Kind::Audio));
    assert_eq!(kind_of(Path::new("a.dll")), Some(Kind::Binary));
    assert_eq!(kind_of(Path::new("a.cs")), None);
    assert_eq!(kind_of(Path::new("Makefile")), None);
}

#[test]
fn sizes_read_plainly() {
    assert_eq!(crate::util::text::size_text(12), "12 bytes");
    assert_eq!(crate::util::text::size_text(2048), "2.0 KB");
    assert_eq!(crate::util::text::size_text(3 * 1048576), "3.0 MB");
}

#[test]
fn a_picture_loads_with_its_size() {
    let dir = std::env::temp_dir().join(format!("kiln_code_preview_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("p.png");
    image::RgbaImage::from_pixel(7, 5, image::Rgba([255, 0, 0, 255])).save(&file).unwrap();
    let ctx = egui::Context::default();
    let mut shown = load(&ctx, &file, Kind::Image);
    while shown.size.is_none() && shown.error.is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        shown.take(&ctx);
    }
    assert_eq!(shown.size, Some([7, 5]));
    assert!(shown.texture.is_some());
    let bad = dir.join("bad.png");
    std::fs::write(&bad, b"not a picture").unwrap();
    let mut shown = load(&ctx, &bad, Kind::Image);
    while shown.error.is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        shown.take(&ctx);
    }
}
