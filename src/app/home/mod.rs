// Home: the screen Kiln opens on. This file draws the screen and returns what the user asked for as `Act`s;
// the shell applies them. Pure wall logic is in wall.rs, drawing helpers in paint.rs.
mod add;
mod column;
mod fit;
pub mod guide;
mod menu;
mod paint;
mod thumbs;
mod wall;

use crate::{hearth, suite, theme};
use eframe::egui::{self, Color32, Painter, Rect, Stroke, pos2, vec2};
use fit::*;
use menu::*;
use paint::*;
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};
pub use thumbs::thumb_path;
use thumbs::*;
use wall::*;
pub use wall::{History, PIN_MAX, WallState, ordered_groups, search_start};

// The Projects column: its width follows the window, and below NARROW it moves under the page.
const NARROW: f32 = 760.0;
/// Space kept between the page and its scrollbar.
const SIDE_GAP: f32 = 24.0;
/// The page never gets wider than this.
const PAGE_MAX: f32 = 1460.0;

pub enum Act {
    MoveGroup(&'static str, i32),
    SignIn,
    Pull,
    Widgets(Vec<String>),
    WelcomeSeen,
    SetPins(Vec<String>),
    Move(&'static suite::Module, &'static suite::Module),
    RemoveMany(Vec<&'static str>),
    Open(&'static suite::Module),
    OpenFile(&'static suite::Module, PathBuf),
    OpenCode(PathBuf, u32),
    Add(&'static suite::Module),
    Remove(&'static suite::Module),
    OpenDialog,
    Project(crate::workspace::Ask),
    Example(&'static suite::Module),
}

struct Spark {
    x: f32,
    born: f64,
    rise: f32,
    life: f32,
    sway: f32,
}
pub struct Home {
    pub group_order: Vec<String>,
    pub overview: crate::overview::Overview,
    pub hidden_widgets: Vec<String>,
    pub embers: bool,
    // Set by the shell: whether Ctrl+Z has a wall change to put back (shown on the empty wall).
    pub can_undo: bool,
    pub thumbs: Option<PathBuf>,
    pub pins: Option<Vec<String>>,
    drag: Option<&'static str>,
    arranging: bool,
    picked: Vec<&'static str>,
    // To do shows one row until asked for the rest.
    todo_all: bool,
    pub used: std::collections::BTreeMap<&'static str, usize>,
    /// The project's files are still being read for the first time, so `used` says nothing yet.
    pub counting: bool,
    sparks: Vec<Spark>,
    // Where this frame's page holds content: the pattern and sparks stay out of it.
    filled: Vec<Rect>,
    seed: u32,
    previews: Previews,
    pub(crate) adding: bool,
    pub workspace: crate::workspace::Workspace,
    add_find: String,
    pub guide: crate::home::guide::Guide,
    pub examples: Vec<&'static str>,
}

impl Default for Home {
    fn default() -> Self {
        Home {
            group_order: vec![],
            overview: Default::default(),
            hidden_widgets: vec![],
            embers: true,
            can_undo: false,
            thumbs: None,
            pins: None,
            drag: None,
            arranging: false,
            picked: vec![],
            todo_all: false,
            used: Default::default(),
            counting: false,
            sparks: vec![],
            filled: vec![],
            seed: 0x2545_F491,
            previews: Default::default(),
            adding: false,
            workspace: Default::default(),
            add_find: String::new(),
            guide: Default::default(),
            examples: vec![],
        }
    }
}

// The part of a Home column that holds content: `width` wide, as tall as what was laid out less the empty `tail`,
// with a margin so no line touches the text.
fn filled<R>(out: &egui::scroll_area::ScrollAreaOutput<R>, width: f32, tail: f32) -> Rect {
    let from = out.inner_rect.min - out.state.clamped_offset();
    let size = vec2(width, (out.content_size.y - tail).max(0.0));
    Rect::from_min_size(from, size).intersect(out.inner_rect).expand(CLEAR)
}
// More than a cut triangle can reach past its middle (two thirds of a backdrop piece).
const CLEAR: f32 = 24.0;

impl Home {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        wall: &[&'static suite::Module],
        recent: &[(SystemTime, PathBuf, &'static suite::Module)],
    ) -> Vec<Act> {
        // Decoration is drawn after the real content (docs/design.md): its places in the paint order are kept
        // first, so it still shows behind the page, and are filled once the page is done. Both keep to the empty areas.
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        let lines = theme::heat_lines_later(ui);
        crate::wallpaper::draw(ui, rect, "home");
        let sparks = p.add(egui::Shape::Noop);
        self.filled.clear();
        let acts = self.page(ui, wall, recent);
        let ctx = ui.ctx().clone();
        lines.fill(rect, 0.9, &self.filled);
        if self.embers {
            p.set(sparks, self.sparks(&ctx, rect));
        }
        acts
    }

    fn page(
        &mut self,
        ui: &mut egui::Ui,
        wall: &[&'static suite::Module],
        recent: &[(SystemTime, PathBuf, &'static suite::Module)],
    ) -> Vec<Act> {
        let mut acts = vec![];
        let ctx = ui.ctx().clone();
        let rect = ui.max_rect();
        let missing: Vec<&'static suite::Module> =
            suite::MODULES.iter().filter(|m| suite::built(m.id) && !suite::is_panel(m.id) && !wall.iter().any(|w| w.id == m.id)).collect();
        let hole = !missing.is_empty() || wall.is_empty();
        let used = self.used.clone();
        let in_project = self.workspace.active().is_some();
        if self.arranging && (wall.is_empty() || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            self.arranging = false;
            self.picked.clear();
        }
        // Adding modules and the guide are full pages in place of the wall, not windows over it.
        if self.adding || self.guide.open {
            let area = Rect::from_min_max(pos2(rect.left() + 24.0, rect.top() + 24.0), rect.max - vec2(24.0, 0.0));
            let aw: f32 = area.width().min(1240.0);
            let area = Rect::from_min_size(area.min + vec2(((area.width() - aw) * 0.5).max(0.0), 0.0), vec2(aw, area.height()));
            self.filled.push(area);
            if self.adding {
                self.add_page(ui, area, &missing, &mut acts);
                return acts;
            }
            let examples = std::mem::take(&mut self.examples);
            match self.guide.page(ui, area, &examples) {
                Some(crate::home::guide::Go::Open(m)) => acts.push(Act::Open(m)),
                Some(crate::home::guide::Go::Example(m)) => acts.push(Act::Example(m)),
                None => {}
            }
            self.examples = examples;
            return acts;
        }
        let side = (rect.width() >= NARROW).then(|| {
            let w = (rect.width() * 0.16).clamp(200.0, 310.0);
            Rect::from_min_max(rect.min, pos2(rect.left() + w, rect.bottom()))
        });
        if let Some(s) = side {
            ui.painter().rect_filled(s, 0.0, theme::chrome(theme::DOCK));
            self.filled.push(s);
            ui.scope_builder(egui::UiBuilder::new().max_rect(s.shrink2(vec2(12.0, 12.0))), |ui| {
                self.projects_column(ui, true, &mut acts);
            });
        }
        let left = side.map_or(rect.left(), |s| s.right());
        let area = Rect::from_min_max(pos2(left + 24.0, rect.top() + 12.0), rect.max - vec2(8.0, 0.0));
        // The page's content always stops short of its scrollbar (QA-0048).
        let aw = theme::beside_scrollbar(ui, area.width(), SIDE_GAP).min(PAGE_MAX);
        let area =
            Rect::from_min_size(area.min + vec2(((area.width() - SIDE_GAP - aw) * 0.5).max(0.0), 0.0), vec2(aw + SIDE_GAP, area.height()));
        let gap = 10.0f32;
        let on_wall: Vec<&str> = wall.iter().map(|m| m.id).collect();
        let pin_row = !wall.is_empty() && (wall.len() > PIN_MAX || self.pins.is_some());
        let pins: Vec<String> = if pin_row { shown_pins(self.pins.as_deref(), &on_wall) } else { vec![] };
        for (k, key) in
            [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6].into_iter().enumerate()
        {
            if let Some(m) = pins.get(k).and_then(|id| wall.iter().find(|m| m.id == id)) {
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)) {
                    acts.push(Act::Open(m));
                }
            }
        }
        if self.drag.is_some() && !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.drag = None;
        }
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let mut drops: Vec<(Rect, usize)> = vec![];
        // With nothing focused, Down steps into the tiles; the arrows then move between them.
        let mut into_wall = ui.memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
        let subtitle = |m: &suite::Module| -> String {
            if !in_project {
                return String::new();
            }
            match m.id {
                "team" => {
                    let n = crate::team::load().members.len();
                    if n == 1 { "1 person".into() } else { format!("{n} people") }
                }
                // Nothing is claimed until git has read the folder, or if it is no repository.
                "projects" => match self.overview.data.git.as_ref() {
                    Some(g) if g.dirty > 0 => crate::util::text::pl(format!("{} change(s)", g.dirty)),
                    Some(_) if crate::platform::git::ready() => "No changes".into(),
                    _ => String::new(),
                },
                _ => match used.get(suite::base_id(m.id)) {
                    Some(n) => file_count(*n),
                    // A module with no file type of its own has nothing to count.
                    None if self.counting || (m.ext.is_empty() && m.id != "engine") => String::new(),
                    None => "Not used yet".into(),
                },
            }
        };
        let subs: std::collections::BTreeMap<&str, String> = wall.iter().map(|m| (m.id, subtitle(m))).collect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            let out = egui::ScrollArea::vertical().id_salt("home_launcher").auto_shrink([false, false]).show(ui, |ui| {
                let q = ui.painter().clone();
                ui.set_width(aw);
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("What are you making?")
                        .font(egui::FontId::new(crate::theme::text::DISPLAY, theme::logo_font()))
                        .color(theme::TEXT),
                );
                if let Some(note) = self.workspace.active().and_then(|p| p.notes.lines().next()).filter(|n| !n.trim().is_empty()) {
                    ui.label(egui::RichText::new(note).small().color(theme::TEXT_MUTED));
                }
                ui.add_space(8.0);
                if in_project && self.overview.welcome.as_deref() == Some(self.overview.data.folder.as_path()) {
                    let mut dos = vec![];
                    let name = self.workspace.active().map_or_else(String::new, |p| p.about.name.clone());
                    self.overview.welcome_card(ui, aw, &name, &mut dos);
                    acts.extend(dos.into_iter().map(from_overview));
                    ui.add_space(8.0);
                }
                if wall.is_empty() {
                    let (rr, _) = ui.allocate_exact_size(vec2(aw, 240.0), egui::Sense::hover());
                    if missing.is_empty() {
                        theme::empty_state(ui, rr, "No modules are installed", "Install a Kiln module and it shows up here.", &[]);
                    } else {
                        let body = if self.can_undo {
                            "Add the modules you use and they show up here.\nCtrl+Z puts back what you just took off."
                        } else {
                            "Add the modules you use and they show up here."
                        };
                        if theme::empty_state(ui, rr, "Nothing on the wall yet", body, &["Add modules"]).is_some() {
                            self.adding = true;
                        }
                    }
                }
                if !wall.is_empty() {
                    ui.horizontal(|ui| {
                        heading(ui, &q, (aw - 170.0).max(80.0), if pin_row { "Pinned" } else { "Modules" });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !self.arranging
                                && crate::theme::btn(ui, "Arrange modules")
                                    .on_hover_text("Take several off the wall at once, or change their order")
                                    .clicked()
                            {
                                self.arranging = true;
                                self.picked.clear();
                            }
                        });
                    });
                }
                if pin_row {
                    // All six in a row only where their names and counts still fit.
                    let per: usize = if aw >= PIN_MAX as f32 * (PIN_LEAST_W + gap) - gap { PIN_MAX } else { 3 };
                    let slots = (pins.len() + 1).min(PIN_MAX);
                    let zone = grid(ui, aw, slots, per, TILE_H, gap);
                    for k in 0..slots {
                        let r = zone(k);
                        drops.push((r, k));
                        let over = self.drag.is_some() && pointer.is_some_and(|at| r.contains(at));
                        let Some(m) = pins.get(k).and_then(|id| wall.iter().copied().find(|m| m.id == id)) else {
                            slot(&q, r, over, if r.width() >= 130.0 { "Drag one here" } else { "Pin" });
                            continue;
                        };
                        let resp = ui.interact(r, ui.scope_id().with(("pin", m.id)), egui::Sense::click_and_drag());
                        if std::mem::take(&mut into_wall) {
                            resp.request_focus();
                        }
                        let hot = resp.hovered() || resp.has_focus() || over;
                        tile(&q, r, m, &subs[m.id], Some(k), hot, resp.is_pointer_button_down_on());
                        theme::focus_ring(ui, &resp);
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &format!("Pinned {}", m.title)));
                        if resp.clicked() {
                            acts.push(Act::Open(m));
                        }
                        if resp.drag_started() {
                            self.drag = Some(m.id);
                        }
                        module_menu(resp, m, recent, &pins, &mut acts);
                    }
                    ui.add_space(10.0);
                }
                if !wall.is_empty() && !self.arranging {
                    // A pinned module shows only in the pinned row; the rest follow their groups' order.
                    let rest: Vec<&'static suite::Module> = ordered_groups(&self.group_order)
                        .into_iter()
                        .flat_map(|g| wall.iter().copied().filter(move |m| m.group == g))
                        .filter(|m| !pins.iter().any(|p| p == m.id))
                        .collect();
                    let count = rest.len() + usize::from(hole);
                    if count > 0 {
                        if pin_row {
                            heading(ui, &q, aw, "More modules");
                        }
                        let per = (((aw + gap) / (140.0 + gap)).floor() as usize).clamp(2, 7);
                        let zone = grid(ui, aw, count, per, TILE_H, gap);
                        for (k, m) in rest.iter().copied().enumerate() {
                            let r = zone(k);
                            let resp = ui.interact(r, ui.scope_id().with(("brick", m.id)), egui::Sense::click_and_drag());
                            if std::mem::take(&mut into_wall) {
                                resp.request_focus();
                            }
                            if resp.gained_focus() {
                                resp.scroll_to_me(None);
                            }
                            let hot = resp.hovered() || resp.has_focus();
                            tile(&q, r, m, &subs[m.id], None, hot, resp.is_pointer_button_down_on());
                            theme::focus_ring(ui, &resp);
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &format!("{} {}", m.title, m.tagline)));
                            if resp.clicked() {
                                acts.push(Act::Open(m));
                            }
                            if resp.drag_started() && pin_row {
                                self.drag = Some(m.id);
                            }
                            module_menu(resp, m, recent, &pins, &mut acts);
                        }
                        if hole {
                            let r = zone(rest.len());
                            let resp = ui
                                .interact(r, ui.scope_id().with("hole"), egui::Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(if missing.is_empty() {
                                    "Every module is already on your wall".to_string()
                                } else {
                                    format!("{} more {} you can add", missing.len(), if missing.len() == 1 { "module" } else { "modules" })
                                });
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add module"));
                            slot(&q, r, resp.hovered(), "Add module");
                            theme::focus_ring(ui, &resp);
                            if resp.clicked() {
                                self.adding = true;
                            }
                        }
                        ui.add_space(10.0);
                    }
                }
                let ncols = (((aw + 12.0) / 182.0).floor() as usize).clamp(1, SHELVES.len());
                let cw = (aw - (ncols as f32 - 1.0) * 12.0) / ncols as f32;
                if !wall.is_empty() && self.arranging {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("Click to pick. Drag to reorder.").color(theme::TEXT_SECONDARY));
                        let n = self.picked.len();
                        let take = crate::theme::enabled_group(ui, n > 0, "Pick modules first", |ui| {
                            crate::theme::btn(ui, &format!("Take {n} off the wall"))
                        })
                        .inner;
                        if take.clicked() {
                            acts.push(Act::RemoveMany(std::mem::take(&mut self.picked)));
                        }
                        if crate::theme::btn(ui, "Pick all").clicked() {
                            self.picked = wall.iter().map(|m| m.id).collect();
                        }
                        if crate::theme::primary_button(ui, "", "Done", "").clicked() {
                            self.arranging = false;
                            self.picked.clear();
                        }
                    });
                    ui.add_space(8.0);
                    // A module always stays in its own group (it names it in suite.rs, and takes its colour).
                    let shelf = |m: &suite::Module| m.group;
                    let cols = columns(|g| wall.iter().filter(|m| shelf(m) == g).count(), ncols, &self.group_order);
                    let used_groups: Vec<&str> =
                        ordered_groups(&self.group_order).into_iter().filter(|g| wall.iter().any(|m| shelf(m) == *g)).collect();
                    let (first_group, last_group) = (used_groups.first().copied(), used_groups.last().copied());
                    let (rh, head_h, between) = (SHELF_ROW_H, SHELF_HEAD_H, SHELF_BETWEEN);
                    let counts: Vec<Vec<usize>> =
                        cols.iter().map(|c| c.iter().map(|g| wall.iter().filter(|m| shelf(m) == *g).count()).collect()).collect();
                    let tall = wall_height(&counts);
                    let (zone, _) = ui.allocate_exact_size(vec2(aw, tall), egui::Sense::hover());
                    for (ci, col) in cols.iter().enumerate() {
                        let x = zone.left() + ci as f32 * (cw + 12.0);
                        let mut y = zone.top();
                        for g in col {
                            let Some(label) = suite::group(g).map(|x| x.name) else { continue };
                            let tint = group_colour(g);
                            theme::text_fit(
                                &q,
                                pos2(x + 2.0, y + 9.0),
                                egui::Align2::LEFT_CENTER,
                                label,
                                egui::FontId::new(crate::theme::text::BODY, theme::logo_font()),
                                tint,
                                cw - if self.arranging { 52.0 } else { 4.0 },
                                false,
                            );
                            if self.arranging {
                                for (k, (glyph, step, tip)) in
                                    [("left", -1, "Move this group earlier"), ("right", 1, "Move this group later")].into_iter().enumerate()
                                {
                                    let b = Rect::from_min_size(pos2(x + cw - 44.0 + k as f32 * 22.0, y), vec2(20.0, 18.0));
                                    let at_end = if step < 0 { first_group == Some(*g) } else { last_group == Some(*g) };
                                    let hit = ui
                                        .interact(
                                            b,
                                            ui.scope_id().with(("shelf_move", *g, k)),
                                            if at_end { egui::Sense::hover() } else { egui::Sense::click() },
                                        )
                                        .on_hover_text(if at_end { "Already at this end" } else { tip });
                                    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{tip}: {label}")));
                                    q.rect_filled(b, 4.0, if hit.hovered() { theme::CONTROL } else { theme::DOCK });
                                    theme::glyph(&q, glyph, b.center(), if at_end { theme::TEXT_MUTED } else { theme::TEXT_SECONDARY });
                                    if hit.clicked() {
                                        acts.push(Act::MoveGroup(*g, step));
                                    }
                                }
                            }
                            q.rect_filled(Rect::from_min_size(pos2(x, y + 20.0), vec2(cw, 2.0)), 1.0, theme::a(tint, 150));
                            y += head_h;
                            for m in wall.iter().copied().filter(|m| shelf(m) == *g) {
                                let r = Rect::from_min_size(pos2(x, y), vec2(cw, rh));
                                y += SHELF_ROW_STEP;
                                let resp = ui.interact(r, ui.scope_id().with(("brick", m.id)), egui::Sense::click_and_drag());
                                if std::mem::take(&mut into_wall) {
                                    resp.request_focus();
                                }
                                if resp.gained_focus() {
                                    resp.scroll_to_me(None);
                                }
                                shelf_row(
                                    &q,
                                    r,
                                    m,
                                    resp.hovered() || resp.has_focus(),
                                    resp.is_pointer_button_down_on(),
                                    self.picked.contains(&m.id),
                                );
                                theme::focus_ring(ui, &resp);
                                let c = pos2(r.right() - 14.0, r.center().y);
                                q.rect_stroke(
                                    Rect::from_center_size(c, vec2(14.0, 14.0)),
                                    3.0,
                                    Stroke::new(1.5, theme::TEXT_SECONDARY),
                                    egui::StrokeKind::Inside,
                                );
                                if self.picked.contains(&m.id) {
                                    q.rect_filled(Rect::from_center_size(c, vec2(8.0, 8.0)), 2.0, theme::ACCENT);
                                }
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, true, &format!("{} {}", m.title, m.tagline))
                                });
                                if resp.clicked() {
                                    if let Some(k) = self.picked.iter().position(|x| *x == m.id) {
                                        self.picked.remove(k);
                                    } else {
                                        self.picked.push(m.id);
                                    }
                                }
                                if resp.drag_started() {
                                    self.drag = Some(m.id);
                                }
                                let same_group = wall.iter().any(|x| Some(x.id) == self.drag && x.group == m.group);
                                if same_group && self.drag != Some(m.id) && pointer.is_some_and(|at| r.contains(at)) {
                                    q.line_segment([r.left_top(), r.right_top()], Stroke::new(2.5, theme::ACCENT));
                                    if ctx.input(|i| i.pointer.any_released())
                                        && let Some(from) = wall.iter().copied().find(|x| Some(x.id) == self.drag)
                                    {
                                        acts.push(Act::Move(from, m));
                                    }
                                }
                            }
                            y += between;
                        }
                    }
                }
                if in_project {
                    let folder = &self.overview.data;
                    if !folder.folder.as_os_str().is_empty() {
                        let items = self.overview.todo(&crate::team::load(), &self.hidden_widgets, crate::util::time::unix_now());
                        self.todo_row(ui, aw, items, &mut acts);
                    }
                }
                self.recent_grid(ui, aw, wall, recent, &mut acts);
                if used.values().sum::<usize>() >= crate::workspace::MOST_FILES {
                    ui.label(
                        egui::RichText::new(crate::util::text::pl(format!(
                            "Only the first {} file(s) are counted",
                            crate::workspace::MOST_FILES
                        )))
                        .small()
                        .color(theme::TEXT_MUTED),
                    );
                }
                if side.is_none() {
                    ui.add_space(16.0);
                    self.projects_column(ui, false, &mut acts);
                }
                ui.add_space(12.0);
            });
            self.filled.push(filled(&out, aw, 12.0));
        });
        if let Some(m) = self.drag.and_then(|id| wall.iter().copied().find(|m| m.id == id)) {
            if ctx.input(|i| i.pointer.any_released()) {
                if let Some((_, k)) = pointer.and_then(|at| drops.iter().find(|d| d.0.contains(at))) {
                    acts.push(Act::SetPins(place_pin(&pins, m.id, *k)));
                }
                self.drag = None;
            } else if let Some(at) = pointer {
                let ghost = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("home_pin_drag")));
                shelf_row(&ghost, Rect::from_min_size(at + vec2(10.0, 10.0), vec2(180.0, 36.0)), m, true, false, false);
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                ctx.request_repaint();
            }
        }
        acts
    }

    // Rising sparks: decoration only, drawn behind the wall. After a late frame no new spark starts.
    fn sparks(&mut self, ctx: &egui::Context, rect: Rect) -> egui::Shape {
        let (now, late) = ctx.input(|i| (i.time, i.unstable_dt > crate::backdrop::LATE_S));
        let mut out = vec![];
        let bed = rect.bottom();
        let mut seed = self.seed;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 8) as f32 / 16_777_216.0
        };
        if !late && self.sparks.len() < 18 && rnd() < 0.08 {
            let (x, rise, life, sway) = (rect.left() + rnd() * rect.width(), 18.0 + rnd() * 30.0, 4.0 + rnd() * 5.0, rnd() * 6.28);
            self.sparks.push(Spark { x, born: now, rise, life, sway });
        }
        self.seed = seed;
        self.sparks.retain(|k| ((now - k.born) as f32) < k.life);
        for k in &self.sparks {
            let t = (now - k.born) as f32;
            let a = 1.0 - t / k.life;
            let at = pos2(k.x + (t * 1.3 + k.sway).sin() * 7.0, bed - t * k.rise);
            if self.filled.iter().any(|f| f.contains(at)) {
                continue;
            }
            out.push(egui::Shape::circle_filled(at, 3.5, theme::a(theme::ACCENT, (34.0 * a) as u8)));
            out.push(egui::Shape::circle_filled(at, 1.4, theme::a(theme::DECORATION, (200.0 * a) as u8)));
        }
        if ctx.input(|i| i.focused) {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
        egui::Shape::Vec(out)
    }
}

fn from_overview(d: crate::overview::Do) -> Act {
    use crate::overview::Do;
    match d {
        Do::SignIn => Act::SignIn,
        Do::Open(m) => Act::Open(m),
        Do::OpenFile(m, p) => Act::OpenFile(m, p),
        Do::OpenCode(p, line) => Act::OpenCode(p, line),
        Do::Pull => Act::Pull,
        Do::CloseWelcome => Act::WelcomeSeen,
        Do::Project(a) => Act::Project(a),
    }
}
