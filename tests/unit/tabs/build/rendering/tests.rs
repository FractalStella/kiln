use super::*;
#[test]
fn a_looping_clip_leaves_out_its_last_frame() {
    assert_eq!(frame_times(1.0, 4.0, true), vec![0.0, 0.25, 0.5, 0.75]);
    assert_eq!(frame_times(1.0, 4.0, false).len(), 5);
}
#[test]
fn the_scene_turns_into_something_the_tracer_can_see() {
    let mut s = BuildScene::default();
    let mut sh = Shared::default();
    let m = s.new_material("red", None);
    if let Some(m) = s.mat_mut(m) {
        m.color = [1.0, 0.0, 0.0];
    }
    let mut mesh = emesh::make_box(2.0, 2.0, 2.0);
    for f in mesh.faces.iter_mut() {
        f.m = Some(m);
    }
    s.add_mesh_object("box", mesh);
    let _ = &mut sh;
    let world = world_of(&s, &sh, None);
    assert_eq!(world.triangle_count(), 12);
    assert_eq!(world.surfaces.len(), 2);
    let mut cam = camera::Cam::default();
    cam.target = Vec3::ZERO;
    let lens = lens_of(&cam, 0.0, cam.dist);
    let mut film = pt::Film::new(32, 32);
    for _ in 0..8 {
        film.pass(&world, &lens, pt::Quality { bounces: 2, clamp: 12.0 }, true, false);
    }
    let px = finish(&film, &Effects::default());
    let middle = (16 * 32 + 16) * 4;
    assert!(px[middle] > px[middle + 1] && px[middle + 3] == 255, "{:?}", &px[middle..middle + 4]);
    assert_eq!(px[3], 0);
}
