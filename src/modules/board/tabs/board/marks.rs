//! The small marks of a card: its type, its priority, its owner and its icon.
use super::*;
use crate::theme::{look, size};
use eframe::egui::{Atom, Sense, Vec2};

/// Across the round mark of an owner.
pub(super) const AVATAR: f32 = 18.0;
/// The square a type or a priority is drawn in.
pub(super) const MARK: f32 = 15.0;
/// A square to click in the list of icons.
const ICON_TILE: f32 = 28.0;
/// Six icons beside each other.
const TILES_W: f32 = 6.0 * ICON_TILE + 5.0 * theme::SPACE_XS;

/// The icons of cards and boards. Files keep the letter at the left; Kiln draws the icon at the right.
pub(super) const ICONS: [(&str, &str); 24] = [
    ("📋", "board"),
    ("🎨", "paint"),
    ("🎮", "play"),
    ("🔥", "bolt"),
    ("⭐", "star"),
    ("💡", "light"),
    ("📌", "pin"),
    ("🎵", "music"),
    ("🎬", "camera"),
    ("📝", "pen"),
    ("🔑", "key"),
    ("🗺", "world"),
    ("🏠", "room"),
    ("📦", "box"),
    ("💬", "dialogue"),
    ("🔒", "lock"),
    ("🎭", "mask"),
    ("🖌", "brush"),
    ("📅", "calendar"),
    ("⚙", "gear"),
    ("🔍", "search"),
    ("📚", "library"),
    ("✨", "sparkle"),
    ("👾", "entity"),
];

/// Kiln's icon for what a file keeps, None for one that is no longer in the list.
pub(super) fn glyph_of(icon: &str) -> Option<&'static str> {
    ICONS.iter().find(|(kept, _)| *kept == icon).map(|(_, glyph)| *glyph)
}

/// The icon in `r`: Kiln's own in `ink`, or the letter an older file has.
pub(super) fn paint_icon(p: &egui::Painter, r: Rect, icon: &str, ink: Color32) {
    match glyph_of(icon) {
        Some(glyph) => theme::glyph_sized(p, glyph, r.center(), ink, r.width()),
        None => {
            p.text(r.center(), egui::Align2::CENTER_CENTER, icon, egui::FontId::proportional(theme::text::BODY), ink);
        }
    }
}

/// The icon in a row; nothing without one.
pub(super) fn icon(ui: &mut egui::Ui, icon: &str, ink: Color32) {
    if !icon.is_empty() {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(size::ICON), Sense::hover());
        paint_icon(ui.painter(), r, icon, ink);
    }
}

/// The icons to pick from, the crossed-out one for none first. True when one was picked.
pub(super) fn icon_tiles(ui: &mut egui::Ui, icon: &mut String) -> bool {
    let mut picked = None;
    ui.allocate_ui_with_layout(vec2(TILES_W, 0.0), egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true), |ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(theme::SPACE_XS);
        for (kept, glyph) in std::iter::once(("", "")).chain(ICONS) {
            let on = *icon == kept;
            let name = if kept.is_empty() { "No icon".to_string() } else { theme::icon_tip(glyph, "") };
            let (r, resp) = theme::kit::hand_drawn_selected(ui, Vec2::splat(ICON_TILE), Sense::click(), &name, on);
            let state = look::State::of(&resp, on);
            look::tile(ui.painter(), r, state, theme::CONTROL);
            if kept.is_empty() {
                colour::swatch(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(size::ICON)), None);
            } else {
                theme::glyph(ui.painter(), glyph, r.center(), state.ink());
            }
            theme::focus_ring(ui, &resp);
            if resp.on_hover_text(name).clicked() {
                picked = Some(kept.to_string());
            }
        }
    });
    let done = picked.is_some();
    if let Some(new) = picked {
        *icon = new;
    }
    done
}

/// A mark in front of a value in a button: `paint` draws it.
pub(super) fn atom<'a>(paint: impl Fn(&egui::Painter, Rect) + 'a) -> Atom<'a> {
    Atom::paint(Vec2::splat(MARK), move |ui, args| paint(ui.painter(), args.rect))
}

/// The card's own icon, or its type.
pub(super) fn kind_badge(ui: &mut egui::Ui, bd: &Bd, c: &Card) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(MARK), Sense::hover());
    if c.icon.is_empty() {
        paint_kind(ui.painter(), r, c.kind);
    } else {
        paint_icon(ui.painter(), r, &c.icon, theme::TEXT_SECONDARY);
    }
    resp.on_hover_text(bd.kind_name(c.kind))
}

pub(super) fn paint_kind(p: &egui::Painter, r: Rect, kind: u8) {
    let k = (kind as usize).min(KINDS.len() - 1);
    let col = KINDS[k].1;
    p.rect_filled(r.shrink(0.5), 3.5, col);
    let c = r.center();
    let w = Stroke::new(1.5, theme::TEXT);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    match k {
        0 => {
            p.add(egui::Shape::line(vec![pt(-3.4, 0.2), pt(-1.0, 2.6), pt(3.5, -2.5)], w));
        }
        1 => {
            p.circle_filled(c, 3.3, theme::TEXT);
            p.circle_filled(c, 1.4, col);
        }
        2 => {
            p.add(egui::Shape::closed_line(
                vec![pt(-2.8, -3.8), pt(2.8, -3.8), pt(2.8, 3.8), pt(0.0, 1.5), pt(-2.8, 3.8)],
                Stroke::new(1.4, theme::TEXT),
            ));
        }
        3 => {
            p.add(egui::Shape::closed_line(
                vec![pt(1.2, -4.4), pt(-2.8, 0.8), pt(0.2, 0.8), pt(-1.0, 4.4), pt(3.0, -0.9), pt(0.0, -0.9)],
                Stroke::new(1.2, theme::TEXT),
            ));
        }
        4 => {
            p.circle_stroke(pt(0.0, -0.9), 2.7, w);
            p.line_segment([pt(-1.4, 3.4), pt(1.4, 3.4)], w);
        }
        _ => {
            for y in [-2.8f32, 0.0, 2.8] {
                p.line_segment([pt(-3.2, y), pt(3.2, y)], Stroke::new(1.3, theme::TEXT));
            }
        }
    }
}
pub(super) fn paint_prio(p: &egui::Painter, r: Rect, prio: u8) {
    let c = r.center();
    match prio {
        0 => {
            for x in [-4.0f32, 0.0, 4.0] {
                p.circle_filled(pos2(c.x + x, c.y + 2.5), 1.0, theme::TEXT_MUTED);
            }
        }
        4 => {
            p.rect_filled(Rect::from_center_size(c, vec2(12.0, 12.0)), 3.0, theme::DANGER);
            p.line_segment([pos2(c.x, c.y - 3.5), pos2(c.x, c.y + 1.0)], Stroke::new(1.8, theme::TEXT));
            p.circle_filled(pos2(c.x, c.y + 3.3), 1.0, theme::TEXT);
        }
        n => {
            let on = match n {
                1 => theme::TEXT_SECONDARY,
                2 => theme::DECORATION,
                _ => theme::GROUP_1,
            };
            for k in 0..3u8 {
                let h = 4.0 + k as f32 * 3.0;
                let x = c.x - 4.5 + k as f32 * 4.0;
                p.rect_filled(
                    Rect::from_min_max(pos2(x, c.y + 5.0 - h), pos2(x + 2.6, c.y + 5.0)),
                    1.0,
                    if k < n { on } else { theme::CONTROL },
                );
            }
        }
    }
}
pub(super) fn prio_icon(ui: &mut egui::Ui, prio: u8) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
    paint_prio(ui.painter(), r, prio);
    resp.on_hover_text(format!("Priority: {}", PRIORITY[(prio as usize).min(4)]))
}
pub(super) fn avatar(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(AVATAR, AVATAR), egui::Sense::hover());
    paint_avatar(ui.painter(), r.center(), name);
    resp.on_hover_text(name)
}
pub(super) fn paint_avatar(p: &egui::Painter, at: egui::Pos2, name: &str) {
    let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let ini: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase();
    let colour = crate::team::load().who(name).map_or(PALETTE[h as usize % PALETTE.len()], |m| m.colour);
    p.circle_filled(at, AVATAR / 2.0, rgb(colour).gamma_multiply(0.85));
    let font = egui::FontId::new(theme::text::SMALL, theme::semibold());
    p.text(at, egui::Align2::CENTER_CENTER, ini, font, theme::TEXT);
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/marks/tests.rs"]
mod tests;
