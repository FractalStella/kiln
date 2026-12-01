use super::*;
fn project(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-pics-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    d
}
fn make(path: &Path, w: u32, h: u32, alpha: bool) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut img = image::RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels_mut() {
        *p = image::Rgba([(x * 255 / w.max(1)) as u8, (y * 255 / h.max(1)) as u8, 90, if alpha && x < w / 2 { 0 } else { 255 }]);
    }
    img.save(path).unwrap();
}
#[test]
fn optimise_shrinks_into_a_copy_and_leaves_originals() {
    let d = project("opt");
    make(&d.join("cg/a.png"), 400, 200, false);
    make(&d.join("cg/sub/b.png"), 100, 100, true);
    let r = optimise(
        &d,
        &d.join("cg"),
        &d.join("cg_optimised"),
        Opts { max_edge: 200, jpeg_quality: 80, opaque_to_jpeg: true, lossy_webp: false },
    );
    assert_eq!(r.files, 2);
    assert!(r.failed.is_empty());
    assert_eq!(image::image_dimensions(d.join("cg/a.png")).unwrap(), (400, 200));
    assert!(d.join("cg_optimised/a.jpg").exists() && !d.join("cg_optimised/a.png").exists());
    assert_eq!(image::image_dimensions(d.join("cg_optimised/a.jpg")).unwrap(), (200, 100));
    assert!(d.join("cg_optimised/sub/b.png").exists());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn thumbnails_fill_the_box_and_set_the_moment() {
    let d = project("thumb");
    make(&d.join("cg/one.png"), 800, 300, false);
    make(&d.join("cg/two.png"), 50, 50, false);
    std::fs::write(d.join("kiln/moments.json"), r#"[{"id":"one","kind":"image","path":"res://cg/one.png"},{"id":"set","kind":"image","pages":["res://cg/two.png","res://cg/one.png"]},{"id":"has","kind":"image","path":"res://cg/one.png","thumb":"res://x.png"},{"id":"ev","kind":"events","path":"res://events/a.json"}]"#).unwrap();
    let (n, notes) = thumbnails(&d, 160, 100, false);
    assert_eq!(n, 2, "{notes:?}");
    assert_eq!(image::image_dimensions(d.join("kiln/thumbs/one.png")).unwrap(), (160, 100));
    let m: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(d.join("kiln/moments.json")).unwrap()).unwrap();
    assert_eq!(m[0]["thumb"], "res://kiln/thumbs/one.png");
    assert_eq!(m[1]["thumb"], "res://kiln/thumbs/set.png");
    assert_eq!(m[2]["thumb"], "res://x.png");
    assert!(m[3]["thumb"].is_null());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn shelf_packing_never_overlaps_or_leaves_the_page() {
    let sizes: Vec<(String, u32, u32)> = (0..30).map(|i| (format!("s{i}"), 40 + (i * 7) % 60, 30 + (i * 13) % 70)).collect();
    let placed = shelf_pack(&sizes, 256, 2).unwrap();
    assert_eq!(placed.len(), 30);
    for (i, a) in placed.iter().enumerate() {
        assert!(a.x + a.w <= 256 && a.y + a.h <= 256);
        for b in &placed[i + 1..] {
            if a.page == b.page {
                assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} {b:?}");
            }
        }
    }
    assert!(placed.iter().map(|p| p.page).max().unwrap() >= 1);
    assert!(shelf_pack(&[("big".into(), 300, 10)], 256, 2).is_err());
}
#[test]
fn atlas_writes_pages_index_and_textures() {
    let d = project("atlas");
    make(&d.join("spr/a.png"), 30, 20, true);
    make(&d.join("spr/b.png"), 16, 16, false);
    let (n, pages) = pack_atlas(&d, &d.join("spr"), "ui", 128).unwrap();
    assert_eq!((n, pages), (2, 1));
    assert_eq!(image::image_dimensions(d.join("atlas/ui_0.png")).unwrap(), (128, 128));
    let idx: Value = serde_json::from_str(&std::fs::read_to_string(d.join("atlas/ui.json")).unwrap()).unwrap();
    assert_eq!(idx["a"]["w"], 30);
    let tres = std::fs::read_to_string(d.join("atlas/ui_a.tres")).unwrap();
    assert!(tres.contains("res://atlas/ui_0.png") && tres.contains("Rect2("));
    assert!(pack_atlas(&d, &d.join("nothing"), "x", 128).is_err());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn batch_import_edits_only_existing_sidecars() {
    let d = project("imp");
    make(&d.join("cg/a.png"), 8, 8, false);
    make(&d.join("cg/b.png"), 8, 8, false);
    std::fs::write(d.join("cg/a.png.import"), "[remap]\nimporter=\"texture\"\n\n[params]\n\ncompress/mode=0\n").unwrap();
    let n = batch_import_value(&d, &d.join("cg"), "compress/mode", "2");
    assert_eq!(n, 1);
    assert!(std::fs::read_to_string(d.join("cg/a.png.import")).unwrap().contains("compress/mode=2"));
    assert!(!d.join("cg/b.png.import").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn scene_moments_take_their_cover_or_the_first_picture_they_use() {
    let d = std::env::temp_dir().join(format!("kiln-cover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("art")).unwrap();
    image::RgbaImage::new(4, 4).save(d.join("art/bg.png")).unwrap();
    std::fs::write(d.join("a.tscn"), "[ext_resource type=\"Texture2D\" path=\"res://missing.png\" id=\"1\"]\n[ext_resource type=\"Texture2D\" path=\"res://art/bg.png\" id=\"2\"]\n").unwrap();
    assert_eq!(cover_source(&d, &json!({"path": "res://a.tscn"})).as_deref(), Some("res://art/bg.png"));
    assert_eq!(cover_source(&d, &json!({"path": "res://a.tscn", "cover": "res://art/c.webp"})).as_deref(), Some("res://art/c.webp"));
    assert_eq!(cover_source(&d, &json!({"path": "res://art/bg.png"})).as_deref(), Some("res://art/bg.png"));
    assert_eq!(cover_source(&d, &json!({"path": "res://none.tscn"})), None);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn extrusion_repeats_border_pixels_into_the_padding() {
    let mut sheet = image::RgbaImage::new(10, 10);
    for x in 3..6 {
        for y in 3..6 {
            sheet.put_pixel(x, y, image::Rgba([200, 10, 10, 255]));
        }
    }
    extrude(&mut sheet, 3, 3, 3, 3, 2);
    assert_eq!(sheet.get_pixel(1, 4)[0], 200);
    assert_eq!(sheet.get_pixel(4, 7)[0], 200);
    assert_eq!(sheet.get_pixel(1, 1)[0], 200);
    assert_eq!(sheet.get_pixel(9, 9)[0], 0);
}
