use super::*;

fn picture(w: u32, h: u32, seed: u8) -> Vec<u8> {
    let px: Vec<u8> = (0..w * h * 4).map(|i| if i % 4 == 3 { 255 } else { (i as u8).wrapping_mul(seed) }).collect();
    crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap()
}

#[test]
fn entries_round_trip_through_a_document() {
    let pic = picture(300, 270, 7);
    let entries = vec![
        ("paint/state.json".to_string(), br#"{"b":1,"a":[1,2]}"#.to_vec()),
        ("notes/readme.md".to_string(), b"# Hello\nworld\n".to_vec()),
        ("paint/layers/1_0.png".to_string(), pic.clone()),
        ("audio/take.wav".to_string(), vec![0, 1, 2, 3, 255, 0]),
    ];
    let mut blobs = Collected::default();
    let doc = to_doc("paint", Some("p1"), &entries, &mut blobs).unwrap();
    assert_eq!(doc["kiln"], "paint");
    assert_eq!(doc["entries"]["paint/state.json"]["json"]["b"], 1);
    assert_eq!(doc["entries"]["notes/readme.md"]["text"], "# Hello\nworld\n");
    // 300x270 is 2x2 tiles of at most 256.
    assert_eq!(doc["entries"]["paint/layers/1_0.png"]["picture"]["tiles"].as_array().unwrap().len(), 4);
    let back = from_doc(&doc, &blobs);
    let v: Value = serde_json::from_slice(&back["paint/state.json"]).unwrap();
    assert_eq!(v["a"][1], 2);
    assert_eq!(back["notes/readme.md"], b"# Hello\nworld\n".to_vec());
    assert_eq!(back["audio/take.wav"], vec![0, 1, 2, 3, 255, 0]);
    assert_eq!(crate::imgfmt::decode_rgba(&back["paint/layers/1_0.png"]), crate::imgfmt::decode_rgba(&pic));
}

#[test]
fn the_same_picture_twice_is_stored_once_and_empty_tiles_not_at_all() {
    let pic = picture(256, 256, 3);
    let empty = crate::imgfmt::png(512, 256, &vec![0u8; 512 * 256 * 4], image::ExtendedColorType::Rgba8).unwrap();
    let entries = vec![("a.png".to_string(), pic.clone()), ("b.png".to_string(), pic), ("c.png".to_string(), empty)];
    let mut blobs = Collected::default();
    let doc = to_doc("paint", None, &entries, &mut blobs).unwrap();
    assert_eq!(blobs.len(), 1);
    assert!(doc["entries"]["c.png"]["picture"]["tiles"].as_array().unwrap().is_empty());
    let back = from_doc(&doc, &blobs);
    assert_eq!(crate::imgfmt::decode_rgba(&back["c.png"]).unwrap().2, vec![0u8; 512 * 256 * 4]);
}

#[test]
fn tagged_pictures_keep_their_exact_bytes() {
    let px = vec![9u8; 4 * 4 * 4];
    let tagged = crate::imgfmt::png_tagged(4, 4, &px, crate::modules::PictureTags { dpi: 300, linear: true }).unwrap();
    let mut blobs = Collected::default();
    let doc = to_doc("paint", None, &[("t.png".to_string(), tagged.clone())], &mut blobs).unwrap();
    assert!(doc["entries"]["t.png"].get("blob").is_some());
    assert_eq!(from_doc(&doc, &blobs)["t.png"], tagged);
}

#[test]
fn a_missing_tile_shows_a_checkerboard_and_keeps_its_name_when_saved_again() {
    let pic = picture(256, 256, 5);
    let mut blobs = Collected::default();
    let doc = to_doc("paint", None, &[("a.png".to_string(), pic)], &mut blobs).unwrap();
    let _ = crate::project::take_damage();
    let back = from_doc(&doc, &Collected::default());
    assert!(crate::project::take_damage().iter().any(|d| d.contains("checkerboard")));
    let again = to_doc("paint", None, &[("a.png".to_string(), back["a.png"].clone())], &mut Collected::default()).unwrap();
    assert_eq!(again["entries"]["a.png"], doc["entries"]["a.png"]);
}

#[test]
fn hashes_lists_tiles_and_chunks() {
    let mut blobs = Collected::default();
    let doc = to_doc("x", None, &[("a.png".to_string(), picture(10, 10, 2)), ("b.bin".to_string(), vec![0, 0, 1])], &mut blobs).unwrap();
    assert_eq!(hashes(&doc).len(), 2);
    assert_eq!(parse_hex(&hex(&hashes(&doc)[0])), Some(hashes(&doc)[0]));
}
