use super::*;
#[test]
fn box_unwraps_to_unique_islands() {
    let mut a = make_box(2.0, 1.0, 3.0);
    let mut b = make_cylinder(0.5, 1.0, 8, true, true, None);
    let n = {
        let mut items: Vec<(&mut EMesh, P3)> = vec![(&mut a, [1.0; 3]), (&mut b, [1.0; 3])];
        unwrap_atlas(&mut items, 128, 1.0)
    };
    assert!(n >= 6 + 8 + 2, "islands {n}");
    let mut rects: Vec<[f32; 4]> = vec![];
    for m in [&a, &b] {
        for f in &m.faces {
            assert!(!f.tx.auto);
            let (mut x0, mut y0, mut x1, mut y1) = (9.0f32, 9.0f32, -9.0f32, -9.0f32);
            for u in &f.uv {
                assert!(u[0] >= -1e-4 && u[0] <= 1.0001 && u[1] >= -1e-4 && u[1] <= 1.0001, "{u:?}");
                x0 = x0.min(u[0]);
                x1 = x1.max(u[0]);
                y0 = y0.min(u[1]);
                y1 = y1.max(u[1]);
            }
            rects.push([x0, y0, x1, y1]);
        }
    }
    for i in 0..6 {
        for j in i + 1..6 {
            let (p, q) = (rects[i], rects[j]);
            let ox = (p[2].min(q[2]) - p[0].max(q[0])).max(0.0);
            let oy = (p[3].min(q[3]) - p[1].max(q[1])).max(0.0);
            assert!(ox * oy < 1e-6, "box faces {i},{j} overlap");
        }
    }
}
