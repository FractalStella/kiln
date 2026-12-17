//! The brush library window (QA-0191): every brush in big tiles drawn at its own size, by category, with search,
//! favourites and drag to reorder. The order and favourites are the shared `library::Shelf`.
use super::Paint;
use super::brush_panel::{FAVOURITES, MINE};
use super::tools::Tool;
use crate::gfx::brush::{kiln, library, model::Brush};
use crate::theme::size;
use eframe::egui::{self, Rect, Sense, pos2, vec2};
use std::collections::HashSet;

/// The category drop-down in the header; the search field takes the rest of the row.
const CATEGORY_W: f32 = 112.0;
/// A tile's sample stroke, in pixels: tall enough for a 32 px brush at its own size.
const TILE_PREVIEW: [usize; 2] = [224, 44];
const TILE_SIZE_MAX: f32 = 32.0;
const TILE_MIN_W: f32 = 200.0;
const TILE_NAME_H: f32 = 24.0;
const LIST_PREVIEW: [usize; 2] = [120, 24];
const LIST_SIZE_MAX: f32 = 16.0;
/// A list row's sample takes at most this share of the row, so the name keeps room before the star.
const LIST_PREVIEW_SHARE: f32 = 0.45;
/// Previews made per frame, so opening the library never stalls a frame on 60 strokes.
const PREVIEWS_PER_FRAME: usize = 4;
const ROUND: f32 = 4.0;
/// How fast a dragged tile held at the list's top or bottom scrolls it, in points per second.
const AUTOSCROLL: f32 = 600.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Category {
    /// Every brush, in the dragged order.
    All,
    Favourites,
    Mine,
    Group(&'static str),
}

impl Category {
    fn name(self) -> &'static str {
        match self {
            Category::All => "All brushes",
            Category::Favourites => FAVOURITES,
            Category::Mine => MINE,
            Category::Group(g) => g,
        }
    }
}

fn categories() -> Vec<Category> {
    [Category::Favourites, Category::Mine].into_iter().chain(kiln::GROUPS.iter().map(|g| Category::Group(g))).collect()
}

/// Whether `b` belongs in `cat`; `mine` are the uuids of the painter's own brushes.
fn in_category(b: &Brush, cat: Category, shelf: &library::Shelf, mine: &HashSet<String>) -> bool {
    match cat {
        Category::All => true,
        Category::Favourites => shelf.is_favourite(&b.uuid),
        Category::Mine => mine.contains(&b.uuid),
        Category::Group(g) => !mine.contains(&b.uuid) && b.group == g,
    }
}

/// The dock's search, category and view.
pub(super) struct View {
    category: Category,
    query: String,
    grid: bool,
}

impl Default for View {
    fn default() -> Self {
        View { category: Category::All, query: String::new(), grid: false }
    }
}

/// What a tile asked for this frame.
enum Act {
    Pick(Brush),
    Star(String),
    Move(usize, usize),
}

/// A tile being dragged: its place in the list and its brush's uuid, which the tool column takes to pin it.
#[derive(Clone)]
pub(super) struct TileDrag(pub usize, pub String);

impl Paint {
    /// The Brushes dock: search and the category drop-down, then the brushes as tiles or a list, then the footer.
    pub(super) fn brush_panel(&mut self, ui: &mut egui::Ui) {
        let mut view = self.brush_lib.take().unwrap_or_default();
        self.refresh_mine();
        let all = self.all_brushes();
        let shelf = self.brush_shelf.clone();
        let mine = self.mine_ids();
        let searching = !view.query.trim().is_empty();
        let shown: Vec<Brush> = shelf
            .arrange(
                all.iter()
                    .filter(|b| if searching { library::matches(b, &view.query) } else { in_category(b, view.category, &shelf, &mine) })
                    .collect(),
            )
            .into_iter()
            .cloned()
            .collect();
        header(ui, &mut view, &all, &shelf, &mine);
        let error_room = if self.brush_error.is_some() { size::ROW } else { 0.0 };
        let body_h = (ui.available_height() - size::FOOTER - size::GAP_S - error_room).max(size::ROW);
        let mut act = None;
        ui.allocate_ui(vec2(ui.available_width(), body_h), |ui| {
            ui.set_min_height(body_h);
            act = self.tiles(ui, &view, &shown, searching);
        });
        self.brush_footer(ui);
        if let Some(e) = &self.brush_error {
            ui.label(egui::RichText::new(e).color(crate::theme::DANGER));
        }
        let ids: Vec<String> = shown.iter().map(|b| b.uuid.clone()).collect();
        let every: Vec<String> = shelf.arrange(all.iter().collect()).into_iter().map(|b| b.uuid.clone()).collect();
        match act {
            Some(Act::Pick(b)) => {
                self.brushes_mine.armed = None;
                self.pick_brush(b);
                self.tool = Self::tool_for(&self.opts.brush.uuid);
            }
            Some(Act::Star(uuid)) => {
                self.brush_shelf.toggle_favourite(&uuid);
                self.keep_shelf();
            }
            Some(Act::Move(from, to)) => {
                self.brush_shelf.move_to(&every, &ids, from, to);
                self.keep_shelf();
            }
            None => {}
        }
        self.brush_lib = Some(view);
    }

    pub(super) fn keep_shelf(&mut self) {
        self.brush_error = self.brush_shelf.save().err().map(|e| format!("Could not save the brush order: {e:#}"));
    }

    /// The tiles (or rows) of `shown`; a drag between them reorders, except in search results.
    fn tiles(&mut self, ui: &mut egui::Ui, view: &View, shown: &[Brush], searching: bool) -> Option<Act> {
        let ctx = ui.ctx().clone();
        let mut act = None;
        let mut budget = PREVIEWS_PER_FRAME;
        if shown.is_empty() {
            let rect = ui.available_rect_before_wrap();
            let (title, body) = match (searching, view.category) {
                (true, _) => ("No brush matches", "Try another word, or clear the search."),
                (false, Category::Favourites) => ("No favourites yet", "Click the star on a brush to keep it here."),
                (false, _) => ("No brushes here yet", "Save the current brush with the plus below."),
            };
            crate::theme::empty_state(ui, rect, title, body, &[]);
            return None;
        }
        egui::ScrollArea::vertical().id_salt("paint_library_tiles").auto_shrink([false, false]).show(ui, |ui| {
            let room = ui.available_width();
            let cols = if view.grid { ((room + size::GAP_M) / (TILE_MIN_W + size::GAP_M)).floor().max(1.0) as usize } else { 1 };
            let tile_w = (room - size::GAP_M * (cols - 1) as f32) / cols as f32;
            let tile_h = if view.grid { TILE_PREVIEW[1] as f32 + TILE_NAME_H + size::GAP_M } else { size::ROW_TALL };
            ui.spacing_mut().item_spacing = vec2(size::GAP_M, size::GAP_M);
            let dragging = !searching && egui::DragAndDrop::has_payload_of_type::<TileDrag>(&ctx);
            if dragging && let Some(p) = ctx.pointer_interact_pos() {
                // Held near the top or bottom of the list, a dragged tile scrolls it to reach the tiles out of view.
                let seen = ui.clip_rect();
                let speed = AUTOSCROLL * ctx.input(|i| i.stable_dt);
                let dy = if p.y < seen.top() + size::ROW {
                    speed
                } else if p.y > seen.bottom() - size::ROW {
                    -speed
                } else {
                    0.0
                };
                if dy != 0.0 && seen.x_range().contains(p.x) {
                    ui.scroll_with_delta_animation(vec2(0.0, dy), egui::style::ScrollAnimation::none());
                    ctx.request_repaint();
                }
            }
            let mut last = Rect::NOTHING;
            for (row, chunk) in shown.chunks(cols).enumerate() {
                ui.horizontal(|ui| {
                    for (col, b) in chunk.iter().enumerate() {
                        let k = row * cols + col;
                        let (rect, r) = ui.allocate_exact_size(vec2(tile_w, tile_h), Sense::click_and_drag());
                        last = rect;
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let preview = if view.grid { TILE_PREVIEW } else { LIST_PREVIEW };
                        let max = if view.grid { TILE_SIZE_MAX } else { LIST_SIZE_MAX };
                        let tex = match self.brush_preview_cached(b, preview) {
                            Some(t) => Some(t),
                            None if budget > 0 => {
                                budget -= 1;
                                Some(self.brush_preview_sized(&ctx, b, preview, max))
                            }
                            None => {
                                ctx.request_repaint();
                                None
                            }
                        };
                        let on = self.tool == Self::tool_for(&b.uuid) && self.opts.brush.uuid == b.uuid;
                        let star = self.brush_shelf.is_favourite(&b.uuid);
                        if let Some(a) = tile(ui, rect, &r, b, tex, on, star, view.grid) {
                            act = Some(a);
                        }
                        if r.drag_started() {
                            r.dnd_set_drag_payload(TileDrag(k, b.uuid.clone()));
                        }
                        if !searching {
                            if r.dnd_hover_payload::<TileDrag>().is_some_and(|d| d.0 != k) {
                                let x = if view.grid { rect.left() - size::GAP_M / 2.0 } else { rect.left() };
                                let line = if view.grid {
                                    [pos2(x, rect.top()), pos2(x, rect.bottom())]
                                } else {
                                    [pos2(rect.left(), rect.top()), pos2(rect.right(), rect.top())]
                                };
                                ui.painter().line_segment(line, egui::Stroke::new(size::SELECTED_EDGE, crate::theme::TEXT));
                            }
                            if let Some(d) = r.dnd_release_payload::<TileDrag>() {
                                let to = if d.0 < k { k - 1 } else { k };
                                act = Some(Act::Move(d.0, to));
                            }
                        }
                    }
                });
            }
            // Past the last tile: a drop there puts the brush at the end.
            if !searching {
                let (end, r) = ui.allocate_exact_size(vec2(room, size::ROW_TALL), Sense::hover());
                if r.dnd_hover_payload::<TileDrag>().is_some() {
                    let line = if view.grid && last.right() + tile_w <= end.right() {
                        let x = last.right() + size::GAP_M / 2.0;
                        [pos2(x, last.top()), pos2(x, last.bottom())]
                    } else {
                        let y = last.bottom() + size::GAP_M / 2.0;
                        [pos2(end.left(), y), pos2(end.right(), y)]
                    };
                    ui.painter().line_segment(line, egui::Stroke::new(size::SELECTED_EDGE, crate::theme::TEXT));
                }
                if let Some(d) = r.dnd_release_payload::<TileDrag>() {
                    act = Some(Act::Move(d.0, shown.len() - 1));
                }
            }
        });
        act
    }
}

/// The header row: the search field, the category drop-down with each category's count, and tiles or list.
fn header(ui: &mut egui::Ui, view: &mut View, all: &[Brush], shelf: &library::Shelf, mine: &HashSet<String>) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), size::HEADER), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        crate::theme::icon_toggle(ui, &mut view.grid, "grid", "Big tiles; off lists the brushes in rows");
        let count = |cat: Category| all.iter().filter(|b| in_category(b, cat, shelf, mine)).count();
        let mut cat = view.category;
        egui::ComboBox::from_id_salt("paint_brush_category").width(CATEGORY_W).selected_text(cat.name()).show_ui(ui, |ui| {
            for c in std::iter::once(Category::All).chain(categories()) {
                let n = count(c);
                ui.selectable_value(&mut cat, c, format!("{}  {n}", c.name()))
                    .on_hover_text(format!("Show the {n} brushes in {}", c.name()));
            }
        });
        if cat != view.category {
            view.category = cat;
            view.query.clear();
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let (icon, _) = ui.allocate_exact_size(vec2(size::ICON, size::ICON), Sense::hover());
            crate::theme::glyph(ui.painter(), "search", icon.center(), crate::theme::TEXT_MUTED);
            ui.add(
                egui::TextEdit::singleline(&mut view.query)
                    .id(egui::Id::unique("paint_library_search"))
                    // Short so it fits beside the category drop-down in a narrow dock; the tip says the rest.
                    .hint_text("Search")
                    .desired_width(ui.available_width()),
            )
            .on_hover_text(format!(
                "Search the {} brushes by name, group and note. {}",
                all.len(),
                super::brush_panel::LIBRARY_HINT
            ));
        });
    });
}

/// One tile (or list row): sample stroke on a dark well, name, and the favourite star.
#[allow(clippy::too_many_arguments)]
fn tile(
    ui: &mut egui::Ui,
    rect: Rect,
    r: &egui::Response,
    b: &Brush,
    tex: Option<egui::TextureHandle>,
    on: bool,
    star: bool,
    grid: bool,
) -> Option<Act> {
    let p = ui.painter();
    let fill = if on {
        crate::theme::SELECTED
    } else if r.hovered() {
        crate::theme::HOVER
    } else {
        crate::theme::CONTROL
    };
    p.rect_filled(rect, ROUND, fill);
    if on {
        p.rect_stroke(rect, ROUND, egui::Stroke::new(crate::theme::BORDER_WIDTH, crate::theme::TEXT_SECONDARY), egui::StrokeKind::Inside);
    }
    let inset = size::GAP_S;
    let well = if grid {
        Rect::from_min_size(rect.min + vec2(inset, inset), vec2(rect.width() - 2.0 * inset, TILE_PREVIEW[1] as f32))
    } else {
        let (w, h) = ((LIST_PREVIEW[0] as f32).min(rect.width() * LIST_PREVIEW_SHARE), LIST_PREVIEW[1] as f32);
        Rect::from_min_size(pos2(rect.left() + inset, rect.center().y - h / 2.0), vec2(w, h))
    };
    p.rect_filled(well, ROUND, crate::theme::FIELD);
    if let Some(t) = tex {
        let s = t.size_vec2();
        let img = Rect::from_center_size(well.center(), vec2(s.x.min(well.width()), s.y.min(well.height())));
        p.image(t.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
    }
    let font = egui::FontId::proportional(crate::theme::text::BODY);
    let (name_at, star_c) = if grid {
        let y = well.bottom() + TILE_NAME_H / 2.0 + inset / 2.0;
        (pos2(rect.left() + size::INSET, y), pos2(rect.right() - size::INSET - size::ICON / 2.0, y))
    } else {
        (pos2(well.right() + size::GAP_L, rect.center().y), pos2(rect.right() - size::INSET - size::ICON / 2.0, rect.center().y))
    };
    let star_rect = Rect::from_center_size(star_c, vec2(size::CONTROL, size::CONTROL));
    // The name stops a gap before the star instead of running under it.
    let name = crate::theme::elide(p, &b.name, &font, star_rect.left() - size::GAP_M - name_at.x, false);
    p.text(name_at, egui::Align2::LEFT_CENTER, name, font, crate::theme::TEXT);
    let s = ui.interact(star_rect, r.id.with("star"), Sense::click());
    let tint = if star {
        crate::theme::GROUP_3
    } else if s.hovered() {
        crate::theme::TEXT_SECONDARY
    } else {
        crate::theme::a(crate::theme::TEXT_MUTED, STAR_OFF_ALPHA)
    };
    crate::theme::glyph(ui.painter(), "star", star_c, tint);
    let tip = if star { format!("Take {} out of Favourites", b.name) } else { format!("Keep {} in Favourites", b.name) };
    if s.on_hover_text(tip).clicked() {
        return Some(Act::Star(b.uuid.clone()));
    }
    let what = if b.note.is_empty() { "one of your brushes".to_string() } else { b.note.clone() };
    if r.clone().on_hover_text(format!("{}: {what}. {} px. Click to paint with it", b.name, b.vals.num("size"))).clicked() {
        return Some(Act::Pick(b.clone()));
    }
    None
}

/// The star of a brush that is not a favourite: faint, so the tiles stay quiet.
const STAR_OFF_ALPHA: u8 = 120;

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/brush_library/tests.rs"]
mod tests;
