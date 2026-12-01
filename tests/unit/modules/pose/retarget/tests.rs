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
