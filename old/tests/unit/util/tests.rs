use super::files::*;

#[test]
fn save_file_replaces_in_place_and_leaves_no_temp_file() {
    let dir = std::env::temp_dir().join(format!("kiln-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("scene.tscn");
    save_file(&file, "one").unwrap();
    save_file(&file, "two").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "two");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = dir.join("link.tscn");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        save_file(&link, "three").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "three");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o755);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn blend_spaces_round_trip_every_stored_code() {
    use super::color::BlendSpace;
    for space in [BlendSpace::Linear, BlendSpace::Gamma] {
        for v in 0..=255u8 {
            assert_eq!(space.encode(space.decode(v)), v, "{space:?} {v}");
        }
        assert_eq!(BlendSpace::from_key(space.key()), Some(space));
    }
}

#[test]
fn hex_colours_are_read_with_three_six_or_eight_digits() {
    use super::color::{parse_hex, parse_rgb};
    assert_eq!(parse_hex("#ff7a2e"), Some([255, 122, 46, 255]));
    assert_eq!(parse_hex(" FF7A2E80 "), Some([255, 122, 46, 128]));
    assert_eq!(parse_hex("#f80"), Some([255, 136, 0, 255]));
    assert_eq!(parse_rgb("#ff7a2e80"), Some([255, 122, 46]));
    for wrong in ["", "#", "red", "#12", "#12345", "#gggggg", "#+1+2+3", "é1234", "#1234567"] {
        assert_eq!(parse_hex(wrong), None, "{wrong}");
    }
}
