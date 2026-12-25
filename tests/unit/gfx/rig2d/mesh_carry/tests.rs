use super::*;
use crate::gfx::rig2d::rig::drive::{Binding, Interp, Pt};

#[test]
fn a_drives_mesh_shape_follows_to_the_new_points() {
    let bind = |id| Binding { prop: Prop::Ffd(id), interp: Interp::Linear, pts: vec![Pt { i: 0, j: 0, v: vec![0.0, 0.0, 4.0, 8.0] }] };
    let mut drives = [Drive { binds: vec![bind(1), bind(2)], ..Default::default() }];
    let map = [[(0, 1.0), (0, 0.0), (0, 0.0)], [(0, 0.5), (1, 0.5), (0, 0.0)], [(1, 1.0), (0, 0.0), (0, 0.0)]];
    mix_binds(&mut drives, 1, &map);
    assert_eq!(drives[0].binds[0].pts[0].v, [0.0, 0.0, 2.0, 4.0, 4.0, 8.0]);
    assert_eq!(drives[0].binds[1], bind(2), "another layer's shape stays");
}

#[test]
fn a_new_point_takes_after_the_triangle_it_lies_in() {
    let old = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
    let map = around(&old, &[0, 1, 2], &[[5.0, 0.0], [30.0, 1.0]]);
    assert_eq!(mix(&map, &[0.0, 8.0, 4.0], 1), [4.0, 8.0], "between two points, and the nearest one outside the mesh");
}

#[test]
fn painted_weights_are_mixed_and_add_up_to_one() {
    let old = Bind { bones: vec![7, 9], idx: vec![0, 0, 1, 0], wt: vec![1.0, 0.0, 1.0, 0.0] };
    let map = [[(0, 0.25), (1, 0.75), (0, 0.0)]];
    let new = mix_weights(&map, &old, 2);
    assert_eq!((new.bones, new.idx, new.wt), (vec![7, 9], vec![1, 0], vec![0.75, 0.25]));
}
