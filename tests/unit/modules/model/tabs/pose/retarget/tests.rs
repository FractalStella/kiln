use super::*;

#[test]
fn an_exported_character_clip_comes_back_as_the_same_pose_on_the_same_figure() {
    let mut p = Prop { kind: 0, figure: 1, ..Default::default() };
    let h = body_of(&p).expect("the built-in figures load in tests");
    let mut still = vec![[0.0f32; 3]; 17];
    for (j, e) in preset(2) {
        still[j] = e;
    }
    let mut raised = still.clone();
    raised[6] = [-60.0, 0.0, 0.0];
    raised[11] = [-40.0, 0.0, 0.0];
    p.pose = still.clone();
    let keys = vec![(0.0, still.clone()), (1.0, raised.clone())];
    let bytes = glbfig::build_clip(&p, false, "again", "wave", &keys).unwrap();
    let back = clips_from_glb(&bytes, h).unwrap();
    let end = back[0].1.last().unwrap().1.clone();
    for (want, got) in [(still, back[0].1[0].1.clone()), (raised, end)] {
        let at = |pose: &clips::PoseV| {
            let mut q = p.clone();
            q.pose = pose.clone();
            let (world, _) = figures::human_mats(&q, h);
            [7, 10, 13, 16].map(|j: usize| world[j].w_axis.truncate())
        };
        for (a, b) in at(&want).iter().zip(at(&got)) {
            assert!(a.distance(b) < 0.08 * h.h, "{a:?} {b:?}");
        }
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_an_animated_fbx_is_converted_by_the_engine_and_its_clip_moves_a_figure() {
    if crate::import::convert::engine_bin().is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("kiln-fbx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fbx = dir.join("wave.fbx");
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/make_animated_fbx.py");
    let made = std::process::Command::new("blender").args(["-b", "--factory-startup", "--python"]).arg(script).arg("--").arg(&fbx).output();
    if made.is_err() || !fbx.is_file() {
        println!("skipped: Blender is needed to make the sample");
        return;
    }
    let glb = crate::import::convert::to_glb(&fbx).unwrap();
    let figure = Prop { kind: 0, figure: 1, ..Default::default() };
    let h = body_of(&figure).expect("the built-in figures load in tests");
    let clips = clips_from_glb(&std::fs::read(&glb).unwrap(), h).unwrap();
    let (name, keys) = &clips[0];
    assert!(keys.len() > 5, "{name} has {} keys", keys.len());
    let hand = |pose: &clips::PoseV| {
        let mut posed = figure.clone();
        posed.pose = pose.clone();
        figures::human_mats(&posed, h).0[7].w_axis.truncate()
    };
    assert!(hand(&keys[0].1).distance(hand(&keys.last().unwrap().1)) > 0.15, "the left hand did not move");
    let _ = std::fs::remove_dir_all(dir);
}
