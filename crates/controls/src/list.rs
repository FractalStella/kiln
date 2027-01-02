//! Lists: the row of a list of the user's own things ([`row`]) and a list of things to pick from, as tiles or rows
//! ([`view`]).
pub mod row;
pub mod view;

use crate::{tabs, text};
use egui::style::ScrollAnimation;
use egui::{Color32, Painter, Pos2, Rect, Ui, pos2, vec2};
use kiln_look::Icon;
use kiln_look::colours::{PANEL_HEADER, TEXT, faded};
use kiln_look::sizes::{HEADER, ICON, ROUND, ROW, gap};

/// How much of what is under a dragged thing is hidden, of 255.
const GHOST: u8 = 200;

/// How fast a list goes along with what is dragged at its end, in points a second.
const ALONG: f32 = 600.0;

/// Scrolls the list around while something is dragged at its top or its bottom, to reach what is out of sight.
pub fn scroll_at_ends(ui: &mut Ui, pointer: Pos2) {
    let (seen, step) = (ui.clip_rect(), ALONG * ui.input(|i| i.stable_dt));
    let by = if pointer.y < seen.top() + ROW {
        step
    } else if pointer.y > seen.bottom() - ROW {
        -step
    } else {
        return;
    };
    if seen.x_range().contains(pointer.x) {
        ui.scroll_with_delta_animation(vec2(0.0, by), ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
}

/// What is being dragged, beside the pointer and see-through.
pub fn ghost(p: &Painter, pointer: Pos2, icon: Icon, ink: Color32, name: &str) {
    let words = text::one_line(p, name, tabs::font(true), Color32::PLACEHOLDER, f32::INFINITY);
    let wide = gap::M * 2.0 + ICON + gap::S + words.size().x;
    let rect = Rect::from_min_size(pointer + vec2(gap::M, gap::M), vec2(wide, HEADER));
    p.rect_filled(rect, ROUND, faded(PANEL_HEADER, GHOST));
    icon.draw(p, pos2(rect.left() + gap::M + ICON / 2.0, rect.center().y), ink);
    p.galley(pos2(rect.left() + gap::M + ICON + gap::S, rect.center().y - words.size().y / 2.0), words, TEXT);
}
