use super::*;

#[test]
fn every_godot_picture_is_replaced_at_its_own_size() {
    let dir = std::env::temp_dir().join(format!("kiln_brand_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let put = |rel: &str, w: u32, h: u32| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        image::RgbaImage::new(w, h).save(&p).unwrap();
    };
    put("main/app_icon.png", 64, 64);
    put("main/splash.png", 620, 300);
    put("platform/android/java/app/res/mipmap-hdpi/icon_background.png", 162, 162);
    put("platform/android/java/app/res/mipmap-hdpi/icon_foreground.png", 162, 162);
    put("platform/android/java/app/res/drawable/other.png", 8, 8);
    std::fs::create_dir_all(dir.join("platform/windows")).unwrap();
    std::fs::write(dir.join("platform/windows/godot.ico"), b"old").unwrap();

    let done = brand(&dir).expect("brand");
    assert_eq!(done.len(), 5, "two main pictures, two Android icons, one .ico; not the drawable: {done:?}");
    assert_eq!(image::image_dimensions(dir.join("main/splash.png")).unwrap(), (620, 300));
    let bg = image::open(dir.join("platform/android/java/app/res/mipmap-hdpi/icon_background.png")).unwrap().to_rgba8();
    assert_eq!(bg.get_pixel(0, 0).0, BACKGROUND, "the adaptive background is a plain fill");
    let splash = image::open(dir.join("main/splash.png")).unwrap().to_rgba8();
    assert_eq!(splash.get_pixel(0, 0).0[3], 0, "the splash corner stays clear: the logo is centred and small");
    assert!(splash.get_pixel(310, 150).0[3] > 0, "the logo is drawn in the middle");
    assert!(image::open(dir.join("platform/windows/godot.ico")).is_ok(), "the .ico is a real icon");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_checkout_without_the_main_pictures_is_refused() {
    let dir = std::env::temp_dir().join(format!("kiln_brand_empty_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(brand(&dir).is_err(), "Godot moved its pictures: say so instead of building with its logo");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_stock_robot_is_recognised_and_other_icons_are_not() {
    assert!(is_stock_godot_icon(r##"<svg><rect fill="#363d52"/><path fill="#478CBF" d="m1 2"/></svg>"##));
    assert!(!is_stock_godot_icon(LOGO), "Kiln's own logo is not the robot");
}
