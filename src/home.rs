//! The home screen (the Wall tab). The forge's heat drifts behind everything. On the left, a floating card to get back into work: a
//! search field and the files opened last in any module. On the right, the user's modules as fired-brick tiles laid in running bond,
//! one course per category; a click opens the module as a tab. Modules not added are not shown; the empty slot at the end adds one.
//! Nothing moves on its own except the heat and a few sparks; hover and press are the only other changes.
use crate::{hearth, suite, theme};
use eframe::egui::{self, epaint::Shadow, pos2, vec2, Color32, Painter, Rect, Stroke};
use std::{path::{Path, PathBuf}, time::SystemTime};

pub enum Act { Open(&'static suite::Module), OpenFile(&'static suite::Module, PathBuf), Add(&'static suite::Module), Remove(&'static suite::Module), OpenDialog }

/// A spark drifting up from the ember bed: where it started, when, how fast it rises and how long it lives.
struct Spark { x: f32, born: f64, rise: f32, life: f32, sway: f32 }
pub struct Home { /** modules whose file is downloading */ pub downloading: Vec<&'static suite::Module>, /** rising embers on */ pub embers: bool, /** where saved previews of files are kept */ pub thumbs: Option<PathBuf>,
    sparks: Vec<Spark>, seed: u32, previews: std::collections::HashMap<PathBuf, (SystemTime, Option<egui::TextureHandle>)>, find: String, adding: bool }

impl Default for Home { fn default() -> Self { Home { downloading: vec![], embers: true, thumbs: None, sparks: vec![], seed: 0x2545_F491, previews: Default::default(), find: String::new(), adding: false } } }
/// Where the preview of a file is kept: one PNG per file path, in the data folder.
pub fn thumb_path(dir: &Path, file: &Path) -> PathBuf { let mut h = 0xcbf2_9ce4_8422_2325u64; for b in file.display().to_string().bytes() { h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3); } dir.join(format!("{h:016x}.png")) }
fn file_name(p: &Path) -> String { p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string()) }
/// "just now", "12 min ago", "3 h ago", "yesterday", "5 days ago", or the date.
pub fn ago(t: SystemTime) -> String {
    let s = SystemTime::now().duration_since(t).map_or(0, |d| d.as_secs());
    match s { 0..=59 => "just now".into(), 60..=3599 => format!("{} min ago", s / 60), 3600..=86_399 => format!("{} h ago", s / 3600), 86_400..=172_799 => "yesterday".into(), 172_800..=2_591_999 => format!("{} days ago", s / 86_400), _ => format!("{} weeks ago", s / 604_800) }
}
fn folder(p: &Path) -> String { let d = p.parent().map(|d| d.display().to_string()).unwrap_or_default(); match std::env::var("HOME") { Ok(h) if d.starts_with(&h) => format!("~{}", &d[h.len()..]), _ => d } }

impl Home {
    pub fn show_add(&mut self) { self.adding = true; }
    /// The saved preview of a file, loaded once and again whenever it is re-captured.
    fn preview(&mut self, ctx: &egui::Context, file: &Path) -> Option<egui::TextureHandle> {
        let path = thumb_path(self.thumbs.as_ref()?, file); let when = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
        if let Some((t, tex)) = self.previews.get(file) { if *t == when { return tex.clone(); } }
        let tex = std::fs::read(&path).ok().and_then(|b| crate::project::decode_rgba(&b)).map(|(w, h, px)| ctx.load_texture(format!("thumb_{}", path.display()), egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px), egui::TextureOptions::LINEAR));
        self.previews.insert(file.to_path_buf(), (when, tex.clone())); tex
    }
    /// `wall`: the modules on the wall, in order. `recent`: files opened last in any of them, newest first.
    pub fn ui(&mut self, ui: &mut egui::Ui, wall: &[&'static suite::Module], recent: &[(SystemTime, PathBuf, &'static suite::Module)]) -> Vec<Act> {
        let mut acts = vec![]; let ctx = ui.ctx().clone(); let rect = ui.max_rect();
        // anything not on the wall can be added: compiled in, or downloaded as a module file
        let missing: Vec<&'static suite::Module> = suite::MODULES.iter().filter(|m| (suite::built(m.id) || crate::plugins::separate(m.id)) && !wall.iter().any(|w| w.id == m.id)).collect();
        let hole = !missing.is_empty() || wall.is_empty();
        let p = ui.painter().clone();
        theme::heat_lines(ui, rect, 0.9);
        if self.embers {
            // a few sparks rising off the bottom edge, where the fire is
            let now = ctx.input(|i| i.time); let bed = rect.bottom(); let mut seed = self.seed; let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed >> 8) as f32 / 16_777_216.0 };
            if self.sparks.len() < 18 && rnd() < 0.08 { let (x, rise, life, sway) = (rect.left() + rnd() * rect.width(), 18.0 + rnd() * 30.0, 4.0 + rnd() * 5.0, rnd() * 6.28); self.sparks.push(Spark { x, born: now, rise, life, sway }); }
            self.seed = seed; self.sparks.retain(|k| ((now - k.born) as f32) < k.life);
            for k in &self.sparks { let t = (now - k.born) as f32; let a = 1.0 - t / k.life; let at = pos2(k.x + (t * 1.3 + k.sway).sin() * 7.0, bed - t * k.rise);
                p.circle_filled(at, 3.5, Color32::from_rgba_unmultiplied(255, 110, 36, (34.0 * a) as u8)); p.circle_filled(at, 1.4, Color32::from_rgba_unmultiplied(255, 200, 120, (200.0 * a) as u8)); }
            if ctx.input(|i| i.focused) { ctx.request_repaint_after(std::time::Duration::from_millis(40)); }
        }
        let f = self.find.trim().to_lowercase(); let hit = |m: &suite::Module| f.is_empty() || m.title.to_lowercase().contains(&f) || m.blurb.to_lowercase().contains(&f);
        // ---- layout: the recent card on the left when there is room, the launcher in the rest
        let panel = (rect.width() >= 880.0).then(|| { let w = (rect.width() * 0.27).clamp(300.0, 380.0); Rect::from_min_max(rect.min + vec2(24.0, 24.0), pos2(rect.left() + 24.0 + w, rect.bottom() - 24.0)) });
        let area = Rect::from_min_max(pos2(panel.map_or(rect.left() + 24.0, |p| p.right() + 32.0), rect.top() + 24.0), rect.max - vec2(24.0, 0.0));
        // ---- the launcher: one course of brick tiles per category, every other course set half a tile in (running bond)
        let (tw, th, gap, lab) = (204.0f32, 62.0f32, 8.0f32, 96.0f32); let pitch = tw + gap; let half = (pitch * 0.5).round();
        let biggest = suite::GROUPS.iter().map(|g| wall.iter().filter(|m| m.group == g.0).count()).max().unwrap_or(0).max(1) + hole as usize;
        let per = (((area.width() - lab - half + gap) / pitch).floor() as usize).clamp(2, 6).min(biggest.max(2));
        let mut courses: Vec<(Option<&'static str>, Vec<Option<&'static suite::Module>>)> = vec![];
        for (g, label) in suite::GROUPS { let here: Vec<&'static suite::Module> = wall.iter().copied().filter(|m| m.group == *g).collect();
            for (k, chunk) in here.chunks(per).enumerate() { courses.push(((k == 0).then_some(*label), chunk.iter().map(|m| Some(*m)).collect())); } }
        if hole { match courses.last_mut() { Some(c) if c.1.len() < per => c.1.push(None), _ => courses.push((None, vec![None])) } }
        let head = 44.0; let block_w = lab + per as f32 * pitch - gap + half; let block_h = head + courses.len() as f32 * (th + gap) - gap;
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| { egui::ScrollArea::vertical().id_salt("home_launcher").auto_shrink([false, false]).show(ui, |ui| {
            let pad = ((area.height() - 24.0 - block_h) * 0.42).max(0.0);
            let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width(), block_h + pad + 24.0), egui::Sense::hover());
            let o = pos2((outer.left() + (outer.width() - block_w) * 0.5).max(outer.left()).round(), outer.top() + pad); let q = ui.painter().clone();
            // header: a scrap of brickwork and the count
            let tiles_x = o.x + lab; theme::brick_motif(&q, Rect::from_min_size(pos2(tiles_x, o.y + 10.0), vec2(22.0, 11.0)), hearth::BRICK);
            let title_r = q.text(pos2(tiles_x + 32.0, o.y + 16.0), egui::Align2::LEFT_CENTER, if wall.is_empty() { "YOUR MODULES".to_string() } else { format!("YOUR MODULES  ·  {}", wall.len()) }, egui::FontId::new(12.5, theme::logo_font()), theme::BONE2);
            let right = courses.iter().enumerate().map(|(row, c)| tiles_x + if row % 2 == 1 { half } else { 0.0 } + c.1.len() as f32 * pitch - gap).fold(tiles_x + tw, f32::max);
            // the hint only when there are modules to right-click and it clears the title (a one-tile wall is narrower than both)
            let hint = q.layout_no_wrap("Right-click a module for more".into(), egui::FontId::proportional(11.5), theme::BONE3);
            if !wall.is_empty() && right - hint.size().x > title_r.right() + 16.0 { q.galley(pos2(right - hint.size().x, o.y + 16.0 - hint.size().y * 0.5), hint, theme::BONE3); }
            for (row, (label, items)) in courses.iter().enumerate() {
                let y = o.y + head + row as f32 * (th + gap); let x = tiles_x + if row % 2 == 1 { half } else { 0.0 };
                if let Some(l) = label { q.text(pos2(o.x, y + th * 0.5), egui::Align2::LEFT_CENTER, *l, egui::FontId::new(11.5, theme::logo_font()), theme::BONE3); }
                for (k, m) in items.iter().enumerate() {
                    let r = Rect::from_min_size(pos2(x + k as f32 * pitch, y), vec2(tw, th));
                    let Some(m) = m else {
                        // the empty slot: where a new module goes
                        let resp = ui.interact(r, ui.scope_id().with("hole"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if missing.is_empty() { "Every module is already on your wall".to_string() } else { format!("{} more {} you can add", missing.len(), if missing.len() == 1 { "module" } else { "modules" }) });
                        slot(&q, r, resp.hovered());
                        if resp.clicked() { self.adding = true; }
                        continue;
                    };
                    let resp = ui.interact(r, ui.scope_id().with(("brick", m.id)), egui::Sense::click()); let dim = !hit(m);
                    brick_tile(&q, r, m, !dim && resp.hovered(), !dim && resp.is_pointer_button_down_on());
                    if dim { q.rect_filled(r, 8.0, Color32::from_rgba_unmultiplied(23, 18, 17, 190)); continue; }
                    let files: Vec<&PathBuf> = recent.iter().filter(|x| x.2.id == m.id).map(|x| &x.1).collect();
                    if resp.clicked() { acts.push(Act::Open(m)); }
                    resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui(|ui| { ui.set_max_width(300.0);
                        ui.label(egui::RichText::new(format!("Kiln {}", m.title)).font(egui::FontId::new(14.0, theme::logo_font())).color(hearth::glaze(m.id))); ui.label(m.blurb);
                        ui.label(egui::RichText::new(if m.ext.is_empty() { "Saved automatically · right-click for more".to_string() } else { format!("Saves .{} files · right-click for more", m.ext) }).small().color(theme::BONE3)); });
                    resp.context_menu(|ui| { ui.set_min_width(220.0);
                        if ui.button(format!("Open Kiln {}", m.title)).clicked() { acts.push(Act::Open(m)); ui.close(); }
                        if !files.is_empty() { ui.separator(); ui.label(egui::RichText::new("Recent files").small().color(theme::BONE3)); for file in files.iter().take(6) { if ui.button(file_name(file)).on_hover_text(file.display().to_string()).clicked() { acts.push(Act::OpenFile(m, (*file).clone())); ui.close(); } } }
                        ui.separator(); if ui.button("Take off the wall").on_hover_text("Hides this module from the wall. Its files stay where they are; add it back any time").clicked() { acts.push(Act::Remove(m)); ui.close(); } });
                }
            }
        }); });
        // ---- the panel: search and recent files
        if let Some(pr) = panel {
            float_card(&p, pr);
            ui.scope_builder(egui::UiBuilder::new().max_rect(pr.shrink2(vec2(18.0, 18.0))), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                let find = ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("Find a module or a file").desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 7)));
                if find.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !f.is_empty() {
                    if let Some(m) = wall.iter().find(|m| hit(m)) { acts.push(Act::Open(m)); } else if let Some((_, file, m)) = recent.iter().find(|x| file_name(&x.1).to_lowercase().contains(&f)) { acts.push(Act::OpenFile(m, file.clone())); }
                    self.find.clear();
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| { ui.label(egui::RichText::new("RECENT FILES").font(egui::FontId::new(12.5, theme::logo_font())).color(theme::BONE2));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add(egui::Button::new(egui::RichText::new("Open…").small()).frame(false)).on_hover_text("Open any Kiln file (Ctrl+O)").clicked() { acts.push(Act::OpenDialog); } }); });
                ui.add_space(4.0);
                let rows: Vec<&(SystemTime, PathBuf, &'static suite::Module)> = recent.iter().filter(|x| f.is_empty() || file_name(&x.1).to_lowercase().contains(&f) || x.2.title.to_lowercase().contains(&f)).collect();
                if rows.is_empty() { ui.add_space(6.0); ui.label(egui::RichText::new(if recent.is_empty() { "Files you save or open in any module show up here." } else { "No recent file matches." }).color(theme::BONE3)); }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (t, file, m) in rows {
                        let preview = self.preview(&ctx, file);
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), egui::Sense::click()); let q = ui.painter();
                        if resp.hovered() { q.rect_filled(r, 7.0, theme::INK2); }
                        let th = Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 7.0), vec2(82.0, 52.0)); q.rect_filled(th, 4.0, theme::INK2);
                        match preview { Some(tex) => { let s = tex.size_vec2(); let k = (th.width() / s.x).max(th.height() / s.y); let uv = vec2(th.width() / (s.x * k), th.height() / (s.y * k)); q.image(tex.id(), th, Rect::from_min_max(pos2(0.0, 0.0), uv.to_pos2()), Color32::WHITE); }
                            None => { q.rect_filled(th, 4.0, Color32::from_rgba_unmultiplied(hearth::glaze(m.id).r(), hearth::glaze(m.id).g(), hearth::glaze(m.id).b(), 22)); hearth::mark(q, m.id, th.center(), 0.7, hearth::glaze(m.id)); } }
                        q.rect_stroke(th, 4.0, Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside); q.rect_filled(Rect::from_min_size(th.left_bottom() - vec2(0.0, 3.0), vec2(th.width(), 3.0)), egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, hearth::glaze(m.id));
                        let clip = q.with_clip_rect(Rect::from_min_max(r.min, pos2(r.right() - 8.0, r.max.y))); let tx = th.right() + 12.0;
                        clip.text(pos2(tx, r.top() + 23.0), egui::Align2::LEFT_CENTER, file.file_stem().map_or_else(|| file_name(file), |n| n.to_string_lossy().to_string()), egui::FontId::new(14.0, theme::semibold()), theme::BONE);
                        clip.text(pos2(tx, r.top() + 43.0), egui::Align2::LEFT_CENTER, format!("{}  ·  {}", m.title, ago(*t)), egui::FontId::proportional(12.0), theme::BONE3);
                        if resp.on_hover_text(format!("{}\n{}", file.display(), folder(file))).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { acts.push(Act::OpenFile(m, file.clone())); }
                    }
                });
            });
        }
        // ---- the list of modules not on the wall
        if self.adding { let mut open = true;
            egui::Window::new("Add a module").open(&mut open).collapsible(false).resizable(false).default_width(500.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(&ctx, |ui| { theme::window_heat(ui);
                if missing.is_empty() { ui.label("Every module is already on your wall."); }
                else { ui.label(egui::RichText::new("Each module is a tool of its own. Add one and it is set into your wall.").color(theme::BONE2)); ui.add_space(8.0); }
                egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| { for (g, label) in suite::GROUPS { let here: Vec<&&'static suite::Module> = missing.iter().filter(|m| m.group == *g).collect(); if here.is_empty() { continue; }
                    ui.add_space(4.0); ui.label(egui::RichText::new(*label).font(egui::FontId::new(11.5, theme::logo_font())).color(theme::BONE3)); ui.add_space(2.0);
                    for m in here { ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), egui::Sense::hover()); mark_well(ui.painter(), r, m);
                    ui.vertical(|ui| { ui.set_width(320.0); ui.label(egui::RichText::new(m.title).strong().color(theme::BONE)); ui.label(egui::RichText::new(m.blurb).small().color(theme::BONE2)); });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.downloading.iter().any(|d| d.id == m.id) { ui.spinner(); ui.label(egui::RichText::new("Downloading").small().color(theme::BONE2)); }
                        else { let dl = !suite::built(m.id); if theme::primary_button(ui, "", if dl { "Download" } else { "Add" }, "").on_hover_text(if dl { "Fetch this module and set it into your wall" } else { "Set it into your wall" }).clicked() { acts.push(Act::Add(m)); } } });
                }); ui.add_space(10.0); } } });
            });
            self.adding = open && !missing.is_empty();
        }
        acts
    }
}

/// A floating card painted by hand (same look as `theme::card()`): soft shadow, INK1 face, 12 px radius, hairline lit edge.
fn float_card(p: &Painter, r: Rect) {
    p.add(Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(r, 12)); p.rect_filled(r, 12.0, theme::INK1);
    p.rect_stroke(r, 12.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 16)), egui::StrokeKind::Inside);
}
/// A recessed square well holding the module's mark in its glaze colour.
fn mark_well(p: &Painter, r: Rect, m: &suite::Module) {
    let g = hearth::glaze(m.id); p.rect_filled(r, 8.0, theme::INK0); p.rect_filled(r, 8.0, Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), 20));
    p.line_segment([r.left_top() + vec2(6.0, 0.5), r.right_top() + vec2(-6.0, 0.5)], Stroke::new(1.0, Color32::from_black_alpha(160)));   // its top lip in shadow
    p.line_segment([r.left_bottom() + vec2(6.0, -0.5), r.right_bottom() + vec2(-6.0, -0.5)], Stroke::new(1.0, Color32::from_white_alpha(12)));   // lower lip catches the fire
    hearth::mark(p, m.id, r.center(), r.height() / 36.0 * 0.66, g);
}
/// A module as a fired brick: brick proportions, a lit top edge and a dark bottom edge (the bevel), its mark in a recessed well, name and tagline.
fn brick_tile(p: &Painter, r: Rect, m: &suite::Module, hot: bool, down: bool) {
    p.add(Shadow { offset: [0, 3], blur: 10, spread: 0, color: Color32::from_black_alpha(if hot { 120 } else { 90 }) }.as_shape(r, 8));
    p.rect_filled(r, 8.0, if down { Color32::from_rgb(36, 28, 26) } else if hot { theme::INK3 } else { theme::INK2 });
    p.line_segment([r.left_top() + vec2(8.0, 0.5), r.right_top() + vec2(-8.0, 0.5)], Stroke::new(1.0, Color32::from_white_alpha(if down { 6 } else { 22 })));
    p.line_segment([r.left_bottom() + vec2(8.0, -0.5), r.right_bottom() + vec2(-8.0, -0.5)], Stroke::new(1.0, Color32::from_black_alpha(150)));
    p.rect_stroke(r, 8.0, if hot { Stroke::new(1.0, theme::a_ember(170)) } else { Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 14)) }, egui::StrokeKind::Inside);
    let well = Rect::from_min_size(pos2(r.left() + 10.0, r.center().y - 21.0), vec2(42.0, 42.0)); mark_well(p, well, m);
    let clip = p.with_clip_rect(Rect::from_min_max(r.min, r.max - vec2(8.0, 0.0)).intersect(p.clip_rect())); let tx = well.right() + 12.0;
    clip.text(pos2(tx, r.center().y - 9.0), egui::Align2::LEFT_CENTER, m.title, egui::FontId::new(14.0, theme::medium()), if hot { Color32::WHITE } else { theme::BONE });
    clip.text(pos2(tx, r.center().y + 10.0), egui::Align2::LEFT_CENTER, m.tagline, egui::FontId::proportional(12.0), theme::BONE3);
}
/// The empty slot at the end of the bond: recessed, a brick scrap and "Add module".
fn slot(p: &Painter, r: Rect, hot: bool) {
    p.rect_filled(r, 8.0, Color32::from_rgba_unmultiplied(12, 9, 8, 210));
    p.line_segment([r.left_top() + vec2(8.0, 0.5), r.right_top() + vec2(-8.0, 0.5)], Stroke::new(1.0, Color32::from_black_alpha(200)));
    p.rect_stroke(r, 8.0, Stroke::new(1.0, if hot { theme::a_ember(170) } else { theme::LINE }), egui::StrokeKind::Inside);
    let col = if hot { theme::EMBER_HI } else { theme::BONE2 }; let g = p.layout_no_wrap("Add module".into(), egui::FontId::new(13.0, theme::medium()), col);
    let x = r.center().x - (g.size().x + 22.0) * 0.5; theme::glyph(p, "plus", pos2(x + 7.0, r.center().y), col); p.galley(pos2(x + 22.0, r.center().y - g.size().y * 0.5), g, col);
}

#[cfg(test)]
mod tests { #[test] fn ago_reads_naturally() { let now = std::time::SystemTime::now(); assert_eq!(super::ago(now), "just now"); assert_eq!(super::ago(now - std::time::Duration::from_secs(7200)), "2 h ago"); assert_eq!(super::ago(now - std::time::Duration::from_secs(100_000)), "yesterday"); } }
