use crate::{hearth, suite, theme};
use eframe::egui::{self, Color32, Painter, Rect, Stroke, epaint::Shadow, pos2, vec2};
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

pub enum Act {
    MoveGroup(&'static str, i32),
    Reshelve(&'static str, &'static str),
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
    AddCollection,
    PickCollection(usize),
    RemoveCollection(usize),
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
    pub shelf_of: std::collections::BTreeMap<String, String>,
    pub overview: crate::overview::Overview,
    pub hidden_widgets: Vec<String>,
    pub embers: bool,
    pub thumbs: Option<PathBuf>,
    pub pins: Option<Vec<String>>,
    drag: Option<&'static str>,
    pub shelf_mode: bool,
    arranging: bool,
    picked: Vec<&'static str>,
    pub used: std::collections::BTreeMap<&'static str, usize>,
    pub collections: Vec<String>,
    pub collection: usize,
    sparks: Vec<Spark>,
    seed: u32,
    previews: std::collections::HashMap<PathBuf, (SystemTime, Option<egui::TextureHandle>)>,
    pub(crate) find: String,
    pub(crate) adding: bool,
    pub workspace: crate::workspace::Workspace,
    add_find: String,
    shots: std::collections::HashMap<&'static str, Option<egui::TextureHandle>>,
    pub guide: crate::home_guide::Guide,
    pub examples: Vec<&'static str>,
}

impl Default for Home {
    fn default() -> Self {
        Home {
            group_order: vec![],
            shelf_of: Default::default(),
            overview: Default::default(),
            hidden_widgets: vec![],
            embers: true,
            thumbs: None,
            pins: None,
            drag: None,
            shelf_mode: false,
            arranging: false,
            picked: vec![],
            used: Default::default(),
            collections: vec![],
            collection: 0,
            sparks: vec![],
            seed: 0x2545_F491,
            previews: Default::default(),
            find: String::new(),
            adding: false,
            workspace: Default::default(),
            add_find: String::new(),
            shots: Default::default(),
            guide: Default::default(),
            examples: vec![],
        }
    }
}
pub const PIN_MAX: usize = 6;
const PIN_START: [&str; PIN_MAX] = ["engine", "pixel", "board", "model", "paint", "audio"];
const SHELVES: &[&[&str]] = &[&["art"], &["planning"], &["3d", "levels"], &["game", "sound"], &["writing", "kiln"]];
fn shown_pins(saved: Option<&[String]>, on_wall: &[&str]) -> Vec<String> {
    let ids: Vec<&str> = match saved {
        Some(v) => v.iter().map(String::as_str).collect(),
        None => PIN_START.to_vec(),
    };
    ids.into_iter().filter(|id| on_wall.contains(id)).take(PIN_MAX).map(String::from).collect()
}
fn place_pin(pins: &[String], id: &str, at: usize) -> Vec<String> {
    let mut v = pins.to_vec();
    if let Some(from) = v.iter().position(|x| x == id) {
        v.remove(from);
    } else if v.len() >= PIN_MAX {
        v[at.min(PIN_MAX - 1)] = id.to_string();
        return v;
    }
    v.insert(at.min(v.len()), id.to_string());
    v
}
pub fn shelf_for(m: &suite::Module, moved: &std::collections::BTreeMap<String, String>) -> &'static str {
    moved.get(m.id).and_then(|g| suite::GROUPS.iter().find(|x| x.0 == g)).map_or(m.group, |x| x.0)
}
pub fn ordered_groups(saved: &[String]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = saved.iter().filter_map(|g| suite::GROUPS.iter().find(|x| x.0 == g).map(|x| x.0)).collect();
    for g in SHELVES.iter().flat_map(|c| c.iter().copied()) {
        if !out.contains(&g) {
            out.push(g);
        }
    }
    out
}
fn columns(count: impl Fn(&str) -> usize, ncols: usize, order: &[String]) -> Vec<Vec<&'static str>> {
    let shelves: Vec<Vec<&'static str>> = if order.is_empty() {
        SHELVES.iter().map(|c| c.to_vec()).collect()
    } else {
        ordered_groups(order).into_iter().map(|g| vec![g]).collect()
    };
    let stacks: Vec<Vec<&'static str>> =
        shelves.into_iter().map(|c| c.into_iter().filter(|g| count(g) > 0).collect::<Vec<_>>()).filter(|c| !c.is_empty()).collect();
    if stacks.len() <= ncols {
        return stacks;
    }
    let mut out: Vec<(usize, Vec<&'static str>)> = vec![(0, vec![]); ncols.max(1)];
    for stack in stacks {
        if let Some(col) = out.iter_mut().min_by_key(|c| c.0) {
            col.0 += stack.iter().map(|g| count(g) + 1).sum::<usize>();
            col.1.extend(stack);
        }
    }
    out.into_iter().map(|c| c.1).collect()
}
fn rank(m: &suite::Module, f: &str) -> Option<u8> {
    let title = m.title.to_lowercase();
    if title.starts_with(f) {
        Some(0)
    } else if title.contains(f) {
        Some(1)
    } else if m.tagline.to_lowercase().contains(f) {
        Some(2)
    } else if m.blurb.to_lowercase().contains(f) {
        Some(3)
    } else {
        None
    }
}

pub fn thumb_path(dir: &Path, file: &Path) -> PathBuf {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in file.display().to_string().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    dir.join(format!("{h:016x}.png"))
}
fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string())
}
pub fn ago(t: SystemTime) -> String {
    let s = SystemTime::now().duration_since(t).map_or(0, |d| d.as_secs());
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        86_400..=172_799 => "yesterday".into(),
        172_800..=2_591_999 => format!("{} days ago", s / 86_400),
        _ => format!("{} weeks ago", s / 604_800),
    }
}
fn folder(p: &Path) -> String {
    let d = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
    match std::env::var("HOME") {
        Ok(h) if d.starts_with(&h) => format!("~{}", &d[h.len()..]),
        _ => d,
    }
}

impl Home {
    fn preview(&mut self, ctx: &egui::Context, file: &Path) -> Option<egui::TextureHandle> {
        let path = thumb_path(self.thumbs.as_ref()?, file);
        let when = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
        if let Some((t, tex)) = self.previews.get(file) {
            if *t == when {
                return tex.clone();
            }
        }
        let tex = std::fs::read(&path).ok().and_then(|b| crate::project::decode_rgba(&b)).map(|(w, h, px)| {
            crate::ui::texture::upload(
                ctx,
                format!("thumb_{}", path.display()),
                [w as usize, h as usize],
                &px,
                egui::TextureOptions::LINEAR,
            )
        });
        self.previews.insert(file.to_path_buf(), (when, tex.clone()));
        tex
    }
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        wall: &[&'static suite::Module],
        recent: &[(SystemTime, PathBuf, &'static suite::Module)],
    ) -> Vec<Act> {
        let mut acts = vec![];
        let ctx = ui.ctx().clone();
        let rect = ui.max_rect();
        let examples = std::mem::take(&mut self.examples);
        match self.guide.show(&ctx, &examples) {
            Some(crate::home_guide::Go::Open(m)) => acts.push(Act::Open(m)),
            Some(crate::home_guide::Go::Example(m)) => acts.push(Act::Example(m)),
            None => {}
        }
        self.examples = examples;
        let missing: Vec<&'static suite::Module> =
            suite::MODULES.iter().filter(|m| suite::built(m.id) && !suite::is_panel(m.id) && !wall.iter().any(|w| w.id == m.id)).collect();
        let hole = !missing.is_empty() || wall.is_empty();
        let p = ui.painter().clone();
        theme::heat_lines(ui, rect, 0.9);
        crate::wallpaper::draw(ui, rect, "home");
        if self.embers {
            let now = ctx.input(|i| i.time);
            let bed = rect.bottom();
            let mut seed = self.seed;
            let mut rnd = || {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                (seed >> 8) as f32 / 16_777_216.0
            };
            if self.sparks.len() < 18 && rnd() < 0.08 {
                let (x, rise, life, sway) = (rect.left() + rnd() * rect.width(), 18.0 + rnd() * 30.0, 4.0 + rnd() * 5.0, rnd() * 6.28);
                self.sparks.push(Spark { x, born: now, rise, life, sway });
            }
            self.seed = seed;
            self.sparks.retain(|k| ((now - k.born) as f32) < k.life);
            for k in &self.sparks {
                let t = (now - k.born) as f32;
                let a = 1.0 - t / k.life;
                let at = pos2(k.x + (t * 1.3 + k.sway).sin() * 7.0, bed - t * k.rise);
                p.circle_filled(at, 3.5, Color32::from_rgba_unmultiplied(255, 110, 36, (34.0 * a) as u8));
                p.circle_filled(at, 1.4, Color32::from_rgba_unmultiplied(255, 200, 120, (200.0 * a) as u8));
            }
            if ctx.input(|i| i.focused) {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
            }
        }
        let f = self.find.trim().to_lowercase();
        let used = self.used.clone();
        let in_project = self.workspace.active().is_some();
        let hit = |m: &suite::Module| f.is_empty() || rank(m, &f).is_some();
        if self.arranging && (wall.is_empty() || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            self.arranging = false;
            self.picked.clear();
        }
        let panel: Option<Rect> = None;
        let _unused = (rect.width() >= 880.0).then(|| {
            let w = (rect.width() * 0.27).clamp(300.0, 380.0);
            Rect::from_min_max(rect.min + vec2(24.0, 24.0), pos2(rect.left() + 24.0 + w, rect.bottom() - 24.0))
        });
        let area =
            Rect::from_min_max(pos2(panel.map_or(rect.left() + 24.0, |p| p.right() + 32.0), rect.top() + 24.0), rect.max - vec2(24.0, 0.0));
        let aw: f32 = area.width().min(1240.0);
        let area = Rect::from_min_size(area.min + vec2(((area.width() - aw) * 0.5).max(0.0), 0.0), vec2(aw, area.height()));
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
        let accent = |g: &str| wall.iter().find(|m| m.group == g).map_or(theme::EMBER, |m| hearth::glaze(m.id));
        let best: Option<&'static suite::Module> = if f.is_empty() {
            None
        } else {
            suite::GROUPS
                .iter()
                .flat_map(|(g, _)| wall.iter().copied().filter(move |m| m.group == *g))
                .filter_map(|m| rank(m, &f).map(|r| (r, m)))
                .min_by_key(|x| x.0)
                .map(|x| x.1)
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().id_salt("home_launcher").auto_shrink([false, false]).show(ui, |ui| {
                let q = ui.painter().clone();
                ui.set_width(aw);
                ui.add_space(10.0);
                let wide = aw >= 720.0;
                let hint = if wall.is_empty() { "Find a file" } else { "Find a module or a file" };
                let search = |ui: &mut egui::Ui, text: &mut String, w: f32| {
                    ui.add(
                        egui::TextEdit::singleline(text)
                            .hint_text(hint)
                            .desired_width(w)
                            .font(egui::FontId::proportional(16.0))
                            .margin(egui::Margin::symmetric(12, 8)),
                    )
                };
                let mut find = None;
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 14.0), egui::Sense::hover());
                    theme::brick_motif(&q, Rect::from_center_size(r.center(), vec2(24.0, 12.0)), hearth::BRICK);
                    ui.label(
                        egui::RichText::new("What are you making?").font(egui::FontId::new(28.0, theme::logo_font())).color(theme::BONE),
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
                        if let Some(m) = best {
                            acts.push(Act::Open(m));
                        } else if let Some((_, file, m)) = recent.iter().find(|x| file_name(&x.1).to_lowercase().contains(&f)) {
                            acts.push(Act::OpenFile(m, file.clone()));
                        }
                        self.find.clear();
                    }
                }
                ui.add_space(10.0);
                self.project_strip(ui, &mut acts);
                ui.add_space(12.0);
                if f.is_empty()
                    && let Some(name) = self.workspace.active().map(|p| p.about.name.clone())
                {
                    let mut dos = vec![];
                    self.overview.ui(ui, aw, &self.hidden_widgets, &name, &mut dos);
                    acts.extend(dos.into_iter().map(from_overview));
                    ui.add_space(4.0);
                }
                if f.is_empty() && in_project {
                    let mine = in_this_project(&wall, &used);
                    if !mine.is_empty() {
                        heading(ui, &q, aw, "IN THIS PROJECT", "");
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
                                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("In this project: {} {words}", m.title))
                            });
                            if resp.clicked() {
                                acts.push(Act::Open(m));
                            }
                            module_menu(resp, m, recent, &pins, &mut acts);
                        }
                        if used.values().sum::<usize>() >= crate::workspace::MOST_FILES {
                            ui.label(
                                egui::RichText::new(format!("Only the first {} files are counted", crate::workspace::MOST_FILES))
                                    .small()
                                    .color(theme::BONE3),
                            );
                        }
                        ui.add_space(16.0);
                    }
                }
                if pin_row {
                    heading(ui, &q, aw, "PINNED", "drag a module here");
                    let per: usize = if aw >= 600.0 { PIN_MAX } else { 3 };
                    let slots = (pins.len() + 1).min(PIN_MAX);
                    let ph = 94.0f32;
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
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &format!("Pinned {}", m.title)));
                        if resp.clicked() {
                            acts.push(Act::Open(m));
                        }
                        if resp.drag_started() {
                            self.drag = Some(m.id);
                        }
                        module_menu(resp, m, recent, &pins, &mut acts);
                    }
                    ui.add_space(16.0);
                }
                let rcols = (((aw + gap) / 230.0).floor() as usize).clamp(1, 4);
                let on_recent: Vec<&(SystemTime, PathBuf, &'static suite::Module)> =
                    recent.iter().filter(|x| wall.iter().any(|w| w.id == x.2.id)).collect();
                if !on_recent.is_empty() {
                    heading(ui, &q, aw, "RECENT FILES", "");
                    let card_h = 56.0f32;
                    let cw = (aw - (rcols as f32 - 1.0) * gap) / rcols as f32;
                    let (zone, _) = ui.allocate_exact_size(vec2(aw, card_h), egui::Sense::hover());
                    let shown: Vec<_> =
                        on_recent.iter().filter(|x| f.is_empty() || file_name(&x.1).to_lowercase().contains(&f)).take(rcols).collect();
                    if shown.is_empty() {
                        q.text(
                            pos2(zone.left() + 2.0, zone.center().y),
                            egui::Align2::LEFT_CENTER,
                            "No recent file matches",
                            egui::FontId::proportional(13.0),
                            theme::BONE3,
                        );
                    }
                    for (k, x) in shown.iter().enumerate() {
                        let (when, file, m) = (&x.0, &x.1, x.2);
                        let r = Rect::from_min_size(pos2(zone.left() + k as f32 * (cw + gap), zone.top()), vec2(cw, card_h));
                        let resp = ui.interact(r, ui.scope_id().with(("recent_card", k)), egui::Sense::click());
                        q.rect_filled(r, 9.0, if resp.hovered() { theme::INK3 } else { theme::INK2 });
                        q.rect_stroke(
                            r,
                            9.0,
                            Stroke::new(
                                1.0,
                                if resp.hovered() { theme::a_ember(150) } else { Color32::from_rgba_unmultiplied(255, 236, 220, 16) },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        let th = Rect::from_min_size(r.left_top() + vec2(8.0, 8.0), vec2(58.0f32.min(cw * 0.3), card_h - 16.0));
                        match self.preview(&ctx, file) {
                            Some(tex) => {
                                let sz = tex.size_vec2();
                                let kk = (th.width() / sz.x).max(th.height() / sz.y);
                                let uv = vec2(th.width() / (sz.x * kk), th.height() / (sz.y * kk));
                                q.image(
                                    tex.id(),
                                    th,
                                    Rect::from_min_max(pos2(0.5 - uv.x * 0.5, 0.5 - uv.y * 0.5), pos2(0.5 + uv.x * 0.5, 0.5 + uv.y * 0.5)),
                                    Color32::WHITE,
                                );
                            }
                            None => {
                                let g = hearth::glaze(m.id);
                                q.rect_filled(th, 5.0, Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), 26));
                                hearth::mark(&q, m.id, th.center(), 0.7, g);
                            }
                        }
                        q.rect_stroke(th, 5.0, Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
                        let tx = th.right() + 11.0;
                        let room = r.right() - tx - 10.0;
                        theme::text_fit(
                            &q,
                            pos2(tx, r.center().y - 10.0),
                            egui::Align2::LEFT_CENTER,
                            &file.file_stem().map_or_else(|| file_name(file), |n| n.to_string_lossy().to_string()),
                            egui::FontId::new(13.0, theme::semibold()),
                            theme::BONE,
                            room,
                            true,
                        );
                        theme::text_fit(
                            &q,
                            pos2(tx, r.center().y + 10.0),
                            egui::Align2::LEFT_CENTER,
                            &format!("{}  ·  {}", m.title, ago(*when)),
                            egui::FontId::proportional(12.0),
                            theme::BONE3,
                            room,
                            false,
                        );
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &format!("{} {}", file_name(file), m.title))
                        });
                        if resp
                            .on_hover_text(format!("{}\n{}", file.display(), folder(file)))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            acts.push(Act::OpenFile(m, file.clone()));
                        }
                    }
                    ui.add_space(16.0);
                }
                if !wall.is_empty() {
                    let (line, _) = ui.allocate_exact_size(vec2(aw, 1.0), egui::Sense::hover());
                    q.rect_filled(line, 0.0, theme::INK3);
                    ui.add_space(8.0);
                    if in_project {
                        heading(ui, &q, aw, "ALL MODULES", "");
                    }
                    ui.horizontal_wrapped(|ui| {
                        if self.arranging {
                            ui.label(
                                egui::RichText::new("Click to pick. Drag to reorder, or onto another group to move it there")
                                    .color(theme::BONE2),
                            );
                            let n = self.picked.len();
                            if ui
                                .add_enabled(n > 0, egui::Button::new(format!("Take {n} off the wall")))
                                .on_disabled_hover_text("Pick modules first")
                                .clicked()
                            {
                                acts.push(Act::RemoveMany(std::mem::take(&mut self.picked)));
                            }
                            if crate::theme::btn(ui, "Pick all").clicked() {
                                self.picked = wall.iter().map(|m| m.id).collect();
                            }
                            if ui.add(crate::theme::main_button("Done")).clicked() {
                                self.arranging = false;
                                self.picked.clear();
                            }
                        } else {
                            if ui
                                .button("Arrange modules")
                                .on_hover_text("Take several off the wall at once, or change their order")
                                .clicked()
                            {
                                self.arranging = true;
                                self.picked.clear();
                            }
                        }
                    });
                    ui.add_space(8.0);
                    let ncols = (((aw + 12.0) / 182.0).floor() as usize).clamp(1, SHELVES.len());
                    let moved = self.shelf_of.clone();
                    let shelf = |m: &suite::Module| shelf_for(m, &moved);
                    let cols = columns(|g| wall.iter().filter(|m| shelf(m) == g).count(), ncols, &self.group_order);
                    let cw = (aw - (ncols as f32 - 1.0) * 12.0) / ncols as f32;
                    let (rh, head_h, between) = (36.0f32, 28.0f32, 12.0f32);
                    let tall = cols
                        .iter()
                        .map(|c| {
                            c.iter()
                                .map(|g| head_h + wall.iter().filter(|m| shelf(m) == *g).count() as f32 * (rh + 4.0) + between)
                                .sum::<f32>()
                        })
                        .fold(0.0, f32::max);
                    let (zone, _) = ui.allocate_exact_size(vec2(aw, tall), egui::Sense::hover());
                    for (ci, col) in cols.iter().enumerate() {
                        let x = zone.left() + ci as f32 * (cw + 12.0);
                        let mut y = zone.top();
                        for g in col {
                            let Some((_, label)) = suite::GROUPS.iter().find(|x| x.0 == *g) else { continue };
                            let tint = accent(g);
                            theme::text_fit(
                                &q,
                                pos2(x + 2.0, y + 9.0),
                                egui::Align2::LEFT_CENTER,
                                label,
                                egui::FontId::new(13.0, theme::logo_font()),
                                tint,
                                cw - if self.arranging { 52.0 } else { 4.0 },
                                false,
                            );
                            if self.arranging {
                                for (k, (glyph, step, tip)) in
                                    [("left", -1, "Move this group earlier"), ("right", 1, "Move this group later")].into_iter().enumerate()
                                {
                                    let b = Rect::from_min_size(pos2(x + cw - 44.0 + k as f32 * 22.0, y), vec2(20.0, 18.0));
                                    let hit =
                                        ui.interact(b, ui.scope_id().with(("shelf_move", *g, k)), egui::Sense::click()).on_hover_text(tip);
                                    hit.widget_info(|| {
                                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{tip}: {label}"))
                                    });
                                    q.rect_filled(b, 4.0, if hit.hovered() { theme::INK3 } else { theme::INK2 });
                                    theme::glyph(&q, glyph, b.center(), theme::BONE2);
                                    if hit.clicked() {
                                        acts.push(Act::MoveGroup(*g, step));
                                    }
                                }
                                let head = Rect::from_min_size(pos2(x, y), vec2(cw - 48.0, head_h));
                                if self.drag.is_some() && pointer.is_some_and(|at| head.contains(at)) {
                                    q.rect_stroke(head, 5.0, Stroke::new(2.0, theme::EMBER_HI), egui::StrokeKind::Inside);
                                    if ctx.input(|i| i.pointer.any_released())
                                        && let Some(id) = self.drag
                                    {
                                        acts.push(Act::Reshelve(id, *g));
                                    }
                                }
                            }
                            q.rect_filled(
                                Rect::from_min_size(pos2(x, y + 20.0), vec2(cw, 2.0)),
                                1.0,
                                Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 150),
                            );
                            y += head_h;
                            for m in wall.iter().copied().filter(|m| shelf(m) == *g) {
                                let r = Rect::from_min_size(pos2(x, y), vec2(cw, rh));
                                y += rh + 4.0;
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
                                        Stroke::new(1.5, theme::BONE2),
                                        egui::StrokeKind::Inside,
                                    );
                                    if self.picked.contains(&m.id) {
                                        rq.rect_filled(Rect::from_center_size(c, vec2(8.0, 8.0)), 2.0, theme::EMBER_HI);
                                    }
                                }
                                if !faded {
                                    resp.widget_info(|| {
                                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &format!("{} {}", m.title, m.tagline))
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
                                    if self.drag.is_some_and(|d| d != m.id) && pointer.is_some_and(|at| r.contains(at)) {
                                        q.line_segment([r.left_top(), r.right_top()], Stroke::new(2.5, theme::EMBER_HI));
                                        if ctx.input(|i| i.pointer.any_released())
                                            && let Some(from) = wall.iter().copied().find(|x| Some(x.id) == self.drag)
                                        {
                                            if shelf(from) != shelf(m) {
                                                acts.push(Act::Reshelve(from.id, shelf(m)));
                                            }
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
                    let (rr, _) = ui.allocate_exact_size(vec2(aw.min(560.0), 150.0), egui::Sense::hover());
                    float_card(&q, rr);
                    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rr.shrink(22.0)));
                    inner.label(
                        egui::RichText::new(if missing.is_empty() { "No modules are installed" } else { "Nothing on the wall yet" })
                            .font(egui::FontId::new(16.0, theme::logo_font()))
                            .color(theme::BONE),
                    );
                    inner.add_space(4.0);
                    if missing.is_empty() {
                        inner.label(egui::RichText::new("Install a Kiln module and it shows up here.").size(13.0).color(theme::BONE2));
                    }
                    inner.add_space(12.0);
                    if !missing.is_empty()
                        && theme::primary_button(&mut inner, "", "Add modules", "")
                            .on_hover_text(format!(
                                "{} {} you can add",
                                missing.len(),
                                if missing.len() == 1 { "module" } else { "modules" }
                            ))
                            .clicked()
                    {
                        self.adding = true;
                    }
                }
                if hole && !wall.is_empty() && f.is_empty() {
                    let (rr, _) = ui.allocate_exact_size(vec2(aw, 56.0), egui::Sense::hover());
                    let r = Rect::from_min_size(rr.min, vec2(aw.min(300.0), 56.0));
                    let resp = ui
                        .interact(r, ui.scope_id().with("hole"), egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(if missing.is_empty() {
                            "Every module is already on your wall".to_string()
                        } else {
                            format!("{} more {} you can add", missing.len(), if missing.len() == 1 { "module" } else { "modules" })
                        });
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Add module"));
                    slot(&q, r, resp.hovered(), "Add module");
                    if resp.clicked() {
                        self.adding = true;
                    }
                }
                if !f.is_empty() && !wall.is_empty() && !wall.iter().any(|m| hit(m)) {
                    ui.add_space(20.0);
                    ui.label(
                        egui::RichText::new("No module matches that. Press Enter to look for a file with that name.")
                            .size(13.0)
                            .color(theme::BONE3),
                    );
                }
                ui.add_space(40.0);
            });
        });
        if let Some(m) = self.drag.and_then(|id| wall.iter().copied().find(|m| m.id == id)) {
            if ctx.input(|i| i.pointer.any_released()) {
                if let Some((_, k)) = pointer.and_then(|at| drops.iter().find(|d| d.0.contains(at))) {
                    acts.push(Act::SetPins(place_pin(&pins, m.id, *k)));
                }
                self.drag = None;
            } else if let Some(at) = pointer {
                let ghost = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("home_pin_drag")));
                shelf_row(&ghost, Rect::from_min_size(at + vec2(10.0, 10.0), vec2(180.0, 36.0)), m, true, false, true);
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                ctx.request_repaint();
            }
        }
        if let Some(pr) = panel {
            float_card(&p, pr);
            ui.scope_builder(egui::UiBuilder::new().max_rect(pr.shrink2(vec2(18.0, 18.0))), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    theme::segmented(
                        ui,
                        &mut self.shelf_mode,
                        &[
                            (false, "Recent", "Files you saved or opened in any module"),
                            (true, "Shelf", "Every Kiln document inside a folder or game project, from all modules"),
                        ],
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(egui::RichText::new("Open…").small()).frame(false))
                            .on_hover_text("Open any Kiln file (Ctrl+O)")
                            .clicked()
                        {
                            acts.push(Act::OpenDialog);
                        }
                    });
                });
                if self.shelf_mode {
                    ui.horizontal(|ui| {
                        if self.collections.is_empty() {
                            ui.label(egui::RichText::new("Add a folder to see its files here.").size(12.0).color(theme::BONE3));
                        } else {
                            let cur = self.collection.min(self.collections.len() - 1);
                            egui::ComboBox::from_id_salt("home_collection")
                                .selected_text(self.collections[cur].clone())
                                .width(260.0)
                                .show_ui(ui, |ui| {
                                    for (i, n) in self.collections.iter().enumerate() {
                                        if ui.selectable_label(i == cur, n).clicked() {
                                            acts.push(Act::PickCollection(i));
                                        }
                                    }
                                });
                            if crate::theme::small(ui, crate::theme::danger("Remove")).on_hover_text("Forget this collection (the files stay)").clicked() {
                                acts.push(Act::RemoveCollection(cur));
                            }
                        }
                        if crate::theme::small(ui, "Add folder…").on_hover_text("Pick a folder of Kiln files").clicked() {
                            acts.push(Act::AddCollection);
                        }
                    });
                }
                ui.add_space(4.0);
                let rows: Vec<&(SystemTime, PathBuf, &'static suite::Module)> = recent
                    .iter()
                    .filter(|x| f.is_empty() || file_name(&x.1).to_lowercase().contains(&f) || x.2.title.to_lowercase().contains(&f))
                    .collect();
                if rows.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(if !recent.is_empty() {
                            "No recent file matches."
                        } else if self.shelf_mode {
                            "No Kiln files in this collection yet."
                        } else {
                            "No recent files"
                        })
                        .color(theme::BONE3),
                    );
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (t, file, m) in rows {
                        let preview = self.preview(&ctx, file);
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), egui::Sense::click());
                        let q = ui.painter();
                        if resp.hovered() {
                            q.rect_filled(r, 7.0, theme::INK2);
                        }
                        let th = Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 7.0), vec2(82.0, 52.0));
                        q.rect_filled(th, 4.0, theme::INK2);
                        match preview {
                            Some(tex) => {
                                let s = tex.size_vec2();
                                let k = (th.width() / s.x).max(th.height() / s.y);
                                let uv = vec2(th.width() / (s.x * k), th.height() / (s.y * k));
                                q.image(tex.id(), th, Rect::from_min_max(pos2(0.0, 0.0), uv.to_pos2()), Color32::WHITE);
                            }
                            None => {
                                q.rect_filled(
                                    th,
                                    4.0,
                                    Color32::from_rgba_unmultiplied(
                                        hearth::glaze(m.id).r(),
                                        hearth::glaze(m.id).g(),
                                        hearth::glaze(m.id).b(),
                                        22,
                                    ),
                                );
                                hearth::mark(q, m.id, th.center(), 0.7, hearth::glaze(m.id));
                            }
                        }
                        q.rect_stroke(th, 4.0, Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
                        q.rect_filled(
                            Rect::from_min_size(th.left_bottom() - vec2(0.0, 3.0), vec2(th.width(), 3.0)),
                            egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 },
                            hearth::glaze(m.id),
                        );
                        let clip = q.with_clip_rect(Rect::from_min_max(r.min, pos2(r.right() - 8.0, r.max.y)));
                        let tx = th.right() + 12.0;
                        clip.text(
                            pos2(tx, r.top() + 23.0),
                            egui::Align2::LEFT_CENTER,
                            file.file_stem().map_or_else(|| file_name(file), |n| n.to_string_lossy().to_string()),
                            egui::FontId::new(13.0, theme::semibold()),
                            theme::BONE,
                        );
                        clip.text(
                            pos2(tx, r.top() + 43.0),
                            egui::Align2::LEFT_CENTER,
                            format!("{}  ·  {}", m.title, ago(*t)),
                            egui::FontId::proportional(12.0),
                            theme::BONE3,
                        );
                        if resp
                            .on_hover_text(format!("{}\n{}", file.display(), folder(file)))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            acts.push(Act::OpenFile(m, file.clone()));
                        }
                    }
                });
            });
        }
        if self.adding {
            self.add_window(&ctx, &missing, &mut acts);
        }
        acts
    }

    fn project_strip(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        use crate::workspace::{Ask, rgb};
        let ws = &self.workspace;
        let overview = &self.overview;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Project").color(theme::BONE3));
            let (name, colour) = ws.active().map_or(("No project".to_string(), None), |p| (p.about.name.clone(), Some(p.about.colour)));
            if let Some(c) = colour {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 18.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, rgb(c));
            }
            ui.menu_button(egui::RichText::new(format!("{name}  ▾")).strong().color(theme::BONE), |ui| {
                if let Some(a) = crate::workspace::menu(ui, ws) {
                    acts.push(Act::Project(a));
                }
            })
            .response
            .on_hover_text("Switch projects. Each one keeps its own open modules and files");
            if ws.active().is_some() {
                let mut dos = vec![];
                overview.update_button(ui, &mut dos);
                acts.extend(dos.into_iter().map(from_overview));
            }
            if ui
                .button("Import Godot project…")
                .on_hover_text("Pick the game's folder. It becomes a Kiln project and its files stay where they are")
                .clicked()
            {
                acts.push(Act::Project(crate::workspace::Ask::ImportGodot));
            }
            for p in ws.listed().iter().filter(|p| p.pinned && ws.current.as_ref() != Some(&p.folder)).take(6) {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(format!("● {}", p.about.name)).color(rgb(p.about.colour)))
                            .corner_radius(12.0),
                    )
                    .on_hover_text(p.folder.display().to_string())
                    .clicked()
                {
                    acts.push(Act::Project(Ask::Switch(Some(p.folder.clone()))));
                }
            }
            if ui
                .button("Import from Git…")
                .on_hover_text("Paste the address of a repository (GitHub, GitLab…). Kiln downloads it and opens it as a project")
                .clicked()
            {
                acts.push(Act::Project(Ask::FromGit));
            }
            if ui
                .button("+ New project")
                .on_hover_text("A folder that keeps one game's boards, maps, art, sound and story together, with its own history")
                .clicked()
            {
                acts.push(Act::Project(Ask::New));
            }
            if ui
                .button(egui::RichText::new("New to making games?").color(theme::EMBER_HI))
                .on_hover_text("Pick what you want to make and follow the steps; also explains the words")
                .clicked()
            {
                self.guide.open = true;
            }
            if let Some(p) = ws.active()
                && !p.about.notes.trim().is_empty()
            {
                ui.label(egui::RichText::new(p.about.notes.lines().next().unwrap_or("")).small().color(theme::BONE3));
            }
        });
    }

    fn add_window(&mut self, ctx: &egui::Context, missing: &[&'static suite::Module], acts: &mut Vec<Act>) {
        let mut open = true;
        let screen = ctx.content_rect().size();
        egui::Window::new("Add a module")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                theme::window_heat(ui);
                let wide = (screen.x - 60.0).min(1180.0).max(300.0);
                ui.set_width(wide);
                if missing.is_empty() {
                    ui.label("Every module is already on your wall.");
                    return;
                }
                let find = ui.add(
                    egui::TextEdit::singleline(&mut self.add_find)
                        .id(egui::Id::new("home_add_find"))
                        .hint_text("Search modules: paint, sound, dialogue...")
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(10, 7)),
                );
                theme::autofocus(&find);
                let f = self.add_find.trim().to_lowercase();
                ui.add_space(6.0);
                let cols = ((wide / 370.0).floor() as usize).max(1);
                let cw = (wide - 14.0 - 10.0 * (cols as f32 - 1.0)) / cols as f32;
                egui::ScrollArea::vertical()
                    .max_height((screen.y - 180.0).max(240.0))
                    .min_scrolled_height((screen.y - 180.0).max(240.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut shown = 0;
                        if f.is_empty()
                            && let Some(forge) = missing.iter().find(|m| m.id == "engine")
                        {
                            ui.label(
                                egui::RichText::new("START HERE").font(egui::FontId::new(13.0, theme::logo_font())).color(theme::EMBER_HI),
                            );
                            ui.add_space(3.0);
                            self.add_card(ui, forge, wide - 14.0, acts);
                            ui.add_space(8.0);
                            shown += 1;
                        }
                        for (g, label) in suite::GROUPS {
                            let here: Vec<&&'static suite::Module> = missing
                                .iter()
                                .filter(|m| {
                                    m.group == *g
                                        && !(f.is_empty() && m.id == "engine")
                                        && (f.is_empty()
                                            || [m.title, m.tagline, m.blurb, label].iter().any(|t| t.to_lowercase().contains(&f)))
                                })
                                .collect();
                            if here.is_empty() {
                                continue;
                            }
                            shown += here.len();
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(*label).font(egui::FontId::new(13.0, theme::logo_font())).color(group_colour(g)));
                            ui.add_space(3.0);
                            for row in here.chunks(cols) {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    for m in row {
                                        self.add_card(ui, m, cw, acts);
                                    }
                                });
                                ui.add_space(8.0);
                            }
                        }
                        if shown == 0 {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("No module matches that.").color(theme::BONE3));
                        }
                    });
            });
        self.adding = open && !missing.is_empty();
        if !self.adding {
            self.add_find.clear();
        }
    }

    fn add_card(&mut self, ui: &mut egui::Ui, m: &'static suite::Module, w: f32, acts: &mut Vec<Act>) {
        let (pw, ph) = (112.0f32.min(w * 0.3), 70.0f32.min(w * 0.19));
        let font = egui::FontId::proportional(13.0);
        let text_w = (w - pw - 34.0).max(80.0);
        let blurb = {
            let mut job = egui::text::LayoutJob::simple(m.blurb.to_string(), font, theme::BONE2, text_w);
            job.wrap.max_rows = 3;
            ui.painter().layout_job(job)
        };
        let (r, resp) = ui.allocate_exact_size(vec2(w, 100.0), egui::Sense::click());
        if ui.is_rect_visible(r) {
            let picture = self
                .shots
                .entry(m.id)
                .or_insert_with(|| {
                    picture_of(m.id).and_then(|b| crate::imgfmt::load(b).ok()).map(|i| {
                        let i = i.to_rgba8();
                        crate::ui::texture::upload(
                            &ui.ctx(),
                            format!("module_{}", m.id),
                            [i.width() as usize, i.height() as usize],
                            &i,
                            egui::TextureOptions::LINEAR,
                        )
                    })
                })
                .clone();
            let p = ui.painter();
            let hot = resp.hovered();
            brick_face(p, r, hot, false, false);
            let view = Rect::from_min_size(pos2(r.left() + 10.0, r.center().y - ph * 0.5), vec2(pw, ph));
            match picture {
                Some(t) => {
                    p.image(t.id(), view, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    p.rect_filled(view, 6.0, theme::INK0);
                    hearth::mark(p, m.id, view.center(), 1.4, hearth::glaze(m.id));
                }
            }
            p.rect_filled(Rect::from_min_size(view.left_bottom(), vec2(pw, 3.0)), 1.0, hearth::glaze(m.id));
            let x = view.right() + 14.0;
            theme::text_fit(
                p,
                pos2(x, r.top() + 19.0),
                egui::Align2::LEFT_CENTER,
                m.title,
                egui::FontId::new(16.0, theme::semibold()),
                theme::BONE,
                text_w - 92.0,
                false,
            );
            p.galley(pos2(x, r.top() + 34.0), blurb, theme::BONE2);
            p.text(
                pos2(r.right() - 12.0, r.top() + 19.0),
                egui::Align2::RIGHT_CENTER,
                "+ Add",
                egui::FontId::new(13.0, theme::semibold()),
                if hot { Color32::WHITE } else { theme::EMBER_HI },
            );
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Add {}", m.title)));
        if resp.on_hover_text(m.blurb).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            acts.push(Act::Add(m));
        }
    }
}

fn group_colour(g: &str) -> Color32 {
    suite::MODULES.iter().find(|m| m.group == g).map_or(theme::EMBER_HI, |m| hearth::glaze(m.id))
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
    }
}

fn picture_of(id: &str) -> Option<&'static [u8]> {
    Some(match id {
        "assets" => include_bytes!("../../assets/modules/assets.jpg"),
        "audio" => include_bytes!("../../assets/modules/audio.jpg"),
        "board" => include_bytes!("../../assets/modules/board.jpg"),
        "brushes" => include_bytes!("../../assets/modules/brushes.jpg"),
        "cut" => include_bytes!("../../assets/modules/cut.jpg"),
        "database" => include_bytes!("../../assets/modules/database.jpg"),
        "engine" => include_bytes!("../../assets/modules/engine.jpg"),
        "foley" => include_bytes!("../../assets/modules/foley.jpg"),
        "fonts" => include_bytes!("../../assets/modules/fonts.jpg"),
        "jams" => include_bytes!("../../assets/modules/jams.jpg"),
        "level" => include_bytes!("../../assets/modules/level.jpg"),
        "mind" => include_bytes!("../../assets/modules/mind.jpg"),
        "model" => include_bytes!("../../assets/modules/model.jpg"),
        "notes" => include_bytes!("../../assets/modules/notes.jpg"),
        "paint" => include_bytes!("../../assets/modules/paint.jpg"),
        "particles" => include_bytes!("../../assets/modules/particles.jpg"),
        "pixel" => include_bytes!("../../assets/modules/pixel.jpg"),
        "playtest" => include_bytes!("../../assets/modules/playtest.jpg"),
        "pose" => include_bytes!("../../assets/modules/pose.jpg"),
        "present" => include_bytes!("../../assets/modules/present.jpg"),
        "ref" => include_bytes!("../../assets/modules/ref.jpg"),
        "rig" => include_bytes!("../../assets/modules/rig.jpg"),
        "rooms" => include_bytes!("../../assets/modules/rooms.jpg"),
        "scenes" => include_bytes!("../../assets/modules/scenes.jpg"),
        "scribe" => include_bytes!("../../assets/modules/scribe.jpg"),
        "story" => include_bytes!("../../assets/modules/story.jpg"),
        "texture" => include_bytes!("../../assets/modules/texture.jpg"),
        "tiles" => include_bytes!("../../assets/modules/tiles.jpg"),
        "ui" => include_bytes!("../../assets/modules/ui.jpg"),
        _ => return None,
    })
}

fn float_card(p: &Painter, r: Rect) {
    p.add(Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(r, 12));
    p.rect_filled(r, 12.0, theme::INK1);
    p.rect_stroke(r, 12.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 16)), egui::StrokeKind::Inside);
}
fn mark_well(p: &Painter, r: Rect, m: &suite::Module) {
    let g = hearth::glaze(m.id);
    p.rect_filled(r, 8.0, theme::INK0);
    p.rect_filled(r, 8.0, Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), 20));
    p.line_segment([r.left_top() + vec2(6.0, 0.5), r.right_top() + vec2(-6.0, 0.5)], Stroke::new(1.0, Color32::from_black_alpha(160)));
    p.line_segment(
        [r.left_bottom() + vec2(6.0, -0.5), r.right_bottom() + vec2(-6.0, -0.5)],
        Stroke::new(1.0, Color32::from_white_alpha(12)),
    );
    hearth::mark(p, m.id, r.center(), r.height() / 36.0 * 0.66, g);
}
fn in_this_project(
    wall: &[&'static suite::Module],
    used: &std::collections::BTreeMap<&'static str, usize>,
) -> Vec<(&'static suite::Module, usize)> {
    wall.iter().copied().filter_map(|m| used.get(suite::base_id(m.id)).map(|n| (m, *n))).collect()
}
fn file_count(n: usize) -> String {
    if n == 1 { "1 file".into() } else { format!("{n} files") }
}
fn project_card(p: &Painter, r: Rect, m: &suite::Module, words: &str, hot: bool) {
    let g = hearth::glaze(m.id);
    p.rect_filled(r, 9.0, theme::INK2);
    p.rect_filled(r, 9.0, g.gamma_multiply(if hot { 0.22 } else { 0.13 }));
    p.rect_stroke(r, 9.0, Stroke::new(1.5, g.gamma_multiply(if hot { 1.0 } else { 0.75 })), egui::StrokeKind::Inside);
    let well = Rect::from_min_size(pos2(r.left() + 11.0, r.center().y - 18.0), vec2(36.0, 36.0));
    mark_well(p, well, m);
    let tx = well.right() + 12.0;
    let room = r.right() - tx - 10.0;
    theme::text_fit(
        p,
        pos2(tx, r.center().y - 10.0),
        egui::Align2::LEFT_CENTER,
        m.title,
        egui::FontId::new(16.0, theme::semibold()),
        theme::BONE,
        room,
        true,
    );
    theme::text_fit(
        p,
        pos2(tx, r.center().y + 11.0),
        egui::Align2::LEFT_CENTER,
        words,
        egui::FontId::proportional(12.0),
        theme::BONE2,
        room,
        false,
    );
}
fn heading(ui: &mut egui::Ui, p: &Painter, w: f32, title: &str, hint: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(w, 20.0), egui::Sense::hover());
    let t = p.text(
        pos2(r.left() + 2.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(13.0, theme::logo_font()),
        theme::EMBER_HI,
    );
    if !hint.is_empty() {
        theme::text_fit(
            p,
            pos2(t.right() + 12.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            hint,
            egui::FontId::proportional(12.0),
            theme::BONE3,
            r.right() - t.right() - 14.0,
            false,
        );
    }
    ui.add_space(6.0);
}
fn brick_face(p: &Painter, r: Rect, hot: bool, down: bool, lit: bool) {
    p.rect_filled(
        r,
        8.0,
        if down {
            Color32::from_rgb(36, 28, 26)
        } else if hot || lit {
            theme::INK3
        } else {
            theme::INK2
        },
    );
    p.line_segment(
        [r.left_top() + vec2(8.0, 0.5), r.right_top() + vec2(-8.0, 0.5)],
        Stroke::new(1.0, Color32::from_white_alpha(if down { 6 } else { 18 })),
    );
    p.line_segment(
        [r.left_bottom() + vec2(8.0, -0.5), r.right_bottom() + vec2(-8.0, -0.5)],
        Stroke::new(1.0, Color32::from_black_alpha(150)),
    );
    p.rect_stroke(
        r,
        8.0,
        if hot || lit {
            Stroke::new(1.5, theme::a_ember(190))
        } else {
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 14))
        },
        egui::StrokeKind::Inside,
    );
}
fn shelf_row(p: &Painter, r: Rect, m: &suite::Module, hot: bool, down: bool, lit: bool) {
    brick_face(p, r, hot, down, lit);
    let well = Rect::from_min_size(pos2(r.left() + 5.0, r.center().y - 14.0), vec2(28.0, 28.0));
    mark_well(p, well, m);
    theme::text_fit(
        p,
        pos2(well.right() + 10.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        m.title,
        egui::FontId::new(13.0, theme::medium()),
        if hot || lit { Color32::WHITE } else { theme::BONE },
        r.right() - well.right() - 16.0,
        false,
    );
}
fn pin_tile(p: &Painter, r: Rect, m: &suite::Module, k: usize, hot: bool, down: bool) {
    p.add(Shadow { offset: [0, 3], blur: 10, spread: 0, color: Color32::from_black_alpha(if hot { 120 } else { 90 }) }.as_shape(r, 9));
    brick_face(p, r, hot, down, false);
    let g = hearth::glaze(m.id);
    p.rect_filled(Rect::from_min_size(pos2(r.left() + 9.0, r.bottom() - 3.5), vec2(r.width() - 18.0, 3.5)), 2.0, g);
    mark_well(p, Rect::from_center_size(pos2(r.center().x, r.top() + 36.0), vec2(46.0, 46.0)), m);
    theme::text_fit(
        p,
        pos2(r.center().x, r.bottom() - 19.0),
        egui::Align2::CENTER_CENTER,
        m.title,
        egui::FontId::new(16.0, theme::medium()),
        if hot { Color32::WHITE } else { theme::BONE },
        r.width() - 12.0,
        false,
    );
    if r.width() >= 80.0 {
        p.text(
            r.right_top() + vec2(-9.0, 7.0),
            egui::Align2::RIGHT_TOP,
            (k + 1).to_string(),
            egui::FontId::proportional(11.0),
            theme::BONE3,
        );
    }
}
fn module_menu(
    resp: egui::Response,
    m: &'static suite::Module,
    recent: &[(SystemTime, PathBuf, &'static suite::Module)],
    pins: &[String],
    acts: &mut Vec<Act>,
) {
    let files: Vec<&PathBuf> = recent.iter().filter(|x| x.2.id == m.id).map(|x| &x.1).collect();
    let at = pins.iter().position(|x| x == m.id);
    resp.context_menu(|ui| {
        ui.set_min_width(220.0);
        if crate::theme::btn_any(ui, format!("Open Kiln {}", m.title)).clicked() {
            acts.push(Act::Open(m));
            ui.close();
        }
        if at.is_some() {
            if crate::theme::btn(ui, "Unpin").clicked() {
                acts.push(Act::SetPins(pins.iter().filter(|x| *x != m.id).cloned().collect()));
                ui.close();
            }
        } else if ui
            .add_enabled(pins.len() < PIN_MAX, egui::Button::new("Pin to the top"))
            .on_disabled_hover_text("All six pins are taken. Drag this onto one to swap it in")
            .clicked()
        {
            acts.push(Act::SetPins(place_pin(pins, m.id, pins.len())));
            ui.close();
        }
        if !files.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Recent files").small().color(theme::BONE3));
            for file in files.iter().take(6) {
                if crate::theme::btn_any(ui, file_name(file)).on_hover_text(file.display().to_string()).clicked() {
                    acts.push(Act::OpenFile(m, (*file).clone()));
                    ui.close();
                }
            }
        }
        ui.separator();
        if ui
            .button(crate::theme::danger("Take off the wall"))
            .on_hover_text("Hides this module from the wall. Its files stay where they are; add it back any time")
            .clicked()
        {
            acts.push(Act::Remove(m));
            ui.close();
        }
    });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui(|ui| {
        ui.set_max_width(320.0);
        ui.label(
            egui::RichText::new(format!("Kiln {}", m.title)).font(egui::FontId::new(13.0, theme::logo_font())).color(hearth::glaze(m.id)),
        );
        ui.label(m.blurb);
        let keys = at.map_or(String::new(), |k| format!("Ctrl+{} · ", k + 1));
        ui.label(
            egui::RichText::new(if m.ext.is_empty() {
                format!("{keys}Saved automatically · right-click for more")
            } else {
                format!("{keys}Saves .{} files · right-click for more", m.ext)
            })
            .small()
            .color(theme::BONE3),
        );
    });
}
fn slot(p: &Painter, r: Rect, hot: bool, label: &str) {
    p.rect_filled(r, 8.0, Color32::from_rgba_unmultiplied(12, 9, 8, 210));
    p.line_segment([r.left_top() + vec2(8.0, 0.5), r.right_top() + vec2(-8.0, 0.5)], Stroke::new(1.0, Color32::from_black_alpha(200)));
    p.rect_stroke(r, 8.0, Stroke::new(1.0, if hot { theme::a_ember(170) } else { theme::LINE }), egui::StrokeKind::Inside);
    let col = if hot { theme::EMBER_HI } else { theme::BONE2 };
    let g = p.layout_no_wrap(label.to_string(), egui::FontId::new(13.0, theme::medium()), col);
    let x = r.center().x - (g.size().x + 22.0) * 0.5;
    theme::glyph(p, "plus", pos2(x + 7.0, r.center().y), col);
    p.galley(pos2(x + 22.0, r.center().y - g.size().y * 0.5), g, col);
}

#[cfg(test)]
#[path = "../../tests/unit/app/home/tests.rs"]
mod tests;
