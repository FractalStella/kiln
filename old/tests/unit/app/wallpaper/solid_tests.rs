use super::*;
use eframe::egui::{Rect, pos2};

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
fn every_kind_of_solid_area_is_named_and_backed_opaque() {
    for (kind, name) in SOLIDS {
        assert!(!name.is_empty());
        assert_eq!(kind.backing().a(), 255, "{name}");
    }
    assert_eq!(Solid::Code.backing(), crate::theme::BACKGROUND);
}
