use super::*;
use eframe::egui::{Mesh, Rect, pos2};

fn area(r: &[Rect]) -> f32 {
    r.iter().map(|p| p.width() * p.height()).sum()
}

#[test]
fn the_picture_skips_every_solid_area() {
    let window = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 800.0));
    let solids = [
        Rect::from_min_max(pos2(100.0, 100.0), pos2(300.0, 300.0)),
        Rect::from_min_max(pos2(250.0, 250.0), pos2(400.0, 500.0)),
        Rect::from_min_max(pos2(900.0, 700.0), pos2(1200.0, 900.0)),
    ];
    let pieces = open_pieces(window, &solids);
    for p in &pieces {
        assert!(window.contains_rect(*p));
        for s in &solids {
            let cut = p.intersect(*s);
            assert!(cut.width() <= 0.0 || cut.height() <= 0.0, "{p:?} covers the solid area {s:?}");
        }
    }
    let covered = 200.0 * 200.0 + 150.0 * 250.0 - 50.0 * 50.0 + 100.0 * 100.0;
    assert!((area(&pieces) - (1000.0 * 800.0 - covered)).abs() < 0.5);
    assert_eq!(open_pieces(window, &[]), vec![window]);
}

#[test]
fn long_pattern_lines_stop_at_a_solid_area() {
    let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(1280.0, 720.0));
    let text = Rect::from_min_max(pos2(300.0, 100.0), pos2(900.0, 500.0));
    for id in ["grid", "bricks"] {
        let cut = cut_mesh(&crate::backdrop::mesh(id, screen, screen, 0.0, 1.0), &[text.expand(24.0)]);
        assert!(!cut.is_empty(), "{id}");
        for t in cut.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| cut.vertices[t[k] as usize].pos);
            assert!(!Rect::from_points(&[a, b, c]).intersects(text), "{id}: a line reaches the text");
        }
    }
}

#[test]
fn the_pattern_loses_its_lines_over_a_solid_area() {
    let mut mesh = Mesh::default();
    for (k, x) in [10.0f32, 110.0, 210.0].into_iter().enumerate() {
        let first = (k * 3) as u32;
        mesh.colored_vertex(pos2(x, 10.0), Color32::WHITE);
        mesh.colored_vertex(pos2(x + 20.0, 10.0), Color32::WHITE);
        mesh.colored_vertex(pos2(x, 30.0), Color32::WHITE);
        mesh.add_triangle(first, first + 1, first + 2);
    }
    let wheel = Rect::from_min_max(pos2(100.0, 0.0), pos2(150.0, 50.0));
    let cut = cut_mesh(&mesh, &[wheel]);
    assert_eq!(cut.indices.len(), 6);
    assert_eq!(cut.vertices.len(), 6);
    assert!(cut.vertices.iter().all(|v| !wheel.contains(v.pos)));
    assert!(cut.is_valid());
    assert_eq!(cut_mesh(&mesh, &[]).indices.len(), 9);
}

#[test]
fn every_kind_of_solid_area_is_named_and_backed_opaque() {
    for (kind, name) in SOLIDS {
        assert!(!name.is_empty());
        assert_eq!(kind.backing().a(), 255, "{name}");
    }
    assert_eq!(Solid::Code.backing(), crate::theme::BACKGROUND);
}
