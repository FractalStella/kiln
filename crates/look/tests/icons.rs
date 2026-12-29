//! Every icon is drawn, fits its box, and looks like no other.
mod common;

use common::{frame, kiln};
use egui::{Rect, Shape, pos2, vec2};
use kiln_look::colours::{DANGER, SUCCESS, TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{BADGE, ICON, ICON_BUTTON};
use kiln_look::{Icon, colours::DOCK};
use std::collections::HashMap;

/// The shapes of every icon around `centre`.
fn drawings(centre: egui::Pos2, size: f32) -> Vec<(Icon, Vec<Shape>)> {
    let mut out = Vec::new();
    frame(&kiln(), |ui| {
        out = Icon::ALL.iter().map(|icon| (*icon, icon.shapes(ui.painter(), centre, TEXT, size))).collect();
    });
    out
}

/// The room some shapes take.
fn bounds(shapes: &[Shape]) -> Rect {
    shapes.iter().fold(Rect::NOTHING, |all, shape| all.union(shape.visual_bounding_rect()))
}

#[test]
fn every_icon_is_drawn_and_no_two_look_the_same() {
    let mut seen = HashMap::new();
    for (icon, shapes) in drawings(pos2(50.0, 50.0), ICON) {
        assert!(!shapes.is_empty(), "{icon:?} has no drawing");
        if let Some(other) = seen.insert(format!("{shapes:?}"), icon) {
            panic!("{icon:?} looks like {other:?}");
        }
    }
}

#[test]
fn an_icon_stays_inside_an_icon_button() {
    // Some go past their own 16 points, such as the faint tiles around `Wrap`.
    let room = Rect::from_center_size(pos2(50.0, 50.0), vec2(ICON_BUTTON, ICON_BUTTON));
    for (icon, shapes) in drawings(room.center(), ICON) {
        assert!(room.contains_rect(bounds(&shapes)), "{icon:?}: {:?}", bounds(&shapes));
    }
}

#[test]
fn an_icon_is_drawn_at_any_size() {
    let (usual, large) = (drawings(pos2(0.0, 0.0), ICON), drawings(pos2(300.0, 300.0), ICON * 3.0));
    for ((icon, small), (_, big)) in usual.iter().zip(&large) {
        let (small, big) = (bounds(small), bounds(big));
        assert!((big.width() - small.width() * 3.0).abs() < 1.5, "{icon:?}: {} and {}", small.width(), big.width());
    }
}

#[test]
fn a_badge_stands_in_the_corner_on_a_dark_ground() {
    let picture = Rect::from_min_size(pos2(10.0, 10.0), vec2(60.0, 40.0));
    let mut badge = Rect::NOTHING;
    let out = frame(&kiln(), |ui| badge = Icon::Bone.draw_badge(ui.painter(), picture, TEXT));
    assert_eq!((badge.max, badge.size()), (picture.max, vec2(BADGE, BADGE)));
    let ground = out.iter().any(|shape| matches!(shape, Shape::Rect(r) if r.rect == badge && r.fill.a() > 200));
    assert!(ground && DOCK.a() == 255);
}

#[test]
fn only_what_destroys_records_or_plays_has_a_colour() {
    assert_eq!([Icon::Delete, Icon::Stop, Icon::Record].map(|icon| icon.ink(TEXT_SECONDARY)), [DANGER; 3]);
    assert_eq!(Icon::Play.ink(TEXT_SECONDARY), SUCCESS);
    assert_eq!(Icon::Plus.ink(TEXT_SECONDARY), TEXT_SECONDARY);
    assert_eq!(Icon::Delete.ink(TEXT_MUTED), TEXT_MUTED, "a control that is off stays grey");
}
