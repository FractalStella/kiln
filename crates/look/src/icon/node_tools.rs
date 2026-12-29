//! Tools for one thing of a scene.
use super::{Icon, pen::Pen};
use crate::colours::faded;
use egui::*;
use std::f32::consts::{PI, TAU};

/// Draws `icon`, or answers false when it is in another file.
pub(super) fn draw(icon: Icon, pen: &mut Pen) -> bool {
    let &mut Pen { st, thin, col, .. } = pen;
    let soft = faded(col, 80);
    match icon {
        Icon::ColliderExact => {
            hollow(pen);
            pen.ring(&[(-6.5, -6.5), (-0.6, -6.5), (-0.6, 0.6), (0.6, 0.6), (0.6, -6.5), (6.5, -6.5), (6.5, 6.5), (-6.5, 6.5)], thin);
        }
        Icon::ColliderConvex => {
            hollow(pen);
            pen.ring(&[(-5.0, -7.2), (5.0, -7.2), (7.2, -5.0), (7.2, 5.0), (5.0, 7.2), (-5.0, 7.2), (-7.2, 5.0), (-7.2, -5.0)], thin);
        }
        Icon::ColliderSimple => {
            hollow(pen);
            pen.ring(&[(-8.0, -7.0), (8.0, -7.0), (6.0, 7.0), (-6.0, 7.0)], thin);
        }
        Icon::ColliderSeveral => {
            pen.frame(-7.0, -7.0, 5.0, 8.5, 1.0, thin);
            pen.frame(2.0, -7.0, 5.0, 8.5, 1.0, thin);
            pen.frame(-7.0, 3.0, 14.0, 4.5, 1.0, thin);
        }
        Icon::ColliderBox => {
            pen.ring(&[(0.0, -7.5), (6.5, -4.0), (6.5, 4.0), (0.0, 7.5), (-6.5, 4.0), (-6.5, -4.0)], thin);
            pen.line(&[(-6.5, -4.0), (0.0, -0.5), (6.5, -4.0)], thin);
            pen.line(&[(0.0, -0.5), (0.0, 7.5)], thin);
        }
        Icon::ColliderSphere => {
            pen.circle(0.0, 0.0, 7.0, thin);
            pen.oval(0.0, 0.0, 7.0, 2.4, thin);
        }
        Icon::ColliderCapsule => {
            pen.arc(0.0, -3.5, 4.0, PI, TAU, thin);
            pen.arc(0.0, 3.5, 4.0, 0.0, PI, thin);
            pen.line(&[(-4.0, -3.5), (-4.0, 3.5)], thin);
            pen.line(&[(4.0, -3.5), (4.0, 3.5)], thin);
            pen.oval(0.0, -3.5, 4.0, 1.4, thin);
            pen.oval(0.0, 3.5, 4.0, 1.4, thin);
        }
        Icon::ColliderCylinder => {
            pen.oval(0.0, -5.0, 5.5, 2.2, thin);
            pen.line(&[(-5.5, -5.0), (-5.5, 5.0), (-3.0, 6.8), (0.0, 7.2), (3.0, 6.8), (5.5, 5.0), (5.5, -5.0)], thin);
        }
        Icon::ColliderRect => {
            pen.block(-6.5, -5.0, 13.0, 10.0, 0.5, soft);
            pen.frame(-6.5, -5.0, 13.0, 10.0, 1.0, st);
        }
        Icon::ColliderCircle => {
            pen.circle_filled(Pos2::ZERO, 6.5, soft);
            pen.circle(0.0, 0.0, 6.5, st);
        }
        Icon::ColliderPill => {
            let pill = Rect::from_center_size(Pos2::ZERO, vec2(8.0, 15.0));
            pen.rect_filled(pill, 4.0, soft);
            pen.rect_stroke(pill, 4.0, st, StrokeKind::Inside);
        }
        Icon::ColliderPolygon => {
            let corners = [(-6.5, -2.0), (1.0, -7.0), (6.8, -1.0), (3.5, 6.5), (-4.5, 6.0)];
            pen.add(Shape::convex_polygon(corners.iter().map(|q| pos2(q.0, q.1)).collect(), soft, st));
        }
        Icon::ShapeKind => {
            pen.frame(-7.5, -7.0, 8.0, 8.0, 1.0, st);
            pen.circle(3.2, 3.0, 4.2, st);
        }
        Icon::FitShape => {
            pen.block(-3.2, -3.2, 6.4, 6.4, 0.5, soft);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                pen.line(&[(x * 7.5, y * 7.5), (x * 4.4, y * 4.4)], thin);
                pen.line(&[(x * 7.0, y * 4.4), (x * 4.4, y * 4.4), (x * 4.4, y * 7.0)], thin);
            }
        }
        Icon::HitLayers => {
            for y in [-4.0, 0.0, 4.0] {
                pen.ring(&[(0.0, y - 3.2), (7.0, y), (0.0, y + 3.2), (-7.0, y)], thin);
            }
        }
        Icon::WalkArea => {
            pen.ring(&[(-7.5, 3.0), (-2.0, -5.0), (7.0, -3.0), (5.0, 6.0), (-3.0, 7.0)], st);
            pen.line(&[(-2.0, -5.0), (-3.0, 7.0), (7.0, -3.0)], thin);
        }
        Icon::Unwrap => {
            pen.frame(-2.2, -7.5, 4.6, 4.6, 1.0, thin);
            pen.frame(-2.2, 2.7, 4.6, 4.6, 1.0, thin);
            pen.frame(-7.3, -2.4, 4.6, 4.6, 1.0, thin);
            pen.frame(2.9, -2.4, 4.6, 4.6, 1.0, thin);
            pen.block(-2.2, -2.4, 4.6, 4.6, 0.5, col);
        }
        Icon::Bake => {
            pen.line(&[(-7.0, 6.5), (7.0, 6.5)], st);
            pen.block(-4.5, 1.0, 9.0, 4.0, 0.5, soft);
            for x in [-3.6, 0.0, 3.6] {
                pen.line(&[(x, -7.0), (x + 1.2, -5.2), (x, -3.4), (x + 1.2, -1.4)], thin);
            }
        }
        Icon::SizeIn => {
            holder(pen);
            pen.line(&[(-5.0, 0.0), (5.0, 0.0)], st);
            pen.line(&[(-3.0, -2.2), (-5.2, 0.0), (-3.0, 2.2)], st);
            pen.line(&[(3.0, -2.2), (5.2, 0.0), (3.0, 2.2)], st);
        }
        Icon::WrapIn => {
            pen.dashes(&[(-7.5, -7.0), (7.5, -7.0), (7.5, 7.0), (-7.5, 7.0)]);
            pen.block(-3.6, -3.2, 7.2, 6.4, 0.5, col);
        }
        Icon::WrapMargin => {
            holder(pen);
            pen.frame(-3.8, -3.4, 7.6, 6.8, 1.0, st);
        }
        Icon::WrapCentre => {
            holder(pen);
            pen.line(&[(0.0, -5.5), (0.0, 5.5)], thin);
            pen.line(&[(-6.0, 0.0), (6.0, 0.0)], thin);
            pen.block(-2.2, -2.0, 4.4, 4.0, 0.5, col);
        }
        Icon::WrapRatio => {
            holder(pen);
            pen.block(-7.0, -3.4, 14.0, 6.8, 0.5, soft);
            pen.line(&[(-4.5, 1.8), (4.5, -1.8)], thin);
        }
        Icon::WrapScroll => {
            holder(pen);
            pen.line(&[(4.4, -5.0), (4.4, 5.0)], thin);
            pen.block(3.2, -4.6, 2.4, 4.4, 0.5, col);
            pen.block(-5.4, -4.6, 6.6, 9.2, 0.5, soft);
        }
        Icon::WrapColumn => {
            holder(pen);
            pen.block(-5.0, -4.6, 10.0, 3.8, 0.5, col);
            pen.block(-5.0, 0.8, 10.0, 3.8, 0.5, col);
        }
        Icon::WrapRow => {
            holder(pen);
            pen.block(-5.0, -4.6, 4.2, 9.2, 0.5, col);
            pen.block(0.8, -4.6, 4.2, 9.2, 0.5, col);
        }
        Icon::WrapGrid => {
            holder(pen);
            for (x, y) in [(-5.0, -4.6), (0.8, -4.6), (-5.0, 0.8), (0.8, 0.8)] {
                pen.block(x, y, 4.2, 3.8, 0.5, col);
            }
        }
        Icon::WrapPanel => {
            pen.block(-7.5, -7.0, 15.0, 14.0, 0.5, soft);
            holder(pen);
        }
        Icon::Ratio => {
            pen.frame(-7.5, -4.5, 15.0, 9.0, 1.0, st);
            pen.line(&[(-5.0, 0.5), (-5.0, 2.4), (-3.0, 2.4)], thin);
            pen.line(&[(5.0, -0.5), (5.0, -2.4), (3.0, -2.4)], thin);
        }
        Icon::FitRatio => {
            pen.frame(-7.5, -4.5, 15.0, 9.0, 1.0, thin);
            pen.frame(-3.4, -7.5, 6.8, 15.0, 1.0, thin);
            pen.block(-3.4, -4.5, 6.8, 9.0, 0.5, soft);
        }
        Icon::ShadowShape => {
            pen.circle(-2.5, -2.5, 4.5, st);
            pen.oval(2.0, 5.2, 5.6, 1.9, thin);
            pen.block(-2.0, 4.6, 8.0, 1.4, 0.5, col);
        }
        Icon::TurnInto => {
            pen.frame(-8.0, -7.0, 6.5, 6.5, 1.0, st);
            pen.ring(&[(4.5, 0.5), (8.0, 7.0), (1.0, 7.0)], st);
            pen.arc(-0.5, 0.0, 5.0, -PI * 0.42, 0.0, thin);
            pen.arc(-0.5, 0.0, 5.0, PI * 0.58, PI, thin);
        }
        Icon::Frames => {
            for x in [-8.0, -2.5, 3.0] {
                pen.frame(x, -3.5, 5.0, 7.0, 1.0, thin);
            }
            pen.block(-2.5, -3.5, 5.0, 7.0, 0.5, soft);
            pen.line(&[(-8.0, -6.0), (8.0, -6.0)], thin);
            pen.line(&[(-8.0, 6.0), (8.0, 6.0)], thin);
        }
        Icon::PointMove => {
            track(pen);
            pen.block(-0.9, -0.4, 2.8, 2.8, 0.5, col);
            pen.ring(&[(2.6, 0.6), (8.0, 3.4), (5.4, 4.4), (4.4, 7.2)], thin);
        }
        Icon::PointAdd => {
            track(pen);
            pen.block(-0.9, -0.4, 2.8, 2.8, 0.5, col);
            pen.plus(4.8, -4.4);
        }
        Icon::PointRemove => {
            track(pen);
            pen.block(-0.9, -0.4, 2.8, 2.8, 0.5, col);
            pen.line(&[(2.0, -4.4), (7.6, -4.4)], st);
        }
        Icon::PathClose => {
            pen.ring(&[(-6.0, 5.0), (-5.0, -4.5), (5.5, -5.5), (6.0, 4.0)], st);
            for (x, y) in [(-6.0, 5.0), (6.0, 4.0)] {
                pen.dot(x, y, 2.2);
            }
        }
        Icon::BoneAdd => {
            pen.circle(-5.5, 5.5, 2.0, st);
            pen.circle(2.5, -2.5, 2.0, st);
            pen.line(&[(-4.0, 4.0), (1.0, -1.0)], st);
            pen.plus(5.0, 4.6);
        }
        Icon::FloorLevel => {
            pen.ring(&[(0.0, 0.5), (7.5, 4.0), (0.0, 7.5), (-7.5, 4.0)], st);
            pen.line(&[(0.0, 2.5), (0.0, -7.0)], thin);
            pen.line(&[(-2.6, -4.6), (0.0, -7.2), (2.6, -4.6)], thin);
        }
        Icon::FitArea => {
            pen.dashes(&[(-7.5, -7.0), (7.5, -7.0), (7.5, 7.0), (-7.5, 7.0)]);
            for (x, y, r) in [(-3.0, 3.2, 1.7), (2.6, 1.4, 1.5), (-1.2, -1.6, 1.3), (3.2, -3.8, 1.1)] {
                pen.dot(x, y, r);
            }
        }
        Icon::Emit => {
            pen.ring(&[(-7.0, 7.0), (0.0, 1.0), (7.0, 7.0)], st);
            for (x, y, r) in [(-4.5, -1.5, 1.3), (0.0, -3.5, 1.5), (4.5, -1.5, 1.3), (-2.4, -6.5, 1.0), (2.8, -6.5, 1.0)] {
                pen.dot(x, y, r);
            }
        }
        Icon::CornerView => {
            pen.frame(-7.5, -6.5, 15.0, 13.0, 1.0, thin);
            pen.block(0.6, 0.4, 5.6, 4.8, 0.5, col);
        }
        Icon::MatchView => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                pen.line(&[(x * 7.5, y * 3.6), (x * 7.5, y * 6.5), (x * 4.4, y * 6.5)], st);
            }
            pen.line(&[(-4.0, 0.0), (2.6, 0.0)], st);
            pen.line(&[(0.6, -2.6), (3.4, 0.0), (0.6, 2.6)], st);
        }
        Icon::Limits => {
            pen.frame(-4.2, -3.8, 8.4, 7.6, 1.0, thin);
            for (x, y) in [(-7.5, 0.0), (7.5, 0.0)] {
                pen.line(&[(x, y - 6.5), (x, y + 6.5)], st);
            }
            pen.line(&[(-5.0, -6.8), (5.0, -6.8)], st);
            pen.line(&[(-5.0, 6.8), (5.0, 6.8)], st);
        }
        Icon::Reach => {
            pen.dot(0.0, 0.0, 1.8);
            pen.line(&[(2.8, 0.0), (6.4, 0.0)], st);
            for part in 0..6 {
                let from = part as f32 * TAU / 6.0 + 0.15;
                pen.arc(0.0, 0.0, 7.2, from, from + 0.7, thin);
            }
        }
        Icon::BlockAdd => {
            pen.block(-7.0, -7.0, 9.0, 9.0, 0.5, col);
            pen.block(-2.0, -2.0, 9.0, 9.0, 0.5, col);
        }
        Icon::BlockCut => {
            pen.block(-7.0, -7.0, 9.0, 5.0, 0.5, col);
            pen.block(-7.0, -2.0, 5.0, 4.0, 0.5, col);
            pen.dashes(&[(-1.4, -1.4), (7.0, -1.4), (7.0, 7.0), (-1.4, 7.0)]);
        }
        Icon::BlockOverlap => {
            pen.frame(-7.0, -7.0, 9.0, 9.0, 1.0, thin);
            pen.frame(-2.0, -2.0, 9.0, 9.0, 1.0, thin);
            pen.block(-2.0, -2.0, 4.0, 4.0, 0.5, col);
        }
        Icon::TileTurn => {
            pen.frame(-7.0, -1.0, 8.0, 8.0, 1.0, thin);
            pen.line(&[(-2.0, -5.5), (2.5, -5.5), (5.5, -2.5), (5.5, 2.0)], thin);
            pen.line(&[(3.0, -0.2), (5.5, 2.4), (8.0, -0.2)], thin);
        }
        Icon::Children => {
            pen.block(-7.0, -7.0, 4.6, 4.6, 0.5, col);
            pen.line(&[(-4.7, -2.4), (-4.7, 5.0), (0.5, 5.0)], thin);
            pen.line(&[(-4.7, -0.4), (0.5, -0.4)], thin);
            pen.frame(1.0, -2.6, 6.0, 4.4, 1.0, thin);
            pen.frame(1.0, 2.8, 6.0, 4.4, 1.0, thin);
        }
        _ => return false,
    }
    true
}

/// The U-shaped thing the mesh colliders go around.
fn hollow(pen: &mut Pen) {
    let soft = faded(pen.col, 80);
    pen.block(-5.0, -5.0, 3.2, 10.0, 0.5, soft);
    pen.block(1.8, -5.0, 3.2, 10.0, 0.5, soft);
    pen.block(-1.8, 1.8, 3.6, 3.2, 0.5, soft);
}

/// The box a wrapper puts around what is inside.
fn holder(pen: &mut Pen) {
    pen.frame(-7.5, -7.0, 15.0, 14.0, 1.0, pen.thin);
}

/// A curve with its points, for the point tools.
fn track(pen: &mut Pen) {
    pen.line(&[(-7.0, 5.0), (-3.5, -1.0), (0.5, 1.0)], pen.thin);
    pen.block(-8.3, 3.6, 2.8, 2.8, 0.5, pen.col);
}
