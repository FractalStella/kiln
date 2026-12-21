use super::*;
fn letters(text: &str, extrude: f32, bevel: f32) -> EMesh {
    build(&TextShape { text: text.into(), extrude, bevel, ..Default::default() }, &font_bytes("").unwrap(), None).unwrap()
}
fn volume(m: &EMesh) -> f32 {
    m.triangles()
        .iter()
        .map(|t| Vec3::from(m.verts[t.1 as usize]).dot(Vec3::from(m.verts[t.2 as usize]).cross(Vec3::from(m.verts[t.3 as usize]))) / 6.0)
        .sum()
}
#[test]
fn letters_are_solid_and_holes_stay_open() {
    for text in ["I", "O", "B8", "Kiln"] {
        let m = letters(text, 0.1, 0.0);
        assert!(!m.faces.is_empty(), "{text}");
        assert!(crate::gfx::scene3d::meshtools::open_edges(&m).is_empty(), "{text} has a gap");
        assert!(volume(&m) > 0.0, "{text} is inside out");
    }
    let flat = letters("O", 0.0, 0.0);
    let solid: f32 = flat
        .faces
        .iter()
        .map(|f| {
            let p: Vec<Vec2> = f.v.iter().map(|&v| Vec2::new(flat.verts[v as usize][0], flat.verts[v as usize][1])).collect();
            area(&p)
        })
        .sum();
    let b = flat.bounds();
    assert!(solid > 0.0 && solid < (b.max.x - b.min.x) * (b.max.y - b.min.y) * 0.5, "the middle of the O is not filled: {solid}");
    assert!(letters("O", 0.1, 0.03).faces.len() > letters("O", 0.1, 0.0).faces.len());
}
#[test]
fn a_square_with_a_square_hole_keeps_its_area() {
    let points: Vec<Vec2> = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (1.0, 1.0), (1.0, 3.0), (3.0, 3.0), (3.0, 1.0)]
        .iter()
        .map(|p| Vec2::new(p.0, p.1))
        .collect();
    let t = triangulate(&points, &[0, 1, 2, 3], &[vec![4, 5, 6, 7]]);
    let total: f32 = t.iter().map(|t| area(&[points[t[0]], points[t[1]], points[t[2]]])).sum();
    assert!((total - 12.0).abs() < 1e-4, "{total}");
}
