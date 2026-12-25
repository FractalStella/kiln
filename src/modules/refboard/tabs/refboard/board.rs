//! The board itself: drawing what lies on it, and the pointer's work there (moving, resizing, picking colours).
use super::pictures::View;
use super::tools::{LINE_W, Tool, adjusted, turned};
use super::{Item, NOTE_PAD, NOTE_TEXT, RefBoard, actions, docks, props};
use crate::modules::{Level, notify};
use crate::theme;
use crate::ui::canvas2d::View2D;
use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Stroke, Vec2, pos2, vec2};

/// The dots of the empty board are this far apart at 100%, and never nearer than `LEAST_DOTS` on the screen.
const DOTS: f32 = 40.0;
const LEAST_DOTS: f32 = 24.0;
/// The handle that resizes, and how near the pointer has to come.
const HANDLE: f32 = 10.0;
const HANDLE_REACH: f32 = 16.0;
/// A pixel with less than this much of its colour lets the eyedropper look at what lies under it.
const SEEN: u8 = 13;
/// The least room, on the screen, in which a box says why it is empty.
const ROOM_TO_SAY: f32 = 150.0;

/// What the left button moves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Drag {
    Item(u32),
    /// The item's corner, held this far from where the pointer took it.
    Corner(u32, Vec2),
}

/// What lies under the pointer.
#[derive(Default)]
struct Under {
    item: Option<u32>,
    corner: bool,
    comment: Option<String>,
}

impl RefBoard {
    /// The middle of what is seen, on the board.
    pub(super) fn middle(&self) -> Pos2 {
        self.view.map_or(Pos2::ZERO, |v| self.to_board(v.min, v.center()))
    }

    pub(super) fn board_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let (rect, bg) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::solid(ui, rect, crate::wallpaper::Solid::Canvas);
        let p = ui.painter_at(rect);
        let org = rect.min;
        self.view = Some(rect);
        self.dots(&p, rect);
        if self.doc.items.is_empty() {
            let (title, note) = ("Nothing on the board yet", "or drop files here, or paste with Ctrl+V");
            if theme::state_card(ui, rect, theme::StateKind::Empty, "paint", title, "", &[actions::IMPORT.label], note, "").is_some() {
                self.todo.push(actions::IMPORT.id);
            }
        }
        let idle: bool = !ctx.text_edit_focused();
        let pick_key = actions::KEYS.key(actions::PICK.id);
        let (pointer, held, down) =
            ctx.input(|i| (i.pointer.hover_pos(), pick_key.is_some_and(|k| i.key_down(k)) && idle, i.pointer.any_down()));
        let picking = held || self.tool == Tool::Pick;
        if idle && self.tool != Tool::Select && theme::esc_pressed(&ctx) {
            self.set_tool(Tool::Select);
        }
        self.pointer = pointer.filter(|q| rect.contains(*q)).map(|q| self.to_board(org, q));
        if bg.hovered() {
            let (scroll, pinch) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let by = (1.0 + scroll * 0.0022) * pinch;
            if let Some(at) = pointer.filter(|_| by != 1.0) {
                self.zoom_to(self.zoom * by, at - org);
            }
        }
        self.pictures.receive(&ctx, &self.doc.items);
        let under = self.draw_items(&p, rect, pointer, !down);
        if let Some(comment) = &under.comment {
            let _ = bg.clone().on_hover_text(comment);
        }
        // The middle button and Space move the board with every tool, as on Kiln's other canvases.
        let moving = View2D::panning(ui) || (self.tool == Tool::Hand && !picking);
        let selecting = !moving && !picking && self.tool == Tool::Select;
        if moving {
            self.drag = None;
            if bg.dragged() && !bg.dragged_by(PointerButton::Secondary) {
                self.pan += bg.drag_delta();
            }
            if bg.hovered() {
                ctx.set_cursor_icon(if bg.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
            }
        } else if picking {
            if bg.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                self.pick_colour(&ctx, &p, pointer);
            }
        } else if self.tool != Tool::Select {
            if bg.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            self.make_with_tool(&bg, self.pointer);
        }
        let line: Vec<Pos2> = self.stroke.iter().map(|q| self.to_screen(org, *q)).collect();
        p.add(egui::Shape::line(line, Stroke::new(LINE_W * self.zoom, theme::TEXT)));
        if selecting {
            self.select(&bg, &under);
        }
        self.grow_notes(ui);
        self.note_editor(ui, org);
        self.drop_blank_texts();
        if bg.secondary_clicked() {
            self.sel = under.item;
        }
        let k = self.sel.and_then(|id| self.doc.items.iter().position(|i| i.id == id));
        crate::ui::menu::right_click(&bg, |ui| match k {
            Some(k) => self.item_menu(ui, k),
            None => self.board_menu(ui),
        });
        // Every other key comes through `actions`; a paste reaches the board as an event.
        // Without text on the clipboard it comes as a picture, or as the bare key.
        let is_paste = |e: &egui::Event| match e {
            egui::Event::Paste(_) | egui::Event::PasteImage(_) => true,
            egui::Event::Key { key: egui::Key::V, pressed: true, modifiers, .. } => modifiers.command,
            _ => false,
        };
        if idle && self.editing.is_none() && ctx.input(|i| i.events.iter().any(is_paste)) {
            self.todo.push(actions::PASTE.id);
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t, &ctx, rect);
        }
    }

    fn dots(&self, p: &egui::Painter, rect: Rect) {
        let mut step = DOTS * self.zoom;
        while step < LEAST_DOTS {
            step *= 2.0;
        }
        let off = vec2(self.pan.x.rem_euclid(step), self.pan.y.rem_euclid(step));
        let mut y = rect.top() + off.y;
        while y < rect.bottom() {
            let mut x = rect.left() + off.x;
            while x < rect.right() {
                p.circle_filled(pos2(x, y), 1.0, theme::CONTROL);
                x += step;
            }
            y += step;
        }
    }

    /// Draws every item in its order and finds what the pointer is on. `settled`: no slider is being pulled.
    fn draw_items(&mut self, p: &egui::Painter, rect: Rect, pointer: Option<Pos2>, settled: bool) -> Under {
        let org = rect.min;
        let slack = 6.0 / self.zoom;
        let mut under = Under::default();
        for it in &self.doc.items {
            let r = Rect::from_min_max(self.to_screen(org, it.rect().min), self.to_screen(org, it.rect().max));
            if !r.expand(r.size().max_elem()).intersects(rect) {
                continue;
            }
            // A note is written upright.
            let angle = if self.editing == Some(it.id) { 0.0 } else { it.angle };
            let on_screen = |q: Pos2| turned(q, r.center(), angle);
            let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(on_screen);
            if it.is_drawing() {
                let line = Stroke::new(LINE_W * it.scale * self.zoom, theme::TEXT.gamma_multiply(it.opacity));
                for [a, b] in it.strokes() {
                    p.line_segment([on_screen(r.min + a.to_vec2() * self.zoom), on_screen(r.min + b.to_vec2() * self.zoom)], line);
                }
            } else if it.is_note() {
                draw_note(p, it, r, corners, angle, self.zoom, self.editing == Some(it.id));
            } else {
                match self.pictures.view(p.ctx(), it, settled) {
                    View::Ready(texture) => {
                        let mut mesh = egui::Mesh::with_texture(texture);
                        let color = theme::NO_TINT.gamma_multiply(it.opacity);
                        for (pos, uv) in corners.iter().zip(it.uvs()) {
                            mesh.vertices.push(egui::epaint::Vertex { pos: *pos, uv, color });
                        }
                        mesh.add_triangle(0, 1, 2);
                        mesh.add_triangle(0, 2, 3);
                        p.add(mesh);
                    }
                    not_there => draw_empty(p, r, corners, not_there == View::Broken),
                }
            }
            let picked = self.sel == Some(it.id);
            if picked {
                if angle == 0.0 {
                    p.rect_stroke(r.expand(2.0), 2.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Outside);
                } else {
                    p.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.5, theme::ACCENT)));
                }
                if !it.locked {
                    p.rect_filled(Rect::from_center_size(corners[2], Vec2::splat(HANDLE)), 2.0, theme::ACCENT);
                }
            }
            let Some(q) = pointer else { continue };
            if it.hit(self.to_board(org, q), slack) {
                under = Under { item: Some(it.id), corner: false, comment: Some(it.comment.clone()).filter(|c| !c.is_empty()) };
            }
            if picked && !it.locked && Rect::from_center_size(corners[2], Vec2::splat(HANDLE_REACH)).contains(q) {
                (under.item, under.corner) = (Some(it.id), true);
            }
        }
        under
    }

    /// The Select tool: a press picks, a drag moves or resizes, a drag on the empty board moves the board.
    fn select(&mut self, bg: &egui::Response, under: &Under) {
        if bg.drag_started_by(PointerButton::Primary) {
            let item = under.item.and_then(|id| self.doc.items.iter().find(|i| i.id == id));
            self.sel = item.map(|i| i.id).or(self.sel);
            self.drag = item.filter(|i| !i.locked).map(|i| match self.pointer.filter(|_| under.corner) {
                Some(at) => Drag::Corner(i.id, i.corner() - at),
                None => Drag::Item(i.id),
            });
        }
        if bg.dragged_by(PointerButton::Primary) {
            let by = bg.drag_delta() / self.zoom;
            let at = bg.interact_pointer_pos().map(|q| self.to_board(bg.rect.min, q));
            let held = match self.drag {
                Some(Drag::Item(id) | Drag::Corner(id, _)) => self.doc.items.iter_mut().find(|i| i.id == id),
                None => None,
            };
            match self.drag {
                Some(Drag::Item(_)) => {
                    if let Some(it) = held {
                        it.x += by.x;
                        it.y += by.y;
                    }
                }
                Some(Drag::Corner(_, from)) => {
                    if let (Some(it), Some(at)) = (held, at) {
                        it.pull_corner(at + from);
                    }
                }
                None => self.pan += bg.drag_delta(),
            }
        }
        if bg.drag_stopped() {
            self.drag = None;
        }
        if bg.clicked() {
            self.sel = under.item;
            if self.editing.is_some() && self.editing != self.sel {
                self.editing = None;
            }
        }
        if bg.double_clicked()
            && let Some(id) = under.item
            && self.doc.items.iter().any(|i| i.id == id && i.is_note())
        {
            self.edit(id);
        }
    }

    /// The colour on the screen at the board point `at`: of the uppermost picture that is not see-through there. None
    /// also while that picture is still being unpacked.
    fn colour_at(&mut self, ctx: &egui::Context, at: Pos2) -> Option<[u8; 3]> {
        for it in self.doc.items.iter().rev() {
            let (Some(part), Some(file)) = (it.part_at(at).filter(|_| it.is_picture()), &it.file) else { continue };
            let Some(c) = self.pictures.pixels(ctx, file)?.at(part.x, part.y).filter(|c| c[3] >= SEEN) else { continue };
            let c = adjusted(&c, it.grey, it.contrast);
            return Some([c[0], c[1], c[2]]);
        }
        None
    }

    /// The eyedropper: the colour beside the pointer; a click copies it and keeps it in the palette.
    fn pick_colour(&mut self, ctx: &egui::Context, p: &egui::Painter, pointer: Option<Pos2>) {
        let Some((q, c)) = pointer.zip(self.pointer).and_then(|(q, at)| Some((q, self.colour_at(ctx, at)?))) else { return };
        let (hex, middle) = (docks::hex(c), q + vec2(26.0, -26.0));
        p.circle_filled(middle, 16.0, Color32::from_rgb(c[0], c[1], c[2]));
        p.circle_stroke(middle, 16.0, Stroke::new(2.0, theme::TEXT));
        let font = egui::FontId::proportional(theme::text::BODY);
        p.text(q + vec2(46.0, -26.0), egui::Align2::LEFT_CENTER, &hex, font, theme::TEXT);
        if ctx.input(|i| i.pointer.primary_clicked()) {
            ctx.copy_text(hex.clone());
            props::keep_colours(&mut self.doc.picks, &[c]);
            notify(Level::Success, format!("Copied {hex}"));
        }
    }
}

fn draw_note(p: &egui::Painter, it: &Item, r: Rect, corners: [Pos2; 4], angle: f32, zoom: f32, writing: bool) {
    if it.bare {
        // Only its words show.
    } else if angle == 0.0 {
        p.rect_filled(r, 6.0, theme::NOTE);
    } else {
        p.add(egui::Shape::convex_polygon(corners.to_vec(), theme::NOTE, Stroke::NONE));
    }
    if !writing {
        let z = it.scale * zoom;
        let ink = if it.bare { theme::TEXT } else { theme::PAPER_TEXT };
        let text = p.layout(it.text.clone(), egui::FontId::proportional(NOTE_TEXT * z), ink, r.width() - 2.0 * NOTE_PAD * z);
        let at = turned(r.min + Vec2::splat(NOTE_PAD * z), r.center(), angle);
        p.add(egui::epaint::TextShape::new(at, text, ink).with_angle(angle.to_radians()));
    }
}

/// The place of a picture that is still being read, or cannot be.
fn draw_empty(p: &egui::Painter, r: Rect, corners: [Pos2; 4], broken: bool) {
    p.add(egui::Shape::convex_polygon(corners.to_vec(), theme::CONTROL, Stroke::new(1.0, theme::SEPARATOR)));
    if broken {
        theme::glyph(p, "warning", r.center() - vec2(0.0, theme::size::ICON), theme::WARNING);
    }
    if r.width() > ROOM_TO_SAY {
        let said = if broken { "This picture cannot be read" } else { "Reading\u{2026}" };
        let font = egui::FontId::proportional(theme::text::SMALL);
        p.text(r.center() + vec2(0.0, theme::text::SMALL), egui::Align2::CENTER_CENTER, said, font, theme::TEXT_SECONDARY);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/refboard/tabs/refboard/board/tests.rs"]
mod tests;
