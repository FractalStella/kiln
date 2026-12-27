use super::*;

/// A sprite sheet's frames file replaced any JSON with a list called `frames`, such as another program's sheet.
#[test]
fn only_a_frames_file_from_kiln_is_replaced() {
    let ours = crate::gfx::sprite_sheet::Frames { w: 8, h: 4, pictures: vec![], ms: vec![100, 50] }.json(2);
    assert!(is_frames_file(ours.as_bytes()));
    for other in [
        r#"{"frames":[]}"#,
        r#"{"frames":[1,2]}"#,
        r#"{"frames":[{"filename":"a","frame":{"x":0,"y":0,"w":8,"h":4},"duration":100}],"meta":{}}"#,
        r#"{"frames":[{"x":0,"y":0,"w":8,"h":4,"ms":100}],"name":"walk"}"#,
        r#"{"frames":[{"x":0,"y":0,"w":8,"h":4,"ms":100,"tag":"walk"}]}"#,
        "not JSON",
    ] {
        assert!(!is_frames_file(other.as_bytes()), "{other}");
    }
}
