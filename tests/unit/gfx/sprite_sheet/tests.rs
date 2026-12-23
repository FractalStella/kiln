use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn two() -> Frames {
    Frames { w: 2, h: 3, pictures: vec![RED.repeat(6), BLUE.repeat(6)], ms: vec![100, 150] }
}

#[test]
fn the_strip_holds_the_frames_side_by_side() {
    let f = two();
    assert_eq!(f.strip_w(), 4);
    assert_eq!(f.strip(), [RED, RED, BLUE, BLUE].concat().repeat(3));
}

#[test]
fn the_json_places_the_frames_at_the_exported_size() {
    let v: serde_json::Value = serde_json::from_str(&two().json(4)).unwrap();
    assert_eq!(v["frames"][1], serde_json::json!({ "x": 8, "y": 0, "w": 8, "h": 12, "ms": 150 }));
    assert_eq!(v["frames"].as_array().unwrap().len(), 2);
}

#[test]
fn the_library_gets_the_frames_the_sheet_and_its_resource() {
    let files = two().files("hero");
    let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(names, ["hero_0.png", "hero_1.png", "hero.tres", "hero_sheet.png"]);
    let tres = String::from_utf8(files[2].1.clone()).unwrap();
    assert!(tres.contains("path=\"{{RES}}hero_sheet.png\"") && tres.contains("region = Rect2(2, 0, 2, 3)"), "{tres}");
    // Each frame keeps its own time: 10 frames a second, the second one half as long again.
    assert!(tres.contains("\"speed\": 10.000") && tres.contains("\"duration\": 1.0") && tres.contains("\"duration\": 1.5"), "{tres}");
    let one = Frames { w: 1, h: 1, pictures: vec![RED.to_vec()], ms: vec![MS] };
    assert_eq!(one.files("a").len(), 1, "a still picture has no sheet");
}

#[test]
fn a_bigger_gif_is_bigger() {
    let b = two().gif(3).unwrap();
    assert_eq!(&b[..6], b"GIF89a");
    assert_eq!((b[6], b[8]), (6, 9));
}
