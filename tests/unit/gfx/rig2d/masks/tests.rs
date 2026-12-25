use super::*;
fn d(mode: MaskMode, inv: bool) -> MaskDef {
    let mut m = MaskDef::new(1, 0, "m", Shape::Polygon(vec![]));
    m.mode = mode;
    m.invert = inv;
    m
}
#[test]
fn combine_modes() {
    use MaskMode::*;
    assert_eq!(combine(&[(Add, false, true, 1.0)]), 1.0);
    assert_eq!(combine(&[(Add, false, true, 0.0)]), 0.0);
    assert_eq!(combine(&[(Subtract, false, true, 1.0)]), 0.0);
    assert_eq!(combine(&[(Subtract, false, true, 0.0)]), 1.0);
    assert_eq!(combine(&[(Add, false, true, 1.0), (Subtract, false, false, 1.0)]), 0.0);
    assert_eq!(combine(&[(Add, false, true, 0.5), (Add, false, false, 0.75)]), 0.75);
    assert_eq!(combine(&[(Add, false, true, 1.0), (Intersect, false, false, 0.25)]), 0.25);
    assert_eq!(combine(&[(Add, true, true, 0.0)]), 1.0);
    assert_eq!(combine(&[(Add, false, true, 1.0), (Add, false, true, 0.5)]), 0.5);
}
#[test]
fn outside_values() {
    assert_eq!(outside_value(&[&d(MaskMode::Add, false)], &[true]), 0.0);
    assert_eq!(outside_value(&[&d(MaskMode::Subtract, false)], &[true]), 1.0);
    assert_eq!(outside_value(&[&d(MaskMode::Add, true)], &[true]), 1.0);
    assert_eq!(outside_value(&[&d(MaskMode::Intersect, false)], &[true]), 0.0);
}
#[test]
fn follow_matrix_tracks_the_node() {
    use crate::gfx::rig2d::rig::{NodePose, Xf, trs};
    let node = |world: Aff| NodePose { xf: Xf::default(), parent_world: IDENT, world, eff_alpha: 1.0, hidden: false };
    let ref_w = trs(100.0, 0.0, 0.0, 1.0, 1.0);
    let mut m = MaskDef::new(1, 0, "m", Shape::Polygon(vec![[100.0, 0.0]]));
    m.follow = Follow::Node(0);
    m.follow_ref = ref_w;
    let moved = Pose { bones: Default::default(), nodes: vec![node(trs(130.0, 20.0, 0.0, 1.0, 1.0))] };
    let p = apply(&m.matrix(&moved), 100.0, 0.0);
    assert!((p[0] - 130.0).abs() < 1e-3 && (p[1] - 20.0).abs() < 1e-3);
    let rest = Pose { bones: Default::default(), nodes: vec![node(ref_w)] };
    let q = apply(&m.matrix(&rest), 100.0, 0.0);
    assert!((q[0] - 100.0).abs() < 1e-3);
    let rot = Pose { bones: Default::default(), nodes: vec![node(trs(100.0, 0.0, 90.0, 1.0, 1.0))] };
    let r = apply(&m.matrix(&rot), 110.0, 0.0);
    assert!((r[0] - 100.0).abs() < 1e-3 && (r[1] - 10.0).abs() < 1e-3, "{r:?}");
}
#[test]
fn pack_transforms_to_px() {
    let pose = Pose { bones: Default::default(), nodes: vec![] };
    let mut m = MaskDef::new(1, 0, "m", Shape::Polygon(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]));
    m.feather = 2.0;
    let (s, init) = pack(&[&m], &pose, &|p| [p[0] * 2.0 + 100.0, 50.0 - p[1] * 2.0], [90.0, 0.0]);
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].pts[1].0, [30.0, 50.0]);
    assert!((s[0].feather - 4.0).abs() < 1e-4);
    assert_eq!(init, 0.0);
    assert!(s[0].new_stack);
    let b = px_bounds(&s).unwrap();
    assert!(b[0] < 10.0 && b[2] > 30.0);
}
#[test]
fn stacks_by_target() {
    let pose = Pose { bones: Default::default(), nodes: vec![] };
    let (a, mut b) = (
        MaskDef::new(1, 5, "a", Shape::Polygon(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]])),
        MaskDef::new(2, 7, "b", Shape::Polygon(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]])),
    );
    b.mode = MaskMode::Subtract;
    let (s, _) = pack(&[&a, &b, &b], &pose, &|p| p, [0.0; 2]);
    assert_eq!(s.iter().map(|x| x.new_stack).collect::<Vec<_>>(), vec![true, true, false]);
}
#[test]
fn brush_strokes_break() {
    let pose = Pose { bones: Default::default(), nodes: vec![] };
    let m =
        MaskDef::new(1, 0, "b", Shape::Brush { strokes: vec![vec![[0.0, 0.0], [5.0, 0.0]], vec![[20.0, 0.0], [25.0, 0.0]]], radius: 4.0 });
    let (s, _) = pack(&[&m], &pose, &|p| p, [0.0; 2]);
    assert_eq!(s[0].kind, 1);
    assert_eq!(s[0].pts.iter().map(|p| p.1).collect::<Vec<_>>(), vec![true, false, true, false]);
    assert_eq!(s[0].radius, 4.0);
}
#[test]
fn geometry_helpers() {
    let sq = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    assert!(point_in_poly(&sq, [5.0, 5.0]) && !point_in_poly(&sq, [15.0, 5.0]));
    let e = ellipse_poly([0.0, 0.0], 10.0, 5.0, 0.0, 48);
    assert_eq!(e.len(), 48);
    assert!(point_in_poly(&e, [9.0, 0.0]) && !point_in_poly(&e, [0.0, 6.0]));
    let line: Vec<V2> = (0..50).map(|i| [i as f32, (i as f32 * 0.001)]).collect();
    assert_eq!(crate::util::geom::simplify_line(&line, 0.5).len(), 2);
    let corner: Vec<V2> = (0..10).map(|i| [i as f32, 0.0]).chain((1..10).map(|i| [9.0, i as f32])).collect();
    assert_eq!(crate::util::geom::simplify_line(&corner, 0.5).len(), 3);
}
#[test]
fn json_roundtrip() {
    let mut m = MaskDef::new(3, 4, "x", Shape::Ellipse { c: [1.0, 2.0], rx: 3.0, ry: 4.0, rot: 5.0 });
    m.follow = Follow::Bone(9);
    let s = serde_json::to_string(&m).unwrap();
    assert_eq!(serde_json::from_str::<MaskDef>(&s).unwrap(), m);
}
