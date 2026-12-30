//! The patterns on Home.
use egui::epaint::Mesh;
use egui::{Context, RawInput, Rect, Shape, pos2, vec2};
use kiln_backdrop::Pattern;

fn area(wide: f32, high: f32) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(wide, high))
}

fn places(mesh: &Mesh) -> Vec<[u32; 2]> {
    mesh.vertices.iter().map(|corner| [corner.pos.x.to_bits(), corner.pos.y.to_bits()]).collect()
}

#[test]
fn every_pattern_is_another_one_and_moves_only_if_it_says_so() {
    let screen = area(1920.0, 1080.0);
    let mut seen = vec![];
    for pattern in Pattern::ALL {
        let mesh = pattern.mesh(screen, 3.0, 1.0);
        assert!(!mesh.is_empty() && mesh.vertices.len() < 200_000, "{pattern:?}: {} corners", mesh.vertices.len());
        let now = places(&mesh);
        assert!(!seen.contains(&now), "{pattern:?}");
        assert_eq!(places(&pattern.mesh(screen, 9.0, 1.0)) != now, pattern.moves(), "{pattern:?}");
        seen.push(now);
    }
}

#[test]
fn every_pattern_shows_in_its_small_picture() {
    let tile = area(170.0, 84.0);
    for pattern in Pattern::ALL {
        // Embers are few: some dots of 8 triangles must be in sight.
        assert!(pattern.mesh(tile, 3.0, 1.6).indices.len() >= 4 * 8 * 3, "{pattern:?}");
    }
}

#[test]
fn heat_lines_hold_still_after_a_late_frame_and_in_a_window_behind() {
    let ctx = Context::default();
    let frame = |time: f64, focused: bool| {
        let raw = RawInput { time: Some(time), focused, screen_rect: Some(area(400.0, 300.0)), ..RawInput::default() };
        let mut out = ctx.run_ui(raw, |ui| Pattern::HeatLines.show(ui, area(400.0, 300.0), 1.0));
        out.textures_delta.clear();
        let mesh = out.shapes.into_iter().find_map(|shape| if let Shape::Mesh(mesh) = shape.shape { Some(mesh) } else { None });
        places(&mesh.unwrap())
    };
    frame(1.0, true);
    let before = frame(1.04, true);
    assert_eq!(frame(2.0, true), before, "a frame of a second is late");
    let moved = frame(2.04, true);
    assert_ne!(moved, before);
    assert_eq!(frame(2.08, false), moved);
    assert_ne!(frame(2.12, true), moved);
}
