//! The small picture of each app a brush setting belongs to (Clip Studio Paint, Photoshop, Procreate, Kiln Paint).

use super::settings::{APPS, CSP, KILN, PS};
use crate::theme;
use eframe::egui::{self, Color32, Rect, Stroke, pos2, vec2};

/// One app badge's side.
pub const BADGE: f32 = 16.0;
/// The gap between two badges.
pub const BADGE_GAP: f32 = theme::SPACE_XS;
/// Every app's badge side by side: the column a settings row keeps for them.
pub const BADGES_W: f32 = APPS.len() as f32 * (BADGE + BADGE_GAP) - BADGE_GAP;

/// The badges of the apps in `apps`, each naming its app on hover.
pub fn badges(ui: &mut egui::Ui, apps: u8) {
    ui.spacing_mut().item_spacing.x = BADGE_GAP;
    for (app, name) in APPS {
        if apps & app == 0 {
            continue;
        }
        let (r, resp) = ui.allocate_exact_size(vec2(BADGE, BADGE), egui::Sense::hover());
        badge(ui.painter(), app, r, true);
        resp.on_hover_text(name);
    }
}

pub fn badge(p: &egui::Painter, app: u8, r: Rect, on: bool) {
    let a = if on { 255 } else { 70 };
    let rr = r.height() * 0.24;
    if app == CSP {
        p.rect_filled(r, rr, Color32::from_rgba_unmultiplied(246, 246, 246, a)); // not a role: picture (the badge of the app a brush comes from)
        let c = r.center();
        let s = r.height();
        let nib = vec![
            pos2(c.x, c.y + s * 0.34),
            pos2(c.x - s * 0.2, c.y - s * 0.02),
            pos2(c.x - s * 0.12, c.y - s * 0.32),
            pos2(c.x + s * 0.12, c.y - s * 0.32),
            pos2(c.x + s * 0.2, c.y - s * 0.02),
        ];
        p.add(egui::Shape::convex_polygon(nib, Color32::from_rgba_unmultiplied(232, 120, 40, a), Stroke::NONE)); // not a role: picture (the badge of the app a brush comes from)
        p.circle_filled(pos2(c.x, c.y - s * 0.04), s * 0.06, Color32::from_rgba_unmultiplied(246, 246, 246, a)); // not a role: picture (the badge of the app a brush comes from)
        return;
    }
    match app {
        KILN => {
            p.rect_filled(r, rr, Color32::from_rgba_unmultiplied(28, 74, 88, a)); // not a role: picture (the badge of the app a brush comes from)
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "K",
                egui::FontId::new((r.height() * 0.62).max(10.0), theme::semibold()),
                Color32::from_rgba_unmultiplied(170, 236, 246, a), // not a role: picture (the badge of the app a brush comes from)
            );
        }
        PS => {
            p.rect_filled(r, rr, Color32::from_rgba_unmultiplied(0, 30, 54, a)); // not a role: picture (the badge of the app a brush comes from)
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "Ps",
                egui::FontId::new((r.height() * 0.58).max(10.0), theme::semibold()),
                Color32::from_rgba_unmultiplied(49, 168, 255, a), // not a role: picture (the badge of the app a brush comes from)
            );
        }
        _ => {
            p.rect_filled(r, rr, Color32::from_rgba_unmultiplied(18, 18, 20, a)); // not a role: picture (the badge of the app a brush comes from)
            let s = r.height();
            let c = r.center();
            let pts: Vec<egui::Pos2> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    pos2(c.x - s * 0.3 + t * s * 0.6, c.y + s * 0.18 - (t * std::f32::consts::PI).sin() * s * 0.32 + t * s * 0.05)
                })
                .collect();
            let col = [
                Color32::from_rgba_unmultiplied(255, 200, 60, a), // not a role: picture (the badge of the app a brush comes from)
                Color32::from_rgba_unmultiplied(255, 90, 120, a), // not a role: picture (the badge of the app a brush comes from)
                Color32::from_rgba_unmultiplied(80, 170, 255, a), // not a role: picture (the badge of the app a brush comes from)
            ];
            for (k, w) in pts.windows(2).enumerate() {
                p.line_segment(
                    [w[0], w[1]],
                    Stroke::new(s * (0.07 + 0.09 * (k as f32 / 12.0 * std::f32::consts::PI).sin()), col[k * 3 / 12]),
                );
            }
        }
    }
}

/// A clickable app badge for picking an app; the picked one gets the accent edge that marks a selection.
pub fn pick(ui: &mut egui::Ui, app: u8, picked: bool, size: f32) -> egui::Response {
    let (r, resp) = crate::theme::kit::hand_drawn(ui, egui::vec2(size, size), egui::Sense::click(), "App badge");
    badge(ui.painter(), app, r.shrink(2.0), picked || resp.hovered());
    if picked {
        ui.painter().rect_stroke(r, size * 0.28, egui::Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
    }
    resp
}
