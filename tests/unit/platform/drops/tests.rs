use super::*;

fn png() -> Vec<u8> {
    crate::imgfmt::png(1, 1, &[255, 0, 0, 255], image::ExtendedColorType::Rgba8).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("kiln-drop-test-{tag}-{}", std::process::id()))
}

#[test]
fn picture_bytes_from_a_browser_become_a_file_named_after_the_picture() {
    let dir = scratch("bytes");
    let got = resolve(Got::Data { bytes: png(), name: "cat photo?.jpeg".into() }, &dir).unwrap();
    assert_eq!(got, vec![dir.join("cat photo.png")], "the extension follows the bytes, the name is cleaned");
    assert_eq!(std::fs::read(&got[0]).unwrap(), png());
    let nameless = resolve(Got::Data { bytes: png(), name: String::new() }, &dir).unwrap();
    assert_eq!(nameless, vec![dir.join("dropped picture.png")]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_data_link_is_decoded_and_text_that_is_no_picture_is_refused() {
    let dir = scratch("data");
    let link = format!("<img src=\"data:image/png;base64,{}\">", crate::util::text::b64(&png()));
    let got = resolve(Got::Text(link), &dir).unwrap();
    assert_eq!(std::fs::read(&got[0]).unwrap(), png());
    assert!(resolve(Got::Text("just words".into()), &dir).is_err());
    assert!(resolve(Got::Data { bytes: b"<html>".to_vec(), name: String::new() }, &dir).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_list_gives_its_files_but_a_browser_link_list_does_not() {
    let f = std::env::temp_dir().join(format!("kiln drop {}.png", std::process::id()));
    std::fs::write(&f, png()).unwrap();
    let list = format!("# from a file manager\r\nfile://{}\r\n", f.display().to_string().replace(' ', "%20"));
    assert_eq!(uri_files(&list), vec![f.clone()]);
    assert_eq!(resolve(Got::Text(list), &scratch("list")).unwrap(), vec![f.clone()]);
    assert!(uri_files("https://a.test/cat.png\r\n").is_empty());
    assert!(uri_files(&format!("file://{}\nhttps://a.test/x.png", f.display())).is_empty(), "mixed lists are links");
    let _ = std::fs::remove_file(f);
}

#[test]
fn link_names_and_windows_text_are_read() {
    assert_eq!(url_name("https://a.test/img/cat.jpg?w=200#top"), "cat.jpg");
    assert_eq!(url_name("https://a.test/"), "");
    assert_eq!(url_name("https://a.test"), "");
    let wide: Vec<u8> = "hi\u{e9}\0junk".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(utf16(&wide), "hi\u{e9}");
    let mut group = vec![0u8; 4 + 592];
    group[0] = 1;
    for (i, b) in "cat.png".encode_utf16().flat_map(u16::to_le_bytes).enumerate() {
        group[76 + i] = b;
    }
    assert_eq!(file_group_name(&group), "cat.png");
    assert_eq!(file_group_name(&[1, 0, 0, 0]), "");
}

#[test]
fn old_drop_folders_are_swept_and_new_ones_kept() {
    let root = scratch("sweep");
    std::fs::create_dir_all(root.join("a")).unwrap();
    sweep(&root, std::time::Duration::from_secs(3600));
    assert!(root.join("a").exists(), "a fresh drop stays");
    std::thread::sleep(std::time::Duration::from_millis(20));
    sweep(&root, std::time::Duration::from_millis(1));
    assert!(!root.join("a").exists(), "an old drop goes");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_drop_goes_to_the_window_it_was_made_on() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut drops = Drops {
        rx,
        tx: tx.clone(),
        hovering: None,
        dropped: HashMap::new(),
        #[cfg(windows)]
        targets: win::Targets::new(egui::Context::default()),
        #[cfg(target_os = "linux")]
        reader: None,
    };
    let (main, popped) = (egui::ViewportId::ROOT, egui::ViewportId::from_hash_of("popped"));
    let input = |window, open: &[egui::ViewportId]| egui::RawInput {
        viewport_id: window,
        viewports: open.iter().map(|id| (*id, egui::ViewportInfo::default())).collect(),
        ..Default::default()
    };
    tx.send((popped, Msg::Hover(true))).unwrap();
    let mut raw = input(main, &[main, popped]);
    drops.feed(&mut raw);
    assert!(raw.hovered_files.is_empty());
    let mut raw = input(popped, &[main, popped]);
    drops.feed(&mut raw);
    assert_eq!(raw.hovered_files.len(), 1);
    let file = || Msg::Got(Got::Files(vec![PathBuf::from("cat.png")]));
    tx.send((popped, Msg::Hover(false))).unwrap();
    tx.send((popped, file())).unwrap();
    let mut raw = input(main, &[main, popped]);
    drops.feed(&mut raw);
    assert!(raw.dropped_files.is_empty());
    let mut raw = input(popped, &[main, popped]);
    drops.feed(&mut raw);
    assert_eq!((raw.hovered_files.len(), raw.dropped_files.len()), (0, 1));
    tx.send((popped, file())).unwrap();
    drops.feed(&mut input(main, &[main]));
    let mut raw = input(popped, &[main, popped]);
    drops.feed(&mut raw);
    assert!(raw.dropped_files.is_empty(), "the window was closed before it took them");
}
