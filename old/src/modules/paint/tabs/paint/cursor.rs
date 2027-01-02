//! Paint's own pointers (docs/design/paint-ui/redesign/README.md, Tools): the system has no bucket or picker shape,
//! so over the canvas Kiln hides the system pointer and draws one per tool: a small cross on the exact pixel, the
//! tool's icon off the hotspot below right, white with a dark halo; badges for adding to or taking from a selection;
//! resize and turn arrows over the transform box. The ring that sizes a brush, the edge of the tip and the name of the tool
//! are in crates/paint_module/src/cursor.rs.
use super::lasso::SelMode;
use super::tool_icons::{Icon, paint_icon};
use super::{Drag, Paint, Tool, ToolKind};
use crate::gfx::brush::settings::key;
use eframe::egui::{self, Color32, Pos2, Stroke, Vec2, pos2, vec2};

/// A brush tip smaller than this on screen (points) gets the tool icon beside its outline, so it is still seen.
pub const SMALL_TIP: f32 = 4.0;
/// The cross's arms: from this far from the hotspot to that far.
const CROSS_IN: f32 = 2.0;
const CROSS_OUT: f32 = 7.0;
/// Where the tool icon and the badge sit from the hotspot.
const ICON_AT: Vec2 = vec2(13.0, 13.0);
const BADGE_AT: Vec2 = vec2(2.0, 13.0);
/// The resize arrow's half length and the turn arrow's radius.
const ARROW: f32 = 8.0;
const TURN_R: f32 = 6.0;
/// How a selection tool's next drag joins the selection, shown as a badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    None,
    Add,
    Take,
    Meet,
}

/// The pointer to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// A tool: the cross on the pixel (when `cross`), its icon (when `icon`) and a selection badge.
    Tool {
        tool: Tool,
        cross: bool,
        icon: bool,
        badge: Badge,
    },
    Text,
    Move,
    /// Over a transform handle: a double arrow along this screen angle.
    Resize(f32),
    /// Just outside the transform box or on a round handle.
    Rotate,
}

/// The pointer for `tool`. `tip` is the brush outline's width on screen when one is drawn, `shift` and `alt` the
/// held keys, `mode` the selection tools' chosen mode.
pub fn look(tool: Tool, tip: Option<f32>, shift: bool, alt: bool, mode: SelMode) -> Look {
    let selecting = tool.selects();
    if alt && !selecting && !matches!(tool.kind(), ToolKind::Move | ToolKind::Text | ToolKind::View | ToolKind::Crop) {
        return Look::Tool { tool: Tool::Pick, cross: true, icon: true, badge: Badge::None };
    }
    let small = tip.is_none_or(|t| t < SMALL_TIP);
    match tool {
        Tool::Panel => Look::Tool { tool, cross: true, icon: true, badge: Badge::None },
        _ if tool.kind() == ToolKind::Text => Look::Text,
        _ if tool.kind() == ToolKind::Move => Look::Move,
        _ if tool.kind() == ToolKind::Brush => Look::Tool { tool, cross: true, icon: small, badge: Badge::None },
        _ if tool.kind() == ToolKind::Pixel && tip.is_some() => {
            Look::Tool { tool, cross: tool == Tool::Eraser, icon: small, badge: Badge::None }
        }
        _ if selecting => {
            let badge = match (shift, alt, mode) {
                (true, true, _) | (false, false, SelMode::Intersect) => Badge::Meet,
                (true, false, _) | (false, false, SelMode::Add) => Badge::Add,
                (false, true, _) | (false, false, SelMode::Subtract) => Badge::Take,
                _ => Badge::None,
            };
            Look::Tool { tool, cross: true, icon: true, badge }
        }
        _ => Look::Tool { tool, cross: true, icon: true, badge: Badge::None },
    }
}

/// A line drawn twice: dark and wide under, light on top, so it reads on any picture.
fn halo_line(p: &egui::Painter, a: Pos2, b: Pos2) {
    p.line_segment([a, b], Stroke::new(3.0, crate::theme::BACKGROUND));
    p.line_segment([a, b], Stroke::new(1.2, crate::theme::TEXT));
}

/// Draws `icon` four times in the dark colour around `at`, then once in the light one.
fn halo_icon(p: &egui::Painter, at: Pos2, icon: impl Fn(&egui::Painter, Pos2, Color32)) {
    for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
        icon(p, at + d, crate::theme::BACKGROUND);
    }
    icon(p, at, crate::theme::TEXT);
}

/// A curved arrow round `c`, as on the transform box's turn handles.
pub fn turn_arrow(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    let (from, to) = (-200.0_f32.to_radians(), 70.0_f32.to_radians());
    let pts: Vec<Pos2> = (0..=14).map(|i| from + (to - from) * i as f32 / 14.0).map(|a| c + vec2(a.cos(), a.sin()) * r).collect();
    let end = *pts.last().unwrap_or(&c);
    let along = vec2(-to.sin(), to.cos());
    let side = vec2(to.cos(), to.sin());
    let w = (r * 0.6).max(1.5);
    p.add(egui::Shape::line(pts, Stroke::new(1.3, col)));
    p.add(egui::Shape::convex_polygon(vec![end + along * w, end - side * w * 0.8, end + side * w * 0.8], col, Stroke::NONE));
}

fn arrow_head(p: &egui::Painter, tip: Pos2, dir: Vec2, col: Color32, w: f32) {
    let side = vec2(-dir.y, dir.x);
    let back = tip - dir * (w + 1.0);
    p.add(egui::Shape::convex_polygon(vec![tip, back + side * w, back - side * w], col, Stroke::NONE));
}

fn resize_arrow(p: &egui::Painter, c: Pos2, angle: f32, col: Color32) {
    let dir = Vec2::angled(angle);
    let width = if col == crate::theme::TEXT { 1.2 } else { 3.0 };
    p.line_segment([c - dir * (ARROW - 2.0), c + dir * (ARROW - 2.0)], Stroke::new(width, col));
    let w = if col == crate::theme::TEXT { 3.0 } else { 4.0 };
    arrow_head(p, c + dir * ARROW, dir, col, w);
    arrow_head(p, c - dir * ARROW, -dir, col, w);
}

fn badge_mark(p: &egui::Painter, c: Pos2, badge: Badge, col: Color32) {
    let s = Stroke::new(if col == crate::theme::TEXT { 1.3 } else { 3.3 }, col);
    match badge {
        Badge::None => {}
        Badge::Add => {
            p.line_segment([c - vec2(3.0, 0.0), c + vec2(3.0, 0.0)], s);
            p.line_segment([c - vec2(0.0, 3.0), c + vec2(0.0, 3.0)], s);
        }
        Badge::Take => {
            p.line_segment([c - vec2(3.0, 0.0), c + vec2(3.0, 0.0)], s);
        }
        Badge::Meet => {
            p.line_segment([c - vec2(3.0, 3.0), c + vec2(3.0, 3.0)], s);
            p.line_segment([c + vec2(-3.0, 3.0), c + vec2(3.0, -3.0)], s);
        }
    }
}

impl Look {
    /// The same pointer with the tool's picture left off; the cross and the badge stay.
    pub fn without_icon(self) -> Self {
        match self {
            Look::Tool { tool, cross, badge, .. } => Look::Tool { tool, cross, icon: false, badge },
            other => other,
        }
    }
}

/// Draws `look` with its hotspot at `at`. `pic` stands in for the current tool's picture (a pinned brush's own).
pub fn draw(p: &egui::Painter, at: Pos2, look: Look, pic: (Tool, Icon)) {
    match look {
        Look::Tool { tool, cross, icon, badge } => {
            if cross {
                for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                    halo_line(p, at + d * CROSS_IN, at + d * CROSS_OUT);
                }
            }
            if icon {
                let i = if tool == pic.0 { pic.1 } else { Icon::Tool(tool) };
                halo_icon(p, at + ICON_AT, |p, c, col| paint_icon(p, i, c, col));
            }
            if badge != Badge::None {
                halo_icon(p, at + BADGE_AT, |p, c, col| badge_mark(p, c, badge, col));
            }
        }
        Look::Text => {
            let (h, w) = (8.0, 3.0);
            halo_line(p, at - vec2(0.0, h), at + vec2(0.0, h));
            for y in [-h, h] {
                halo_line(p, at + vec2(-w, y), at + vec2(w, y));
            }
        }
        Look::Move => halo_icon(p, at, |p, c, col| crate::theme::glyph(p, "move", c, col)),
        Look::Resize(angle) => {
            resize_arrow(p, at, angle, crate::theme::BACKGROUND);
            resize_arrow(p, at, angle, crate::theme::TEXT);
        }
        Look::Rotate => halo_icon(p, at, |p, c, col| turn_arrow(p, c, TURN_R, col)),
    }
}

impl Paint {
    /// Draws Paint's pointer at `at` over the canvas: the transform box's handle arrows, the size drag's arrow, or
    /// the tool's own; then the tool's name for a moment after a switch.
    pub(super) fn draw_cursor(&mut self, p: &egui::Painter, ctx: &egui::Context, at: Pos2) {
        let (pic, name) = self.shown_tool();
        let look = if let Some(h) = self.hold {
            Look::Resize((at - h.centre).angle())
        } else if matches!(self.drag, Some(Drag::Size { .. })) {
            Look::Resize(0.0)
        } else if let Some(l) = self.xform_cursor(at).or_else(|| self.crop_cursor(at)).or_else(|| self.lettering_cursor(at)) {
            l
        } else {
            let tip = if self.is_soft(self.tool) || self.tool.kind() == ToolKind::Pixel {
                let (size, _) = self.tip_now();
                Some(size * self.view.zoom)
            } else {
                None
            };
            let (shift, alt) = ctx.input(|i| (i.modifiers.shift, i.modifiers.alt));
            look(self.tool, tip, shift, alt, self.pick.sel_mode)
        };
        // The tool's picture would sit on the line being drawn (QA-0284).
        let drawing = matches!(self.drag, Some(Drag::Draw(_) | Drag::Scribble(_)));
        draw(p, at, if drawing { look.without_icon() } else { look }, (self.tool, pic));
        if let Some(t) = self.tool_flash {
            let age = t.elapsed().as_secs_f32();
            if age < FLASH_SECS {
                flash(p, at, &name, age);
                ctx.request_repaint();
            } else {
                self.tool_flash = None;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/cursor/tests.rs"]
mod tests;
