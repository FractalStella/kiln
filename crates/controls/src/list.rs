//! Lists: the row of a list of the user's own things ([`row`]) and a list of things to pick from, as tiles or rows
//! ([`view`]).
pub mod row;
pub mod view;

use crate::{tabs, text};
use egui::{Color32, Painter, Pos2, Rect, pos2, vec2};
use kiln_look::Icon;
use kiln_look::colours::{PANEL_HEADER, TEXT, faded};
use kiln_look::sizes::{HEADER, ICON, ROUND, gap};

/// How much of what is under a dragged thing is hidden, of 255.
const GHOST: u8 = 200;

/// What is being dragged, beside the pointer and see-through.
pub fn ghost(p: &Painter, pointer: Pos2, icon: Icon, ink: Color32, name: &str) {
    let words = text::one_line(p, name, tabs::font(true), Color32::PLACEHOLDER, f32::INFINITY);
    let wide = gap::M * 2.0 + ICON + gap::S + words.size().x;
    let rect = Rect::from_min_size(pointer + vec2(gap::M, gap::M), vec2(wide, HEADER));
    p.rect_filled(rect, ROUND, faded(PANEL_HEADER, GHOST));
    icon.draw(p, pos2(rect.left() + gap::M + ICON / 2.0, rect.center().y), ink);
    p.galley(pos2(rect.left() + gap::M + ICON + gap::S, rect.center().y - words.size().y / 2.0), words, TEXT);
}
