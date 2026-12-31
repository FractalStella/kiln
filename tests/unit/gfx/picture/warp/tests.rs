use super::*;

fn solid(w: i32, h: i32) -> Img {
    let mut img = Img::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            img.d[i..i + 4].copy_from_slice(&[(x * 10) as u8, (y * 10) as u8, 0, 255]);
        }
    }
    img
}

#[test]
fn the_falloff_is_full_in_the_middle_and_gone_at_the_rim() {
    assert_eq!(falloff(0.0, 10.0), 1.0);
    assert_eq!(falloff(10.0, 10.0), 0.0);
    assert!(falloff(5.0, 10.0) > 0.0 && falloff(5.0, 10.0) < 1.0);
}

#[test]
fn an_untouched_field_gives_the_piece_back() {
    let src = solid(8, 6);
    let f = Field::new(8, 6);
    assert!(is_zero(&f));
    assert_eq!(liquify(&src, &f, true).d, src.d);
}

#[test]
fn push_moves_the_pixels_along_the_stroke() {
    let src = solid(20, 20);
    let mut f = Field::new(20, 20);
    let b = dab(&mut f, Liq::Push, (10.0, 10.0), 6.0, 1.0, (3.0, 0.0), false).expect("touched");
    assert!(b.0 <= 9 && b.2 >= 11);
    let out = liquify(&src, &f, false);
    let i = ((10 * 20 + 10) * 4) as usize;
    assert!(out.d[i] < src.d[i], "the middle now shows a pixel from its left");
    assert_eq!(out.d[0..4], src.d[0..4], "far pixels stay");
}

#[test]
fn a_push_that_does_not_move_does_nothing() {
    let mut f = Field::new(10, 10);
    assert!(dab(&mut f, Liq::Push, (5.0, 5.0), 4.0, 1.0, (0.0, 0.0), false).is_none());
    assert!(is_zero(&f));
}

#[test]
fn pinch_and_bloat_pull_opposite_ways_and_alt_swaps_them() {
    let mut a = Field::new(20, 20);
    let mut b = Field::new(20, 20);
    let mut c = Field::new(20, 20);
    dab(&mut a, Liq::Pinch, (10.0, 10.0), 8.0, 1.0, (0.0, 0.0), false);
    dab(&mut b, Liq::Bloat, (10.0, 10.0), 8.0, 1.0, (0.0, 0.0), false);
    dab(&mut c, Liq::Bloat, (10.0, 10.0), 8.0, 1.0, (0.0, 0.0), true);
    let k = (10 * 20 + 13) as usize;
    assert!(a.get(k)[0] > 0.0 && b.get(k)[0] < 0.0, "pinch reads from further out, bloat from nearer");
    assert_eq!(a, c);
}

#[test]
fn twirl_turns_and_alt_turns_the_other_way() {
    let mut a = Field::new(20, 20);
    let mut b = Field::new(20, 20);
    dab(&mut a, Liq::Twirl, (10.0, 10.0), 8.0, 1.0, (0.0, 0.0), false);
    dab(&mut b, Liq::Twirl, (10.0, 10.0), 8.0, 1.0, (0.0, 0.0), true);
    let k = (10 * 20 + 13) as usize;
    assert!(a.get(k)[1] * b.get(k)[1] < 0.0);
}

#[test]
fn restore_brings_the_field_back_towards_nothing() {
    let mut f = Field::new(20, 20);
    dab(&mut f, Liq::Push, (10.0, 10.0), 6.0, 1.0, (3.0, 0.0), false);
    let k = (10 * 20 + 10) as usize;
    let before = f.get(k)[0].abs();
    for _ in 0..30 {
        dab(&mut f, Liq::Restore, (10.0, 10.0), 6.0, 1.0, (0.0, 0.0), false);
    }
    assert!(f.get(k)[0].abs() < before * 0.01);
}

#[test]
fn a_flipped_field_mirrors_its_offsets() {
    let mut f = Field::new(4, 2);
    f.set(0, [1.0, 2.0]);
    let h = f.flipped(true);
    assert_eq!(h.get(3), [-1.0, 2.0]);
    let v = f.flipped(false);
    assert_eq!(v.get(4), [1.0, -2.0]);
}

#[test]
fn the_surface_passes_through_every_grid_point_and_is_flat_with_none() {
    let mut g = [(0.0, 0.0); MESH_LEN];
    g[5] = (0.5, -0.25);
    let p = surface(&g[..16], 4, 1.0 / 3.0, 1.0 / 3.0);
    assert!((p.0 - 0.5).abs() < 1e-5 && (p.1 + 0.25).abs() < 1e-5);
    let z = [(0.0, 0.0); 16];
    assert_eq!(surface(&z, 4, 0.4, 0.7), (0.0, 0.0));
}

#[test]
fn regrid_keeps_the_shape() {
    let mut g = [(0.0, 0.0); MESH_LEN];
    for (k, o) in g[..16].iter_mut().enumerate() {
        *o = (k as f32 * 0.01, 0.0);
    }
    let r = regrid(&g[..16], 4, 6);
    for (u, v) in [(0.0, 0.0), (1.0, 1.0), (0.4, 0.6)] {
        let (a, b) = (surface(&g[..16], 4, u, v), surface(&r[..36], 6, u, v));
        assert!((a.0 - b.0).abs() < 0.02, "{u} {v}: {a:?} {b:?}");
    }
}

#[test]
fn a_flat_mesh_draws_the_picture_where_its_grid_says() {
    let src = solid(4, 4);
    let side = 3;
    let pts: Vec<(f32, f32)> = (0..side * side).map(|k| ((k % side) as f32 * 2.0 + 10.0, (k / side) as f32 * 2.0 + 20.0)).collect();
    let (out, x0, y0) = mesh_render(&src, &pts, side, false, (100, 100));
    assert_eq!((x0, y0, out.w, out.h), (10, 20, 4, 4));
    assert_eq!(out.d, src.d);
    let uv = mesh_locate(&pts, side, (11.0, 23.0)).unwrap();
    assert!((uv.0 - 0.25).abs() < 1e-4 && (uv.1 - 0.75).abs() < 1e-4);
    assert!(mesh_locate(&pts, side, (0.0, 0.0)).is_none());
}

#[test]
fn quad_at_follows_the_corners() {
    let c = [(0.0, 0.0), (10.0, 0.0), (10.0, 20.0), (0.0, 20.0)];
    let m = lasso::square_to_quad(c);
    let p = quad_at(m, c, 0.5, 0.25);
    assert!((p.0 - 5.0).abs() < 1e-4 && (p.1 - 5.0).abs() < 1e-4);
    assert_eq!(quad_at(None, c, 1.0, 1.0), (10.0, 20.0));
}

/// True when no point of the field moves.
fn is_zero(f: &Field) -> bool {
    (0..(f.w * f.h) as usize).all(|i| f.get(i) == [0.0; 2])
}

#[test]
fn a_copy_shares_the_rows_it_did_not_change() {
    let mut f = Field::new(10, 200);
    let kept = f.clone();
    f.set(5, [1.0, 1.0]);
    assert_eq!(kept.get(5), [0.0; 2], "the copy keeps its own values");
    assert!(Arc::ptr_eq(&f.bands[2], &kept.bands[2]), "rows far from the change stay shared");
    assert!(!Arc::ptr_eq(&f.bands[0], &kept.bands[0]));
    assert_eq!(f.get(10 * 199 + 9), [0.0; 2], "the last, shorter band is there");
}
