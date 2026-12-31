//! How the board's nodes look and what is done in them. A node is drawn in its own small units (`WIDTH` across) and grows
//! with the zoom like the canvases; it stays upright when the view is turned, so its words can be read.
use super::actions;
use super::board::TAG_H;
use super::dots::Carries;
use super::dots_ui::Spot;
use super::links::End;
use super::links_ui::Want;
use super::nodes::{Kind, Made, Node, WORKING};
use super::slots::Slots;
use super::*;
use crate::theme::{self, text};
use crate::ui::{colour, menu};
use crate::util::text::pl;

/// The smallest a swatch of a node is on screen and still takes the pointer.
const LEAST_SWATCH: f32 = 6.0;

/// A node's width in its own units.
pub(super) const WIDTH: f32 = 256.0;
pub(super) const HEAD: f32 = 26.0;
pub(super) const PAD: f32 = 8.0;
const ROUND: f32 = 6.0;
const SWATCHES_ACROSS: usize = 4;
const SWATCH: f32 = 34.0;
/// More colours of its own than this a node shows in rows of twice as many, half as high.
const FEW: usize = 8;
/// The part of a changed colour's swatch, from its corner, that shows what it was.
const WAS: f32 = 0.45;
const BAR: f32 = 12.0;
const RAMP_ROW: f32 = 22.0;
const MATCH_ROW: f32 = 40.0;
const LINE: f32 = 18.0;
/// The body of a node with nothing to show, and the least a note has.
const EMPTY: f32 = 44.0;
/// How many characters of a note fit on a line, at least.
const NOTE_LINE: usize = 26;
/// How narrow a note can be made, in its own units.
const NOTE_ACROSS: f32 = 128.0;
const GRIP: f32 = 12.0;
/// How much further in the layers of a folder stand.
const INDENT: f32 = 12.0;
/// The row of a dot and its name.
pub(super) const ROW: f32 = 22.0;
/// The row of a colour of Flat colours, and the size of its swatch.
pub(super) const INK_ROW: f32 = 14.0;
const INK: [f32; 2] = [28.0, 10.0];
/// A node smaller on screen than this shows everything, but its controls take no pointer: they would be too small to
/// aim at, and a drag on them should move the node.
pub(super) const WORKS_FROM: f32 = 0.8;
/// How much of its colour a title and an edge have over the dock's.
const TITLE_TINT: f32 = 0.42;
const EDGE_TINT: f32 = 0.55;
/// A node that works longer than this says so while it still shows what it had.
const SLOW: Duration = Duration::from_millis(400);
/// How narrow and how wide a node can be made, in board pixels.
const WIDTHS: [i32; 2] = [32, 8192];

/// How many points on screen one of a node's own units is, for a node or box `WIDTH` units across. A note can be
/// made wider or narrower than that, see `unit_of`.
pub(super) fn unit(node: ERect) -> f32 {
    node.width() / WIDTH
}

/// How many of its own units a node is across. A note keeps its letters' size when it is sized, so it has its own
/// number, the first of its values.
pub(super) fn across(node: &Node) -> f32 {
    let own = node.values.first().copied().filter(|a| node.kind == Kind::Note && *a >= NOTE_ACROSS);
    own.unwrap_or(WIDTH)
}

/// `unit` of a node, which `rect` is on screen.
pub(super) fn unit_of(node: &Node, rect: ERect) -> f32 {
    rect.width() / across(node)
}

/// Whether a node is large enough on screen for its controls to work, with `k` points to its unit.
pub(super) fn open(k: f32) -> bool {
    k >= WORKS_FROM
}

/// A note sized so that its corner is `to` units from its upper left one: its width in board pixels and its values,
/// which are how many units it is across and how tall its words have room at least. `per` is board pixels to a unit.
fn note_sized(per: f32, to: egui::Vec2) -> (i32, [f32; 2]) {
    let wide = ((to.x.max(NOTE_ACROSS) * per).round() as i32).max(WIDTHS[0]).min(WIDTHS[1]);
    // Rounding to whole pixels must not take it under the least, which `across` would not read.
    (wide, [(wide as f32 / per).max(NOTE_ACROSS), (to.y - HEAD - PAD * 2.0).max(0.0)])
}

/// The largest part of `free` that `over` leaves.
pub(super) fn beside(free: ERect, over: ERect) -> ERect {
    if !free.intersects(over) {
        return free;
    }
    let parts = [
        ERect::from_min_max(free.min, pos2(over.left(), free.bottom())),
        ERect::from_min_max(pos2(over.right(), free.top()), free.max),
        ERect::from_min_max(free.min, pos2(free.right(), over.top())),
        ERect::from_min_max(pos2(free.left(), over.bottom()), free.max),
    ];
    let area = |r: &ERect| r.width().max(0.0) * r.height().max(0.0);
    parts.into_iter().max_by(|a, b| area(a).total_cmp(&area(b))).filter(ERect::is_positive).unwrap_or(ERect::NOTHING)
}

/// The title of a node on screen.
pub(super) fn title(node: ERect, k: f32) -> ERect {
    ERect::from_min_size(node.min, vec2(node.width(), HEAD * k))
}

/// The middle of the first row of dots.
pub(super) fn first_row(node: ERect, k: f32) -> f32 {
    node.top() + (HEAD + PAD * 0.5 + ROW * 0.5) * k
}

fn font(size: f32, k: f32) -> egui::FontId {
    egui::FontId::proportional(size * k)
}

fn solid([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A node's box and title bar in its group's `colour`, brighter under the pointer.
pub(super) fn node_frame(painter: &egui::Painter, rect: ERect, k: f32, colour: Color32, hovered: bool) {
    let edge = theme::DOCK.lerp_to_gamma(colour, if hovered { 1.0 } else { EDGE_TINT });
    painter.rect(rect, ROUND * k, theme::DOCK, EStroke::new(1.0, edge), egui::StrokeKind::Inside);
    let corners = egui::CornerRadius { nw: (ROUND * k) as u8, ne: (ROUND * k) as u8, sw: 0, se: 0 };
    painter.rect_filled(title(rect, k), corners, theme::DOCK.lerp_to_gamma(colour, TITLE_TINT));
}

/// A button of a title, `place` from its right end, drawn; it takes the pointer when the node is large enough on screen.
#[allow(clippy::too_many_arguments)]
fn title_button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    rect: ERect,
    k: f32,
    clip: ERect,
    place: f32,
    (works, ink): (bool, Color32),
    (id, glyph, named, tip): (egui::Id, &str, &str, &str),
) -> Option<egui::Response> {
    let at = title(rect, k).right_center() - vec2(HEAD * k * (place + 0.5), 0.0);
    let button = works.then(|| {
        let spot = ERect::from_center_size(at, egui::Vec2::splat(HEAD * k)).intersect(clip);
        let resp = ui.interact(spot, id, Sense::click());
        theme::kit::name(ui, resp, named).on_hover_text(tip)
    });
    let hot = button.as_ref().is_some_and(egui::Response::hovered);
    theme::glyph_sized(painter, glyph, at, if hot { theme::TEXT } else { ink }, theme::size::ICON * k);
    button
}

/// The dots at the right of a title; the button they are when the node is large enough on screen.
pub(super) fn more_button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    rect: ERect,
    k: f32,
    clip: ERect,
    id: egui::Id,
    named: &str,
) -> Option<egui::Response> {
    title_button(ui, painter, rect, k, clip, 0.0, (open(k), theme::TEXT_SECONDARY), (id, "dots", named, "More"))
}

/// How many squares of the checkerboard fit across a node's picture.
const CHECKS: f32 = 14.0;
/// The line of a Compare node is taken within this.
const LINE_GRIP: f32 = 12.0;

impl Paint {
    /// A node's height in its own units, for what it shows now.
    fn node_height(&self, node: &Node) -> f32 {
        HEAD + self.node_rows(node) + self.form_height(node) + PAD * 2.0 + self.body_height(node)
    }

    /// The room of the rows of its dots.
    fn node_rows(&self, node: &Node) -> f32 {
        let (out, into): (Vec<Spot>, Vec<Spot>) =
            self.node_dots(node).into_iter().filter(|d| !d.inside && d.dot.setting().is_none()).partition(|d| d.way.goes_out());
        match node.kind {
            Kind::Layers => (into.len() + out.len()) as f32 * ROW,
            Kind::Flats => (into.len() as f32 * ROW).max(ROW + out.len().saturating_sub(1) as f32 * INK_ROW),
            _ => into.len().max(out.len()) as f32 * ROW,
        }
    }

    /// How far down a node its settings begin, in its own units: under its dots. Those of a Variations node come first, as
    /// it gets a dot with each name, which would push the field away while it is typed in.
    fn form_top(&self, node: &Node) -> f32 {
        HEAD + PAD + if node.kind == Kind::Variations { 0.0 } else { self.node_rows(node) }
    }

    /// The middle of the first row of a node's dots on screen, which `rect` is, with `k` points to its unit.
    pub(super) fn dots_from(&self, node: &Node, rect: ERect, k: f32) -> f32 {
        first_row(rect, k) + if node.kind == Kind::Variations { self.form_height(node) * k } else { 0.0 }
    }

    /// How far down a node the middle of its setting `n` is, in its own units.
    pub(super) fn setting_middle(&self, node: &Node, n: usize) -> f32 {
        let in_form = self.joined.rows.get(&(node.id, n)).copied().unwrap_or((n as f32 + 0.5) * ROW);
        self.form_top(node) + in_form
    }

    fn body_height(&self, node: &Node) -> f32 {
        if node.folded || node.kind.is_its_settings() {
            return 0.0;
        }
        match (node.kind, self.joined.nodes.made(node.id)) {
            (Kind::Note, _) => {
                // As measured when it was drawn; until then by its letters.
                let fit = (NOTE_LINE as f32 * across(node) / WIDTH) as usize;
                let lines: usize = node.text.lines().map(|l| l.chars().count() / fit.max(1) + 1).sum();
                let words = self.joined.forms.get(&node.id).copied().unwrap_or(lines as f32 * LINE);
                words.max(node.values.get(1).copied().unwrap_or(0.0)).max(EMPTY)
            }
            (Kind::Layers, _) => {
                if self.joined.links.listed(node.id).is_some() {
                    0.0
                } else {
                    EMPTY
                }
            }
            (_, Some(Made::Colours(c))) => c.len().div_ceil(SWATCHES_ACROSS) as f32 * SWATCH + BAR + PAD,
            (_, Some(Made::Ramps(r))) => r.len() as f32 * RAMP_ROW,
            (_, Some(Made::Match(m))) => m.len() as f32 * MATCH_ROW,
            (_, Some(Made::Picture(img, shares))) => {
                (WIDTH - PAD * 2.0) * img.h as f32 / img.w.max(1) as f32
                    + if shares.is_some() { LINE + PAD } else { 0.0 }
                    + self.joined.nodes.own(node.id).map_or(0.0, |own| {
                        let (across, high) = own_grid(own.colours.len());
                        PAD + own.colours.len().div_ceil(across) as f32 * high
                    })
            }
            // Two pictures in one, the second below the first.
            (_, Some(Made::Compare(img))) => (WIDTH - PAD * 2.0) * img.h as f32 / img.w.max(1) as f32 * 0.5,
            (_, Some(Made::Print(lines))) => lines.len() as f32 * LINE,
            (_, Some(Made::Facts(lines))) => lines.len() as f32 * LINE,
            (_, None) => EMPTY,
        }
    }

    /// A node's place in board pixels.
    pub(super) fn node_board_rect(&self, node: &Node) -> ERect {
        let w = node.width as f32;
        ERect::from_min_size(pos2(node.at[0] as f32, node.at[1] as f32), vec2(w, w * self.node_height(node) / across(node)))
    }

    /// A node on screen: upright, its middle where the turned board has it.
    pub(super) fn node_rect(&self, node: &Node) -> ERect {
        let r = self.node_board_rect(node);
        ERect::from_center_size(self.board_centre(r), r.size() * self.view.zoom)
    }

    pub(super) fn node_at(&self, p: Pos2) -> Option<u32> {
        let shown = |n: &&Node| self.stands(n.id) && self.node_rect(n).contains(p);
        self.joined.links.nodes.iter().rev().find(shown).map(|n| n.id)
    }

    pub(super) fn nodes_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx) {
        let mut held = false;
        let mut written = false;
        self.joined.naming = false;
        let pointer = ui.ctx().pointer_latest_pos().filter(|p| ui.ctx().layer_id_at(*p).is_none_or(|l| l == ui.layer_id()));
        self.joined.under_pointer = pointer.filter(|p| self.view.canvas_rect.contains(*p)).and_then(|p| self.node_at(p));
        let mut nodes = self.joined.links.nodes.clone();
        nodes.retain(|n| self.stands(n.id));
        for (n, node) in nodes.iter().enumerate() {
            let rect = self.node_rect(node);
            if rect.intersects(self.view.canvas_rect) {
                let over = nodes[n + 1..].iter().map(|o| self.node_rect(o)).filter(|o| o.intersects(rect));
                let free = over.fold(rect.intersect(self.view.canvas_rect), beside);
                held |= self.node_ui(ui, cx, node, rect, free);
                written |= self.joined.writing == Some(node.id);
            }
        }
        // A drag of a control in a node is one step too.
        self.joined.held = held || self.joined.naming || ui.input(|i| i.pointer.any_down());
        // A note out of sight has no field to leave.
        if !written {
            self.joined.writing = None;
        }
    }

    /// Draws one node, whose controls have `free` of it; true while it is dragged or sized.
    fn node_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx, node: &Node, rect: ERect, free: ERect) -> bool {
        let k = unit_of(node, rect);
        let clip = self.view.canvas_rect;
        let painter = ui.painter_at(clip);
        let spec = node.kind.spec();
        // A file is known by its name.
        let file = matches!(node.kind, Kind::File | Kind::Booklet).then(|| self.file_name_of(cx, node));
        let (label, colour) = (file.as_deref().unwrap_or(node.label()), spec.used_for.colour());
        let body = ui.interact(rect.intersect(clip), egui::Id::unique(("paint_board_node", node.id)), Sense::click_and_drag());
        let body = theme::kit::name(ui, body, &format!("{} node", node.label()));
        node_frame(&painter, rect, k, colour, body.hovered());
        // Where the board's files leave it, as Start says where a picture begins.
        if spec.used_for == theme::NodeUse::Export {
            let font = font(text::SMALL, k);
            let said = painter.layout_no_wrap("Export".into(), font, theme::DOCK);
            let tall = TAG_H * k;
            let tag = ERect::from_min_size(rect.left_top() - vec2(0.0, tall + PAD * 0.5 * k), vec2(said.size().x + PAD * 2.0 * k, tall));
            painter.rect_filled(tag, tall * 0.5, colour);
            painter.galley(tag.center() - said.size() * 0.5, said, theme::DOCK);
        }
        let head = title(rect, k);
        let icon = theme::size::ICON * k;
        let slow = self.joined.nodes.working_for(node.id).is_some_and(|t| {
            if t < SLOW {
                ui.ctx().request_repaint_after(SLOW - t);
            }
            t >= SLOW
        });
        // What it shows is from before a change: it says so when the new one takes its time.
        let label = if slow && self.joined.nodes.made(node.id).is_some() { format!("{label} · {WORKING}") } else { label.to_string() };
        let label = label.as_str();
        let works = open(k);
        if !works {
            let says = self.joined.nodes.made(node.id).is_none() && node.kind.has_preview();
            let tip = if says { format!("{label}\n{}", self.joined.nodes.says(node)) } else { label.to_string() };
            body.clone().on_hover_text(tip);
        }
        theme::glyph_sized(&painter, node.icon(), head.left_center() + vec2(PAD * k + icon * 0.5, 0.0), theme::TEXT, icon);
        let at = head.left_center() + vec2(PAD * k * 2.0 + icon, 0.0);
        let buttons = if node.kind.has_preview() { 2.0 } else { 1.0 };
        let room = head.right() - at.x - HEAD * k * buttons;
        theme::text_fit(&painter, at, egui::Align2::LEFT_CENTER, label, font(text::BODY, k), theme::TEXT, room, false);
        let size = vec2(across(node) - PAD * 2.0, self.body_height(node)) * k;
        let inside = ERect::from_min_size(rect.max - vec2(PAD, PAD) * k - size, size);
        let under = ERect::from_min_max(head.left_bottom(), rect.max).intersect(clip);
        if node.kind == Kind::Flats {
            self.ink_swatches(ui, &painter.with_clip_rect(under), node, k);
        }
        if !node.folded && !node.kind.is_its_settings() {
            self.node_body(ui, &painter.with_clip_rect(under), node, inside, k);
        }

        let mut gone = false;
        let rows = self.form_top(node);
        let cover = self.node_form(ui, cx, node, rect.min + vec2(PAD, rows) * k, k, free);
        let more_id = egui::Id::unique(("paint_board_node_more", node.id));
        let named = format!("More for this {} node", node.label().to_lowercase());
        if let Some(more) = more_button(ui, &painter, rect, k, clip, more_id, &named) {
            menu::of(&more).stays_open().show(|ui| gone |= self.node_menu(ui, node));
        }
        if node.kind.has_preview() {
            self.eye_button(ui, &painter, node, rect, k);
        }
        menu::right_click(&body, |ui| gone |= self.node_menu(ui, node));
        if let Some(c) = &cover {
            menu::right_click(c, |ui| gone |= self.node_menu(ui, node));
        }
        if gone && !self.delete_picked(Some(node.id)) {
            self.remove_nodes(&[node.id].into());
        }
        if node.kind == Kind::Note && body.double_clicked() {
            self.joined.writing = Some(node.id);
        }

        let grip = ERect::from_min_max(rect.max - egui::Vec2::splat(GRIP * k.max(1.0)), rect.max).intersect(clip);
        let size = works.then(|| {
            let size = ui.interact(grip, egui::Id::unique(("paint_board_node_size", node.id)), Sense::drag());
            let size = theme::kit::name(ui, size, "Resize this node").on_hover_cursor(egui::CursorIcon::ResizeNwSe);
            size.on_hover_text("Drag to resize")
        });
        if size.as_ref().is_some_and(|s| s.hovered() || s.dragged()) {
            for part in [0.4, 0.8] {
                let d = grip.size() * part;
                painter.line_segment([rect.max - vec2(d.x, 2.0), rect.max - vec2(2.0, d.y)], EStroke::new(1.0, theme::TEXT_SECONDARY));
            }
        }
        let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        let over_settings = cover.as_ref();
        if body.clicked() || over_settings.is_some_and(egui::Response::clicked) {
            self.click_node(node.id, shift);
        }
        let primary = egui::PointerButton::Primary;
        if body.drag_started_by(primary)
            || over_settings.is_some_and(|c| c.drag_started_by(primary))
            || body.secondary_clicked()
            || over_settings.is_some_and(egui::Response::secondary_clicked)
        {
            self.take_node(node.id, shift);
        }
        // How far the node was dragged, whole and since the last frame: by itself, or by the cover over its settings,
        // whose points are the node's own units.
        let moved = if body.dragged_by(primary) {
            Some((body.total_drag_delta().unwrap_or_default(), body.drag_delta()))
        } else {
            let k = k * self.form_scale();
            cover.filter(|c| c.dragged_by(primary)).map(|c| (c.total_drag_delta().unwrap_or_default() * k, c.drag_delta() * k))
        };
        let sized = size.as_ref().is_some_and(egui::Response::dragged);
        if let Some(s) = size.filter(|_| sized) {
            // From its size at the press: a node is drawn upright about its middle, which moves as it grows when the view
            // is turned or flipped, so its corner on screen says nothing.
            let key = egui::Id::unique(("paint_board_node_sized", node.id));
            let now = || {
                let per = node.width as f32 / across(node);
                (per, vec2(across(node), HEAD + self.body_height(node) + PAD * 2.0))
            };
            let start = ui.data(|d| d.get_temp::<(f32, egui::Vec2)>(key)).filter(|_| !s.drag_started());
            let (per, from) = start.unwrap_or_else(now);
            ui.data_mut(|d| d.insert_temp(key, (per, from)));
            let to = from + s.total_drag_delta().unwrap_or_default() / (self.view.zoom * per);
            let (wide, values) = note_sized(per, to);
            if let Some(n) = self.joined.edit().node_mut(node.id) {
                if n.kind == Kind::Note {
                    n.width = wide;
                    n.values = values.to_vec();
                } else {
                    n.width = ((to.x * per).round() as i32).max(WIDTHS[0]).min(WIDTHS[1]);
                }
            }
        } else if let Some((whole, last)) = moved {
            let step = |v: egui::Vec2| (self.from_view(v) / self.view.zoom).round();
            // Counted from the press, so slow drags lose no part of a pixel.
            let by = step(whole) - step(whole - last);
            let by = [by.x as i32, by.y as i32];
            if self.board.sel.nodes.set.contains(&node.id) {
                self.move_picked(by, self.canvases.cur);
            } else if let Some(n) = self.joined.edit().node_mut(node.id) {
                n.at = [n.at[0] + by[0], n.at[1] + by[1]];
            }
        }
        sized || moved.is_some()
    }

    fn node_body(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, node: &Node, room: ERect, k: f32) {
        if node.kind == Kind::Note {
            return self.note_body(ui, painter, node, room, k);
        }
        if node.kind == Kind::Layers && self.joined.links.listed(node.id).is_some() {
            return self.layers_body(ui, painter, node, k);
        }
        let line = |at: Pos2, align: egui::Align2, words: &str, ink: Color32, wide: f32| {
            theme::text_fit(painter, at, align, words, font(text::SMALL, k), ink, wide, false);
        };
        let mut swatches: Vec<(ERect, [u8; 3], Option<f32>)> = vec![];
        let changes = node.kind == Kind::Palette || node.has_own();
        // What each colour was in the picture, for a node that changes them.
        let began = self.joined.nodes.own(node.id).map_or_else(Vec::new, |own| own.began().to_vec());
        match self.joined.nodes.made(node.id) {
            None => line(room.center(), egui::Align2::CENTER_CENTER, self.joined.nodes.says(node), theme::TEXT_MUTED, room.width()),
            Some(Made::Colours(colours)) => {
                share_bar(painter, ERect::from_min_size(room.min, vec2(room.width(), BAR * k)), colours);
                let cell = vec2(room.width() / SWATCHES_ACROSS as f32, SWATCH * k);
                let top = room.top() + (BAR + PAD) * k;
                for (n, (c, share)) in colours.iter().enumerate() {
                    let at = pos2(room.left() + (n % SWATCHES_ACROSS) as f32 * cell.x, top + (n / SWATCHES_ACROSS) as f32 * cell.y);
                    swatches.push((ERect::from_min_size(at, cell).shrink(k), *c, Some(*share)));
                }
            }
            Some(Made::Ramps(ramps)) => {
                for (row, ramp) in ramps.iter().enumerate() {
                    let cell = vec2(room.width() / ramp.len() as f32, RAMP_ROW * k);
                    let at = room.min + vec2(0.0, row as f32 * cell.y);
                    let of =
                        |(n, c): (usize, &[u8; 3])| (ERect::from_min_size(at + vec2(n as f32 * cell.x, 0.0), cell).shrink(k), *c, None);
                    swatches.extend(ramp.iter().enumerate().map(of));
                }
            }
            Some(Made::Match(all)) => {
                for (row, m) in all.iter().enumerate() {
                    let top = room.top() + row as f32 * MATCH_ROW * k;
                    let middle = top + LINE * 0.5 * k;
                    let percent = format!("{:.0}%", m.close * 100.0);
                    let said = if row == 0 { "Reference" } else { percent.as_str() };
                    line(pos2(room.right(), middle), egui::Align2::RIGHT_CENTER, said, theme::TEXT_SECONDARY, room.width() * 0.5);
                    line(pos2(room.left(), middle), egui::Align2::LEFT_CENTER, &m.name, theme::TEXT, room.width() * 0.5);
                    let bar = ERect::from_min_size(pos2(room.left(), top + LINE * k), vec2(room.width(), BAR * k));
                    share_bar(painter, bar, &m.colours);
                }
            }
            Some(Made::Picture(img, shares)) => {
                let shown = vec2(room.width(), room.width() * img.h as f32 / img.w.max(1) as f32);
                let at = ERect::from_min_size(room.min, shown);
                if let Some(t) = self.joined.nodes.texture(node.id) {
                    let whole = ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    checks(painter, at);
                    painter.image(t.id(), at, whole, theme::NO_TINT);
                }
                if let Some(own) = self.joined.nodes.own(node.id) {
                    let (across, high) = own_grid(own.colours.len());
                    let cell = vec2(room.width() / across as f32, high * k);
                    for (n, c) in own.colours.iter().enumerate() {
                        let by = vec2((n % across) as f32 * cell.x, PAD * k + (n / across) as f32 * cell.y);
                        swatches.push((ERect::from_min_size(at.left_bottom() + by, cell).shrink(k), *c, None));
                    }
                }
                if let Some([dark, middle, light]) = shares.map(|s| s.map(|v| (v * 100.0).round())) {
                    let said = format!("Dark {dark}%   Middle {middle}%   Light {light}%");
                    line(
                        pos2(room.center().x, at.bottom() + PAD * k + LINE * 0.5 * k),
                        egui::Align2::CENTER_CENTER,
                        &said,
                        theme::TEXT,
                        room.width(),
                    );
                }
            }
            Some(Made::Compare(_)) => {
                if let Some(t) = self.joined.nodes.texture(node.id) {
                    self.compare_body(ui, painter, node, room, t.id(), k);
                }
            }
            Some(Made::Facts(lines)) => {
                for (row, said) in lines.iter().enumerate() {
                    let y = room.top() + (row as f32 + 0.5) * LINE * k;
                    line(pos2(room.left(), y), egui::Align2::LEFT_CENTER, said, theme::TEXT, room.width());
                }
            }
            Some(Made::Print(lines)) => {
                for (row, f) in lines.iter().enumerate() {
                    let y = room.top() + (row as f32 + 0.5) * LINE * k;
                    let mark = theme::size::BADGE * k;
                    let (icon, ink) = if f.good { ("check", theme::SUCCESS) } else { ("warning", theme::WARNING) };
                    theme::glyph_sized(painter, icon, pos2(room.left() + mark * 0.5, y), ink, mark);
                    let left = room.left() + mark + PAD * 0.5 * k;
                    line(pos2(left, y), egui::Align2::LEFT_CENTER, &f.text, theme::TEXT, room.right() - left);
                }
            }
        }
        for (n, (r, c, share)) in swatches.into_iter().enumerate() {
            painter.rect_filled(r, 2.0 * k, solid(c));
            let was = began.get(n).filter(|was| **was != c);
            if let Some(was) = was {
                let side = r.height() * WAS;
                let corner = vec![r.min, r.min + vec2(side, 0.0), r.min + vec2(0.0, side)];
                painter.add(egui::Shape::convex_polygon(corner, solid(*was), EStroke::NONE));
            }
            let spot = r.intersect(self.view.canvas_rect);
            // At any zoom the swatch is still big enough to hit: no need to zoom in for it (QA-0296).
            if spot.width().min(spot.height()) < LEAST_SWATCH {
                continue;
            }
            let hex = crate::util::color::rgb_hex(c);
            let resp = ui.interact(spot, egui::Id::unique(("paint_board_swatch", node.id, n)), Sense::click());
            let how = if changes {
                "Click to change it, Alt+click to paint with it, right-click for the second colour"
            } else {
                "Click to paint with it, right-click for the second colour"
            };
            let part = share.map_or(String::new(), |s| format!(", {:.0}% of the picture", s * 100.0));
            let part = was.map_or(part, |was| format!(", was {}", crate::util::color::rgb_hex(*was)));
            let resp = theme::kit::name(ui, resp, &format!("{} {hex}", if changes { "Change" } else { "Paint with" }))
                .on_hover_text(format!("{hex}{part}\n{how}"));
            if resp.hovered() {
                painter.rect_stroke(r, 2.0 * k, EStroke::new(1.5, theme::SELECTED_EDGE), egui::StrokeKind::Inside);
            }
            let paints = resp.clicked() && (!changes || ui.input(|i| i.modifiers.alt));
            if paints {
                self.set_color(1, c);
            } else if resp.secondary_clicked() {
                self.set_color(2, c);
            }
            // Not on the Alt+click itself, or the picker would open too.
            if changes && !paints {
                self.palette_swatch(ui, node, n, &resp, c);
            }
        }
    }

    /// The picker of colour `n` of a node whose colours are changed in it. One that is changed keeps them from then on.
    fn palette_swatch(&mut self, ui: &mut egui::Ui, node: &Node, n: usize, swatch: &egui::Response, shown: [u8; 3]) {
        // What it shows is worked out beside the window, too late for a colour that is being dragged.
        let now = self.joined.nodes.slots(node);
        let was = now.as_ref().and_then(|s| s.colours.get(n)).copied().unwrap_or(shown);
        let mut c = was;
        if !crate::ui::colour::change_at_once(ui, swatch, &mut c) {
            return;
        }
        if let Some(to) = now.and_then(|s| s.with_colour(n, c))
            && let Some(node) = self.joined.edit().node_mut(node.id)
        {
            node.hold(to);
        }
    }

    /// The colour of each colour dot of Flat colours, beside it; only an edge for one that is gone.
    fn ink_swatches(&self, ui: &mut egui::Ui, painter: &egui::Painter, node: &Node, k: f32) {
        let found = self.joined.nodes.inks(node.id).map(|i| i.found.as_slice());
        let end = End::Node(node.id);
        for dot in self.joined.dots.iter().filter(|d| d.end == end && d.way.goes_out()) {
            let Some(c) = self.ink_of(end, dot.dot) else { continue };
            let size = vec2(INK[0], INK[1]) * k;
            let middle = dot.at - dot.out * (PAD * k + size.x * 0.5);
            let r = ERect::from_center_size(middle, size);
            let there = found.is_none_or(|f| f.contains(&c));
            colour::swatch(painter, r, there.then(|| colour::opaque(c)));
            let spot = r.intersect(self.view.canvas_rect);
            if spot.is_positive() && k >= WORKS_FROM {
                let hex = crate::util::color::rgb_hex(c);
                let said = if there { hex } else { format!("{hex}, no longer scribbled") };
                let resp = ui.interact(spot, egui::Id::unique(("paint_board_ink", node.id, dot.dot)), Sense::hover());
                theme::kit::name(ui, resp, &said).on_hover_text(said);
            }
        }
    }
    /// The first picture left of the line and the second right of it. The line goes where it is dragged.
    fn compare_body(&self, ui: &mut egui::Ui, painter: &egui::Painter, node: &Node, room: ERect, texture: egui::TextureId, k: f32) {
        let id = egui::Id::unique(("paint_board_compare", node.id));
        let mut at = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.5);
        let line = |at: f32| room.left() + room.width() * at;
        let grip =
            ERect::from_center_size(pos2(line(at), room.center().y), vec2(LINE_GRIP, room.height())).intersect(self.view.canvas_rect);
        if grip.is_positive() && k >= WORKS_FROM {
            let resp = ui.interact(grip, id, Sense::drag());
            let resp = theme::kit::name(ui, resp, "The line between the two pictures").on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            let resp = resp.on_hover_text("Drag to show more of one picture");
            if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged()) {
                at = ((p.x - room.left()) / room.width().max(1.0)).max(0.0).min(1.0);
                ui.data_mut(|d| d.insert_temp(id, at));
            }
        }
        checks(painter, room);
        let part = |from: f32, to: f32, top: f32| {
            let shown = ERect::from_min_max(pos2(line(from), room.top()), pos2(line(to), room.bottom()));
            painter.image(texture, shown, ERect::from_min_max(pos2(from, top), pos2(to, top + 0.5)), theme::NO_TINT);
        };
        part(0.0, at, 0.0);
        part(at, 1.0, 0.5);
        painter.vline(line(at), room.y_range(), EStroke::new(2.0, theme::SELECTED_EDGE));
        painter.circle(pos2(line(at), room.center().y), PAD * 0.5 * k, theme::DOCK, EStroke::new(2.0, theme::SELECTED_EDGE));
    }

    fn note_body(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, node: &Node, room: ERect, k: f32) {
        let font = egui::FontId::proportional(text::BODY * k);
        let writing = self.joined.writing == Some(node.id);
        let (words, ink) =
            if node.text.is_empty() { (node.kind.spec().wants, theme::TEXT_MUTED) } else { (node.text.as_str(), theme::TEXT) };
        let laid = painter.layout(words.to_string(), font.clone(), ink, room.width());
        // The node is as tall as its words, from the next frame on.
        let tall = laid.size().y / k.max(f32::EPSILON);
        if self.joined.forms.insert(node.id, tall).is_none_or(|was| (was - tall).abs() > 0.5) {
            ui.ctx().request_repaint();
        }
        if !writing {
            painter.with_clip_rect(room.intersect(self.view.canvas_rect)).galley(room.min, laid, ink);
            return;
        }
        let mut words = node.text.clone();
        let id = egui::Id::unique(("paint_board_note", node.id));
        // The words are written where and as large as they are shown, so the field never leaves the node.
        let field = theme::kit::TextEdit::multiline(&mut words)
            .id(id)
            .font(font)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_rows(1)
            .desired_width(room.width())
            .hint_text(node.kind.spec().wants);
        let resp = ui.put(room, field);
        let resp = theme::kit::name(ui, resp, "Note");
        if words != node.text
            && let Some(n) = self.joined.edit().node_mut(node.id)
        {
            n.text = words;
        }
        if resp.lost_focus() {
            self.joined.writing = None;
        } else if !resp.has_focus() {
            resp.request_focus();
        }
    }

    /// The layers of a Layers node as a list, each at its dot. A folder opens in place.
    fn layers_body(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, node: &Node, k: f32) {
        let rect = self.node_rect(node);
        let canvas = self.joined.links.listed(node.id).unwrap_or_default();
        let mut fold = None;
        for dot in self.joined.dots.iter().filter(|d| d.end == End::Node(node.id) && d.way.goes_out() && !d.inside) {
            let row = dot.dot.layer().and_then(|uid| self.row(canvas, uid));
            let left = rect.left() + (PAD + row.map_or(0, |r| r.depth) as f32 * INDENT) * k;
            let icon = theme::size::ICON * k;
            if let Some(r) = row.filter(|r| r.folder && !open(unit(rect))) {
                let shown = if node.open.contains(&r.uid) { "down" } else { "right" };
                theme::glyph_sized(painter, shown, pos2(left + icon * 0.5, dot.at.y), theme::TEXT_SECONDARY, icon);
            } else if let Some(r) = row.filter(|r| r.folder) {
                let spot = ERect::from_center_size(pos2(left + icon * 0.5, dot.at.y), egui::Vec2::splat(ROW * k));
                let spot = spot.intersect(self.view.canvas_rect);
                let resp = ui.interact(spot, egui::Id::unique(("paint_board_node_fold", node.id, r.uid)), Sense::click());
                let shown = node.open.contains(&r.uid);
                let tip = if shown { "Close this folder" } else { "Open this folder" };
                let resp = theme::kit::name(ui, resp, tip).on_hover_text(tip);
                let shade = if resp.hovered() { theme::TEXT } else { theme::TEXT_SECONDARY };
                theme::glyph_sized(painter, if shown { "down" } else { "right" }, spot.center(), shade, icon);
                if resp.clicked() {
                    fold = Some(r.uid);
                }
            }
            let at = pos2(left + icon + PAD * 0.5 * k, dot.at.y);
            // A hidden layer gives an empty picture.
            let ink = if row.is_some_and(|r| r.shown) { theme::TEXT } else { theme::TEXT_MUTED };
            let name = row.map_or(super::dots_ui::GONE, |r| r.name.as_str());
            theme::text_fit(painter, at, egui::Align2::LEFT_CENTER, name, font(text::SMALL, k), ink, rect.right() - at.x - PAD * k, false);
        }
        // How a node lists its layers is no step to undo.
        if let Some((uid, n)) = fold.and_then(|uid| Some((uid, self.joined.links.node_mut(node.id)?))) {
            match n.open.iter().position(|o| *o == uid) {
                Some(at) => _ = n.open.remove(at),
                None => n.open.push(uid),
            }
        }
    }

    /// The eye of a node's title, which puts its preview away or brings it back (QA-0286); with the node picked, those
    /// of all picked nodes.
    fn eye_button(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, node: &Node, rect: ERect, k: f32) {
        let picked = &self.board.sel.nodes.set;
        let have = |id: &&u32| self.joined.links.node(**id).is_some_and(|n| n.kind.has_preview());
        let previews = if picked.contains(&node.id) { picked.iter().filter(have).count() } else { 1 };
        let shown = if node.folded { "Show" } else { "Hide" };
        let words = if previews > 1 { format!("{shown} {previews} previews") } else { format!("{shown} preview") };
        // The icon says how the preview is now, as on `theme::eye_toggle`.
        let (glyph, ink) = if node.folded { ("eye_off", theme::TEXT_MUTED) } else { ("eye", theme::TEXT_SECONDARY) };
        let named = format!("{words} of this {} node", node.label().to_lowercase());
        let id = egui::Id::unique(("paint_board_node_eye", node.id));
        // At any zoom: it is the only way to the preview, and a zoomed out board is where one is tidied.
        let button = title_button(ui, painter, rect, k, self.view.canvas_rect, 1.0, (true, ink), (id, glyph, &named, &words));
        if button.is_some_and(|b| b.clicked()) {
            self.take_node(node.id, false);
            self.fold_picked(!node.folded);
        }
    }

    /// The rows of a node's menu; true when the node is to go.
    fn node_menu(&mut self, ui: &mut egui::Ui, node: &Node) -> bool {
        let wants = node.wants();
        if node.kind == Kind::Note && menu::item(ui, "edit", "Edit note").clicked() {
            self.joined.writing = Some(node.id);
            ui.close();
        }
        let gives = |what: Carries| node.kind.gives().iter().any(|g| g.what == what);
        if gives(Carries::Picture) {
            let ready = matches!(self.joined.nodes.made(node.id), Some(Made::Picture(..)));
            if menu::item_if(ui, ready, "plus", "Make a canvas of it").on_disabled_hover_text(wants).clicked() {
                self.joined.wanted.push(Want::Copy(node.id));
                ui.close();
            }
        }
        if node.has_own() {
            let off = match self.joined.nodes.own(node.id) {
                Some(_) if node.slots.is_some() => None,
                Some(_) => Some("These are the picture's own colours"),
                None if self.joined.nodes.made(node.id).is_some() => Some("A wired palette gives the colours"),
                None => Some(wants),
            };
            let back = menu::item_if(ui, off.is_none(), "reset", "Reset colours");
            if back.on_disabled_hover_text(off.unwrap_or_default()).clicked() {
                if let Some(n) = self.joined.edit().node_mut(node.id) {
                    n.slots = None;
                }
                ui.close();
            }
        }
        if gives(Carries::Colours) {
            let colours = self.joined.nodes.colours(node.id);
            if node.kind == Kind::Palette {
                let take = menu::item_if(ui, !self.col.palette.is_empty(), "import", "Take Paint's palette");
                if take.on_disabled_hover_text("Paint's palette is empty").clicked() {
                    let to = node.slots.as_ref().filter(|_| node.holds()).and_then(|h| h.placed(&self.col.palette));
                    if let Some(n) = self.joined.edit().node_mut(node.id) {
                        n.hold(to.unwrap_or_else(|| Slots::of(&self.col.palette)));
                    }
                    ui.close();
                }
            }
            if menu::item_if(ui, !colours.is_empty(), "apply", "Use as palette").on_disabled_hover_text(wants).clicked() {
                self.joined.wanted.push(Want::Palette(colours));
                ui.close();
            }
        }
        if node.kind == Kind::Note || gives(Carries::Picture) || gives(Carries::Colours) {
            ui.separator();
        }
        let picked = &self.board.sel.nodes;
        let many = if picked.set.contains(&node.id) { picked.set.len() } else { 1 };
        let both =
            if picked.set.contains(&node.id) && !self.board.sel.canvases.is_empty() { many + self.board.sel.canvases.len() } else { 0 };
        let grouped = match (both, many) {
            (0, 1) => "Group node".to_string(),
            (0, _) => pl(format!("Group {many} node(s)")),
            _ => format!("Group {both} picked"),
        };
        let keys = actions::keys(&actions::GROUP_NODES);
        if menu::item(ui, "group", &format!("{grouped}  {keys}")).clicked() {
            self.take_node(node.id, false);
            self.group_picked();
            ui.close();
        }
        let copies = if many > 1 { pl(format!("Duplicate {many} node(s)")) } else { "Duplicate node".to_string() };
        if menu::item(ui, "duplicate", &copies).clicked() {
            self.take_node(node.id, false);
            self.duplicate_picked();
            ui.close();
        }
        let delete = if many > 1 { pl(format!("Delete {many} node(s)")) } else { "Delete node".to_string() };
        if menu::item(ui, "delete", &delete).clicked() {
            ui.close();
            return true;
        }
        false
    }
}

/// How many of `count` colours of its own a node shows in a row, and how high a row is.
fn own_grid(count: usize) -> (usize, f32) {
    if count > FEW { (SWATCHES_ACROSS * 2, SWATCH * 0.5) } else { (count.clamp(1, SWATCHES_ACROSS), SWATCH) }
}

/// What shows through a picture where it is clear.
pub(super) fn checks(painter: &egui::Painter, room: ERect) {
    crate::ui::canvas2d::checker_with(painter, room, room.width() / CHECKS, theme::CONTROL, theme::DOCK);
}

/// Colours side by side, each as wide as its share.
fn share_bar(painter: &egui::Painter, bar: ERect, colours: &nodes::Shares) {
    let all: f32 = colours.iter().map(|c| c.1).sum::<f32>().max(f32::EPSILON);
    let mut x = bar.left();
    for (c, share) in colours {
        let next = x + bar.width() * share / all;
        painter.rect_filled(ERect::from_min_max(pos2(x, bar.top()), pos2(next, bar.bottom())), 0.0, solid(*c));
        x = next;
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/nodes_ui/tests.rs"]
mod tests;
