use super::*;

#[test]
fn property_values_blend_like_the_kit() {
    let track = json!({"type": "property", "ease": "linear", "keys": [{"t": 0, "value": [0, 0]}, {"t": 4, "value": [40, 20]}]});
    assert_eq!(value_at(&track, 2.0), Some(json!([20.0, 10.0])));
    assert_eq!(value_at(&track, 9.0), Some(json!([40, 20])));
    let eased = json!({"type": "property", "keys": [{"t": 0, "value": 0.0}, {"t": 1, "value": 10.0, "ease": "in"}]});
    assert_eq!(value_at(&eased, 0.5), Some(json!(2.5)));
}

#[test]
fn the_line_under_the_playhead_is_shown() {
    let data = json!({"tracks": [{"type": "line", "keys": [{"t": 1.0, "who": "Mira", "text": "Hi", "hold": 2.0}]}]});
    assert_eq!(line_at(&data, 2.0).as_deref(), Some("Mira: Hi"));
    assert_eq!(line_at(&data, 3.5), None);
}

#[test]
fn keys_stay_in_time_order_and_poses_name_their_bones() {
    let mut track = json!({"keys": [{"t": 3.0}, {"t": 1.0}]});
    sort_keys(&mut track);
    assert_eq!(track["keys"][0]["t"], json!(1.0));
    let mut pose = vec![[0.0f32; 3]; 17];
    pose[4] = [0.0, 30.0, 0.0];
    assert_eq!(pose_bones(&pose)["Head"], json!([0.0, 30.0, 0.0]));
}

#[test]
fn a_dragged_key_keeps_its_selection_and_its_order() {
    let mut editor = CutsceneEditor::default();
    editor.data = json!({"length": 4.0, "tracks": [{"type": "line", "keys": [{"t": 1.0, "text": "a"}, {"t": 2.0, "text": "b"}]}]});
    editor.did(Act::Grab { key: (0, 0), add: false });
    editor.did(Act::Move(1.52));
    editor.did(Act::Drop);
    let keys = &editor.data["tracks"][0]["keys"];
    assert_eq!((keys[0]["text"].as_str(), keys[1]["t"].as_f64()), (Some("b"), Some(2.5)));
    assert_eq!((editor.selected, editor.track_sel), (Some((0, 1)), Some(0)));
    editor.did(Act::Move(9.0));
    assert_eq!(editor.data["tracks"][0]["keys"][1]["t"].as_f64(), Some(4.0), "not past the end");
}
