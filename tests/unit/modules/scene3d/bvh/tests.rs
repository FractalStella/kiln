use super::*;
#[test]
fn raycast_matches_bruteforce() {
    let mut m = super::super::emesh::make_sphere(1.0, 24, 16);
    let s = super::super::emesh::make_box(0.4, 0.4, 0.4);
    super::super::emesh::append_mesh(&mut m, &s, &|p| [p[0] + 0.3, p[1], p[2] + 2.0], false);
    let b = MeshBvh::build(&m);
    for i in 0..200 {
        let a = i as f32 * 0.37;
        let o = Vec3::new(a.sin() * 5.0, (a * 1.3).cos() * 3.0, a.cos() * 5.0);
        let d = (Vec3::new(0.1, 0.0, 0.5) - o).normalize();
        let brute = m
            .triangles()
            .iter()
            .filter_map(|&(_, x, y, z)| {
                tri_hit(
                    &[
                        super::super::emesh::v3(m.verts[x as usize]),
                        super::super::emesh::v3(m.verts[y as usize]),
                        super::super::emesh::v3(m.verts[z as usize]),
                    ],
                    o,
                    d,
                )
            })
            .fold(f32::INFINITY, f32::min);
        let h = b.raycast(o, d, f32::INFINITY).map(|h| h.t).unwrap_or(f32::INFINITY);
        assert!((brute - h).abs() < 1e-4 || (brute.is_infinite() && h.is_infinite()), "{i}: {brute} vs {h}");
    }
}
