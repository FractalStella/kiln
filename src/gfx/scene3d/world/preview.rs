use crate::gfx::scene3d::{camera::Cam, model::*, sel::Sel};
use crate::modules::Shared;
use glam::Vec3;

pub fn frame_all(cam: &mut Cam, scene: &BuildScene) {
    let w = scene.world_matrices();
    let (mut mn, mut mx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for (i, o) in scene.objects.iter().enumerate() {
        if o.is_mesh() && o.mesh.verts.is_empty() {
            continue;
        }
        let (a, b) = scene.world_bounds(i, &w[i]);
        mn = mn.min(a);
        mx = mx.max(b);
    }
    cam.frame(mn, mx);
}

pub fn demo_scene(scene: &mut BuildScene, shared: &mut Shared) -> (ObjId, ObjId) {
    use crate::gfx::scene3d::{emesh, ops};
    let mut sel = Sel::default();
    let mut px = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let c: [u8; 3] = if (x / 8 + y / 8) % 2 == 1 { [122, 111, 93] } else { [156, 144, 122] };
            let edge = x == 0 || y == 0 || x == 63 || y == 63;
            let c = if edge { [61, 54, 43] } else { c };
            let i = (y * 64 + x) * 4;
            px[i..i + 3].copy_from_slice(&c);
            px[i + 3] = 255;
        }
    }
    let t = shared.add_texture("checker", 64, 64, px);
    let m = Some(scene.new_material("checker", Some(t)));
    let mut fl = emesh::make_box(16.0, 0.5, 16.0);
    for f in fl.faces.iter_mut() {
        f.m = m;
    }
    let fid = scene.add_mesh_object("Floor", fl);
    scene.obj_mut(fid).unwrap().pos = [0.0, -0.25, 0.0];
    let at = |x: f32, z: f32| ops::Place { x, y: 0.0, z, rot_y: 0.0, snap: true };
    for (k, x, z) in [
        ("pillar", -4.0, -4.0),
        ("pillar", 4.0, -4.0),
        ("pillar", -4.0, 4.0),
        ("rock", -3.0, 2.0),
        ("tree", 5.0, 3.0),
        ("stairs", 3.0, -1.0),
    ] {
        ops::add_primitive(scene, &mut sel, shared, k, &at(x, z), m);
    }
    ops::add_entity(scene, &mut sel, "omni", &ops::Place { x: 0.0, y: 0.5, z: 2.5, rot_y: 0.0, snap: false });
    ops::add_entity(scene, &mut sel, "spot", &ops::Place { x: -3.0, y: 1.0, z: -2.0, rot_y: 0.0, snap: false });
    ops::add_camera(scene, &mut sel, Vec3::new(6.0, 0.0, 7.0), Vec3::new(-0.25, 0.55, 0.0));
    let hum = ops::add_humanoid(scene, &mut sel, &ops::Place { x: 0.0, y: 0.0, z: 0.0, rot_y: 0.0, snap: false }, m);
    let b1 = ops::add_bone(scene, &mut sel, Vec3::new(-2.0, 0.0, 0.5), Vec3::new(-2.0, 1.0, 0.5), None);
    let b2 = ops::add_bone(scene, &mut sel, Vec3::new(-2.0, 1.0, 0.5), Vec3::new(-1.6, 1.8, 0.5), Some(b1));
    let _ = b2;
    let mut bm = emesh::make_box(0.3, 1.8, 0.3);
    for f in bm.faces.iter_mut() {
        f.m = m;
    }
    let pole = scene.add_mesh_object("Pole", bm);
    scene.obj_mut(pole).unwrap().pos = [-2.0, 0.9, 0.5];
    scene.set_parent(pole, Some(b1));
    scene.reindex();
    scene.touch();
    (hum, b1)
}
