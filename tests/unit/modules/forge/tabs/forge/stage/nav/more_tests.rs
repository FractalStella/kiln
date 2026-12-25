use super::super::settings::NavStyle;
use super::super::view::Drag;
use super::*;

#[test]
fn affine_round_trips() {
    let m: Affine = Affine::from_slice(&[2.0, 0.0, 0.0, 2.0, 10.0, 20.0]).unwrap();
    let (x, y): (f32, f32) = m.apply(3.0, 4.0);
    assert_eq!((x, y), (16.0, 28.0));
    let (px, py): (f32, f32) = m.inverse(x, y).unwrap();
    assert!((px - 3.0).abs() < 1e-5 && (py - 4.0).abs() < 1e-5);
    assert!(Affine::from_slice(&[1.0, 2.0]).is_none());
}

#[test]
fn navigation_styles_map_the_mouse() {
    assert!(drag_for(NavStyle::Unity, true, false, false, true, false, false, true) == Some(Drag::Orbit));
    assert!(drag_for(NavStyle::Unity, false, false, true, false, false, false, true) == Some(Drag::PanScene));
    assert!(drag_for(NavStyle::Godot, false, false, true, false, false, false, true) == Some(Drag::Orbit));
    assert!(drag_for(NavStyle::Godot, false, false, true, false, true, false, true) == Some(Drag::PanScene));
    assert!(drag_for(NavStyle::Blender, false, false, true, false, false, true, true) == Some(Drag::ZoomDrag));
    assert!(drag_for(NavStyle::Unity, false, true, false, false, false, false, true) == Some(Drag::Look));
    assert!(drag_for(NavStyle::Unity, false, true, false, true, false, false, true) == Some(Drag::ZoomDrag));
    assert!(drag_for(NavStyle::Unity, true, false, false, false, false, false, true).is_none());
    assert!(drag_for(NavStyle::Godot, false, true, false, false, false, false, false) == Some(Drag::Pan));
}

#[test]
fn the_nearest_edge_wins() {
    let square: Vec<(f32, f32)> = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    let (insert_at, distance, foot): (usize, f32, (f32, f32)) = nearest_edge(&square, (5.0, 1.0), true).unwrap();
    assert_eq!(insert_at, 1);
    assert!((distance - 1.0).abs() < 1e-5 && foot == (5.0, 0.0));
    let (last, _, _): (usize, f32, (f32, f32)) = nearest_edge(&square, (-1.0, 5.0), true).unwrap();
    assert_eq!(last, 4);
    assert!(nearest_edge(&square[..1], (0.0, 0.0), true).is_none());
}

#[test]
fn each_kind_of_gizmo_hides_on_its_own() {
    let mut nav: Nav = Nav::default();
    let all: Vec<&str> = GIZMO_KINDS.iter().map(|kind| kind.0).collect();
    assert_eq!(nav.wanted().gizmos, all);
    nav.gizmo_kinds[0] = false;
    assert_eq!(nav.wanted().gizmos, all[1..]);
    nav.gizmos = false;
    assert!(nav.wanted().gizmos.is_empty());
    // Turning gizmos back on keeps what was hidden.
    nav.gizmos = true;
    assert_eq!(nav.wanted().gizmos, all[1..]);
}

#[test]
fn the_host_and_the_engine_know_every_kind_of_gizmo() {
    let lines = include_str!("../../../../../../../../godot/host/lines.gd");
    let engine = include_str!("../../../../../../../../godot/patches/module/kiln_tools.h");
    for (kind, ..) in GIZMO_KINDS {
        assert!(lines.contains(&format!("\t\"{kind}\": Color(")), "GIZMO_COLOURS in lines.gd lacks {kind}");
        // Script gizmos are drawn by the host script, not by the engine.
        assert!(kind == "scripts" || engine.contains(&format!("(d, \"{kind}\")")), "KilnTools.scene_lines lacks {kind}");
    }
}
