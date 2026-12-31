//! The board (QA-0121): every canvas laid out side by side on one surface, like artboards in other paint
//! programs. One view (zoom and pan) covers them all. A click on a canvas makes it the one you draw on (strokes paint
//! the canvas they start in and stop at its edge); a canvas moves on the board by dragging its header. Layers, undo and
//! export stay per canvas. Only the open canvas is ever "current": the pointer maths everywhere else in Paint reads the
//! board position of the current canvas through `board_offset`.
use super::canvas::{self, DrawCb, U};
use super::links;
use super::*;

/// The least room between canvases, in board pixels.
const GAP: f32 = 48.0;
/// The room beside a canvas as a part of its width, so the dots and a wire fit between large pages.
const GAP_PART: f32 = 0.25;
pub(super) const HEAD: f32 = 22.0;
const HEAD_MIN_W: f32 = 70.0;
/// The least room worth giving a name beside the kind of page.
const LEAST_NAME: f32 = 40.0;
const HEAD_ROUND: f32 = 4.0;
const HEAD_PAD: f32 = 6.0;
/// A tab turned by less than this, in radians, is upright: quarter turns leave a rounding remainder.
const UPRIGHT_WITHIN: f32 = 1e-4;
const FIRST_SLOT: usize = 2;

/// The red dot on the name tab of a canvas being recorded.
const REC_DOT: f32 = 8.0;
/// The tag beside a name.
pub(super) const TAG_H: f32 = 16.0;

/// The room beside something `width` wide on the board.
pub(super) fn gap(width: f32) -> f32 {
    (width * GAP_PART).round().max(GAP)
}

/// The least a view must move so that `shown` is in it, with a little room around; its upper left corner when it is
/// larger than the view.
pub(super) fn into_view(shown: ERect, view: ERect) -> egui::Vec2 {
    let shown = shown.expand(HEAD);
    let along = |from: f32, to: f32, lo: f32, hi: f32| (hi - to).min(0.0).max(lo - from);
    vec2(along(shown.left(), shown.right(), view.left(), view.right()), along(shown.top(), shown.bottom(), view.top(), view.bottom()))
}

/// A canvas's name tab: a strip `HEAD` tall standing on an edge of the canvas, turned with it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Header {
    /// Its lower left corner, a corner of the canvas.
    at: Pos2,
    /// At most an eighth of a turn either way, so the name is never on its side or upside down.
    pub(super) angle: f32,
    pub(super) width: f32,
    /// How long the canvas's edge under it is, and the edges beside that one.
    pub(super) edge: egui::Vec2,
}

/// Where a canvas is drawn: its middle, how many points a pixel of it is, and the view's turn and flip.
pub(super) struct OnScreen {
    pub(super) centre: Pos2,
    pub(super) zoom: f32,
    pub(super) rot: f32,
    pub(super) flip: bool,
    /// Whether the edge of a canvas on the board goes round it.
    pub(super) edge: bool,
}

/// What a name tab says and how it looks.
struct Said<'a> {
    page: &'a str,
    name: &'a str,
    fill: Color32,
    ink: Color32,
    recording: bool,
    /// The wires of the board start here.
    start: bool,
}

impl Header {
    /// A point of the strip on screen: `x` along the canvas's edge, `y` up from it.
    pub(super) fn point(&self, x: f32, y: f32) -> Pos2 {
        self.at + egui::emath::Rot2::from_angle(self.angle) * vec2(x, -y)
    }
    fn contains(&self, p: Pos2) -> bool {
        let v = egui::emath::Rot2::from_angle(-self.angle) * (p - self.at);
        (0.0..=self.width).contains(&v.x) && (-HEAD..=0.0).contains(&v.y)
    }
    /// The upright rectangle around it.
    pub(super) fn bounds(&self) -> ERect {
        let corners = [self.point(0.0, 0.0), self.point(self.width, 0.0), self.point(self.width, HEAD), self.point(0.0, HEAD)];
        ERect::from_points(&corners)
    }
    /// A box from `x` along the strip, turned with it.
    fn fill(&self, painter: &egui::Painter, x: f32, size: egui::Vec2, round: f32, fill: Color32) {
        let strip = ERect::from_center_size(self.point(x + size.x * 0.5, HEAD * 0.5), size);
        painter.add(egui::epaint::RectShape::filled(strip, round, fill).with_angle(self.angle));
    }
    fn draw(&self, painter: &egui::Painter, said: &Said) {
        let Said { page, name, fill, ink, recording, start } = *said;
        // Shortened as on the document tabs, not clipped: a clip is always upright.
        let font = egui::FontId::proportional(crate::theme::text::BODY);
        let mark = if recording { REC_DOT + HEAD_PAD } else { 0.0 };
        let room = self.width - HEAD_PAD * 2.0 - mark;
        let mut name = crate::theme::elide(painter, name, &font, room, true);
        // The kind of page stays whole; the name has the room beside it, or none.
        if !page.is_empty() {
            let page = format!("{page}  ·  ");
            let left = room - painter.layout_no_wrap(page.clone(), font.clone(), ink).size().x;
            name = if left >= LEAST_NAME {
                page + &crate::theme::elide(painter, &name, &font, left, true)
            } else {
                crate::theme::elide(painter, page.trim_end_matches("  ·  "), &font, room, true)
            };
        }
        let text = painter.layout_no_wrap(name, font, ink);
        let used = text.size().x + HEAD_PAD * 2.0 + mark;
        self.fill(painter, 0.0, vec2(used, HEAD), HEAD_ROUND, fill);
        if start {
            let small = egui::FontId::proportional(crate::theme::text::SMALL);
            let tag = painter.layout_no_wrap("Start".into(), small, crate::theme::DOCK);
            let size = vec2(tag.size().x + HEAD_PAD * 2.0, TAG_H);
            // The name matters more than the tag.
            if used + HEAD_PAD + size.x <= self.width {
                self.fill(painter, used + HEAD_PAD, size, TAG_H * 0.5, crate::theme::Thing::Picture.colour());
                let at = self.point(used + HEAD_PAD * 2.0, (HEAD + tag.size().y) * 0.5);
                painter.add(egui::epaint::TextShape::new(at, tag, crate::theme::DOCK).with_angle(self.angle));
            }
        }
        if recording {
            let dot = self.point(HEAD_PAD + text.size().x + HEAD_PAD, HEAD * 0.5);
            painter.circle_filled(dot, REC_DOT / 2.0, crate::theme::DANGER);
        }
        let at = self.point(HEAD_PAD, (HEAD + text.size().y) * 0.5);
        painter.add(egui::epaint::TextShape::new(at, text, ink).with_angle(self.angle));
    }
}

impl Paint {
    /// Where the current canvas's corner lies from the board's origin, on screen. Zero when the board is off.
    pub(super) fn board_offset(&self) -> egui::Vec2 {
        if !self.board.board_on {
            return vec2(0.0, 0.0);
        }
        let p = self.canvases.cur.and_then(|c| self.board.board_pos.get(&c)).copied().unwrap_or([0, 0]);
        vec2(p[0] as f32, p[1] as f32) * self.view.zoom
    }

    /// The screen point the whole board turns about: the middle of the current canvas, which turns in place. Every
    /// other canvas keeps its distance and direction from it, so the board rotates as one sheet.
    /// `turn_view_to` pans along, so what you see turns about the middle of the view (QA-0276).
    fn board_pivot(&self) -> Pos2 {
        self.board_screen(self.cur_board_rect()).center()
    }

    pub(super) fn cur_board_rect(&self) -> ERect {
        let page = self.view.page_px;
        let at = self.canvases.cur.and_then(|c| self.board.board_pos.get(&c)).map_or(Pos2::ZERO, |p| pos2(p[0] as f32, p[1] as f32));
        self.canvases.cur.and_then(|c| self.board_rect(c)).unwrap_or_else(|| ERect::from_min_size(at, page))
    }

    /// Where the middle of a board canvas is on screen with the view turned or flipped.
    pub(super) fn board_centre(&self, r: ERect) -> Pos2 {
        let pivot = self.board_pivot();
        pivot + self.to_view(self.board_screen(r).center() - pivot)
    }

    /// Where a canvas's middle is now, to hold it there when the pivot moves to it; None when the board is off, or neither turned
    /// nor flipped.
    pub(super) fn board_turned_centre(&self, id: u32) -> Option<Pos2> {
        let (_, r) = self.board.board_rects.iter().find(|(i, _)| *i == id)?;
        (self.board.board_on && (self.view.rot != 0.0 || self.view.flip_view)).then(|| self.board_centre(*r))
    }

    /// Pans so the canvas `id` has its middle at `at`: other canvases keep their place because the board moves as one.
    pub(super) fn board_keep_centre(&mut self, id: u32, at: Pos2) {
        if let Some((_, r)) = self.board.board_rects.iter().find(|(i, _)| *i == id) {
            self.view.pan += at - self.board_screen(*r).center();
        }
    }

    /// The four corners of a board canvas on screen with the view turned.
    pub(super) fn board_corners(&self, r: ERect) -> [Pos2; 4] {
        let (c, h) = (self.board_centre(r), r.size() * self.view.zoom * 0.5);
        [vec2(-h.x, -h.y), vec2(h.x, -h.y), vec2(h.x, h.y), vec2(-h.x, h.y)].map(|v| c + self.turn(v, self.view.rot))
    }

    /// The smallest upright rectangle holding a board canvas on screen.
    pub(super) fn board_bounds(&self, r: ERect) -> ERect {
        self.board_corners(r).iter().fold(ERect::NOTHING, |b, p| b.union(ERect::from_min_max(*p, *p)))
    }

    /// Whether a screen point lies on a board canvas, however the view is turned.
    pub(super) fn board_hit(&self, r: ERect, p: Pos2) -> bool {
        let v = self.turn(p - self.board_centre(r), -self.view.rot);
        let h = r.size() * self.view.zoom * 0.5;
        v.x.abs() <= h.x && v.y.abs() <= h.y
    }

    /// Gives every canvas a place (new ones go right of the others) and remembers their sizes for this frame.
    pub(super) fn place_on_board(&mut self, cx: &TabCtx) {
        if !self.board.board_on {
            self.board.all_rects.clear();
            self.see_canvases();
            self.board.sel.clear();
            return;
        }
        let size = |id: u32| cx.shared.texture(id).map(|t| (t.w as i32, t.h as i32));
        let mut right: Option<i32> = None;
        for id in &self.canvases.open {
            if let (Some(p), Some((w, _))) = (self.board.board_pos.get(id), size(*id)) {
                right = Some(right.map_or(p[0] + w, |r| r.max(p[0] + w)));
            }
        }
        // In a group a new canvas is put beside what is there, and belongs to it.
        let round = self.inside_group();
        let mut there = round.and_then(|_| self.seen_board_rect());
        let mut all = vec![];
        for id in self.canvases.open.clone() {
            let Some((w, h)) = size(id) else { continue };
            let placed = self.board.board_pos.get(&id).copied();
            if let (None, Some(k)) = (placed, round) {
                self.put_canvas_in(id, k);
            }
            let placed = placed.or_else(|| {
                let home = self.joined.links.groups[round?].home;
                let at = there.map_or(home.map(|[x, y, ..]| [x, y]), |t| Some([(t.right() + gap(w as f32)) as i32, t.top() as i32]))?;
                let new = ERect::from_min_size(pos2(at[0] as f32, at[1] as f32), vec2(w as f32, h as f32));
                there = Some(there.map_or(new, |t| t.union(new)));
                Some(at)
            });
            let p = placed.unwrap_or_else(|| {
                let old = self.canvases.was_at.remove(&id).filter(|p| {
                    let here = ERect::from_min_size(pos2(p[0] as f32, p[1] as f32), vec2(w as f32, h as f32));
                    self.canvases.open.iter().all(|o| match (self.board.board_pos.get(o), size(*o)) {
                        (Some(q), Some((ow, oh))) => {
                            !here.intersects(ERect::from_min_size(pos2(q[0] as f32, q[1] as f32), vec2(ow as f32, oh as f32)))
                        }
                        _ => true,
                    })
                });
                let p = old.unwrap_or_else(|| [right.map_or(0, |r| r + gap(w as f32) as i32), 0]);
                right = Some(right.map_or(p[0] + w, |r| r.max(p[0] + w)));
                p
            });
            self.board.board_pos.insert(id, p);
            all.push((id, ERect::from_min_size(pos2(p[0] as f32, p[1] as f32), vec2(w as f32, h as f32))));
        }
        self.board.all_rects = all;
        self.measure_boxes();
        self.see_canvases();
    }

    /// Loads the open canvases that are not current, so the board can draw them.
    pub(super) fn load_open(&mut self, cx: &TabCtx) {
        if !self.board.board_on {
            return;
        }
        for id in self.canvases.open.clone() {
            if Some(id) != self.canvases.cur && !self.canvases.docs.contains_key(&id) {
                if let Some(d) = self.load_doc(cx, id) {
                    self.canvases.kept.remove(&id);
                    self.canvases.docs.insert(id, d);
                }
            }
        }
    }

    fn board_screen(&self, r: ERect) -> ERect {
        let o = self.view.canvas_rect.min + self.view.pan;
        ERect::from_min_max(o + r.min.to_vec2() * self.view.zoom, o + r.max.to_vec2() * self.view.zoom)
    }

    /// The name tab of a board canvas, along the edge that faces up on screen, so it stays on its canvas and its name
    /// reads at any turn (owner, 2026-12-28). With the view upright that is the canvas's top edge.
    pub(super) fn header_of(&self, r: ERect) -> Header {
        let corners = self.board_corners(r);
        let quarter = std::f32::consts::FRAC_PI_2;
        // Edge `n` runs from corner `n` clockwise, turned by `n` quarters more than the view.
        let turns = (-self.view.rot / quarter).round();
        let n = turns.rem_euclid(4.0) as usize % 4;
        let from = corners[n];
        let edge = vec2((corners[(n + 1) % 4] - from).length(), (corners[(n + 3) % 4] - from).length());
        Header { at: from, angle: self.view.rot + turns * quarter, width: edge.x.max(HEAD_MIN_W), edge }
    }

    /// Whether a name tab takes the pointer this frame. egui's areas are upright, so a turned tab has its bounds as its
    /// area only while the pointer is on the tab itself, or the empty corners would cover the canvas: from the press
    /// to the release it is the tab the press began on, and with no pointer (touch) every tab waits for one.
    fn head_takes(&self, id: u32, head: &Header, press: Option<Pos2>, down: bool, pointer: Option<Pos2>) -> bool {
        head.angle.abs() < UPRIGHT_WITHIN
            || self.board.head_held == Some(id)
            || (press.is_none() && !down && self.board.head_held.is_none() && pointer.is_none_or(|p| head.contains(p)))
    }

    /// Fits what is in sight on the board in the view.
    pub(super) fn fit_board(&mut self) {
        // Measured as it is on screen, turned and flipped; sizes there grow with the zoom.
        self.view.zoom = 1.0;
        let Some(all) = self.seen_bounds() else { return };
        let area = self.view.canvas_rect.size() - vec2(80.0, 80.0 + HEAD);
        let z = (area.x / all.width()).min(area.y / all.height()).max(0.02);
        self.view.zoom = if z >= 1.0 { ((z * 2.0).floor() / 2.0).max(1.0) } else { z };
        if let Some(all) = self.seen_bounds() {
            self.view.pan += self.view.canvas_rect.center() + vec2(0.0, HEAD / 2.0) - all.center();
        }
    }

    /// A press on another canvas makes it the current one before the frame's input is read, so the stroke starts on it.
    pub(super) fn board_pick(&mut self, ui: &egui::Ui) {
        self.links_esc(ui.ctx());
        if !self.board.board_on || self.drag.is_some() || self.dialog.is_some() {
            return;
        }
        let ctx = ui.ctx();
        let press = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary | egui::PointerButton::Secondary,
                    pressed: true,
                    ..
                } => Some(*pos),
                _ => None,
            })
        });
        // Space+drag pans the board; it must not change the canvas you draw on.
        let space = ctx.input(|i| i.key_down(egui::Key::Space)) && !ctx.text_edit_focused();
        // The colour picker (or Alt) never changes the canvas you draw on.
        let picking = self.tool == Tool::Pick || ctx.input(|i| i.modifiers.alt);
        let Some(p) = press.filter(|_| !space && !picking) else { return };
        if !self.view.canvas_rect.contains(p) || ctx.layer_id_at(p).is_some_and(|l| l != ui.layer_id()) || self.board_takes(p) {
            return;
        }
        let hit = |s: &Self, id: u32| s.board.board_rects.iter().find(|(i, _)| *i == id).is_some_and(|(_, r)| s.board_hit(*r, p));
        if self.canvases.cur.is_some_and(|c| hit(self, c)) {
            return;
        }
        if let Some(id) = self.board.board_rects.iter().rev().map(|(i, _)| *i).find(|i| hit(self, *i)) {
            self.select_tex(id);
        }
    }

    /// Centres the view on a canvas picked from the list or by Next/Previous canvas when none of it is on screen.
    pub(super) fn board_reveal(&mut self, id: u32) {
        let Some(r) = self.board.board_rects.iter().find(|(i, _)| *i == id).map(|(_, r)| *r) else { return };
        let s = self.board_bounds(r);
        if !s.intersects(self.view.canvas_rect) {
            self.view.pan += self.view.canvas_rect.center() - s.center();
        }
    }

    pub(super) fn over_header(&self, p: Pos2) -> bool {
        self.board.board_on && self.board.board_rects.iter().any(|(_, r)| self.header_of(*r).contains(p))
    }

    /// Whether a name tab, a group's title, an arrow or a node takes the pointer at `p`, so it does not draw.
    pub(super) fn board_takes(&self, p: Pos2) -> bool {
        self.over_header(p) || self.over_group(p) || (self.board.board_on && self.over_links(p))
    }

    /// Draws the open canvases other than the current one, under it and its overlays (canvas_ui calls this before it
    /// draws the current canvas), so a canvas moved over another never hides the brush outline or the selection.
    pub(super) fn board_draw(&mut self, painter: &egui::Painter) {
        let now = Instant::now();
        // Not the current canvas: it is drawn right after this, and coming back to Paint should not copy it all again.
        for (id, d) in self.canvases.docs.iter_mut() {
            if Some(*id) != self.canvases.cur {
                d.drop_idle_gpu(now);
            }
        }
        if !self.board.board_on {
            return;
        }
        self.board_draw_under(painter);
        // One slice for all of them.
        let until = now + PUBLISH_SLICE;
        for (id, r) in self.board.board_rects.clone() {
            if Some(id) != self.canvases.cur && self.board_bounds(r).intersects(self.view.canvas_rect) {
                let at = OnScreen {
                    centre: self.board_centre(r),
                    zoom: self.view.zoom,
                    rot: self.view.rot,
                    flip: self.view.flip_view,
                    edge: true,
                };
                self.draw_canvas(painter, id, at, until);
            }
        }
    }

    /// What lies under the canvases of the board: the frames of groups and the wires.
    pub(super) fn board_draw_under(&mut self, painter: &egui::Painter) {
        self.board.flat = self.flat_on_board(&self.drawn_canvases());
        self.place_dots();
        self.draw_groups(&painter.with_clip_rect(self.view.canvas_rect));
        self.draw_wires(painter);
    }

    /// The canvases on screen, in their place or small on the box of a closed group.
    fn drawn_canvases(&self) -> Vec<u32> {
        let on_screen = |r: ERect| r.intersects(self.view.canvas_rect);
        let own = self.board.board_rects.iter().filter(|(_, r)| on_screen(self.board_bounds(*r))).map(|(id, _)| *id);
        let groups = self.joined.links.groups.iter().enumerate();
        let boxes = groups.filter(|(k, g)| g.collapsed && !self.tucked(*k) && self.box_rect(g).is_some_and(on_screen));
        let small = boxes.flat_map(|(k, _)| self.things_in(Some(k)));
        let small = small.filter_map(|(thing, _)| if let inside::Thing::Canvas(id) = thing { Some(id) } else { None });
        own.chain(small).collect()
    }

    /// Draws a canvas that is not the current one, composing it no longer than `until`. Once a frame for each: its place
    /// in the list is what it is drawn by.
    pub(super) fn draw_canvas(&mut self, painter: &egui::Painter, id: u32, at: OnScreen, until: Instant) {
        let ppp = painter.ctx().pixels_per_point();
        let Some(n) = self.board.all_rects.iter().position(|(i, _)| *i == id) else { return };
        let gpu = self.gpu.clone();
        let Some(d) = self.canvases.docs.get_mut(&id) else { return };
        let rect = self.view.canvas_rect;
        let half = vec2(d.buf.w as f32, d.buf.h as f32) * at.zoom * 0.5;
        // Turned about its own middle, which is put where the board's turn takes it.
        let s = ERect::from_center_size(at.centre, half * 2.0);
        let one = if self.board.flat.contains(&id) { d.show_flat(&gpu, until) } else { None };
        let (view, premul) = one.map_or_else(|| d.show(&gpu, self.opts.gpu_drawing), |view| (view, false));
        let full = d.buf.full();
        let flags = if self.srgb_target { canvas::F_SRGB } else { 0 }
            | if self.opts.grid { canvas::F_GRID } else { 0 }
            | if self.opts.hard_pixels { canvas::F_HARD } else { 0 }
            | if at.flip { canvas::F_FLIP_X } else { 0 }
            | if at.edge { 0 } else { canvas::F_NO_EDGE }
            | if premul { canvas::F_PREMUL } else { 0 };
        let u = U {
            canvas_origin: [s.min.x * ppp, s.min.y * ppp],
            zoom: at.zoom * ppp,
            ppp,
            tex_size: [d.buf.w as f32, d.buf.h as f32],
            flags,
            mode: 0,
            adj: [0.0; 4],
            sel: [full.x as f32, full.y as f32, full.w as f32, full.h as f32],
            m: [0.0; 4],
            p0: [0.0; 4],
            p1: [0.0; 4],
            glow_col: [0.0; 4],
            area: [0.0; 4],
            reps: [0.0; 4],
            turn: [at.rot.cos(), at.rot.sin(), 0.0, 0.0],
        };
        painter.add(egui_wgpu::Callback::new_paint_callback(rect, DrawCb { slot: FIRST_SLOT + n, u, view }));
        crate::wallpaper::exclude(ERect::from_center_size(at.centre, super::view::inscribed(half, at.rot) * 2.0).intersect(rect));
    }

    /// Draws every canvas's frame and header, and moves canvases dragged by their header.
    pub(super) fn board_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx) {
        if !self.board.board_on {
            // A group's name half written is not waited for.
            self.board.sel.nodes.let_go();
            self.board.sel.drag.clear();
            return;
        }
        let rect = self.view.canvas_rect;
        let painter = ui.painter_at(rect);
        let rects = self.board.board_rects.clone();
        let (press, down, pointer) = ui.ctx().input(|i| {
            let p = &i.pointer;
            (p.any_pressed().then(|| p.press_origin().or(p.latest_pos())).flatten(), p.any_down(), p.latest_pos())
        });
        if let Some(at) = press {
            self.board.head_held = rects.iter().rev().find(|(_, r)| self.header_of(*r).contains(at)).map(|(id, _)| *id);
        }
        let mut picked = None;
        let mut moved: Option<(u32, [i32; 2])> = None;
        let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        for (id, r) in rects.iter() {
            let is_cur = self.canvases.cur == Some(*id);
            painter.add(egui::Shape::closed_line(
                self.board_corners(*r).to_vec(),
                EStroke::new(1.0, if is_cur { crate::theme::ACCENT } else { crate::theme::SEPARATOR }),
            ));
            let head = self.header_of(*r);
            let bounds = head.bounds();
            if !bounds.intersects(rect) {
                continue;
            }
            let key = egui::Id::unique(("paint_board_head", *id));
            let takes = self.head_takes(*id, &head, press, down, pointer);
            let resp = takes.then(|| ui.interact(bounds, key, Sense::click_and_drag()));
            let fill = if is_cur {
                crate::theme::SELECTED
            } else if resp.as_ref().is_some_and(egui::Response::hovered) {
                crate::theme::CONTROL
            } else {
                crate::theme::DOCK
            };
            let name = cx.shared.texture(*id).map_or(String::new(), |t| t.name.clone());
            let ink = if is_cur { crate::theme::TEXT } else { crate::theme::TEXT_SECONDARY };
            let page = self.page_label(*id);
            let start = self.joined.links.starts(*id);
            head.draw(&painter, &Said { page: &page, name: &name, fill, ink, recording: self.recording(*id), start });
            let Some(resp) = resp else { continue };
            let resp = resp.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(format!(
                "{name}\nDrag to move this canvas, Shift+click to pick more, double-click to rename it, right-click for its kind of page"
            ));
            crate::ui::menu::right_click(&resp, |ui| self.page_kind_menu(ui, *id));
            if resp.drag_started() {
                self.take_canvas(*id, shift);
            } else if resp.clicked() {
                self.click_canvas(*id, shift);
            }
            // Shift only picks it: the canvas being drawn on stays.
            if (resp.clicked() || resp.drag_started()) && !shift {
                picked = Some(*id);
            }
            // QA-0260: double-click the name to rename, as the tab's Rename does.
            if resp.double_clicked() {
                self.dialog = Some(Dialog::Rename { id: *id, name: cx.shared.texture(*id).map_or(String::new(), |t| t.name.clone()) });
            }
            if resp.dragged() {
                self.board.board_acc += self.from_view(resp.drag_delta()) / self.view.zoom;
                let (dx, dy) = (self.board.board_acc.x.trunc(), self.board.board_acc.y.trunc());
                self.board.board_acc -= vec2(dx, dy);
                if let Some(p) = self.board.board_pos.get(id) {
                    moved = Some((*id, [p[0] + dx as i32, p[1] + dy as i32]));
                }
            }
        }
        // The frame of the release still counts for the tab, so this comes after it.
        if !down {
            self.board.head_held = None;
            self.board.board_acc = vec2(0.0, 0.0);
        }
        if let Some((id, p)) = moved {
            let from = self.board.board_pos.get(&id).copied().unwrap_or(p);
            if self.board.sel.canvases.contains(&id) {
                self.move_picked([p[0] - from[0], p[1] - from[1]], picked.or(self.canvases.cur));
            } else {
                self.take_hold(vec![id | links::CANVAS], false);
                self.move_canvas(id, p, picked.or(self.canvases.cur));
            }
        }
        // Before the nodes and wires, so the move and the change of group are one undo step.
        if !down {
            self.let_go_of_held(ui.ctx().input(|i| crate::ui::pointer::at_or_released(&i.pointer)));
        }
        self.groups_ui(ui, cx);
        self.nodes_ui(ui, cx);
        self.picked_ui(ui);
        self.links_ui(ui, cx);
        if let Some(id) = picked {
            self.select_tex(id);
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/board/tests.rs"]
mod tests;
