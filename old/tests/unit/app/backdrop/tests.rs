use super::*;
/// How often a pattern is drawn to time it.
const TIMED: usize = 5;

#[test]
fn every_pattern_draws_something_different_and_cheaply() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0));
    let mut seen = vec![];
    for (id, _, moves) in PATTERNS {
        let m = mesh(id, screen, screen, 3.0, 1.0);
        // The fastest of a few: other tests running beside this one only ever make it slower.
        let ms = (0..TIMED)
            .map(|_| {
                let begun = std::time::Instant::now();
                std::hint::black_box(mesh(id, screen, screen, 3.0, 1.0));
                begun.elapsed().as_secs_f64() * 1000.0
            })
            .fold(f64::INFINITY, f64::min);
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

#[test]
fn heat_lines_hold_still_after_a_late_frame() {
    let ctx = egui::Context::default();
    let rect = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 300.0));
    let frame = |time: f64, dt: f32| {
        let raw = egui::RawInput { time: Some(time), predicted_dt: dt, ..Default::default() };
        let mut out = None;
        let _ = ctx.run_ui(raw, |ui| out = shape(ui.ctx(), rect, "contours", 1.0));
        match out {
            Some(Shape::Mesh(m)) => m.vertices.iter().map(|v| v.pos.x).sum::<f32>(),
            _ => panic!("no heat lines drawn"),
        }
    };
    // egui measures a frame's time from the previous one: a jump of a second is a late frame.
    let _ = frame(1.0, 0.016);
    let before = frame(1.016, 0.016);
    assert_eq!(frame(2.0, 0.016), before, "after a late frame the lines stay where they were");
    assert_ne!(frame(2.016, 0.016), before, "on time again: the lines move on");
}

#[test]
fn every_pattern_shows_in_its_small_picture() {
    let tile = Rect::from_min_size(Pos2::ZERO, vec2(176.0, 104.0));
    for (id, name, _) in PATTERNS {
        let drawn = mesh(id, tile, tile, STILL_S as f32, 1.6).indices.len();
        assert_eq!(drawn > 0, id != "none", "{name}");
    }
    // Sparks are few and small: several must be in sight (5 dots of 8 triangles).
    assert!(mesh("embers", tile, tile, STILL_S as f32, 1.6).indices.len() >= 5 * 8 * 3);
}
