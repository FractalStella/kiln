use super::*;
fn disc(w: usize, h: usize, hole: bool) -> Vec<u8> {
    let mut a = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 - w as f32 / 2.0, y as f32 - h as f32 / 2.0);
            let r = (dx * dx + dy * dy).sqrt();
            if r < w as f32 * 0.35 && !(hole && r < w as f32 * 0.12) {
                a[y * w + x] = 255;
            }
        }
    }
    a
}
fn tri_area(g: &Gen) -> f32 {
    g.tris
        .chunks(3)
        .map(|t| {
            let (a, b, c) = (g.pts[t[0] as usize], g.pts[t[1] as usize], g.pts[t[2] as usize]);
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0
        })
        .map(|x| -x)
        .sum()
}
#[test]
fn disc_mesh_fits_the_shape() {
    let g = generate(&disc(200, 200, false), 200, 200, &Params::default());
    assert!(g.tris.len() > 30 && g.pts.len() > 20, "{} tris", g.tris.len());
    let a = tri_area(&g);
    let circle = std::f32::consts::PI * 70.0 * 70.0;
    assert!((a - circle).abs() / circle < 0.12, "area {a} vs {circle}");
    for t in g.tris.chunks(3) {
        let (a, b, c) = (g.pts[t[0] as usize], g.pts[t[1] as usize], g.pts[t[2] as usize]);
        let cr = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        assert!(cr < 0.0, "triangles must be CCW in y-up");
    }
    assert!(g.tris.iter().all(|&i| (i as usize) < g.pts.len()));
}
#[test]
fn density_and_detail_change_vertex_count_and_margin_grows() {
    let a = disc(240, 240, false);
    let lo = generate(&a, 240, 240, &Params { density: 40.0, ..Default::default() });
    let hi = generate(&a, 240, 240, &Params { density: 12.0, ..Default::default() });
    assert!(hi.pts.len() > lo.pts.len() * 2, "{} vs {}", hi.pts.len(), lo.pts.len());
    let m0 = generate(&a, 240, 240, &Params { margin: 0.0, ..Default::default() });
    let m1 = generate(&a, 240, 240, &Params { margin: 12.0, ..Default::default() });
    assert!(tri_area(&m1) > tri_area(&m0) * 1.1);
    let m2 = generate(&a, 240, 240, &Params { margin: -12.0, ..Default::default() });
    assert!(tri_area(&m2) < tri_area(&m0) * 0.9);
}
#[test]
fn holes_stay_empty() {
    let g = generate(&disc(240, 240, true), 240, 240, &Params { density: 14.0, ..Default::default() });
    let full = std::f32::consts::PI * (84.0f32.powi(2) - 29.0f32.powi(2));
    let a = tri_area(&g);
    assert!((a - full).abs() / full < 0.15, "area {a} vs ring {full}");
    assert!(!g.tris.chunks(3).any(|t| {
        let (a, b, c) = (g.pts[t[0] as usize], g.pts[t[1] as usize], g.pts[t[2] as usize]);
        let (x, y) = ((a[0] + b[0] + c[0]) / 3.0 - 120.0, (a[1] + b[1] + c[1]) / 3.0 - 120.0);
        (x * x + y * y).sqrt() < 20.0
    }));
}
#[test]
fn transparent_layer_gives_nothing_and_delaunay_covers_a_square() {
    assert!(generate(&vec![0u8; 64 * 64], 64, 64, &Params::default()).tris.is_empty());
    let pts: Vec<[f64; 2]> = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [5.0, 5.0]];
    let t = delaunay(&pts);
    assert_eq!(t.len(), 4);
}
