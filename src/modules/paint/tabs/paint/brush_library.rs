//! The brush library window (QA-0191): every brush in big tiles drawn at its own size, by category, with search,
//! favourites and drag to reorder. The order and favourites are the shared `library::Shelf`.
use super::Paint;
use super::brush_panel::{FAVOURITES, MINE};
use super::tools::Tool;
use crate::gfx::brush::{kiln, library, model::Brush};
use crate::theme::size;
use eframe::egui::{self, Color32, Rect, Sense, pos2, vec2};
use std::collections::HashSet;

/// The most height the category list takes over the brushes in a narrow dock.
const CATEGORIES_MAX_H: f32 = 160.0;
const CATEGORY_W: f32 = 180.0;
const SEARCH_W: f32 = 220.0;
/// A tile's sample stroke, in pixels: tall enough for a 32 px brush at its own size.
const TILE_PREVIEW: [usize; 2] = [224, 44];
const TILE_SIZE_MAX: f32 = 32.0;
const TILE_MIN_W: f32 = 200.0;
const TILE_NAME_H: f32 = 24.0;
const LIST_PREVIEW: [usize; 2] = [120, 24];
const LIST_SIZE_MAX: f32 = 16.0;
/// Previews made per frame, so opening the library never stalls a frame on 60 strokes.
const PREVIEWS_PER_FRAME: usize = 4;
const ROUND: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Category {
    Favourites,
    Mine,
    Group(&'static str),
}

impl Category {
    fn name(self) -> &'static str {
        match self {
            Category::Favourites => FAVOURITES,
            Category::Mine => MINE,
            Category::Group(g) => g,
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Category::Favourites => "star",
            Category::Mine => "folder",
            Category::Group(g) => group_icon(g),
        }
    }

    fn tint(self) -> Color32 {
        match self {
            Category::Favourites => crate::theme::GROUP_3,
            Category::Mine => crate::theme::GROUP_2,
            Category::Group(_) => crate::theme::GROUP_1,
        }
    }
}

fn group_icon(group: &str) -> &'static str {
    match group {
        "Ink" => "pen",
        "Pencil" => "pencil",
        "Airbrush and markers" => "scatter",
        "Calligraphy" => "nib",
        "Tilt" => "tilt",
        "Wet" => "liquid",
        "Textured" => "patterns",
        _ => "brush",
    }
}

fn categories() -> Vec<Category> {
    [Category::Favourites, Category::Mine].into_iter().chain(kiln::GROUPS.iter().map(|g| Category::Group(g))).collect()
}

/// Whether `b` belongs in `cat`; `mine` are the uuids of the painter's own brushes.
fn in_category(b: &Brush, cat: Category, shelf: &library::Shelf, mine: &HashSet<String>) -> bool {
    match cat {
        Category::Favourites => shelf.is_favourite(&b.uuid),
        Category::Mine => mine.contains(&b.uuid),
        Category::Group(g) => !mine.contains(&b.uuid) && b.group == g,
    }
}

/// The window's state while it is open.
pub(super) struct View {
    category: Category,
    query: String,
    grid: bool,
}

impl Default for View {
    fn default() -> Self {
        View { category: Category::Group(kiln::GROUPS[0]), query: String::new(), grid: true }
    }
}

/// What a tile asked for this frame.
enum Act {
    Pick(Brush),
    Star(String),
    Move(usize, usize),
}

#[derive(Clone, Copy)]
struct TileDrag(usize);

impl Paint {
    /// The Brushes dock's Library tab (QA-0191, mockup Main: a tab beside Brushes, not a window): search, list or
    /// tiles, the categories over the brushes, favourites and drag to reorder.
    pub(super) fn library_page(&mut self, ui: &mut egui::Ui) {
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
        let mut act = None;
        header(ui, &mut view, all.len());
        let body_h = (ui.available_height() - size::FOOTER - size::GAP_S).max(size::ROW);
        if ui.available_width() >= CATEGORY_W * 2.5 {
            ui.horizontal_top(|ui| {
                ui.allocate_ui(vec2(CATEGORY_W, body_h), |ui| {
                    ui.set_min_size(vec2(CATEGORY_W, body_h));
                    category_list(ui, &mut view, &all, &shelf, &mine, searching);
                });
                ui.separator();
                ui.allocate_ui(vec2(ui.available_width(), body_h), |ui| {
                    ui.set_min_height(body_h);
                    act = self.tiles(ui, &view, &shown, searching);
                });
            });
        } else {
            // A narrow dock: the categories above the brushes.
            let cats_h = (body_h * 0.35).clamp(size::ROW * 2.0, CATEGORIES_MAX_H);
            egui::ScrollArea::vertical().id_salt("paint_library_cats").max_height(cats_h).show(ui, |ui| {
                category_list(ui, &mut view, &all, &shelf, &mine, searching);
            });
            ui.separator();
            ui.allocate_ui(vec2(ui.available_width(), (body_h - cats_h).max(size::ROW)), |ui| {
                act = self.tiles(ui, &view, &shown, searching);
            });
        }
        self.brush_footer(ui, false);
        if let Some(e) = &self.brush_error {
            ui.label(egui::RichText::new(e).color(crate::theme::DANGER));
        }
        let ids: Vec<String> = shown.iter().map(|b| b.uuid.clone()).collect();
        match act {
            Some(Act::Pick(b)) => {
                self.brushes_mine.armed = None;
                self.pick_brush(b);
                self.tool = Tool::Brush;
            }
            Some(Act::Star(uuid)) => {
                self.brush_shelf.toggle_favourite(&uuid);
                self.keep_shelf();
            }
            Some(Act::Move(from, to)) => {
                self.brush_shelf.move_to(&ids, from, to);
                self.keep_shelf();
            }
            None => {}
        }
        self.brush_lib = Some(view);
    }

    fn keep_shelf(&mut self) {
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
            for (row, chunk) in shown.chunks(cols).enumerate() {
                ui.horizontal(|ui| {
                    for (col, b) in chunk.iter().enumerate() {
                        let k = row * cols + col;
                        let (rect, r) = ui.allocate_exact_size(vec2(tile_w, tile_h), Sense::click_and_drag());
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
                        let on = self.tool == Tool::Brush && self.opts.brush.uuid == b.uuid;
                        let star = self.brush_shelf.is_favourite(&b.uuid);
                        if let Some(a) = tile(ui, rect, &r, b, tex, on, star, view.grid) {
                            act = Some(a);
                        }
                        if !searching {
                            if r.drag_started() {
                                r.dnd_set_drag_payload(TileDrag(k));
                            }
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
        });
        act
    }
}

/// The header: title, search, grid or list, close. False when closed.
fn header(ui: &mut egui::Ui, view: &mut View, total: usize) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), size::HEADER), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        let (icon, _) = ui.allocate_exact_size(vec2(size::ICON, size::ICON), Sense::hover());
        crate::theme::glyph(ui.painter(), "brush", icon.center(), crate::theme::GROUP_1);
        ui.label(
            egui::RichText::new("Brush library")
                .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                .color(crate::theme::TEXT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut list = !view.grid;
            if crate::theme::icon_toggle(ui, &mut list, "rows", "Show brushes as a list").clicked() {
                view.grid = false;
            }
            let mut grid = view.grid;
            if crate::theme::icon_toggle(ui, &mut grid, "grid", "Show brushes as big tiles").clicked() {
                view.grid = true;
            }
            let room = (ui.available_width() - size::ICON - ui.spacing().item_spacing.x * 2.0).clamp(60.0, SEARCH_W);
            ui.add(
                egui::TextEdit::singleline(&mut view.query)
                    .id(egui::Id::unique("paint_library_search"))
                    .hint_text(format!("Search {total} brushes"))
                    .desired_width(room),
            );
            let (icon, _) = ui.allocate_exact_size(vec2(size::ICON, size::ICON), Sense::hover());
            crate::theme::glyph(ui.painter(), "search", icon.center(), crate::theme::TEXT_MUTED);
        });
    });
}

/// The categories with their counts; a click shows one and clears the search.
fn category_list(ui: &mut egui::Ui, view: &mut View, all: &[Brush], shelf: &library::Shelf, mine: &HashSet<String>, searching: bool) {
    ui.spacing_mut().item_spacing.y = 0.0;
    for cat in categories() {
        let n = all.iter().filter(|b| in_category(b, cat, shelf, mine)).count();
        let slot = crate::theme::selected_row_slot(ui);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), Sense::click());
        let current = !searching && view.category == cat;
        if current {
            crate::theme::selected_row_paint(ui, slot, rect);
        } else if r.hovered() {
            ui.painter().rect_filled(rect, ROUND, crate::theme::HOVER);
        }
        let p = ui.painter();
        let icon_at = pos2(rect.left() + size::INSET + size::ICON / 2.0, rect.center().y);
        crate::theme::glyph(p, cat.icon(), icon_at, cat.tint());
        let font = egui::FontId::proportional(crate::theme::text::BODY);
        let text_x = rect.left() + size::INSET + size::ICON + size::GAP_M;
        p.text(pos2(text_x, rect.center().y), egui::Align2::LEFT_CENTER, cat.name(), font, crate::theme::TEXT);
        let small = egui::FontId::proportional(crate::theme::text::SMALL);
        p.text(
            pos2(rect.right() - size::INSET, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            n.to_string(),
            small,
            crate::theme::TEXT_MUTED,
        );
        if r.on_hover_text(format!("Show the {n} brushes in {}", cat.name())).clicked() {
            view.category = cat;
            view.query.clear();
        }
    }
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
        let h = LIST_PREVIEW[1] as f32;
        Rect::from_min_size(pos2(rect.left() + inset, rect.center().y - h / 2.0), vec2(LIST_PREVIEW[0] as f32, h))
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
    p.text(name_at, egui::Align2::LEFT_CENTER, &b.name, font, crate::theme::TEXT);
    let star_rect = Rect::from_center_size(star_c, vec2(size::CONTROL, size::CONTROL));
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
