use super::*;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-pack-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn picture(w: u32, h: u32) -> Vec<u8> {
    let px: Vec<u8> = (0..w * h * 4).map(|i| if i % 4 == 3 { 255 } else { (i % 251) as u8 }).collect();
    crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap()
}

#[test]
fn the_header_names_kiln_the_format_and_the_kind() {
    let h = header("story/dialogue");
    assert_eq!(&h[..8], b"\x89KILN\r\n\x1a");
    assert_eq!(identify(&h), Ident::Binary { kind: "story/dialogue".into(), format: FORMAT });
    assert_eq!(identify(b"{\n  \"kiln\": \"paint\",\n  \"format\": 3,\n"), Ident::Text { kind: "paint".into(), format: 3 });
    assert_eq!(identify(b"PK\x03\x04old zip"), Ident::Foreign);
    assert_eq!(identify(b"{\"name\": 1}"), Ident::Foreign);
}

#[test]
fn a_single_file_is_a_header_then_a_zip_any_tool_opens() {
    let d = temp("single");
    let p = d.join("a.kpaint");
    let entries = vec![("paint/state.json".to_string(), b"{\"x\":1}".to_vec()), ("paint/l.png".to_string(), picture(40, 30))];
    save_single(&p, "paint", &entries).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    assert_eq!(identify(&bytes), Ident::Binary { kind: "paint".into(), format: FORMAT });
    // A zip reader that knows nothing about the header finds every entry.
    let z = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    assert!(z.file_names().any(|n| n.is_ok_and(|n| n == DOC_ENTRY)));
    assert!(z.file_names().any(|n| n.is_ok_and(|n| n.starts_with("blob/"))));
    if std::process::Command::new("unzip").arg("-v").output().is_ok() {
        let out = std::process::Command::new("unzip").arg("-t").arg(&p).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    }
    let l = load(&p).unwrap();
    assert_eq!(l.kind, "paint");
    assert_eq!(l.entries["paint/state.json"], b"{\"x\":1}".to_vec());
    assert_eq!(crate::imgfmt::decode_rgba(&l.entries["paint/l.png"]), crate::imgfmt::decode_rgba(&entries[1].1));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn inside_a_project_a_document_is_text_and_its_pictures_go_to_the_store() {
    let d = temp("project");
    std::fs::write(d.join(crate::project::workspace::MARK), "{\"name\": \"P\"}").unwrap();
    std::fs::create_dir_all(d.join("art")).unwrap();
    let p = d.join("art").join("hero.kpaint");
    let entries = vec![("paint/state.json".to_string(), b"{\"x\":1}".to_vec()), ("paint/l.png".to_string(), picture(300, 300))];
    save(&p, "paint", &entries).unwrap();
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.starts_with("{\n  \"kiln\": \"paint\",\n  \"format\": 3,"), "{text}");
    assert!(text.contains("\"project\""));
    assert!(d.join(crate::project::store::DIR).join(".gdignore").exists());
    let l = load(&p).unwrap();
    assert_eq!(crate::imgfmt::decode_rgba(&l.entries["paint/l.png"]), crate::imgfmt::decode_rgba(&entries[1].1));
    // Saving the same thing again gives the same bytes.
    save(&p, "paint", &entries).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap().replace(crate::update::VERSION, ""), text.replace(crate::update::VERSION, ""));
    // A copy out of the project says where its data is; a single-file copy carries it.
    let out = temp("outside");
    std::fs::copy(&p, out.join("hero.kpaint")).unwrap();
    assert!(load(&out.join("hero.kpaint")).is_err());
    export_single(&p, &out.join("whole.kpaint")).unwrap();
    let w = load(&out.join("whole.kpaint")).unwrap();
    assert_eq!(crate::imgfmt::decode_rgba(&w.entries["paint/l.png"]), crate::imgfmt::decode_rgba(&entries[1].1));
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn old_zips_and_other_files_are_refused() {
    let d = temp("old");
    let p = d.join("old.kpaint");
    {
        let f = std::fs::File::create(&p).unwrap();
        let mut z = zip::ZipWriter::new(f);
        z.start_file("doc.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"{}").unwrap();
        z.finish().unwrap();
    }
    assert!(load(&p).unwrap_err().to_string().contains("not a Kiln file"));
    let _ = std::fs::remove_dir_all(&d);
}
