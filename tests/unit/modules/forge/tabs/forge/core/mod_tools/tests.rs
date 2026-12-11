use super::*;

#[test]
fn a_template_zip_has_a_manifest_and_a_signature_can_be_added() {
    let d = std::env::temp_dir().join(format!("kiln-modtpl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("project.godot"), "config/name=\"Quest\"\n").unwrap();
    let zip_path = template(&d, "winter pack!", &d).unwrap();
    assert!(zip_path.ends_with("winterpack.zip"));
    assert_eq!(mod_folder(&zip_path).as_deref(), Some("winterpack"));
    add_signature(&zip_path, "winterpack", "abc=").unwrap();
    add_signature(&zip_path, "winterpack", "xyz=").unwrap();
    let mut z = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
    let mut sig = String::new();
    std::io::Read::read_to_string(&mut z.by_name("kiln_mods/winterpack/mod.sig").unwrap(), &mut sig).unwrap();
    assert_eq!(sig, "xyz=");
    assert!(template(&d, "!!", &d).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn two_games_with_the_same_folder_name_get_different_keys() {
    let d = std::env::temp_dir().join(format!("kiln-modkey-{}", std::process::id()));
    let a = d.join("one").join("game");
    let b = d.join("two").join("game");
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let keys = d.join("keys");
    assert_ne!(private_key_in(&keys, &a), private_key_in(&keys, &b));
    assert_eq!(private_key_in(&keys, &a), private_key_in(&keys, &a));
    let _ = std::fs::remove_dir_all(&d);
}
