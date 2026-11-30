    use super::*;
    fn square() -> Vec<Tri> {
        let uv = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
        let at = uv.map(|u| Vec3::new(u.x * 2.0, u.y * 2.0, 0.0));
        vec![Tri { uv: [uv[0], uv[1], uv[2]], at: [at[0], at[1], at[2]] }, Tri { uv: [uv[0], uv[2], uv[3]], at: [at[0], at[2], at[3]] }]
    }
    #[test] fn a_gradient_runs_across_the_surface_and_v_points_up() {
        let mut px = vec![0u8; 16 * 16 * 4]; for p in px.chunks_exact_mut(4) { p[3] = 255; }
        let mut c = Canvas { w: 16, h: 16, px: &mut px };
        gradient(&mut c, &square(), Blend::Mix, ([0.0; 3], [1.0; 3]), 1.0, |p| p.y / 2.0);
        assert!(c.px[0] > 230, "the top row of the picture is the top of the surface: {}", c.px[0]); assert!(c.px[15 * 16 * 4] < 25);
    }
    #[test] fn a_brush_builds_up_to_its_strength_and_no_further() {
        let mut px = vec![0u8; 16 * 16 * 4]; for p in px.chunks_exact_mut(4) { p[3] = 255; }
        let mut c = Canvas { w: 16, h: 16, px: &mut px }; let mut done = Default::default();
        for _ in 0..5 { brush(&mut c, &square(), Vec3::new(1.0, 1.0, 0.0), 0.6, 0.5, |_, _| Some(([1.0; 3], 1.0)), Blend::Mix, &mut done); }
        let middle = (8 * 16 + 8) * 4; assert!((i32::from(c.px[middle]) - 128).abs() <= 2, "{}", c.px[middle]); assert_eq!(c.px[0], 0);
        let s = Stencil { w: 2, h: 1, px: &[255, 0, 0, 255, 0, 0, 0, 0] }; assert_eq!(s.at(0.2, 0.5), Some([1.0, 0.0, 0.0, 1.0])); assert_eq!(s.at(1.2, 0.5), None);
    }
