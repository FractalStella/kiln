use super::*;
#[test]
fn animated_export_has_one_clip_with_moving_arms() {
    let p = figure_prop(1, 0.0, 0.0);
    let mut a = vec![[0.0f32; 3]; 17];
    let mut b = a.clone();
    for (j, e) in preset(2) {
        a[j] = e;
    }
    b[5] = [0.0, 0.0, 5.0];
    b[8] = [0.0, 0.0, -5.0];
    let keys: clips::Keys = vec![(0.0, a), (1.5, b)];
    let g = build_clip(&p, false, "T", "wave", &keys).expect("export");
    let gl = gltf::Gltf::from_slice(&g).expect("loads again");
    let blob = gl.blob.clone().unwrap();
    let doc = gl.document;
    assert_eq!(doc.animations().count(), 1);
    let an = doc.animations().next().unwrap();
    assert_eq!(an.name(), Some("wave"));
    assert_eq!(an.channels().count(), 18);
    let ch = an
        .channels()
        .find(|c| c.target().node().name() == Some("LeftUpperArm") && matches!(c.target().property(), gltf::animation::Property::Rotation))
        .unwrap();
    let r = ch.reader(|_| Some(&blob[..]));
    let t: Vec<f32> = r.read_inputs().unwrap().collect();
    assert_eq!(t, vec![0.0, 1.5]);
    let gltf::animation::util::ReadOutputs::Rotations(rot) = r.read_outputs().unwrap() else { panic!("rotations") };
    let q: Vec<[f32; 4]> = rot.into_f32().collect();
    let d: f32 = q[0].iter().zip(&q[1]).map(|(x, y)| (x - y).abs()).sum();
    assert!(d > 0.2, "the arm must move: {d} {:?}", q);
    assert!(build_clip(&p, false, "T", "x", &vec![]).is_err());
}
