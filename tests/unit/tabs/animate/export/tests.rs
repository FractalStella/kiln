use super::*;
fn key(t: f32, x: f32, e: Ease) -> Key {
    Key { t, v: [x, 0.0, 0.0], e, b: None }
}
#[test]
fn bakes_eased_and_step_segments() {
    let ks = vec![key(0.0, 0.0, Ease::Smooth), key(0.5, 1.0, Ease::Step), key(1.0, 2.0, Ease::Linear)];
    let t = sample_times(&ks, 10.0, 1.0);
    assert!(t.len() >= 8, "{t:?}");
    assert!(t.iter().any(|x| (*x - 0.999).abs() < 1e-3));
    assert_eq!(*t.last().unwrap(), 1.0);
    let ks2 = vec![key(0.5, 0.0, Ease::Linear)];
    let t2 = sample_times(&ks2, 10.0, 2.0);
    assert_eq!(t2, vec![0.0, 0.5, 2.0]);
}
#[test]
fn clip_channels_and_loop_name() {
    let mut s = BuildScene::default();
    let id = s.add_object("Arm", ObjKind::Bone);
    let mut a = Anim::new(1, "Wave");
    a.length = 1.0;
    let tr = a.tracks.entry(id).or_default();
    set_key(&mut tr.rot, 0.0, [0.0; 3], None);
    set_key(&mut tr.rot, 1.0, [0.0, 0.0, 1.0], None);
    set_key(&mut tr.pos, 0.5, [0.0, 1.0, 0.0], None);
    s.anims.push(a);
    let c = clips_out(&s, &|_| vec![]);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].name, "Wave-loop");
    let rot = c[0].channels.iter().find(|c| c.path == "rotation").unwrap();
    assert_eq!(rot.stride, 4);
    assert_eq!(rot.values.len(), rot.times.len() * 4);
    let pos = c[0].channels.iter().find(|c| c.path == "translation").unwrap();
    assert_eq!(pos.times, vec![0.0, 0.5, 1.0]);
}
