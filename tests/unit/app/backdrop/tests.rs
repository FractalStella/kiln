use super::*;
#[test]
fn every_pattern_draws_something_different_and_cheaply() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0));
    let mut seen = vec![];
    for (id, _, moves) in PATTERNS {
        let begun = std::time::Instant::now();
        let m = mesh(id, screen, screen, 3.0, 1.0);
        let ms = begun.elapsed().as_secs_f64() * 1000.0;
        if id == "none" {
            assert!(m.is_empty());
            continue;
        }
        assert!(!m.is_empty(), "{id}");
        assert!(ms < 40.0 && m.vertices.len() < 200_000, "{id}: {ms} ms, {} vertices", m.vertices.len());
        let shape: Vec<u32> = m.vertices.iter().take(200).map(|v| v.pos.x.to_bits() ^ v.pos.y.to_bits().rotate_left(7)).collect();
        assert!(!seen.contains(&shape), "{id}");
        seen.push(shape);
        let later = mesh(id, screen, screen, 9.0, 1.0);
        let changed = later.vertices.len() != m.vertices.len() || later.vertices.iter().zip(&m.vertices).any(|(a, b)| a.pos != b.pos);
        assert_eq!(changed, moves, "{id} moves only if it is listed as moving");
    }
}
