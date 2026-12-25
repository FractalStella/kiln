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
#[test]
fn a_steam_upload_takes_the_newest_build_of_its_own_profile() {
    let d = std::env::temp_dir().join(format!("kiln-store-steam-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let profile = |name: &str, depot: &str| json!({"name": name, "steam_app": "480", "steam_depot": depot});
    let (windows, linux) = (profile("Windows", "481"), profile("Linux", "482"));
    assert!(steam_script(&d, &windows).is_err(), "nothing is built");
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    let mut made = vec![];
    for p in [&windows, &linux] {
        let name = p["name"].as_str().unwrap();
        let out = d.join("builds").join(name);
        std::fs::create_dir_all(&out).unwrap();
        made.push(
            crate::modules::git::tabs::projects::release::steam_files(
                "480",
                &[(out.clone(), p["steam_depot"].as_str().unwrap().to_string())],
                "1",
            )
            .unwrap(),
        );
        super::super::hub::record_build(&d, json!({"profile": name, "out": out.display().to_string()})).unwrap();
    }
    assert_eq!([steam_script(&d, &windows).unwrap(), steam_script(&d, &linux).unwrap()], [made[0].clone(), made[1].clone()]);
    assert!(steam_script(&d, &profile("Windows", "490")).is_err(), "the depot changed since the build");
    let _ = std::fs::remove_dir_all(&d);
}
