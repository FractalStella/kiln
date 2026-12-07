use super::*;

fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut b = tar::Builder::new(gz);
    for (n, d) in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(d.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, n, *d).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap()
}
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-edl-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}
fn hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn the_newest_release_that_has_the_engine_is_found() {
    let list = serde_json::json!([
        {"tag_name": "v0.22.0", "assets": [{"name": "kiln-linux-x86_64", "browser_download_url": "https://x/a", "size": 5}]},
        {"tag_name": "v0.21.0", "assets": [{"name": "kiln-engine-linux-x86_64.tar.gz", "browser_download_url": "https://x/e", "size": 99, "digest": "sha256:ABCD"}]},
    ]);
    assert_eq!(
        find_asset(&list, "kiln-engine-linux-x86_64.tar.gz"),
        Some(("0.21.0".into(), "https://x/e".into(), 99, Some("abcd".into())))
    );
    assert_eq!(find_asset(&list, "kiln-engine-windows-x86_64.zip"), None);
}

#[test]
fn the_engine_is_unpacked_made_runnable_and_replaces_the_old_one() {
    let d = dir("ok");
    let dest = d.join("engine");
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::write(dest.join("kiln-godot"), "old").unwrap();
    let data = archive(&[("kiln-godot", b"#!/bin/sh\necho new\n"), ("godot-LICENSE.txt", b"mit")]);
    install_from_bytes(&data, &dest, Some(&hex(&data))).unwrap();
    assert_eq!(std::fs::read_to_string(dest.join("kiln-godot")).unwrap(), "#!/bin/sh\necho new\n");
    assert!(dest.join("godot-LICENSE.txt").is_file() && !dest.with_extension("part").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(dest.join("kiln-godot")).unwrap().permissions().mode() & 0o111, 0o111);
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_damaged_download_is_refused_and_nothing_is_changed() {
    let d = dir("bad");
    let dest = d.join("engine");
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::write(dest.join("kiln-godot"), "old").unwrap();
    let data = archive(&[("kiln-godot", b"new")]);
    let err = install_from_bytes(&data, &dest, Some(&hex(b"something else"))).unwrap_err().to_string();
    assert!(err.contains("damaged"), "{err}");
    assert_eq!(std::fs::read_to_string(dest.join("kiln-godot")).unwrap(), "old");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_archive_without_the_engine_or_with_paths_that_climb_out_is_not_installed() {
    let d = dir("evil");
    let dest = d.join("engine");
    let data = archive(&[("notes.txt", b"hi")]);
    assert!(format!("{:#}", install_from_bytes(&data, &dest, None).unwrap_err()).contains("does not contain"));
    let data = archive(&[("kiln-godot", b"x"), ("a/b/c/evil.txt", b"x")]);
    install_from_bytes(&data, &dest, None).unwrap();
    assert!(dest.join("kiln-godot").is_file() && !dest.join("evil.txt").exists() && !d.join("evil.txt").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_local_release_page_can_be_downloaded_end_to_end() {
    let d = dir("net");
    let dest = d.join("engine");
    let data = archive(&[("kiln-godot", b"#!/bin/sh\n"), ("godot-LICENSE.txt", b"mit")]);
    let digest = hex(&data);
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let body = data.clone();
    let t = std::thread::spawn(move || {
        for _ in 0..2 {
            let rq = server.recv().unwrap();
            let url = rq.url().to_string();
            if url.starts_with("/releases") {
                let j = serde_json::json!([{"tag_name": "v9.9.9", "assets": [{"name": asset_name().unwrap_or_default(), "browser_download_url": format!("http://127.0.0.1:{port}/asset"), "size": body.len(), "digest": format!("sha256:{digest}")}]}]);
                rq.respond(tiny_http::Response::from_string(j.to_string())).unwrap();
            } else {
                rq.respond(tiny_http::Response::from_data(body.clone())).unwrap();
            }
        }
    });
    unsafe {
        std::env::set_var("KILN_ENGINE_RELEASES_URL", format!("http://127.0.0.1:{port}/releases"));
    }
    if asset_name().is_some() {
        check_blocking().unwrap();
        assert!(matches!(state(), Dl::Found { ref ver, .. } if ver == "9.9.9"));
        download_blocking(&dest).unwrap();
        assert!(dest.join("kiln-godot").is_file());
        t.join().unwrap();
    }
    let _ = std::fs::remove_dir_all(&d);
}
