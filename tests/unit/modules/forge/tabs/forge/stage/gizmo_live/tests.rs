use super::super::nav;
use super::*;

fn info_3d() -> Value {
    json!({"k": "3d", "w": [1.0, 0.5, -2.0], "bs": [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]})
}

#[test]
fn the_target_is_the_middle_of_the_picture() {
    let cam: Cam3 = [0.6, 0.4, 9.0, 1.0, 0.5, -2.0];
    let centre: [f32; 2] = project(&cam, false, (1000.0, 600.0), Vec3::new(1.0, 0.5, -2.0)).unwrap();
    assert!((centre[0] - 500.0).abs() < 1e-2 && (centre[1] - 300.0).abs() < 1e-2);
    let ortho: [f32; 2] = project(&cam, true, (1000.0, 600.0), Vec3::new(1.0, 0.5, -2.0)).unwrap();
    assert!((ortho[0] - 500.0).abs() < 1e-2 && (ortho[1] - 300.0).abs() < 1e-2);
}

#[test]
fn a_point_above_the_target_is_drawn_higher() {
    let cam: Cam3 = [0.0, 0.0, 10.0, 0.0, 0.0, 0.0];
    let above: [f32; 2] = project(&cam, false, (1000.0, 600.0), Vec3::new(0.0, 2.0, 0.0)).unwrap();
    assert!(above[1] < 300.0 && (above[0] - 500.0).abs() < 1e-2);
    let right_side: [f32; 2] = project(&cam, false, (1000.0, 600.0), nav::right(&cam) * 2.0).unwrap();
    assert!(right_side[0] > 500.0);
}

#[test]
fn points_behind_the_camera_do_not_project() {
    let cam: Cam3 = [0.0, 0.0, 10.0, 0.0, 0.0, 0.0];
    assert!(project(&cam, false, (1000.0, 600.0), nav::eye(&cam) + nav::direction(&cam) * 3.0).is_none());
}

#[test]
fn the_gizmo_follows_the_camera_with_no_engine_answer() {
    let mut cam: Cam3 = [0.6, 0.4, 9.0, 0.0, 0.0, 0.0];
    let before: Value = live(&info_3d(), &cam, &[1.0, 0.0, 0.0], false, (1000.0, 600.0)).unwrap();
    nav::orbit(&mut cam, 40.0, 10.0);
    let after: Value = live(&info_3d(), &cam, &[1.0, 0.0, 0.0], false, (1000.0, 600.0)).unwrap();
    assert_ne!(before["o"], after["o"]);
    assert_eq!(after["ax"].as_array().unwrap().len(), 3);
    assert_eq!(after["rg"].as_array().unwrap().len(), 3);
    assert_eq!(after["rg"][0].as_array().unwrap().len(), RING_POINTS);
}

#[test]
fn a_part_behind_the_camera_has_no_gizmo() {
    let cam: Cam3 = [0.0, 0.0, 10.0, 0.0, 0.0, 0.0];
    let behind: Vec3 = nav::eye(&cam) + nav::direction(&cam) * 5.0;
    let info: Value = json!({"k": "3d", "w": [behind.x, behind.y, behind.z], "bs": [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]});
    assert_eq!(live(&info, &cam, &[1.0, 0.0, 0.0], false, (800.0, 600.0)).unwrap()["behind"], json!(true));
}

#[test]
fn an_old_host_answer_without_world_data_is_left_alone() {
    let cam: Cam3 = [0.0, 0.0, 10.0, 0.0, 0.0, 0.0];
    assert!(live(&json!({"k": "3d", "o": [1.0, 2.0]}), &cam, &[1.0, 0.0, 0.0], false, (800.0, 600.0)).is_none());
    assert!(live(&json!({"k": ""}), &cam, &[1.0, 0.0, 0.0], false, (800.0, 600.0)).is_none());
}

#[test]
fn a_2d_part_lands_where_the_mapper_puts_it() {
    let info: Value = json!({"k": "2d", "gw": [1.0, 0.0, 0.0, 1.0, 100.0, 50.0], "r": [-8.0, -8.0, 16.0, 16.0], "ctl": false});
    let live_info: Value = live(&info, &[0.0; 6], &[2.0, 30.0, -10.0], false, (800.0, 600.0)).unwrap();
    let gt: Vec<f32> = numbers(&live_info["gt"]);
    let mapper = nav::Mapper { origin_x: 0.0, origin_y: 0.0, k: 1.0, zoom: 2.0, offset_x: 30.0, offset_y: -10.0 };
    let (sx, sy): (f32, f32) = mapper.to_screen(100.0, 50.0);
    assert!((gt[4] - sx).abs() < 1e-3 && (gt[5] - sy).abs() < 1e-3);
    assert_eq!(gt[0], 2.0);
    assert_eq!(live_info["r"], info["r"]);
}

#[test]
fn projection_matches_the_pinhole_and_ortho_formulas() {
    let cam: Cam3 = [0.6, 0.4, 9.0, 1.0, 0.5, -2.0];
    let (size, p) = ((1000.0f32, 600.0f32), Vec3::new(2.0, 1.5, -1.0));
    let (fwd, right, up, eye) = (nav::forward(&cam), nav::right(&cam), nav::up(&cam), nav::eye(&cam));
    let rel = p - eye;
    let (aspect, depth) = (size.0 / size.1, rel.dot(fwd));
    let tan_half = (FIELD_OF_VIEW_DEGREES.to_radians() * 0.5).tan();
    let want =
        [(rel.dot(right) / (depth * tan_half * aspect) * 0.5 + 0.5) * size.0, (0.5 - rel.dot(up) / (depth * tan_half) * 0.5) * size.1];
    let got = project(&cam, false, size, p).unwrap();
    assert!((got[0] - want[0]).abs() < 0.05 && (got[1] - want[1]).abs() < 0.05);
    let half = cam[2] * ORTHO_SIZE * 0.5;
    let want = [(rel.dot(right) / (half * aspect) * 0.5 + 0.5) * size.0, (0.5 - rel.dot(up) / half * 0.5) * size.1];
    let got = project(&cam, true, size, p).unwrap();
    assert!((got[0] - want[0]).abs() < 0.05 && (got[1] - want[1]).abs() < 0.05);
}
