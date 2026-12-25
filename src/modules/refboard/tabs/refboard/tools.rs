//! The tool column, and what the tools make: drawings and text besides pictures and notes. Also the geometry the
//! board and the export share.
use super::{Item, NOTE_SIZE, RefBoard, actions};
use crate::theme;
use crate::ui::keymap;
use eframe::egui::{self, PointerButton, Pos2, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};

/// A drawn line's width, its arrow head's length and half angle, on the board at scale 1.
pub(super) const LINE_W: f32 = 3.0;
const HEAD: f32 = 16.0;
const HEAD_SPREAD: f32 = 0.5;
/// How small and how large a corner can make an item.
const SCALE: std::ops::RangeInclusive<f32> = 0.02..=20.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Tool {
    #[default]
    Select,
    Hand,
    Note,
    Text,
    Arrow,
    Pencil,
    Pick,
}

/// An arrow or a freehand line: its points in a box of `size`, which the item's scale stretches.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(super) struct Drawing {
    pub points: Vec<[f32; 2]>,
    pub arrow: bool,
    pub size: [f32; 2],
}

/// The column's tools: the tool, its action, icon and what it does.
const COLUMN: [(Tool, &crate::ui::actions::Action, &str, &str); 7] = [
    (Tool::Select, &actions::SELECT, "select", "Pick, move and resize. Dragging the empty board moves it"),
    (Tool::Hand, &actions::HAND, "hand", "Drag to move the board, also over pictures"),
    (Tool::Note, &actions::STICKY, "note", "Click the board to put a note there"),
    (Tool::Text, &actions::TEXT, "text", "Click the board to write on it without paper"),
    (Tool::Arrow, &actions::ARROW, "connector", "Drag from the tail to the head"),
    (Tool::Pencil, &actions::PENCIL, "pen", "Draw a line by hand: circle or underline something"),
    (Tool::Pick, &actions::EYEDROPPER, "eyedropper", "Click a picture to copy its colour and keep it in the palette"),
];

/// The tool an action of the column picks.
pub(super) fn tool_of(id: &str) -> Option<Tool> {
    COLUMN.iter().find(|t| t.1.id == id).map(|t| t.0)
}

/// The key that picks a colour while it is held, as the user set it.
pub(super) fn pick_key() -> Option<String> {
    keymap::keys_label(actions::TAB, &actions::PICK)
}

/// `p` turned by `degrees` about `mid`.
pub(super) fn turned(p: Pos2, mid: Pos2, degrees: f32) -> Pos2 {
    let (sn, cs) = degrees.to_radians().sin_cos();
    let d = p - mid;
    mid + vec2(d.x * cs - d.y * sn, d.x * sn + d.y * cs)
}

impl Item {
    pub(super) fn is_drawing(&self) -> bool {
        self.drawing.is_some()
    }
    pub(super) fn is_picture(&self) -> bool {
        self.w > 0
    }
    /// A drawing through `points` on the board, or None when they are all in one spot.
    pub(super) fn drawn(id: u32, points: &[Pos2], arrow: bool) -> Option<Item> {
        let mut area = Rect::NOTHING;
        for p in points {
            area.extend_with(*p);
        }
        if points.len() < 2 || area.width().max(area.height()) < 1.0 {
            return None;
        }
        let size = [area.width().max(1.0), area.height().max(1.0)];
        let points = points.iter().map(|p| [p.x - area.min.x, p.y - area.min.y]).collect();
        let drawing = Some(Drawing { points, arrow, size });
        Some(Item { id, x: area.min.x, y: area.min.y, drawing, ..Item::default() })
    }
    /// The lines of a drawing, from the item's top left corner, at its present size.
    pub(super) fn strokes(&self) -> Vec<[Pos2; 2]> {
        let Some(d) = &self.drawing else { return Vec::new() };
        let now = self.size();
        let k = vec2(now.x / d.size[0].max(1.0), now.y / d.size[1].max(1.0));
        let pts: Vec<Pos2> = d.points.iter().map(|p| pos2(p[0] * k.x, p[1] * k.y)).collect();
        let mut out: Vec<[Pos2; 2]> = pts.windows(2).map(|w| [w[0], w[1]]).collect();
        if d.arrow
            && let Some(&[from, tip]) = out.last()
        {
            let back = (from - tip).normalized() * HEAD * self.scale;
            let side = vec2(-back.y, back.x) * HEAD_SPREAD;
            out.push([tip + back + side, tip]);
            out.push([tip + back - side, tip]);
        }
        out
    }
    /// Whether the board point `q` is on the item: a drawing only near its lines (`slack` board units), so that what
    /// it circles can still be picked.
    pub(super) fn hit(&self, q: Pos2, slack: f32) -> bool {
        let r = self.rect();
        let local = turned(q, r.center(), -self.angle);
        if !self.is_drawing() {
            return r.contains(local);
        }
        let p = local - r.min;
        self.strokes().iter().any(|[a, b]| crate::util::geom::segment_distance([p.x, p.y], [a.x, a.y], [b.x, b.y]) <= slack)
    }
    /// The picture's corners in its own pixels (0 to 1), as the box's top left, top right, bottom right and bottom left
    /// show them: cropped, mirrored, then turned.
    pub(super) fn uvs(&self) -> [Pos2; 4] {
        let c = self.crop;
        let mut uv = [pos2(c[0], c[1]), pos2(c[2], c[1]), pos2(c[2], c[3]), pos2(c[0], c[3])];
        if self.flip {
            uv.swap(0, 1);
            uv.swap(2, 3);
        }
        uv.rotate_left((4 - self.turn as usize % 4) % 4);
        uv
    }
    /// Mirrors the picture as it stands on the board, whatever quarter turns it has.
    pub(super) fn mirror(&mut self, vertical: bool) {
        let back = if vertical { 6 } else { 4 };
        self.turn = (back - self.turn % 4) % 4;
        self.flip = !self.flip;
    }
    /// The bottom right corner as it lies on the board: the one that resizes.
    pub(super) fn corner(&self) -> Pos2 {
        let r = self.rect();
        turned(r.max, r.center(), self.angle)
    }
    /// Resizes so that `corner` comes as near to `to` as the proportions allow; the opposite corner stays where it is.
    pub(super) fn pull_corner(&mut self, to: Pos2) {
        let r = self.rect();
        let hold = turned(r.min, r.center(), self.angle);
        let along = turned(to, hold, -self.angle) - hold;
        let by = along.dot(r.size()) / r.size().length_sq().max(1e-6);
        self.scale = (self.scale * by).max(SCALE.start().min(self.scale)).min(SCALE.end().max(self.scale));
        let half = self.size() / 2.0;
        let mid = turned(hold + half, hold, self.angle);
        (self.x, self.y) = (mid.x - half.x, mid.y - half.y);
    }
    /// Which part of the picture (0 to 1 each way) lies under the board point `at`.
    pub(super) fn part_at(&self, at: Pos2) -> Option<Pos2> {
        let r = self.rect();
        let p = turned(at, r.center(), -self.angle);
        let uv = self.uvs();
        r.contains(p).then(|| uv[0] + (uv[1] - uv[0]) * ((p.x - r.left()) / r.width()) + (uv[3] - uv[0]) * ((p.y - r.top()) / r.height()))
    }
    /// Changes the box's width or height to `to`, keeping its proportions.
    pub(super) fn resize(&mut self, to: f32, height: bool) {
        let now = self.size();
        let from = if height { now.y } else { now.x };
        self.scale = (self.scale * to.max(1.0) / from.max(0.001)).max(0.001);
    }
}

/// A picture's pixels as the board shows them: in greys, and with the contrast (-100 to 100) applied.
pub(super) fn adjusted(rgba: &[u8], grey: bool, contrast: f32) -> std::borrow::Cow<'_, [u8]> {
    if !grey && contrast == 0.0 {
        return rgba.into();
    }
    let k = 1.0 + contrast / 100.0;
    let tone = |v: f32| ((v - 128.0) * k + 128.0).round().max(0.0).min(255.0) as u8;
    let out: Vec<u8> = rgba
        .chunks_exact(4)
        .flat_map(|c| {
            let mut rgb = [c[0] as f32, c[1] as f32, c[2] as f32];
            if grey {
                rgb = [(0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]).floor(); 3];
            }
            [tone(rgb[0]), tone(rgb[1]), tone(rgb[2]), c[3]]
        })
        .collect();
    out.into()
}

impl RefBoard {
    /// The tool column at the left edge.
    pub(super) fn tool_column(&mut self, ui: &mut egui::Ui) {
        let now = self.tool;
        let mut pick = None;
        theme::tool_column(ui, "ref_tools", |ui, _| {
            for (tool, action, icon, help) in COLUMN {
                let keys = keymap::keys_label(actions::TAB, action).unwrap_or_default();
                let held = (tool == Tool::Pick).then(pick_key).flatten().map(|k| format!("{help}. Or hold {k}"));
                if theme::tool_button(ui, icon, now == tool, action.label, &keys, held.as_deref().unwrap_or(help)).clicked() {
                    pick = Some(tool);
                }
            }
        });
        if let Some(t) = pick {
            self.set_tool(t);
        }
    }

    pub(super) fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.stroke.clear();
        self.drag = None;
    }

    /// A click or drag on the board with a tool that makes something. `at` is the pointer on the board.
    pub(super) fn make_with_tool(&mut self, bg: &egui::Response, at: Option<Pos2>) {
        match self.tool {
            Tool::Note | Tool::Text => {
                if bg.clicked()
                    && let Some(at) = at
                {
                    let bare = self.tool == Tool::Text;
                    let id = self.note("", at);
                    if let Some(it) = self.doc.items.iter_mut().find(|i| i.id == id) {
                        it.bare = bare;
                        // Text starts where the click was, a note is centred on it.
                        if bare {
                            it.x = at.x;
                            it.y = at.y - NOTE_SIZE.y * it.stretch / 2.0;
                        }
                    }
                    self.edit(id);
                    self.tool = Tool::Select;
                }
            }
            Tool::Arrow | Tool::Pencil => {
                let arrow = self.tool == Tool::Arrow;
                if bg.drag_started_by(PointerButton::Primary) {
                    // Where the press was, not where the drag was noticed.
                    let press = bg.ctx.input(|i| i.pointer.press_origin()).map(|p| self.to_board(bg.rect.min, p));
                    self.stroke = press.into_iter().collect();
                }
                if bg.dragged_by(PointerButton::Primary)
                    && let (Some(at), Some(&first)) = (at, self.stroke.first())
                {
                    if arrow {
                        self.stroke = vec![first, at];
                    } else if self.stroke.last().is_none_or(|l| l.distance(at) * self.zoom > 1.5) {
                        self.stroke.push(at);
                    }
                }
                if bg.drag_stopped_by(PointerButton::Primary) {
                    let points = std::mem::take(&mut self.stroke);
                    if let Some(it) = Item::drawn(self.doc.next + 1, &points, arrow) {
                        self.doc.next += 1;
                        self.sel = Some(it.id);
                        self.doc.items.push(it);
                    }
                }
            }
            Tool::Select | Tool::Hand | Tool::Pick => {}
        }
    }

    /// Text without paper that was left empty would be there but unseen.
    pub(super) fn drop_blank_texts(&mut self) {
        let writing = self.editing;
        self.doc.items.retain(|i| !(i.bare && i.text.trim().is_empty() && writing != Some(i.id)));
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/refboard/tabs/refboard/tools_tests.rs"]
mod tests;
