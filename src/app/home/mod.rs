// Home: the screen Kiln opens on. This file draws the screen and returns what the user asked for as `Act`s;
// the shell applies them. Pure wall logic is in wall.rs, drawing helpers in paint.rs.
mod add;
mod fit;
/// Home's search box: wall undo keys work while it has focus and is empty (it always has focus on Home).
pub(crate) fn find_id() -> egui::Id {
    egui::Id::unique("home_find")
}

pub mod guide;
mod menu;
mod paint;
mod thumbs;
mod wall;

use crate::{hearth, suite, theme};
use eframe::egui::{self, Color32, Painter, Rect, Stroke, epaint::Shadow, pos2, vec2};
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
pub use wall::{History, PIN_MAX, WallState, ordered_groups};

// The overview column inside a project: its width, and the room the page needs before it sits beside the wall.
const SIDE_W: f32 = 250.0;
/// Space kept on both sides of the wall's scrollbar: between it and the wall, and between it and the side column.
const SIDE_GAP: f32 = 24.0;
/// Room the side column's own content keeps beside its scrollbar.
const SIDE_INSET: f32 = 8.0;
/// Height of the Add module slot under the wall.
const HOLE_H: f32 = 56.0;
const SIDE_MIN_AREA: f32 = 980.0;

pub enum Act {
    MoveGroup(&'static str, i32),
    SignIn,
    Pull,
    Fetch,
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
    pub used: std::collections::BTreeMap<&'static str, usize>,
    // When each module's newest file in the project was saved: "In this project" lists the latest first.
    pub last_used: std::collections::BTreeMap<&'static str, SystemTime>,
    sparks: Vec<Spark>,
    // Where this frame's page holds content: the pattern and sparks stay out of it.
    filled: Vec<Rect>,
    seed: u32,
    previews: Previews,
    pub(crate) find: String,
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
            used: Default::default(),
            last_used: Default::default(),
            sparks: vec![],
            filled: vec![],
            seed: 0x2545_F491,
            previews: Default::default(),
            find: String::new(),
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
        let f = self.find.trim().to_lowercase();
        let used = self.used.clone();
        let in_project = self.workspace.active().is_some();
        let hit = |m: &suite::Module| f.is_empty() || rank(m, &f).is_some();
        if self.arranging && (wall.is_empty() || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            self.arranging = false;
            self.picked.clear();
        }
        let area = Rect::from_min_max(pos2(rect.left() + 24.0, rect.top() + 24.0), rect.max - vec2(24.0, 0.0));
        let aw: f32 = area.width().min(1240.0);
        let area = Rect::from_min_size(area.min + vec2(((area.width() - aw) * 0.5).max(0.0), 0.0), vec2(aw, area.height()));
        // Adding modules and the guide are full pages in place of the wall, not windows over it.
        if self.adding {
            self.filled.push(area);
            self.add_page(ui, area, &missing, &mut acts);
            return acts;
        }
        if self.guide.open {
            self.filled.push(area);
            let examples = std::mem::take(&mut self.examples);
            match self.guide.page(ui, area, &examples) {
                Some(crate::home::guide::Go::Open(m)) => acts.push(Act::Open(m)),
                Some(crate::home::guide::Go::Example(m)) => acts.push(Act::Example(m)),
                None => {}
            }
            self.examples = examples;
            return acts;
        }
        // On a wide window the side column (the project's overview, or the way into a project with No project) is a fixed
        // column on the right with its own scroll; otherwise it goes under the wall. A search hides it.
        let project_name = if f.is_empty() { self.workspace.active().map(|p| p.about.name.clone()) } else { None };
        let no_project = f.is_empty() && self.workspace.current.is_none();
        let side = ((project_name.is_some() || no_project) && area.width() >= SIDE_MIN_AREA)
            .then(|| Rect::from_min_max(pos2(area.right() - SIDE_W, area.top()), area.max));
        let area = side.map_or(area, |s| Rect::from_min_max(area.min, pos2(s.left() - SIDE_GAP, area.bottom())));
        // The wall's content always stops short of its scrollbar (QA-0003 beside the side column, QA-0048 without it).
        let aw = theme::beside_scrollbar(ui, area.width(), SIDE_GAP);
        let gap = 10.0f32;
        let on_wall: Vec<&str> = wall.iter().map(|m| m.id).collect();
        let pin_row = !wall.is_empty() && (wall.len() > PIN_MAX || self.pins.is_some());
        let pins: Vec<String> = if pin_row { shown_pins(self.pins.as_deref(), &on_wall) } else { vec![] };
        if !self.adding {
            for (k, key) in [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6]
                .into_iter()
                .enumerate()
            {
                if let Some(m) = pins.get(k).and_then(|id| wall.iter().find(|m| m.id == id)) {
                    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)) {
                        acts.push(Act::Open(m));
                    }
                }
            }
        }
        if self.drag.is_some() && !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.drag = None;
        }
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let mut drops: Vec<(Rect, usize)> = vec![];
        let best: Option<&'static suite::Module> = if f.is_empty() {
            None
        } else {
            suite::GROUPS
                .iter()
                .flat_map(|g| wall.iter().copied().filter(move |m| m.group == g.id))
                .filter_map(|m| rank(m, &f).map(|r| (r, m)))
                .min_by_key(|x| x.0)
                .map(|x| x.1)
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            let out = egui::ScrollArea::vertical().id_salt("home_launcher").auto_shrink([false, false]).show(ui, |ui| {
                let q = ui.painter().clone();
                ui.set_width(aw);
                ui.add_space(10.0);
                let wide = aw >= 720.0;
                let hint = if wall.is_empty() { "Find a file" } else { "Find a module or file" };
                let search = |ui: &mut egui::Ui, text: &mut String, w: f32| {
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(text)
                            .id(find_id())
                            .hint_text(hint)
                            .desired_width(w)
                            .font(egui::FontId::proportional(crate::theme::text::HEADING))
                            .margin(egui::Margin::symmetric(12, 8)),
                    )
                };
                let mut find = None;
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 14.0), egui::Sense::hover());
                    theme::brick_motif(&q, Rect::from_center_size(r.center(), vec2(24.0, 12.0)), hearth::BRICK);
                    ui.label(
                        egui::RichText::new("What are you making?")
                            .font(egui::FontId::new(crate::theme::text::DISPLAY, theme::logo_font()))
                            .color(theme::TEXT),
                    );
                    if wide {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            find = Some(search(ui, &mut self.find, 320.0))
                        });
                    }
                });
                if !wide {
                    ui.add_space(8.0);
                    find = Some(search(ui, &mut self.find, (aw - 40.0).min(420.0)));
                }
                let mut into_wall = false;
                if let Some(find) = find {
                    into_wall = find.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                    if ui.memory(|m| m.focused().is_none()) && !self.adding {
                        find.request_focus();
                    }
                    if find.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !f.is_empty() {
                        // With no match the text stays, so it can be corrected; the message under the wall says why.
                        if let Some(m) = best {
                            acts.push(Act::Open(m));
                            self.find.clear();
                        } else if let Some(file) = first_file(recent, &f) {
                            acts.push(Act::OpenFile(file.2, file.1.clone()));
                            self.find.clear();
                        }
                    }
                }
                ui.add_space(10.0);
                self.project_strip(ui, &mut acts);
                ui.add_space(12.0);
                if f.is_empty() && in_project {
                    let mine = in_this_project(&wall, &used, &self.last_used);
                    if !mine.is_empty() {
                        heading(ui, &q, aw, "In this project", "");
                        let per = (((aw + gap) / 230.0).floor() as usize).clamp(1, 5);
                        let (cw, ch) = ((aw - (per as f32 - 1.0) * gap) / per as f32, 58.0f32);
                        let rows = mine.len().div_ceil(per);
                        let (zone, _) =
                            ui.allocate_exact_size(vec2(aw, rows as f32 * ch + rows.saturating_sub(1) as f32 * gap), egui::Sense::hover());
                        for (k, (m, count)) in mine.into_iter().enumerate() {
                            let r = Rect::from_min_size(
                                zone.min + vec2((k % per) as f32 * (cw + gap), (k / per) as f32 * (ch + gap)),
                                vec2(cw, ch),
                            );
                            let resp = ui.interact(r, ui.scope_id().with(("in_project", m.id)), egui::Sense::click());
                            let words = file_count(count);
                            project_card(&q, r, m, &words, resp.hovered());
                            resp.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, true, format!("In this project: {} {words}", m.title))
                            });
                            if resp.clicked() {
                                acts.push(Act::Open(m));
                            }
                            module_menu(resp, m, recent, &pins, &mut acts);
                        }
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
                        ui.add_space(10.0);
                    }
                }
                if pin_row {
                    heading(ui, &q, aw, "Pinned", "drag a module here");
                    let per: usize = if aw >= 600.0 { PIN_MAX } else { 3 };
                    let slots = (pins.len() + 1).min(PIN_MAX);
                    let ph = PIN_H;
                    let pw = (aw - (per as f32 - 1.0) * gap) / per as f32;
                    let rows = slots.div_ceil(per);
                    let (zone, _) = ui.allocate_exact_size(vec2(aw, rows as f32 * ph + (rows as f32 - 1.0) * gap), egui::Sense::hover());
                    for k in 0..slots {
                        let r = Rect::from_min_size(
                            zone.min + vec2((k % per) as f32 * (pw + gap), (k / per) as f32 * (ph + gap)),
                            vec2(pw, ph),
                        );
                        drops.push((r, k));
                        let over = self.drag.is_some() && pointer.is_some_and(|at| r.contains(at));
                        let Some(m) = pins.get(k).and_then(|id| wall.iter().copied().find(|m| m.id == id)) else {
                            slot(&q, r, over, if pw >= 130.0 { "Drag one here" } else { "Pin" });
                            continue;
                        };
                        let resp = ui.interact(r, ui.scope_id().with(("pin", m.id)), egui::Sense::click_and_drag());
                        let mut pq = q.clone();
                        if !hit(m) {
                            pq.multiply_opacity(0.28);
                        }
                        pin_tile(&pq, r, m, k, resp.hovered() || over, resp.is_pointer_button_down_on());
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
                let rcols = (((aw + gap) / 230.0).floor() as usize).clamp(1, 4);
                let on_recent: Vec<&(SystemTime, PathBuf, &'static suite::Module)> =
                    recent.iter().filter(|x| wall.iter().any(|w| w.id == x.2.id)).collect();
                if !on_recent.is_empty() {
                    heading(ui, &q, aw, "Recent files", "");
                    let card_h = RECENT_H;
                    let cw = (aw - (rcols as f32 - 1.0) * gap) / rcols as f32;
                    let (zone, _) = ui.allocate_exact_size(vec2(aw, card_h), egui::Sense::hover());
                    let shown: Vec<_> =
                        on_recent.iter().filter(|x| f.is_empty() || file_name(&x.1).to_lowercase().contains(&f)).take(rcols).collect();
                    if shown.is_empty() {
                        q.text(
                            pos2(zone.left() + 2.0, zone.center().y),
                            egui::Align2::LEFT_CENTER,
                            "No recent file matches",
                            egui::FontId::proportional(crate::theme::text::BODY),
                            theme::TEXT_MUTED,
                        );
                    }
                    for (k, x) in shown.iter().enumerate() {
                        let (when, file, m) = (&x.0, &x.1, x.2);
                        let r = Rect::from_min_size(pos2(zone.left() + k as f32 * (cw + gap), zone.top()), vec2(cw, card_h));
                        let resp = crate::theme::kit::name(
                            ui,
                            ui.interact(r, ui.scope_id().with(("recent_card", k)), egui::Sense::click()),
                            "Recent file",
                        );
                        q.rect_filled(r, 9.0, if resp.hovered() { theme::CONTROL } else { theme::DOCK });
                        q.rect_stroke(
                            r,
                            9.0,
                            Stroke::new(
                                1.0,
                                if resp.hovered() { crate::theme::a(crate::theme::ACCENT, 150) } else { theme::a(theme::TEXT, 16) },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        let th = Rect::from_min_size(
                            r.left_top() + vec2(THUMB_INSET, THUMB_INSET),
                            vec2(THUMB_W.min(cw * 0.3), card_h - 2.0 * THUMB_INSET),
                        );
                        match self.preview(&ctx, file) {
                            Some(tex) => {
                                let sz = tex.size_vec2();
                                let kk = (th.width() / sz.x).max(th.height() / sz.y);
                                let uv = vec2(th.width() / (sz.x * kk), th.height() / (sz.y * kk));
                                q.image(
                                    tex.id(),
                                    th,
                                    Rect::from_min_max(pos2(0.5 - uv.x * 0.5, 0.5 - uv.y * 0.5), pos2(0.5 + uv.x * 0.5, 0.5 + uv.y * 0.5)),
                                    theme::TEXT,
                                );
                            }
                            None => {
                                let g = hearth::glaze(m.id);
                                q.rect_filled(th, 5.0, theme::a(g, 26));
                                hearth::mark(&q, m.id, th.center(), 0.7, g);
                            }
                        }
                        q.rect_stroke(th, 5.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Inside);
                        let tx = th.right() + 11.0;
                        let room = r.right() - tx - 10.0;
                        theme::text_fit(
                            &q,
                            pos2(tx, r.center().y - 8.0),
                            egui::Align2::LEFT_CENTER,
                            &file.file_stem().map_or_else(|| file_name(file), |n| n.to_string_lossy().to_string()),
                            egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                            theme::TEXT,
                            room,
                            true,
                        );
                        theme::text_fit(
                            &q,
                            pos2(tx, r.center().y + 8.0),
                            egui::Align2::LEFT_CENTER,
                            &format!("{}  ·  {}", m.title, crate::util::time::ago_since(*when)),
                            egui::FontId::proportional(crate::theme::text::BODY),
                            theme::TEXT_MUTED,
                            room,
                            false,
                        );
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, &format!("{} {}", file_name(file), m.title))
                        });
                        if resp.on_hover_text(file.display().to_string()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            acts.push(Act::OpenFile(m, file.clone()));
                        }
                    }
                    ui.add_space(10.0);
                }
                let ncols = (((aw + 12.0) / 182.0).floor() as usize).clamp(1, SHELVES.len());
                let cw = (aw - (ncols as f32 - 1.0) * 12.0) / ncols as f32;
                if !wall.is_empty() {
                    let (line, _) = ui.allocate_exact_size(vec2(aw, 1.0), egui::Sense::hover());
                    q.rect_filled(line, 0.0, theme::CONTROL);
                    ui.add_space(8.0);
                    if in_project {
                        heading(ui, &q, aw, "All modules", "");
                    }
                    ui.horizontal_wrapped(|ui| {
                        if self.arranging {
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
                        } else {
                            if crate::theme::btn(ui, "Arrange modules")
                                .on_hover_text("Take several off the wall at once, or change their order")
                                .clicked()
                            {
                                self.arranging = true;
                                self.picked.clear();
                            }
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
                                let lit = best.is_some_and(|b| b.id == m.id);
                                let faded = !hit(m);
                                let mut rq = q.clone();
                                if faded {
                                    rq.multiply_opacity(0.22);
                                }
                                shelf_row(
                                    &rq,
                                    r,
                                    m,
                                    resp.hovered() || resp.has_focus(),
                                    resp.is_pointer_button_down_on(),
                                    resp.has_focus() || lit || (self.arranging && self.picked.contains(&m.id)),
                                );
                                if self.arranging {
                                    let c = pos2(r.right() - 14.0, r.center().y);
                                    rq.rect_stroke(
                                        Rect::from_center_size(c, vec2(14.0, 14.0)),
                                        3.0,
                                        Stroke::new(1.5, theme::TEXT_SECONDARY),
                                        egui::StrokeKind::Inside,
                                    );
                                    if self.picked.contains(&m.id) {
                                        rq.rect_filled(Rect::from_center_size(c, vec2(8.0, 8.0)), 2.0, theme::ACCENT);
                                    }
                                }
                                if !faded {
                                    resp.widget_info(|| {
                                        egui::WidgetInfo::labeled(egui::Role::Button, true, &format!("{} {}", m.title, m.tagline))
                                    });
                                }
                                if self.arranging {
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
                                    continue;
                                }
                                if resp.clicked() {
                                    acts.push(Act::Open(m));
                                }
                                if resp.drag_started() && pin_row {
                                    self.drag = Some(m.id);
                                }
                                module_menu(resp, m, recent, &pins, &mut acts);
                            }
                            y += between;
                        }
                    }
                }
                if wall.is_empty() && f.is_empty() {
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
                if hole && !wall.is_empty() && f.is_empty() {
                    // Exactly one wall column wide, in the first column, so it sits on the wall's grid (QA-0049).
                    let (rr, _) = ui.allocate_exact_size(vec2(aw, HOLE_H), egui::Sense::hover());
                    let r = Rect::from_min_size(rr.min, vec2(cw, HOLE_H));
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
                    if resp.clicked() {
                        self.adding = true;
                    }
                }
                if !f.is_empty() && !wall.iter().any(|m| hit(m)) && first_file(recent, &f).is_none() {
                    ui.add_space(20.0);
                    ui.label(
                        egui::RichText::new(if in_project {
                            "No module or project file matches."
                        } else {
                            "No module or recent file matches."
                        })
                        .size(crate::theme::text::BODY)
                        .color(theme::TEXT_MUTED),
                    );
                }
                if side.is_none()
                    && let Some(name) = &project_name
                {
                    ui.add_space(20.0);
                    let mut dos = vec![];
                    self.overview.ui(ui, aw, &self.hidden_widgets, name, &mut dos);
                    acts.extend(dos.into_iter().map(from_overview));
                } else if side.is_none() && no_project {
                    ui.add_space(20.0);
                    let mut dos = vec![];
                    crate::overview::Overview::no_project(ui, aw.min(SIDE_W * 1.6), &self.workspace, &mut dos);
                    acts.extend(dos.into_iter().map(from_overview));
                }
                ui.add_space(40.0);
            });
            self.filled.push(filled(&out, aw, 40.0));
        });
        if let Some(s) = side {
            ui.scope_builder(egui::UiBuilder::new().max_rect(s), |ui| {
                let out = egui::ScrollArea::vertical().id_salt("home_side").auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space(10.0);
                    let mut dos = vec![];
                    let w = theme::beside_scrollbar(ui, s.width(), SIDE_INSET);
                    match &project_name {
                        Some(name) => self.overview.ui(ui, w, &self.hidden_widgets, name, &mut dos),
                        None => crate::overview::Overview::no_project(ui, w, &self.workspace, &mut dos),
                    }
                    acts.extend(dos.into_iter().map(from_overview));
                });
                self.filled.push(filled(&out, s.width(), 0.0));
            });
        }
        if let Some(m) = self.drag.and_then(|id| wall.iter().copied().find(|m| m.id == id)) {
            if ctx.input(|i| i.pointer.any_released()) {
                if let Some((_, k)) = pointer.and_then(|at| drops.iter().find(|d| d.0.contains(at))) {
                    acts.push(Act::SetPins(place_pin(&pins, m.id, *k)));
                }
                self.drag = None;
            } else if let Some(at) = pointer {
                let ghost = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("home_pin_drag")));
                shelf_row(&ghost, Rect::from_min_size(at + vec2(10.0, 10.0), vec2(180.0, 36.0)), m, true, false, true);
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

    fn project_strip(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        use crate::workspace::rgb;
        let ws = &self.workspace;
        let overview = &self.overview;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Project").color(theme::TEXT_MUTED));
            let (name, colour) = ws.active().map_or(("No project".to_string(), None), |p| (p.about.name.clone(), Some(p.colour)));
            if let Some(c) = colour {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 18.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, rgb(c));
            }
            crate::theme::kit::menu_button(
                ui,
                (egui::RichText::new(name.to_string()).strong().color(theme::TEXT), crate::theme::kit::arrow()),
                |ui| {
                    if let Some(a) = crate::workspace::menu(ui, ws) {
                        acts.push(Act::Project(a));
                    }
                },
            )
            .response
            .on_hover_text("Switch projects. Each one keeps its own open modules and files");
            if ws.active().is_some() {
                let mut dos = vec![];
                overview.update_button(ui, &mut dos);
                acts.extend(dos.into_iter().map(from_overview));
            }
            // New, import and the pinned projects live in the project menu: one way to do each.
            if theme::btn_icon(ui, "help", "New to making games?")
                .on_hover_text("Pick what you want to make and follow the steps")
                .clicked()
            {
                self.guide.open = true;
            }
            if theme::btn_icon(ui, "import", "Clone from GitHub").on_hover_text("Copy a GitHub repository into a new project").clicked() {
                acts.push(Act::Project(crate::workspace::Ask::FromGit));
            }
            if let Some(p) = ws.active()
                && !p.notes.trim().is_empty()
            {
                ui.label(egui::RichText::new(p.notes.lines().next().unwrap_or("")).small().color(theme::TEXT_MUTED));
            }
        });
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
        Do::Fetch => Act::Fetch,
        Do::Hidden(h) => Act::Widgets(h),
        Do::CloseWelcome => Act::WelcomeSeen,
        Do::FromGit => Act::Project(crate::workspace::Ask::FromGit),
        Do::Project(a) => Act::Project(a),
    }
}
