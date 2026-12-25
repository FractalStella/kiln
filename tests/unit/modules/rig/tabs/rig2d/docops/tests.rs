use super::*;
use crate::gfx::rig2d::rig::drive::{Binding, Interp, Pt};

#[test]
fn a_drives_mesh_shape_follows_to_the_new_points() {
    let bind = |id| Binding { prop: Prop::Ffd(id), interp: Interp::Linear, pts: vec![Pt { i: 0, j: 0, v: vec![0.0, 0.0, 4.0, 8.0] }] };
    let mut drives = [Drive { binds: vec![bind(1), bind(2)], ..Default::default() }];
    let near = [vec![(0, 1.0)], vec![(0, 0.5), (1, 0.5)], vec![(1, 1.0)]];
    carry_binds(&mut drives, 1, &near);
    assert_eq!(drives[0].binds[0].pts[0].v, [0.0, 0.0, 2.0, 4.0, 4.0, 8.0]);
    assert_eq!(drives[0].binds[1], bind(2), "another layer's shape stays");
}
