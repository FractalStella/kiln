use super::*;

#[test]
fn easing_matches_the_standard_shapes() {
    assert_eq!(ease_curve(0.5, 1.0), 0.5);
    assert!(ease_curve(0.5, 2.0) < 0.5);
    assert!(ease_curve(0.5, 0.5) > 0.5);
    assert_eq!(ease_curve(0.3, 0.0), 0.0);
    assert!((ease_curve(0.5, -2.0) - 0.5).abs() < 1e-5);
    assert!(ease_curve(0.25, -2.0) < 0.25);
    assert_eq!(ease_curve(1.0, 2.0), 1.0);
    assert_eq!(ease_curve(0.0, 3.0), 0.0);
}

/// Two tracks of one node and one of another, a second long at 10 frames per second.
fn clip() -> Clip {
    Clip::read(&json!({"n": "walk", "len": 1.0, "step": 0.1, "loop_mode": 0, "tracks": [
        {"p": "Body:position", "t": 0, "k": [0.0, 0.5], "s": ["Vector2(0, 0)", "Vector2(10, 4)"], "kt": [1.0, 2.0]},
        {"p": "Body:rotation", "t": 0, "k": [0.5], "s": ["1.5"], "kt": [0.0]},
        {"p": "Steps", "t": 7, "k": [0.2], "s": ["res://step.ogg"], "kt": [1.0], "on": false},
    ]}))
}

fn ids(list: &[(usize, i32)]) -> BTreeSet<KeyId> {
    list.iter().map(|(track, ms)| KeyId { track: *track, ms: *ms }).collect()
}

#[test]
fn an_animation_is_read_from_the_engine() {
    let clip = clip();
    assert_eq!((clip.fps, clip.times()), (10.0, vec![0.0, 0.2, 0.5]));
    assert_eq!(clip.tracks[0].node(), "Body");
    assert!(clip.tracks[2].asks() && !clip.tracks[2].on);
    assert_eq!(clip.tracks[1].shape(&clip.tracks[1].keys[0]), Shape::Square, "a step holds its value");
    assert_eq!(clip.tracks[0].numbers(), Some(("Vector2".into(), vec![vec![0.0, 0.0], vec![10.0, 4.0]])));
    assert_eq!(clip.tracks[2].numbers(), None);
}

#[test]
fn keys_move_together_and_stay_inside_the_clip() {
    let clip = clip();
    let both = ids(&[(0, 0), (0, 500)]);
    assert_eq!(clip.room(&both, 0.3), 0.3);
    assert_eq!(clip.room(&both, 0.8), 0.5);
    assert_eq!(clip.room(&both, -0.3), 0.0);
    assert_eq!(clip.room(&BTreeSet::new(), 0.3), 0.0);
    assert_eq!(clip.after(&both, 0.3), ids(&[(0, 300), (0, 800)]));
    assert_eq!(clip.places(&ids(&[(0, 500), (2, 200), (2, 900)])), json!([[0, 1], [2, 0]]));
}

#[test]
fn a_move_is_shown_until_the_engine_has_made_it() {
    let before = clip();
    let mut dope = Dope { picked: ids(&[(1, 500)]), moving: Some(Moving { by: 0.2, sent: false }), ..Default::default() };
    assert_eq!(dope.time(KeyId { track: 1, ms: 500 }, &before.tracks[1].keys[0]), 0.7);
    dope.settle(Some(&before), Some(&before));
    assert!(dope.moving.is_some(), "a list that came during the drag does not end it");
    dope.moving = Some(Moving { by: 0.2, sent: true });
    let mut after = before.clone();
    after.tracks[1].keys[0].time = 0.7;
    dope.settle(Some(&before), Some(&after));
    assert_eq!((dope.moving, dope.picked), (None, ids(&[(1, 700)])));
}

#[test]
fn an_animation_ends_loops_or_turns_back() {
    let mut clip = clip();
    assert_eq!(clip.play_on(0.95, false, 0.1), (1.0, false, false));
    clip.ending = ending::LOOP;
    let (time, _, on) = clip.play_on(0.95, false, 0.1);
    assert!((time - 0.05).abs() < 1e-5 && on);
    clip.ending = ending::PING_PONG;
    let (time, back, on) = clip.play_on(0.95, false, 0.1);
    assert!((time - 0.95).abs() < 1e-5 && back && on);
    let (time, back, _) = clip.play_on(0.05, true, 0.1);
    assert!((time - 0.05).abs() < 1e-5 && !back);
}

#[test]
fn key_values_split_into_numbers_and_back() {
    assert_eq!(parts_of("Vector2(128, 58.5)"), Some(("Vector2".to_string(), vec![128.0, 58.5])));
    assert_eq!(text_of("Vector2", &[128.0, 58.5]), "Vector2(128, 58.5)");
    assert_eq!(parts_of("3.5"), Some((String::new(), vec![3.5])));
    assert_eq!(text_of("", &[0.0]), "0");
    assert_eq!(text_of("Vector2i", &[1.6, 2.0]), "Vector2i(2, 2)");
    assert!(parts_of("\"hello\"").is_none() && parts_of("Rect2(1, 2, 3, 4)").is_none());
}

#[test]
fn track_paths_become_names_and_scene_paths() {
    let track = |path: &str, kind| Track { path: path.into(), kind, ..Default::default() };
    assert_eq!(track_name(&track("Look:frame", 0)), "frame");
    assert_eq!(track_name(&track("Steps", kind::SOUND)), "play sound");
    assert_eq!(track_name(&track("Rig:Hip", kind::POSITION)), "Hip position");
    assert_eq!(from_root("Player/Moves", "Look"), "Player/Look");
    assert_eq!(from_root("Player/Moves", "."), "Player");
    assert_eq!(from_root("Moves", ""), ".");
    assert_eq!(from_root("Player/Moves", "../HUD"), "HUD");
}
