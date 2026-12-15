use super::*;

fn close(a: [f32; 3], b: [f32; 3], tol: f32) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < tol)
}

#[test]
fn the_srgb_matrix_matches_the_published_d50_one() {
    // The sRGB primaries adapted to D50, as in the ICC's own sRGB profile.
    let m = Space::Srgb.profile().m;
    assert!(close(m[0], [0.4361, 0.3851, 0.1431], 0.002), "{m:?}");
    assert!(close(m[1], [0.2225, 0.7169, 0.0606], 0.002), "{m:?}");
    assert!(close(m[2], [0.0139, 0.0971, 0.7141], 0.002), "{m:?}");
    // White maps to the connection-space white.
    assert!(close(mul_v(&m, [1.0, 1.0, 1.0]), D50, 0.002));
}

#[test]
fn curves_invert_back_to_where_they_started() {
    for c in [Curve::SRGB, Curve::gamma(563.0 / 256.0), Space::Rec2020.curve(), Curve::LINEAR] {
        for i in 0..=20 {
            let x = i as f32 / 20.0;
            assert!((c.invert(c.eval(x)) - x).abs() < 1e-3, "{c:?} at {x}");
        }
    }
    let t = Curve::Table((0..=255).map(|i| Curve::SRGB.eval(i as f32 / 255.0)).collect());
    assert!((t.invert(t.eval(0.3)) - 0.3).abs() < 1e-3);
}

#[test]
fn a_space_converts_to_itself_unchanged_and_white_stays_white() {
    for s in Space::ALL {
        let t = Transform::new(&s.profile(), &s.profile());
        assert!(close(t.apply([0.2, 0.5, 0.8]), [0.2, 0.5, 0.8], 1e-3), "{s:?}");
        let to = Transform::new(&Space::Srgb.profile(), &s.profile());
        assert!(close(to.apply([1.0, 1.0, 1.0]), [1.0, 1.0, 1.0], 2e-3), "{s:?}");
        assert!(close(to.apply([0.0, 0.0, 0.0]), [0.0, 0.0, 0.0], 1e-3), "{s:?}");
    }
}

#[test]
fn srgb_red_is_less_saturated_in_a_wider_space_and_round_trips() {
    let (srgb, p3) = (Space::Srgb.profile(), Space::DisplayP3.profile());
    let red = Transform::new(&srgb, &p3).apply([1.0, 0.0, 0.0]);
    // Known value: sRGB red in Display P3 is about (0.917, 0.200, 0.139).
    assert!(close(red, [0.917, 0.200, 0.139], 0.01), "{red:?}");
    let back = Transform::new(&p3, &srgb).apply(red);
    assert!(close(back, [1.0, 0.0, 0.0], 0.005), "{back:?}");
}

#[test]
fn colours_outside_srgb_are_clipped() {
    let c = Transform::new(&Space::Rec2020.profile(), &Space::Srgb.profile()).apply([0.0, 1.0, 0.0]);
    assert!(c.iter().all(|v| (0.0..=1.0).contains(v)), "{c:?}");
    assert!(c[1] > 0.99 && c[0] < 0.01, "{c:?}");
}

#[test]
fn a_written_profile_reads_back_the_same() {
    for s in Space::ALL {
        let p = s.profile();
        let icc = p.to_icc();
        assert_eq!(u32::from_be_bytes(icc[0..4].try_into().unwrap()) as usize, icc.len());
        let back = Profile::from_icc(&icc).unwrap_or_else(|| panic!("{s:?} did not read back"));
        assert_eq!(back.name, s.label());
        assert!(back.m.iter().flatten().zip(p.m.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-4));
        for x in [0.01, 0.2, 0.5, 0.9] {
            assert!((back.trc[0].eval(x) - p.trc[0].eval(x)).abs() < 2e-3, "{s:?} at {x}");
        }
        assert_eq!(back.is_srgb(), s == Space::Srgb, "{s:?}");
    }
}

#[test]
fn profiles_that_are_not_rgb_matrix_ones_are_left_alone() {
    assert!(Profile::from_icc(&[]).is_none());
    let mut icc = Space::Srgb.profile().to_icc();
    icc[16..20].copy_from_slice(b"CMYK");
    assert!(Profile::from_icc(&icc).is_none());
}

#[test]
fn parametric_curves_read_as_the_icc_defines_them() {
    let mut t = b"para\0\0\0\0\0\x03\0\0".to_vec();
    for v in [2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045] {
        t.extend(fixed(v));
    }
    let c = read_curve(&t).unwrap();
    for x in [0.01, 0.3, 0.7] {
        assert!((c.eval(x) - Curve::SRGB.eval(x)).abs() < 1e-3);
    }
}

#[test]
fn eight_and_sixteen_bit_conversions_agree() {
    let t = Transform::new(&Space::Srgb.profile(), &Space::AdobeRgb.profile());
    let px = [200u8, 40, 90, 128];
    let deep = t.rgba8_to16(&px);
    let flat = t.rgba8_to8(&px);
    assert_eq!(deep[3], 128 * 257);
    assert_eq!(flat[3], 128);
    for k in 0..3 {
        assert!((deep[k] as i32 / 257 - flat[k] as i32).abs() <= 1);
    }
    let back = Transform::new(&Space::AdobeRgb.profile(), &Space::Srgb.profile()).rgba16_to8(&deep);
    assert!(back.iter().zip(px).all(|(a, b)| (*a as i32 - b as i32).abs() <= 1), "{back:?}");
}
