    use super::*;

    fn cam() -> Cam3 {
        [0.6, 0.5, 8.0, 1.0, 2.0, 3.0]
    }

    #[test]
    fn freelook_keeps_the_eye_still() {
        let mut c: Cam3 = cam();
        let before: Vec3 = eye(&c);
        look(&mut c, 120.0, -40.0);
        assert!((eye(&c) - before).length() < 1e-4);
        assert!((c[0] - 0.6).abs() > 0.1);
    }

    #[test]
    fn orbit_keeps_the_target_still() {
        let mut c: Cam3 = cam();
        let before: Vec3 = target(&c);
        orbit(&mut c, 80.0, 30.0);
        assert!((target(&c) - before).length() < 1e-6);
    }

    #[test]
    fn dolly_passes_through_the_pivot() {
        let mut c: Cam3 = cam();
        let start: Vec3 = eye(&c);
        for _ in 0..400 {
            dolly(&mut c, 30.0);
        }
        assert!((c[2] - MIN_DISTANCE).abs() < 1e-3);
        assert!((eye(&c) - start).dot(forward(&c)) > 8.0);
    }

    #[test]
    fn dolly_out_grows_the_distance() {
        let mut c: Cam3 = cam();
        dolly(&mut c, -50.0);
        assert!(c[2] > 8.0);
    }

    #[test]
    fn fly_forward_moves_along_the_view() {
        let mut c: Cam3 = cam();
        let start: Vec3 = eye(&c);
        fly(&mut c, 0.5, 1.0, 0.0, 0.0, 1.0);
        let moved: Vec3 = eye(&c) - start;
        assert!(moved.normalize().dot(forward(&c)) > 0.999);
        assert!(moved.length() > 1.0);
    }

    #[test]
    fn fly_right_and_up_are_perpendicular_to_the_view() {
        let mut c: Cam3 = cam();
        let start: Vec3 = eye(&c);
        fly(&mut c, 0.5, 0.0, 1.0, 0.0, 1.0);
        let moved: Vec3 = eye(&c) - start;
        assert!(moved.dot(forward(&c)).abs() < 1e-3);
        fly(&mut c, 0.5, 0.0, 0.0, 1.0, 1.0);
        assert!((eye(&c) - start - moved).y > 0.5);
    }

    #[test]
    fn views_look_along_the_axes() {
        let mut c: Cam3 = cam();
        look_along(&mut c, Vec3::Z);
        assert!((direction(&c) - Vec3::Z).length() < 1e-5);
        look_along(&mut c, Vec3::X);
        assert!((direction(&c) - Vec3::X).length() < 1e-5);
        look_along(&mut c, Vec3::Y);
        assert!(direction(&c).y > 0.99);
    }

    #[test]
    fn projected_axes_match_the_view_basis() {
        let mut c: Cam3 = cam();
        look_along(&mut c, Vec3::Z);
        let (x, y, depth) = project_axis(&c, Vec3::X);
        assert!(x > 0.99 && y.abs() < 1e-3 && depth.abs() < 1e-3);
        let (_, up_y, _) = project_axis(&c, Vec3::Y);
        assert!(up_y < -0.99);
    }

    #[test]
    fn the_view_centre_hits_the_ground_under_the_target() {
        let mut c: Cam3 = [0.0, 1.0, 10.0, 3.0, 0.0, -2.0];
        let hit: Vec3 = ground_point(&c, 500.0, 300.0, 1000.0, 600.0, false, 0.0);
        assert!((hit - Vec3::new(3.0, 0.0, -2.0)).length() < 1e-3);
        c[1] = 0.6;
        let left: Vec3 = ground_point(&c, 100.0, 300.0, 1000.0, 600.0, false, 0.0);
        let right_side: Vec3 = ground_point(&c, 900.0, 300.0, 1000.0, 600.0, false, 0.0);
        assert!(right_side.x > left.x);
        let ortho_hit: Vec3 = ground_point(&c, 500.0, 300.0, 1000.0, 600.0, true, 0.0);
        assert!(ortho_hit.y.abs() < 1e-3);
    }

    #[test]
    fn mapper_round_trips() {
        let m: Mapper = Mapper { origin_x: 100.0, origin_y: 50.0, k: 0.8, zoom: 2.0, offset_x: 30.0, offset_y: -10.0 };
        let (sx, sy) = m.to_screen(12.5, -7.0);
        let (wx, wy) = m.to_world(sx, sy);
        assert!((wx - 12.5).abs() < 1e-4 && (wy + 7.0).abs() < 1e-4);
    }

    #[test]
    fn speed_wheel_scales_and_clamps() {
        let mut n: Nav = Nav::default();
        n.change_speed(1.0);
        assert!(n.fly_speed > 1.0 && n.speed_toast.is_some());
        for _ in 0..200 {
            n.change_speed(-1.0);
        }
        assert!((n.fly_speed - 0.05).abs() < 1e-6);
    }
