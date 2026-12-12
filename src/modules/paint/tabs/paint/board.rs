//! Artboards (QA-0121): several canvases laid out side by side on one board, with image references beside them, as
//! in the multiple-canvas boards of the usual drawing apps. The canvas being painted is drawn by the GPU canvas as
//! before; the others and the references are drawn around it from their pictures. Clicking another canvas makes it
//! the one painted, without moving the view. Positions are in canvas pixels on the board.
use super::*;

/// What sits on the board.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(super) enum Piece {
    /// A canvas of the project, by texture id.
    Canvas(u32),
    /// An image reference, by its number on the board.
    Reference(u32),
}

/// One thing on the board: where its top-left corner is, its scale (references only; canvases stay at 1) and, for a
/// reference, its name.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(super) struct Item {
    pub piece: Piece,
    pub at: [f32; 2],
    pub scale: f32,
    #[serde(default)]
    pub name: String,
}

/// The board of a project: whether it is shown, and what is on it, bottom to top.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Board {
    pub on: bool,
    pub items: Vec<Item>,
    pub next_ref: u32,
}

/// Where a point falls on an item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hit {
    /// The canvas's name above it: drag to move the canvas.
    Label,
    /// The picture itself.
    Body,
    /// A reference's bottom-right corner: drag to scale it.
    Corner,
}

/// The smallest and largest scale of a reference.
const REF_SCALE: std::ops::RangeInclusive<f32> = 0.05..=20.0;
/// The space between canvases placed side by side, as a share of the new canvas's width, and at least this many pixels.
const GAP_SHARE: f32 = 0.1;
const GAP_MIN: f32 = 32.0;
/// A canvas's name sits this high above it, on screen.
pub(super) const LABEL_H: f32 = 18.0;
/// A reference's scale handle, on screen.
const HANDLE: f32 = 10.0;
/// The largest side of the pictures drawn for the canvases not being painted and the references.
const PICTURE_MAX: usize = 2048;

impl Board {
    pub fn find(&self, piece: Piece) -> Option<usize> {
        self.items.iter().position(|i| i.piece == piece)
    }

    pub fn at(&self, piece: Piece) -> Option<[f32; 2]> {
        self.find(piece).map(|k| self.items[k].at)
    }

    /// Puts a canvas of `size` on the board, right of everything already there, unless it is there already.
    pub fn place_canvas(&mut self, id: u32, size: [f32; 2], size_of: impl Fn(&Item) -> [f32; 2]) {
        if self.find(Piece::Canvas(id)).is_some() {
            return;
        }
        let at = self.next_spot(size[0], size_of);
        self.items.push(Item { piece: Piece::Canvas(id), at, scale: 1.0, name: String::new() });
    }

    /// Adds an image reference right of everything on the board, scaled to the height of the tallest item (or not
    /// scaled on an empty board). Returns its number.
    pub fn add_reference(&mut self, name: &str, size: [f32; 2], size_of: impl Fn(&Item) -> [f32; 2]) -> u32 {
        let tallest = self.items.iter().map(|i| size_of(i)[1] * i.scale).fold(0.0f32, f32::max);
        let scale = if tallest > 0.0 && size[1] > 0.0 { (tallest / size[1]).min(*REF_SCALE.end()).max(*REF_SCALE.start()) } else { 1.0 };
        let at = self.next_spot(size[0] * scale, size_of);
        let n = self.next_ref;
        self.next_ref += 1;
        self.items.push(Item { piece: Piece::Reference(n), at, scale, name: name.into() });
        n
    }

    fn next_spot(&self, width: f32, size_of: impl Fn(&Item) -> [f32; 2]) -> [f32; 2] {
        let gap = (width * GAP_SHARE).max(GAP_MIN);
        let right = self.items.iter().map(|i| i.at[0] + size_of(i)[0] * i.scale).fold(f32::NEG_INFINITY, f32::max);
        let top = self.items.first().map_or(0.0, |i| i.at[1]);
        if right.is_finite() { [right + gap, top] } else { [0.0, 0.0] }
    }

    /// The topmost item under a board point, and where on it. `label_h` and `handle` are the label's height and the
    /// scale handle's side in board pixels (they keep their size on screen).
    pub fn hit(&self, p: [f32; 2], label_h: f32, handle: f32, size_of: impl Fn(&Item) -> [f32; 2]) -> Option<(usize, Hit)> {
        for k in (0..self.items.len()).rev() {
            let i = &self.items[k];
            let s = size_of(i);
            let (w, h) = (s[0] * i.scale, s[1] * i.scale);
            let (x, y) = (p[0] - i.at[0], p[1] - i.at[1]);
            match i.piece {
                Piece::Reference(_) => {
                    if (w - handle..=w + handle * 0.5).contains(&x) && (h - handle..=h + handle * 0.5).contains(&y) {
                        return Some((k, Hit::Corner));
                    }
                }
                Piece::Canvas(_) => {
                    if (0.0..=w).contains(&x) && (-label_h..0.0).contains(&y) {
                        return Some((k, Hit::Label));
                    }
                }
            }
            if (0.0..w).contains(&x) && (0.0..h).contains(&y) {
                return Some((k, Hit::Body));
            }
        }
        None
    }

    /// Scales item `k` (a reference) so its bottom-right corner follows a board point, keeping its shape.
    pub fn scale_to(&mut self, k: usize, p: [f32; 2], size: [f32; 2]) {
        let i = &mut self.items[k];
        let along = ((p[0] - i.at[0]) / size[0].max(1.0)).max((p[1] - i.at[1]) / size[1].max(1.0));
        i.scale = along.min(*REF_SCALE.end()).max(*REF_SCALE.start());
    }

    /// Takes away canvases the project no longer has.
    pub fn keep_canvases(&mut self, exists: impl Fn(u32) -> bool) {
        self.items.retain(|i| match i.piece {
            Piece::Canvas(id) => exists(id),
            Piece::Reference(_) => true,
        });
    }
}

/// A canvas or reference picture drawn on the board, with the revision it was made from.
pub(super) struct Picture {
    pub rev: u32,
    pub size: [f32; 2],
    pub name: String,
    pub tex: egui::TextureHandle,
}

/// An image reference's picture as it is saved (PNG), and its size.
pub(super) struct RefImage {
    pub png: Vec<u8>,
    pub size: [f32; 2],
}

/// A drag on the board.
pub(super) struct Grab {
    pub k: usize,
    pub start: Pos2,
    pub at0: [f32; 2],
    pub pan0: egui::Vec2,
    pub hit: Hit,
    /// The canvas being painted is moving: the view moves with it, so it stays under the pointer.
    pub moves_view: bool,
}

fn picture(ctx: &egui::Context, key: String, w: usize, h: usize, rgba: &[u8]) -> (egui::TextureHandle, [f32; 2]) {
    let (tw, th, px) = ops::thumb(w, h, rgba, PICTURE_MAX);
    let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
    (ctx.load_texture(key, img, egui::TextureOptions::NEAREST), [w as f32, h as f32])
}

impl Paint {
    /// A board item's size in canvas pixels, before its scale.
    pub(super) fn item_size(&self, i: &Item) -> [f32; 2] {
        match i.piece {
            Piece::Canvas(id) => self.board_pics.get(&id).map_or([1.0, 1.0], |p| p.size),
            Piece::Reference(n) => self.refs.get(&n).map_or([1.0, 1.0], |r| r.size),
        }
    }

    /// Keeps the board in step with the project once a frame: the open canvas is on it, removed canvases leave it,
    /// and the pictures of the others follow their latest pixels.
    pub(super) fn board_sync(&mut self, ctx: &egui::Context, cx: &TabCtx, doc: Option<&Doc>) {
        self.board.keep_canvases(|id| cx.shared.texture(id).is_some());
        self.refs.retain(|n, _| self.board.find(Piece::Reference(*n)).is_some());
        self.ref_pics.retain(|n, _| self.board.find(Piece::Reference(*n)).is_some());
        if !self.board.on {
            return;
        }
        for item in &self.board.items {
            match item.piece {
                Piece::Canvas(id) => {
                    let Some(t) = cx.shared.texture(id) else { continue };
                    if self.board_pics.get(&id).is_some_and(|p| p.rev == t.rev && p.name == t.name) {
                        continue;
                    }
                    let (tex, size) = picture(ctx, format!("paint_board_{id}"), t.w as usize, t.h as usize, &t.rgba);
                    self.board_pics.insert(id, Picture { rev: t.rev, size, name: t.name.clone(), tex });
                }
                Piece::Reference(n) => {
                    if self.ref_pics.contains_key(&n) {
                        continue;
                    }
                    let Some((w, h, px)) = self.refs.get(&n).and_then(|r| crate::imgfmt::decode_rgba(&r.png)) else { continue };
                    let (tex, size) = picture(ctx, format!("paint_ref_{n}"), w as usize, h as usize, &px);
                    self.ref_pics.insert(n, Picture { rev: 0, size, name: item.name.clone(), tex });
                }
            }
        }
        self.board_pics.retain(|id, _| self.board.find(Piece::Canvas(*id)).is_some());
        if let Some(d) = doc {
            let size = [d.buf.w as f32, d.buf.h as f32];
            if let Some(p) = self.board_pics.get_mut(&d.id) {
                // The open canvas can be resized before its pixels are published.
                p.size = size;
            }
            let pics = &self.board_pics;
            let refs = &self.refs;
            self.board.place_canvas(d.id, size, |i| match i.piece {
                Piece::Canvas(id) => pics.get(&id).map_or([1.0, 1.0], |p| p.size),
                Piece::Reference(n) => refs.get(&n).map_or([1.0, 1.0], |r| r.size),
            });
        }
    }

    /// Whether the board is drawn now (it is hidden while the canvas is tiled).
    pub(super) fn board_shown(&self) -> bool {
        self.board.on && !self.opts.tile
    }

    /// The open canvas's top-left corner on the board.
    fn board_origin(&self, doc: &Doc) -> [f32; 2] {
        self.board.at(Piece::Canvas(doc.id)).unwrap_or([0.0, 0.0])
    }

    /// A screen point as a board point.
    pub(super) fn to_board(&self, doc: &Doc, p: Pos2) -> [f32; 2] {
        let o = self.canvas_rect.min + self.pan;
        let w = self.board_origin(doc);
        [w[0] + (p.x - o.x) / self.zoom, w[1] + (p.y - o.y) / self.zoom]
    }

    /// A board point on screen.
    fn from_board(&self, doc: &Doc, b: [f32; 2]) -> Pos2 {
        let o = self.canvas_rect.min + self.pan;
        let w = self.board_origin(doc);
        pos2(o.x + (b[0] - w[0]) * self.zoom, o.y + (b[1] - w[1]) * self.zoom)
    }

    /// A press on the canvas area: if it lands on the board (not on the open canvas), handles it and returns true.
    pub(super) fn board_press(&mut self, doc: &Doc, pos: Pos2) -> bool {
        if !self.board_shown() {
            return false;
        }
        let b = self.to_board(doc, pos);
        let size_of = |i: &Item| self.item_size(i);
        let hit = self.board.hit(b, LABEL_H / self.zoom, HANDLE / self.zoom, size_of);
        let Some((k, hit)) = hit else {
            self.board_pick = None;
            return false;
        };
        let item = self.board.items[k].clone();
        let open = item.piece == Piece::Canvas(doc.id);
        if open && hit == Hit::Body {
            // Painting on the open canvas: not a board press.
            self.board_pick = None;
            return false;
        }
        self.board_pick = Some(item.piece);
        match (item.piece, hit) {
            (Piece::Canvas(id), Hit::Body) => self.board_switch(doc, id),
            _ => {
                self.drag = Some(Drag::Board(Grab { k, start: pos, at0: item.at, pan0: self.pan, hit, moves_view: open }));
            }
        }
        true
    }

    /// The pointer moved during a board drag.
    pub(super) fn board_drag(&mut self, doc: &Doc, pos: Pos2) {
        let Some(Drag::Board(g)) = &self.drag else { return };
        let (k, start, at0, pan0, hit, moves_view) = (g.k, g.start, g.at0, g.pan0, g.hit, g.moves_view);
        if k >= self.board.items.len() {
            return;
        }
        let d = (pos - start) / self.zoom;
        if hit == Hit::Corner {
            let size = self.item_size(&self.board.items[k]);
            let b = self.to_board(doc, pos);
            self.board.scale_to(k, b, size);
            return;
        }
        self.board.items[k].at = [at0[0] + d.x, at0[1] + d.y];
        if moves_view {
            // The view moves with the open canvas, so the others stay where they are on screen.
            self.pan = pan0 + (pos - start);
        }
    }

    /// Makes another canvas on the board the one painted, keeping the view where it is.
    fn board_switch(&mut self, doc: &Doc, id: u32) {
        let (from, to) = (self.board_origin(doc), self.board.at(Piece::Canvas(id)).unwrap_or([0.0, 0.0]));
        let pan = self.pan + vec2(to[0] - from[0], to[1] - from[1]) * self.zoom;
        self.select_tex(id);
        self.pan = pan;
        self.fit_pending = false;
        self.hold_view = true;
    }

    /// Draws the board under the open canvas: the other canvases and the references, and every canvas's name.
    pub(super) fn draw_board(&self, painter: &egui::Painter, doc: &Doc) {
        let font = egui::FontId::proportional(crate::theme::text::SMALL);
        for item in &self.board.items {
            let s = self.item_size(item);
            let min = self.from_board(doc, item.at);
            let r = ERect::from_min_size(min, vec2(s[0], s[1]) * item.scale * self.zoom);
            let open = item.piece == Piece::Canvas(doc.id);
            let picked = self.board_pick == Some(item.piece);
            let pic = match item.piece {
                Piece::Canvas(id) => self.board_pics.get(&id),
                Piece::Reference(n) => self.ref_pics.get(&n),
            };
            if !open {
                if let Some(p) = pic {
                    if matches!(item.piece, Piece::Canvas(_)) {
                        crate::ui::canvas2d::checker_with(painter, r, 8.0, crate::theme::SURFACE_RAISED, crate::theme::SURFACE);
                    }
                    let uv = ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    painter.image(p.tex.id(), r, uv, crate::theme::NO_TINT);
                }
            }
            if let Piece::Canvas(_) = item.piece {
                let name = pic.map_or("", |p| p.name.as_str());
                let colour = if open { crate::theme::ACCENT } else { crate::theme::TEXT_SECONDARY };
                let at = r.left_top() - vec2(0.0, crate::theme::SPACE_XS);
                painter.text(at, egui::Align2::LEFT_BOTTOM, name, font.clone(), colour);
            }
            if picked && !open {
                painter.rect_stroke(r, 0.0, EStroke::new(1.0, crate::theme::ACCENT), egui::StrokeKind::Outside);
                if matches!(item.piece, Piece::Reference(_)) {
                    let h = ERect::from_center_size(r.right_bottom(), vec2(HANDLE, HANDLE));
                    painter.rect_filled(h, 2.0, crate::theme::ACCENT);
                }
            }
        }
    }

    /// The small bar under the picked board item: take a canvas off the board, or delete a reference.
    pub(super) fn board_bar(&mut self, ctx: &egui::Context, doc: Option<&Doc>) {
        let (Some(piece), Some(d)) = (self.board_pick, doc) else { return };
        if !self.board_shown() || piece == Piece::Canvas(d.id) {
            return;
        }
        let Some(k) = self.board.find(piece) else {
            self.board_pick = None;
            return;
        };
        let item = &self.board.items[k];
        let s = self.item_size(item);
        let corner = self.from_board(d, [item.at[0], item.at[1] + s[1] * item.scale]);
        if !self.canvas_rect.contains(corner) {
            return;
        }
        let mut gone = false;
        egui::Area::new(egui::Id::unique("paint_board_bar"))
            .order(egui::Order::Middle)
            .fixed_pos(corner + vec2(0.0, crate::theme::SPACE_S))
            .show(ctx, |ui| {
                crate::theme::bar_card().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon, tip) = match piece {
                            Piece::Canvas(_) => ("close", "Remove this canvas from the board (the canvas itself is kept)"),
                            Piece::Reference(_) => ("delete", "Delete this image reference"),
                        };
                        if crate::theme::icon_btn(ui, icon, tip).clicked() {
                            gone = true;
                        }
                    });
                });
            });
        if gone {
            self.board.items.remove(k);
            self.board_pick = None;
        }
    }

    /// Adds a picture file to the board as an image reference, and shows the board.
    pub(super) fn add_reference(&mut self, p: &std::path::Path) {
        let Some((w, h, px)) = std::fs::read(p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) else {
            self.status = format!("Could not read {}", p.display());
            return;
        };
        // Kept in the project as PNG, made smaller first when it is larger than a canvas can be.
        let (tw, th, small) = ops::thumb(w as usize, h as usize, &px, new_texture::MAX_SIDE as usize);
        let png = match crate::imgfmt::png(tw as u32, th as u32, &small, image::ExtendedColorType::Rgba8) {
            Ok(png) => png,
            Err(e) => {
                self.status = format!("Could not keep {} as a reference: {e}", p.display());
                return;
            }
        };
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("reference").to_string();
        let size = [tw as f32, th as f32];
        let pics = &self.board_pics;
        let refs = &self.refs;
        let n = self.board.add_reference(&name, size, |i| match i.piece {
            Piece::Canvas(id) => pics.get(&id).map_or([1.0, 1.0], |p| p.size),
            Piece::Reference(n) => refs.get(&n).map_or([1.0, 1.0], |r| r.size),
        });
        self.refs.insert(n, RefImage { png, size });
        self.board.on = true;
        self.board_pick = Some(Piece::Reference(n));
    }

    /// The board's saved entries: its layout and each reference's picture.
    pub(super) fn board_entries(&self) -> Vec<(String, Vec<u8>)> {
        if self.board == Board::default() {
            return vec![];
        }
        let mut out = vec![("board.json".to_string(), serde_json::to_vec_pretty(&self.board).unwrap_or_default())];
        let mut refs: Vec<_> = self.refs.iter().collect();
        refs.sort_by_key(|(n, _)| **n);
        for (n, r) in refs {
            out.push((format!("board/ref_{n}.png"), r.png.clone()));
        }
        out
    }

    pub(super) fn load_board(&mut self, e: &HashMap<String, Vec<u8>>) {
        self.board = e.get("board.json").and_then(|b| crate::project::parse::<Board>(b)).unwrap_or_default();
        self.refs.clear();
        self.ref_pics.clear();
        self.board_pics.clear();
        self.board_pick = None;
        for item in &self.board.items {
            let Piece::Reference(n) = item.piece else { continue };
            let Some(png) = e.get(&format!("board/ref_{n}.png")) else { continue };
            if let Some((w, h, _)) = crate::imgfmt::decode_rgba(png) {
                self.refs.insert(n, RefImage { png: png.clone(), size: [w as f32, h as f32] });
            }
        }
        let refs = &self.refs;
        self.board.items.retain(|i| match i.piece {
            Piece::Reference(n) => refs.contains_key(&n),
            Piece::Canvas(_) => true,
        });
    }
}
