use super::*;
#[test]
fn edits_undo_and_save_and_load_back() {
    let mut t = PhotoTab::default();
    t.bring_in("a", RgbaImage::from_pixel(40, 30, image::Rgba([10, 20, 30, 255])));
    t.remember();
    t.tool = Tool::Box;
    t.finish_mark(vec2(5.0, 5.0), vec2(20.0, 20.0));
    t.remember();
    assert_eq!(t.doc.layers.len(), 2);
    t.crop = Some((vec2(0.0, 0.0), vec2(20.0, 25.0)));
    t.apply_crop();
    t.remember();
    assert_eq!((t.doc.w, t.doc.h), (20, 25));
    t.history(true);
    assert_eq!((t.doc.w, t.doc.h), (40, 30));
    t.history(false);
    assert_eq!((t.doc.w, t.doc.h), (20, 25));
    for ext in ["png", "jpg", "webp"] {
        let b = t.encoded(ext).unwrap();
        let back = crate::imgfmt::load(&b).unwrap();
        assert_eq!((back.width(), back.height()), (20, 25), "{ext}");
    }
    assert_eq!(constrain(Tool::Crop, vec2(10.0, 10.0), vec2(30.0, 15.0)), vec2(30.0, 30.0));
    let mut u = PhotoTab::default();
    u.bring_in("b", RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255])));
    u.remember();
    u.history(true);
    assert_eq!(u.doc.layers.len(), 1, "undo never takes the opened picture away");
    u.adjust.brightness = 0.5;
    u.remember();
    u.history(true);
    assert!(u.adjust.is_neutral() && u.doc.layers.len() == 1);
    t.tool = Tool::Hide;
    t.finish_mark(vec2(-5.0, -5.0), vec2(100.0, 100.0));
    assert_eq!(t.doc.layers.last().unwrap().name, "Hidden part");
}
