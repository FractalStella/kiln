use super::*;

/// Forge with a scene of a player, a body and a sound, and one animation of a second at 10 frames per second.
fn engine() -> Engine {
    let mut engine = make();
    let tree = json!({"n": "Hero", "c": "Node2D", "p": ".", "k": [
        {"n": "Moves", "c": "AnimationPlayer", "p": "Moves", "k": []},
        {"n": "Body", "c": "Sprite2D", "p": "Body", "k": []},
        {"n": "Steps", "c": "AudioStreamPlayer", "p": "Steps", "k": []},
    ]});
    engine.scene = Some(Scene { path: "res://hero.tscn".into(), tree, dirty: false, can_undo: false, can_redo: false, is3d: false });
    engine.anims = json!([{"n": "walk", "len": 1.0, "step": 0.1, "loop_mode": 0, "tracks": [
        {"p": "Body:position", "t": 0, "k": [0.0, 0.5], "s": ["Vector2(0, 0)", "Vector2(10, 4)"], "kt": [1.0, 1.0]},
        {"p": "Steps", "t": 7, "k": [0.2], "s": ["res://sfx/step.ogg"], "kt": [1.0]},
        {"p": "Body:rotation", "t": 0, "k": [0.5], "s": ["1.5"], "kt": [1.0]},
    ]}]);
    (engine.anim_for, engine.anim_cur, engine.sel) = ("Moves".into(), "walk".into(), "Body".into());
    engine
}

/// The calls to the engine in `acts`, without the reading of the list after them.
fn calls(acts: &[Act]) -> Vec<(&str, &Value)> {
    let mut calls = vec![];
    for act in acts {
        if let Act::Call(name, args, _) = act {
            calls.push((*name, args));
        }
    }
    calls.retain(|(name, _)| *name != "anims");
    calls
}

fn pick(track: usize, ms: i32) -> Pick {
    Pick { tracks: vec![track], ms }
}

#[test]
fn tracks_stand_under_their_node() {
    let mut engine = engine();
    let clip = engine.anim_clip().unwrap();
    let node = |name: &str| Line::Node(name.into());
    let all = lines(&clip, "", &HashSet::new());
    assert_eq!(all, vec![node("Body"), Line::Track(0), Line::Track(2), node("Steps"), Line::Track(1)]);
    assert_eq!(lines(&clip, "rot", &HashSet::new()), vec![node("Body"), Line::Track(2)]);
    assert_eq!(lines(&clip, "", &HashSet::from(["Body".to_string()])), vec![node("Body"), node("Steps"), Line::Track(1)]);
    // The node's row has one key for both tracks at half a second.
    engine.xf.x.dope.picked.insert(KeyId { track: 2, ms: 500 });
    let keys = engine.lane_keys(&clip, &all);
    let on_node: Vec<_> = keys.iter().filter(|key| key.row == 0).map(|key| (key.id.clone(), key.on)).collect();
    assert_eq!(on_node, vec![(pick(0, 0), On::No), (Pick { tracks: vec![0, 2], ms: 500 }, On::Some)]);
    assert_eq!(keys.last().unwrap().note, "step.ogg");
}

#[test]
fn a_key_is_set_moved_and_played_from_the_timeline() {
    let mut engine = engine();
    let clip = engine.anim_clip().unwrap();
    let rows = lines(&clip, "", &HashSet::new());

    // Set: both tracks of the selected node, at the playhead.
    let mut acts = vec![];
    engine.anim_did(Did::Time(0.3), &clip, &rows, &mut acts);
    engine.set_key(&clip, &mut acts);
    assert_eq!(calls(&acts)[1], ("anim_insert", &json!(["Moves", "walk", [0, 2], 0.3f32, ""])));

    // Move: one call once it is let go, and no further than the end.
    let mut acts = vec![];
    engine.anim_did(Did::Grab { key: pick(0, 500), add: false }, &clip, &rows, &mut acts);
    for _ in 0..3 {
        engine.anim_did(Did::Move(0.25), &clip, &rows, &mut acts);
    }
    assert!(calls(&acts).is_empty());
    engine.anim_did(Did::Drop, &clip, &rows, &mut acts);
    assert_eq!(calls(&acts), vec![("anim_keys_move", &json!(["Moves", "walk", [[0, 1]], 0.5f32, false]))]);

    // Play: to the end, and stops there.
    engine.anim_play = true;
    let ctx = egui::Context::default();
    for _ in 0..200 {
        let _ = theme::run_headless(&ctx, Default::default(), |_| {});
        engine.anim_tick(&ctx);
    }
    assert_eq!((engine.anim_time, engine.anim_play), (1.0, false));
}

#[test]
fn a_chosen_track_is_keyed_alone_and_a_sound_is_asked_for() {
    let mut engine = engine();
    let clip = engine.anim_clip().unwrap();
    let rows = lines(&clip, "", &HashSet::new());
    let mut acts = vec![];
    engine.anim_did(Did::Row { row: 2, add: false }, &clip, &rows, &mut acts);
    engine.set_key(&clip, &mut acts);
    assert_eq!(calls(&acts)[0].1[2], json!([2]));
    engine.anim_did(Did::Row { row: 4, add: false }, &clip, &rows, &mut vec![]);
    engine.sel = "Steps".into();
    engine.set_key(&clip, &mut vec![]);
    assert_eq!(engine.xf.x.dope.asking, Some((1, String::new())));
    // Selecting another node in the scene lets go of the track.
    engine.sel = "Body".into();
    assert_eq!(engine.chosen_track(&clip), None);
}

#[test]
fn a_node_without_tracks_is_keyed_by_the_tool_in_hand() {
    let mut engine = engine();
    engine.anims[0]["tracks"] = json!([]);
    engine.xf.tool = 2;
    let clip = engine.anim_clip().unwrap();
    let mut acts = vec![];
    engine.set_key(&clip, &mut acts);
    assert_eq!(calls(&acts), vec![("anim_key", &json!(["Moves", "walk", "Body", "rotation", 0.0f32]))]);
}

#[test]
fn an_undo_that_changes_the_tracks_lets_go_of_the_keys() {
    let mut engine = engine();
    let all = engine.anims.clone();
    let mut fewer = all.clone();
    fewer[0]["tracks"].as_array_mut().unwrap().remove(0);
    engine.xf.x.dope.picked.insert(KeyId { track: 2, ms: 500 });
    engine.anims_came(all.clone());
    assert_eq!(engine.xf.x.dope.picked.len(), 1, "the same tracks came again");
    engine.anims_came(fewer);
    engine.xf.x.dope.picked.insert(KeyId { track: 0, ms: 200 });
    engine.anims_came(all);
    assert!(engine.xf.x.dope.picked.is_empty(), "the first track is another one now");
}

#[test]
fn a_track_moves_past_the_tracks_of_other_nodes() {
    let clip = engine().anim_clip().unwrap();
    assert_eq!(clip.beside(0), (None, Some(2)));
    assert_eq!(clip.beside(2), (Some(0), None));
    assert_eq!(clip.beside(1), (None, None));
}

#[test]
fn a_new_animation_stays_shown_until_the_list_has_it() {
    let mut engine = engine();
    (engine.anim_cur, engine.xf.x.dope.awaited) = ("run".into(), true);
    engine.anim_sync(&mut vec![]);
    assert_eq!(engine.anim_cur, "run");
    engine.anims_came(engine.anims.clone());
    engine.anim_sync(&mut vec![]);
    assert_eq!(engine.anim_cur, "walk", "the engine did not make it");
}
