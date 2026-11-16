//! The home screen (the Wall tab). A dark chimney lit only from the embers below. On the left, a panel to get back into work: a
//! search field and the files opened last in any module. On the right, the user's modules as small glazed bricks set into the
//! wall; a click opens the module as a tab. Modules not added are not shown; the empty cell in the wall adds one.
//! Nothing moves on its own; hover and press are the only changes.
use crate::{hearth::{self, Bond}, suite, theme};
use eframe::egui::{self, pos2, vec2, Color32, Rect, Stroke};
use std::{path::{Path, PathBuf}, time::SystemTime};

pub enum Act { Open(&'static suite::Module), OpenFile(&'static suite::Module, PathBuf), Add(&'static suite::Module), Remove(&'static suite::Module), OpenDialog }

/// A spark drifting up from the ember bed: where it started, when, how fast it rises and how long it lives.
struct Spark { x: f32, born: f64, rise: f32, life: f32, sway: f32 }
pub struct Home { /** modules whose file is downloading */ pub downloading: Vec<&'static suite::Module>, /** rising embers on */ pub embers: bool, /** where saved previews of files are kept */ pub thumbs: Option<PathBuf>,
    sparks: Vec<Spark>, seed: u32, previews: std::collections::HashMap<PathBuf, (SystemTime, Option<egui::TextureHandle>)>, find: String, adding: bool, wall: Option<(egui::TextureHandle, (usize, usize, Vec<&'static str>, bool, u32))> }

impl Default for Home { fn default() -> Self { Home { downloading: vec![], embers: true, thumbs: None, sparks: vec![], seed: 0x2545_F491, previews: Default::default(), find: String::new(), adding: false, wall: None } } }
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
        let mut acts = vec![]; let ctx = ui.ctx().clone(); let rect = ui.max_rect(); let ppp = ctx.pixels_per_point();
        // anything not on the wall can be added: compiled in, or downloaded as a module file
        let missing: Vec<&'static suite::Module> = suite::MODULES.iter().filter(|m| (suite::built(m.id) || crate::plugins::separate(m.id)) && !wall.iter().any(|w| w.id == m.id)).collect();
        let hole = !missing.is_empty(); let n = wall.len() + hole as usize;
        // ---- layout: the recent panel on the left when there is room, the bricks centred in the rest of the wall
        let s = (rect.height() / 860.0).clamp(0.9, 1.15); let ember = (54.0 * s).round();
        let panel = (rect.width() >= 880.0).then(|| Rect::from_min_max(rect.min + vec2(24.0, 24.0), pos2(rect.left() + 24.0 + 340.0, rect.bottom() - ember - 24.0)));
        let x0 = panel.map_or(rect.left(), |p| p.right() + 16.0);
        // ---- the wall, baked at the window's pixel size
        let (w, h) = ((rect.width() * ppp).round().max(1.0) as usize, (rect.height() * ppp).round().max(1.0) as usize);
        // one shelf per category, in the order of `suite::GROUPS`; a category with more bricks than fit runs on to the next course,
        // and the empty cell goes at the end of the last course (or on a course of its own)
        let fit = ((((rect.right() - x0) * ppp) + 6.0 * s * ppp) / ((172.0 + 6.0) * s * ppp)).floor() as usize;
        let per = suite::GROUPS.iter().map(|g| wall.iter().filter(|m| m.group == g.0).count()).max().unwrap_or(3).clamp(3, 5).min(fit.max(2));
        let (mut courses, mut labels, mut order): (Vec<usize>, Vec<Option<&'static str>>, Vec<&'static suite::Module>) = (vec![], vec![], vec![]);
        for (g, label) in suite::GROUPS { let mut rest: Vec<&'static suite::Module> = wall.iter().copied().filter(|m| m.group == *g).collect(); let mut first = true;
            while !rest.is_empty() { let take = rest.len().min(Bond::cap(per, courses.len())); courses.push(take); labels.push(first.then_some(*label)); order.extend(rest.drain(..take)); first = false; } }
        if hole || wall.is_empty() { let last = courses.len().checked_sub(1); match last { Some(i) if courses[i] < Bond::cap(per, i) => courses[i] += 1, _ => { courses.push(1); labels.push(None); } } }
        let bond = Bond::new((x0 - rect.left()) * ppp, w as f32, 0.0, h as f32 - ember * ppp, per, &courses, s * ppp);
        let key = (w, h, order.iter().map(|m| m.id).collect::<Vec<_>>(), hole, (x0 * 4.0) as u32);
        if self.wall.as_ref().is_none_or(|t| t.1 != key) {
            let mut glazes: Vec<Option<Color32>> = order.iter().map(|m| Some(hearth::glaze(m.id))).collect(); if hole || wall.is_empty() { glazes.push(None); }
            let img = hearth::bake_wall(w, h, &bond, &glazes, s * ppp);
            match &mut self.wall { Some(t) => { t.0.set(img, egui::TextureOptions::NEAREST); t.1 = key; } None => self.wall = Some((ctx.load_texture("kiln_wall", img, egui::TextureOptions::NEAREST), key)) }
        }
        let p = ui.painter().clone();
        if let Some(t) = &self.wall { p.image(t.0.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
        let place = |i: usize| { let r = bond.rect(i); Rect::from_min_max(rect.min + r.min.to_vec2() / ppp, rect.min + r.max.to_vec2() / ppp) };
        if self.embers {
            let now = ctx.input(|i| i.time); let bed = rect.bottom() - ember; let mut seed = self.seed; let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed >> 8) as f32 / 16_777_216.0 };
            if self.sparks.len() < 40 && rnd() < 0.22 { let (x, rise, life, sway) = (rect.left() + rnd() * rect.width(), 22.0 + rnd() * 40.0, 3.0 + rnd() * 4.0, rnd() * 6.28); self.sparks.push(Spark { x, born: now, rise, life, sway }); }
            self.seed = seed; self.sparks.retain(|k| ((now - k.born) as f32) < k.life);
            for k in &self.sparks { let t = (now - k.born) as f32; let a = 1.0 - t / k.life; let at = pos2(k.x + (t * 1.3 + k.sway).sin() * 7.0, bed + 6.0 - t * k.rise);
                p.circle_filled(at, 4.5, Color32::from_rgba_unmultiplied(255, 110, 36, (46.0 * a) as u8)); p.circle_filled(at, 1.8, Color32::from_rgba_unmultiplied(255, 200, 120, (240.0 * a) as u8)); }
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        let f = self.find.trim().to_lowercase(); let hit = |m: &suite::Module| f.is_empty() || m.title.to_lowercase().contains(&f) || m.blurb.to_lowercase().contains(&f);
        // ---- a label chalked above the bricks
        if n > 0 { let top = (0..n).map(|i| place(i).top()).fold(f32::MAX, f32::min); let mid = (0..n).map(|i| place(i).center().x).sum::<f32>() / n as f32;
            p.text(pos2(mid, top - 18.0), egui::Align2::CENTER_CENTER, if wall.is_empty() { "YOUR MODULES".to_string() } else { format!("YOUR MODULES  ·  {}", wall.len()) }, egui::FontId::new(12.0, theme::logo_font()), theme::BONE3); }
        // ---- each shelf's name, painted on the wall beside its first course
        let mut first = 0; for (row, c) in courses.iter().enumerate() { if let Some(l) = labels[row] { let r = place(first);
            p.text(pos2(r.left() - 14.0, r.center().y), egui::Align2::RIGHT_CENTER, l, egui::FontId::new(11.5, theme::logo_font()), theme::BONE3); } first += c; }
        // ---- module bricks: lettering, pointer, click
        for (k, m) in order.iter().enumerate() {
            let r = place(k); let resp = ui.interact(r, ui.scope_id().with(("brick", m.id)), egui::Sense::click()); let dim = !hit(m);
            hearth::mark(&p, m.id, pos2(r.left() + 24.0 * s, r.center().y), 0.62 * s, hearth::INK);
            hearth::stamp(&p, pos2(r.left() + 47.0 * s, r.center().y - 7.5 * s), egui::Align2::LEFT_CENTER, &m.title.to_uppercase(), egui::FontId::new(13.5 * s, theme::logo_font()));
            p.with_clip_rect(r.shrink(3.0)).text(pos2(r.left() + 47.0 * s, r.center().y + 9.0 * s), egui::Align2::LEFT_CENTER, m.tagline, egui::FontId::proportional(11.0 * s), Color32::from_rgba_unmultiplied(28, 18, 16, 190));
            if dim { p.rect_filled(r, 1.0, Color32::from_black_alpha(185)); continue; }
            if resp.is_pointer_button_down_on() { p.rect_filled(r, 1.0, Color32::from_black_alpha(70)); }
            else if resp.hovered() { p.rect_stroke(r.expand(2.0), 3.0, Stroke::new(1.5, theme::EMBER_HI), egui::StrokeKind::Outside); }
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
        // ---- the empty cell: where a new module goes
        if hole || wall.is_empty() {
            let r = place(order.len()); let resp = ui.interact(r, ui.scope_id().with("hole"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{} more {} you can add", missing.len(), if missing.len() == 1 { "module" } else { "modules" }));
            p.text(r.center(), egui::Align2::CENTER_CENTER, "+  Add module", egui::FontId::new(13.0 * s, theme::logo_font()), if resp.hovered() { theme::EMBER_HI } else { theme::BONE3 });
            if resp.hovered() { p.rect_stroke(r.expand(2.0), 3.0, Stroke::new(1.5, theme::EMBER_HI), egui::StrokeKind::Outside); }
            if resp.clicked() { self.adding = true; }
        }
        // ---- the panel: search and recent files
        if let Some(pr) = panel {
            p.rect_filled(pr, 10.0, Color32::from_rgba_unmultiplied(18, 14, 13, 236)); p.rect_stroke(pr, 10.0, Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
            ui.scope_builder(egui::UiBuilder::new().max_rect(pr.shrink2(vec2(18.0, 18.0))), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                let find = ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("Find a module or a file").desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 7)));
                if find.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !f.is_empty() {
                    if let Some(m) = wall.iter().find(|m| hit(m)) { acts.push(Act::Open(m)); } else if let Some((_, file, m)) = recent.iter().find(|x| file_name(&x.1).to_lowercase().contains(&f)) { acts.push(Act::OpenFile(m, file.clone())); }
                    self.find.clear();
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| { ui.label(egui::RichText::new("RECENT FILES").font(egui::FontId::new(12.0, theme::logo_font())).color(theme::BONE3));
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
                            None => hearth::tile(q, Rect::from_center_size(th.center(), vec2(40.0, 26.0)), m, false) }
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
            egui::Window::new(egui::RichText::new("ADD A MODULE").font(egui::FontId::new(14.0, theme::logo_font()))).open(&mut open).collapsible(false).resizable(false).default_width(500.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(&ctx, |ui| {
                if missing.is_empty() { ui.label("Every module is already on your wall."); }
                else { ui.label(egui::RichText::new("Each module is a tool of its own. Add one and it is set into your wall.").color(theme::BONE2)); ui.add_space(8.0); }
                egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| { for (g, label) in suite::GROUPS { let here: Vec<&&'static suite::Module> = missing.iter().filter(|m| m.group == *g).collect(); if here.is_empty() { continue; }
                    ui.add_space(4.0); ui.label(egui::RichText::new(*label).font(egui::FontId::new(11.5, theme::logo_font())).color(theme::BONE3)); ui.add_space(2.0);
                    for m in here { ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(46.0, 30.0), egui::Sense::hover()); hearth::tile(ui.painter(), r, m, false);
                    ui.vertical(|ui| { ui.set_width(320.0); ui.label(egui::RichText::new(m.title).strong().color(theme::BONE)); ui.label(egui::RichText::new(m.blurb).small().color(theme::BONE2)); });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.downloading.iter().any(|d| d.id == m.id) { ui.spinner(); ui.label(egui::RichText::new("Downloading").small().color(theme::BONE2)); }
                        else { let dl = !suite::built(m.id); if ui.add(egui::Button::new(egui::RichText::new(if dl { "Download" } else { "Add" }).strong().color(theme::INK0)).fill(theme::EMBER).min_size(vec2(if dl { 92.0 } else { 60.0 }, 28.0))).on_hover_text(if dl { "Fetch this module and set it into your wall" } else { "Set it into your wall" }).clicked() { acts.push(Act::Add(m)); } } });
                }); ui.add_space(10.0); } } });
            });
            self.adding = open && !missing.is_empty();
        }
        acts
    }
}

#[cfg(test)]
mod tests { #[test] fn ago_reads_naturally() { let now = std::time::SystemTime::now(); assert_eq!(super::ago(now), "just now"); assert_eq!(super::ago(now - std::time::Duration::from_secs(7200)), "2 h ago"); assert_eq!(super::ago(now - std::time::Duration::from_secs(100_000)), "yesterday"); } }
