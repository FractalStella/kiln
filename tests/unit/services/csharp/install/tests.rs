use super::*;
fn pack(path: &Path, files: &[&str]) {
    let with: Vec<(&str, &[u8])> = files.iter().map(|name| (*name, &b"x"[..])).collect();
    pack_with(path, &with);
}
fn pack_with(path: &Path, files: &[(&str, &[u8])]) {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(std::fs::File::create(path).unwrap(), flate2::Compression::fast()));
    for (name, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder.append_data(&mut header, name, *data).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap();
}
#[test]
#[ignore = "needs a C# pack: set KILN_CSHARP_PACK"]
fn the_real_package_installs() {
    let archive = PathBuf::from(std::env::var("KILN_CSHARP_PACK").expect("KILN_CSHARP_PACK"));
    let d = std::env::temp_dir().join(format!("kiln-csreal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let setup = Setup::at(&d);
    install_pack(&setup, &archive).unwrap();
    let have = setup.parts();
    assert!(have[2].1 && have[3].1, "{have:?}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert!(std::fs::metadata(setup.engine_binary()).unwrap().permissions().mode() & 0o111 != 0, "the engine is not runnable");
    }
    for file in ["linux_release.x86_64", "windows_release_x86_64.exe"] {
        assert!(setup.root.join("templates").join(file).is_file(), "{file}");
    }
    let _ = std::fs::remove_dir_all(d);
}
// CI runs this before tools/test.sh so the C# engine test finds every part in target/csdata, as on a machine where
// Kiln installed C#. The same downloads and checksums as Kiln's own installer.
#[test]
#[ignore = "dev tool: installs C# into KILN_CSHARP_DATA from the pack at KILN_CSHARP_PACK"]
fn install_csharp_for_the_engine_tests() {
    let data = PathBuf::from(std::env::var("KILN_CSHARP_DATA").expect("KILN_CSHARP_DATA"));
    let archive = PathBuf::from(std::env::var("KILN_CSHARP_PACK").expect("KILN_CSHARP_PACK"));
    let setup = Setup::at(&data);
    run(&setup, Some(&archive)).unwrap();
    assert!(setup.ready(), "{:?}", setup.parts());
}
#[test]
fn a_pack_installs_removes_and_wrong_files_change_nothing() {
    let d = std::env::temp_dir().join(format!("kiln-cspack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let setup = Setup::at(&d);
    pack(&d.join("wrong.tar.gz"), &["readme.txt"]);
    assert!(install_pack(&setup, &d.join("wrong.tar.gz")).is_err());
    assert!(!setup.engine_dir().exists() && !setup.root.join("pack.new").exists());
    let program = format!("engine/{}", crate::csharp::ENGINE_BINARY);
    let files = [program.as_str(), "engine/GodotSharp/Api/a.dll", "nupkgs/Godot.NET.Sdk.4.7.0.nupkg"];
    pack(&d.join("unstamped.tar.gz"), &files);
    install_pack(&setup, &d.join("unstamped.tar.gz")).unwrap();
    assert!(!setup.parts()[2].1 || env!("KILN_ENGINE_PATCHES").is_empty(), "an engine without this Kiln's patches id is refused");
    let mut with: Vec<(&str, &[u8])> = files.iter().map(|name| (*name, &b"x"[..])).collect();
    with.push(("engine/kiln-patches.txt", env!("KILN_ENGINE_PATCHES").as_bytes()));
    pack_with(&d.join("good.tar.gz"), &with);
    install_pack(&setup, &d.join("good.tar.gz")).unwrap();
    let have = setup.parts();
    assert!(have[2].1 && have[3].1 && !have[0].1 && !setup.ready(), "{have:?}");
    remove(&setup).unwrap();
    assert!(!setup.root.exists() && d.join("good.tar.gz").exists());
    let _ = std::fs::remove_dir_all(d);
}
