use super::*;

#[test]
fn a_finished_file_is_handed_over_once_and_again_when_it_changes() {
    let project = std::env::temp_dir().join(format!("kiln-inbox-{}", std::process::id()));
    let stage = open(&project).unwrap();
    assert!(holds(&stage));
    std::fs::create_dir_all(stage.join("frames")).unwrap();
    std::fs::write(stage.join("frames/one.txt"), "first").unwrap();
    let mine = |items: Vec<Item>| items.into_iter().filter(|i| i.stage == stage).collect::<Vec<_>>();
    assert!(mine(collect(Some(&project), Duration::ZERO)).is_empty(), "the first look only notes the file");
    assert!(mine(collect(None, Duration::ZERO)).is_empty(), "another project waits");
    let got = mine(collect(Some(&project), Duration::ZERO));
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].name.as_str(), got[0].ext.as_str(), got[0].replaces), ("frames/one", "txt", None));
    stored(&stage, &got[0].file, 7);
    assert!(mine(collect(Some(&project), Duration::ZERO)).is_empty());
    std::fs::write(stage.join("frames/one.txt"), "second, longer").unwrap();
    collect(Some(&project), Duration::ZERO);
    let again = mine(collect(Some(&project), Duration::ZERO));
    assert_eq!(again[0].replaces, Some(7));
    let _ = std::fs::remove_dir_all(&stage);
}

#[test]
fn a_half_written_file_is_recognised() {
    let png = crate::project::png(2, 2, &[0u8; 16], image::ExtendedColorType::Rgba8).unwrap();
    assert!(!looks_unfinished("png", &png) && looks_unfinished("png", &png[..png.len() - 12]));
    let wav = |said: u32| [b"RIFF".as_slice(), &said.to_le_bytes(), b"WAVEdata"].concat();
    assert!(!looks_unfinished("wav", &wav(8)) && looks_unfinished("wav", &wav(900)) && !looks_unfinished("wav", &wav(u32::MAX)));
    assert!(looks_unfinished("gif", b"GIF89a..") && !looks_unfinished("gif", b"GIF89a..;"));
    assert!(!looks_unfinished("txt", b"anything"));
}
