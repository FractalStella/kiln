use super::*;

// MDL-21: egui's feathered polygons and closed outlines shoot spikes out of a turned shape's thin faces.
#[test]
fn shape_thumbnails_use_nothing_that_can_spike() {
    let tile = egui::Rect::from_center_size(egui::Pos2::ZERO, egui::Vec2::splat(33.0));
    for key in ["cube", "cone", "sphere", "arch", "torus"] {
        let shapes = thumb_shapes(key, egui::Pos2::ZERO);
        assert!(!shapes.is_empty(), "{key}");
        for s in shapes {
            match s {
                egui::Shape::Mesh(m) => assert!(m.vertices.iter().all(|v| tile.contains(v.pos)), "{key}"),
                egui::Shape::LineSegment { points, .. } => assert!(points.iter().all(|p| tile.contains(*p)), "{key}"),
                other => panic!("{key}: {other:?}"),
            }
        }
    }
}
