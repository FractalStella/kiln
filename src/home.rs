use crate::{hearth, suite, theme};
use eframe::egui::{self, epaint::Shadow, pos2, vec2, Color32, Painter, Rect, Stroke};
use std::{path::{Path, PathBuf}, time::SystemTime};

pub enum Act { Open(&'static suite::Module), OpenFile(&'static suite::Module, PathBuf), Add(&'static suite::Module), Remove(&'static suite::Module), OpenDialog, AddCollection, PickCollection(usize), RemoveCollection(usize) }

struct Spark { x: f32, born: f64, rise: f32, life: f32, sway: f32 }
pub struct Home {  pub downloading: Vec<&'static suite::Module>,  pub embers: bool,  pub thumbs: Option<PathBuf>,
    pub cat: usize, pub shelf_mode: bool, pub collections: Vec<String>, pub collection: usize,
    sparks: Vec<Spark>, seed: u32, previews: std::collections::HashMap<PathBuf, (SystemTime, Option<egui::TextureHandle>)>, pub(crate) find: String, pub(crate) adding: bool }

impl Default for Home { fn default() -> Self { Home { downloading: vec![], embers: true, thumbs: None, cat: 0, shelf_mode: false, collections: vec![], collection: 0, sparks: vec![], seed: 0x2545_F491, previews: Default::default(), find: String::new(), adding: false } } }
pub fn thumb_path(dir: &Path, file: &Path) -> PathBuf { let mut h = 0xcbf2_9ce4_8422_2325u64; for b in file.display().to_string().bytes() { h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3); } dir.join(format!("{h:016x}.png")) }
fn file_name(p: &Path) -> String { p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string()) }
pub fn ago(t: SystemTime) -> String {
    let s = SystemTime::now().duration_since(t).map_or(0, |d| d.as_secs());
    match s { 0..=59 => "just now".into(), 60..=3599 => format!("{} min ago", s / 60), 3600..=86_399 => format!("{} h ago", s / 3600), 86_400..=172_799 => "yesterday".into(), 172_800..=2_591_999 => format!("{} days ago", s / 86_400), _ => format!("{} weeks ago", s / 604_800) }
}
fn folder(p: &Path) -> String { let d = p.parent().map(|d| d.display().to_string()).unwrap_or_default(); match std::env::var("HOME") { Ok(h) if d.starts_with(&h) => format!("~{}", &d[h.len()..]), _ => d } }

impl Home {
    pub fn show_add(&mut self) { self.adding = true; }
    fn preview(&mut self, ctx: &egui::Context, file: &Path) -> Option<egui::TextureHandle> {
        let path = thumb_path(self.thumbs.as_ref()?, file); let when = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
        if let Some((t, tex)) = self.previews.get(file) { if *t == when { return tex.clone(); } }
        let tex = std::fs::read(&path).ok().and_then(|b| crate::project::decode_rgba(&b)).map(|(w, h, px)| ctx.load_texture(format!("thumb_{}", path.display()), egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px), egui::TextureOptions::LINEAR));
        self.previews.insert(file.to_path_buf(), (when, tex.clone())); tex
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, wall: &[&'static suite::Module], recent: &[(SystemTime, PathBuf, &'static suite::Module)]) -> Vec<Act> {
        let mut acts = vec![]; let ctx = ui.ctx().clone(); let rect = ui.max_rect();
        let missing: Vec<&'static suite::Module> = suite::MODULES.iter().filter(|m| (suite::built(m.id) || crate::plugins::separate(m.id)) && !wall.iter().any(|w| w.id == m.id)).collect();
        let hole = !missing.is_empty() || wall.is_empty();
        let p = ui.painter().clone();
        theme::heat_lines(ui, rect, 0.9);
        crate::wallpaper::draw(ui, rect, "home");
        if self.embers {
            let now = ctx.input(|i| i.time); let bed = rect.bottom(); let mut seed = self.seed; let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed >> 8) as f32 / 16_777_216.0 };
            if self.sparks.len() < 18 && rnd() < 0.08 { let (x, rise, life, sway) = (rect.left() + rnd() * rect.width(), 18.0 + rnd() * 30.0, 4.0 + rnd() * 5.0, rnd() * 6.28); self.sparks.push(Spark { x, born: now, rise, life, sway }); }
            self.seed = seed; self.sparks.retain(|k| ((now - k.born) as f32) < k.life);
            for k in &self.sparks { let t = (now - k.born) as f32; let a = 1.0 - t / k.life; let at = pos2(k.x + (t * 1.3 + k.sway).sin() * 7.0, bed - t * k.rise);
                p.circle_filled(at, 3.5, Color32::from_rgba_unmultiplied(255, 110, 36, (34.0 * a) as u8)); p.circle_filled(at, 1.4, Color32::from_rgba_unmultiplied(255, 200, 120, (200.0 * a) as u8)); }
            if ctx.input(|i| i.focused) { ctx.request_repaint_after(std::time::Duration::from_millis(40)); }
        }
        let f = self.find.trim().to_lowercase(); let hit = |m: &suite::Module| f.is_empty() || m.title.to_lowercase().contains(&f) || m.blurb.to_lowercase().contains(&f);
        let panel: Option<Rect> = None; let _unused = (rect.width() >= 880.0).then(|| { let w = (rect.width() * 0.27).clamp(300.0, 380.0); Rect::from_min_max(rect.min + vec2(24.0, 24.0), pos2(rect.left() + 24.0 + w, rect.bottom() - 24.0)) });
        let area = Rect::from_min_max(pos2(panel.map_or(rect.left() + 24.0, |p| p.right() + 32.0), rect.top() + 24.0), rect.max - vec2(24.0, 0.0));
        let aw: f32 = area.width().min(1480.0); let area = Rect::from_min_size(area.min + vec2(((area.width() - aw) * 0.5).max(0.0), 0.0), vec2(aw, area.height()));
        let (gap, th) = (10.0f32, 80.0f32); let cols: usize = (((aw + gap) / 262.0).floor() as usize).clamp(1, 7); let tw: f32 = (aw - (cols as f32 - 1.0) * gap) / cols as f32;
        if self.cat > 0 && !suite::GROUPS.get(self.cat - 1).is_some_and(|(g, _)| wall.iter().any(|m| m.group == *g)) { self.cat = 0; }
        let accent = |g: &str| wall.iter().find(|m| m.group == g).map_or(theme::EMBER, |m| hearth::glaze(m.id));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| { egui::ScrollArea::vertical().id_salt("home_launcher").auto_shrink([false, false]).show(ui, |ui| {
            let q = ui.painter().clone(); ui.set_width(aw);
            ui.add_space(10.0);
            ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(26.0, 14.0), egui::Sense::hover()); theme::brick_motif(&q, Rect::from_center_size(r.center(), vec2(24.0, 12.0)), hearth::BRICK); ui.label(egui::RichText::new("What are you making?").size(27.0).font(egui::FontId::new(27.0, theme::logo_font())).color(theme::BONE)); });
            ui.label(egui::RichText::new(if wall.is_empty() { "Your wall is empty. Add the modules you want to work with." } else { "Pick a brick. Every module is a tool of its own; they all share your projects. Click to open, right-click for recent files." }).size(13.0).color(theme::BONE2));
            ui.add_space(12.0);
            let find = ui.add(egui::TextEdit::singleline(&mut self.find).hint_text(if wall.is_empty() { "Find a file" } else { "Find a module or a file: try pixel, sound, level, story" }).desired_width(aw.min(680.0)).font(egui::FontId::proportional(16.0)).margin(egui::Margin::symmetric(14, 10)));
            if ui.memory(|m| m.focused().is_none()) && !self.adding { find.request_focus(); }
            if find.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !f.is_empty() {
                if let Some(m) = wall.iter().find(|m| hit(m)) { acts.push(Act::Open(m)); } else if let Some((_, file, m)) = recent.iter().find(|x| file_name(&x.1).to_lowercase().contains(&f)) { acts.push(Act::OpenFile(m, file.clone())); }
                self.find.clear();
            }
            ui.add_space(12.0);
            let groups_here: usize = suite::GROUPS.iter().filter(|(g, _)| wall.iter().any(|m| m.group == *g)).count();
            if groups_here > 1 { ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                let mut chips: Vec<(String, usize, Color32)> = vec![(format!("All  {}", wall.len()), 0, theme::EMBER)];
                for (i, (g, label)) in suite::GROUPS.iter().enumerate() { let n = wall.iter().filter(|m| m.group == *g).count(); if n > 0 { chips.push((format!("{}  {}", nice_group(label), n), i + 1, accent(g))); } }
                for (text, idx, col) in &chips { let on = self.cat == *idx; let gal = ui.painter().layout_no_wrap(text.clone(), egui::FontId::new(13.5, theme::medium()), if on { Color32::WHITE } else { theme::BONE2 }); let (r, resp) = ui.allocate_exact_size(vec2(gal.size().x + 28.0, 32.0), egui::Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, text));
                    let p = ui.painter(); p.rect_filled(r, 16.0, if on { Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 70) } else if resp.hovered() { theme::INK3 } else { theme::INK2 });
                    p.rect_stroke(r, 16.0, Stroke::new(1.0, if on { *col } else { Color32::from_rgba_unmultiplied(255, 236, 220, 18) }), egui::StrokeKind::Inside); p.galley(pos2(r.left() + 14.0, r.center().y - gal.size().y * 0.5), gal, if on { Color32::WHITE } else { theme::BONE2 });
                    if resp.clicked() { self.cat = *idx; } } }); ui.add_space(18.0); }
            let browsing = self.cat == 0;
            let shown_recent: Vec<&(SystemTime, PathBuf, &'static suite::Module)> = recent.iter().filter(|x| wall.iter().any(|w| w.id == x.2.id) && (f.is_empty() || file_name(&x.1).to_lowercase().contains(&f))).take(cols * 2).collect();
            if browsing && !shown_recent.is_empty() {
                let (hr, _) = ui.allocate_exact_size(vec2(aw, 26.0), egui::Sense::hover());
                q.text(pos2(hr.left() + 2.0, hr.center().y), egui::Align2::LEFT_CENTER, "RECENT FILES", egui::FontId::new(14.0, theme::logo_font()), theme::EMBER_HI);
                ui.add_space(6.0);
                let card_h: f32 = 72.0; let rows: usize = shown_recent.len().div_ceil(cols);
                let (area, _) = ui.allocate_exact_size(vec2(aw, rows as f32 * (card_h + gap)), egui::Sense::hover());
                for (k, (when, file, m)) in shown_recent.iter().map(|x| (&x.0, &x.1, x.2)).enumerate() {
                    let r = Rect::from_min_size(pos2(area.left() + (k % cols) as f32 * (tw + gap), area.top() + (k / cols) as f32 * (card_h + gap)), vec2(tw, card_h));
                    let resp = ui.interact(r, ui.scope_id().with(("recent_card", k)), egui::Sense::click());
                    q.rect_filled(r, 9.0, if resp.hovered() { theme::INK3 } else { theme::INK2 });
                    q.rect_stroke(r, 9.0, Stroke::new(1.0, if resp.hovered() { theme::a_ember(150) } else { Color32::from_rgba_unmultiplied(255, 236, 220, 16) }), egui::StrokeKind::Inside);
                    let th = Rect::from_min_size(r.left_top() + vec2(8.0, 8.0), vec2(82.0, card_h - 16.0));
                    match self.preview(&ctx, file) { Some(tex) => { let sz = tex.size_vec2(); let kk = (th.width() / sz.x).max(th.height() / sz.y); let uv = vec2(th.width() / (sz.x * kk), th.height() / (sz.y * kk)); q.image(tex.id(), th, Rect::from_min_max(pos2(0.0, 0.0), uv.to_pos2()), Color32::WHITE); }
                        None => { let g = hearth::glaze(m.id); q.rect_filled(th, 5.0, Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), 26)); hearth::mark(&q, m.id, th.center(), 0.7, g); } }
                    q.rect_stroke(th, 5.0, Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
                    let tx = th.right() + 12.0; let room = r.right() - tx - 10.0;
                    theme::text_fit(&q, pos2(tx, r.center().y - 12.0), egui::Align2::LEFT_CENTER, &file.file_stem().map_or_else(|| file_name(file), |n| n.to_string_lossy().to_string()), egui::FontId::new(14.0, theme::semibold()), theme::BONE, room, true);
                    theme::text_fit(&q, pos2(tx, r.center().y + 10.0), egui::Align2::LEFT_CENTER, &format!("{}  ·  {}", m.title, ago(*when)), egui::FontId::proportional(12.0), theme::BONE3, room, false);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &format!("{} {}", file_name(file), m.title)));
                    if resp.on_hover_text(format!("{}\n{}", file.display(), folder(file))).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { acts.push(Act::OpenFile(m, file.clone())); }
                }
                ui.add_space(14.0);
            } else if browsing && f.is_empty() && wall.len() > 6 && recent.is_empty() {
                let (hr, _) = ui.allocate_exact_size(vec2(aw, 26.0), egui::Sense::hover());
                q.text(pos2(hr.left() + 2.0, hr.center().y), egui::Align2::LEFT_CENTER, "START HERE", egui::FontId::new(14.0, theme::logo_font()), theme::EMBER_HI); ui.add_space(6.0);
                let (row, _) = ui.allocate_exact_size(vec2(aw, th + 6.0), egui::Sense::hover());
                for (k, id) in ["engine", "pixel", "texture", "model"].iter().filter(|id| wall.iter().any(|m| m.id == **id)).take(cols.min(4)).enumerate() { if let Some(m) = wall.iter().find(|m| m.id == *id) { let r = Rect::from_min_size(pos2(row.left() + k as f32 * (tw + gap), row.top()), vec2(tw, th)); let resp = ui.interact(r, ui.scope_id().with(("start", m.id)), egui::Sense::click()); brick_tile(&q, r, m, resp.hovered(), resp.is_pointer_button_down_on(), None, true); resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &format!("{} start", m.title))); if resp.clicked() { acts.push(Act::Open(m)); } resp.on_hover_cursor(egui::CursorIcon::PointingHand); } }
                ui.add_space(22.0);
            }
            let mut groups: Vec<(usize, &'static str, &'static str, Vec<&'static suite::Module>)> = vec![];
            for (gi, (g, label)) in suite::GROUPS.iter().enumerate() {
                if self.cat != 0 && self.cat != gi + 1 { continue; }
                let mods: Vec<&'static suite::Module> = wall.iter().copied().filter(|m| m.group == *g && hit(m)).collect(); if mods.is_empty() { continue; }
                groups.push((gi, g, label, mods));
            }
            let mut bands: Vec<Vec<(usize, usize, usize)>> = vec![]; let mut used: usize = 0;
            for (k, (_, _, _, mods)) in groups.iter().enumerate() {
                let c: usize = mods.len().min(cols).max(1);
                if bands.is_empty() || used + c > cols { bands.push(vec![]); used = 0; }
                if let Some(band) = bands.last_mut() { band.push((k, used, c)); }
                used += c;
            }
            for band in &bands {
                let rows_max: usize = band.iter().map(|(k, _, c)| groups[*k].3.len().div_ceil(*c)).max().unwrap_or(1);
                let band_h: f32 = 32.0 + rows_max as f32 * (th + gap);
                let (br, _) = ui.allocate_exact_size(vec2(aw, band_h), egui::Sense::hover());
                for (k, col0, c) in band {
                    let (_, g, label, mods) = &groups[*k];
                    let origin: egui::Pos2 = br.min + vec2(*col0 as f32 * (tw + gap), 0.0); let gw: f32 = *c as f32 * tw + (*c as f32 - 1.0) * gap;
                    let col = accent(g); let hr = Rect::from_min_size(origin, vec2(gw, 26.0));
                    let t = q.text(pos2(hr.left() + 2.0, hr.center().y), egui::Align2::LEFT_CENTER, nice_group(label).to_uppercase(), egui::FontId::new(14.0, theme::logo_font()), col);
                    let cnt = q.text(pos2(t.right() + 10.0, hr.center().y), egui::Align2::LEFT_CENTER, format!("{} module{}", mods.len(), if mods.len() == 1 { "" } else { "s" }), egui::FontId::proportional(12.5), theme::BONE3);
                    if cnt.right() + 14.0 < hr.right() { q.line_segment([pos2(cnt.right() + 14.0, hr.center().y), pos2(hr.right(), hr.center().y)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 60))); }
                    for (k2, m) in mods.iter().enumerate() {
                        let r = Rect::from_min_size(origin + vec2((k2 % c) as f32 * (tw + gap), 32.0 + (k2 / c) as f32 * (th + gap)), vec2(tw, th));
                        let resp = ui.interact(r, ui.scope_id().with(("brick", m.id)), egui::Sense::click());
                        brick_tile(&q, r, m, resp.hovered(), resp.is_pointer_button_down_on(), None, false);
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &format!("{} {}", m.title, m.tagline)));
                        let files: Vec<&PathBuf> = recent.iter().filter(|x| x.2.id == m.id).map(|x| &x.1).collect();
                        if resp.clicked() { acts.push(Act::Open(m)); }
                        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui(|ui| { ui.set_max_width(320.0);
                            ui.label(egui::RichText::new(format!("Kiln {}", m.title)).font(egui::FontId::new(14.0, theme::logo_font())).color(hearth::glaze(m.id))); ui.label(m.blurb);
                            ui.label(egui::RichText::new(if m.ext.is_empty() { "Saved automatically · right-click for more".to_string() } else { format!("Saves .{} files · right-click for more", m.ext) }).small().color(theme::BONE3)); });
                        resp.context_menu(|ui| { ui.set_min_width(220.0);
                            if ui.button(format!("Open Kiln {}", m.title)).clicked() { acts.push(Act::Open(m)); ui.close(); }
                            if !files.is_empty() { ui.separator(); ui.label(egui::RichText::new("Recent files").small().color(theme::BONE3)); for file in files.iter().take(6) { if ui.button(file_name(file)).on_hover_text(file.display().to_string()).clicked() { acts.push(Act::OpenFile(m, (*file).clone())); ui.close(); } } }
                            ui.separator(); if ui.button("Take off the wall").on_hover_text("Hides this module from the wall. Its files stay where they are; add it back any time").clicked() { acts.push(Act::Remove(m)); ui.close(); } });
                    }
                }
                ui.add_space(14.0);
            }
            if wall.is_empty() && f.is_empty() {
                let (rr, _) = ui.allocate_exact_size(vec2(aw.min(560.0), 150.0), egui::Sense::hover()); float_card(&q, rr);
                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rr.shrink(22.0)));
                inner.label(egui::RichText::new(if missing.is_empty() { "No modules are installed" } else { "Nothing on the wall yet" }).font(egui::FontId::new(18.0, theme::logo_font())).color(theme::BONE));
                inner.add_space(4.0); inner.label(egui::RichText::new(if missing.is_empty() { "Install a Kiln module and it shows up here." } else { "Each module is a tool of its own. Set the ones you use into your wall and they stay there." }).size(13.0).color(theme::BONE2)); inner.add_space(12.0);
                if !missing.is_empty() && theme::primary_button(&mut inner, "", "Add modules", "").on_hover_text(format!("{} {} you can add", missing.len(), if missing.len() == 1 { "module" } else { "modules" })).clicked() { self.adding = true; }
            }
            if hole && !wall.is_empty() && self.cat == 0 && f.is_empty() {
                let (rr, _) = ui.allocate_exact_size(vec2(aw, 56.0), egui::Sense::hover()); let r = Rect::from_min_size(rr.min, vec2(tw.min(300.0), 56.0));
                let resp = ui.interact(r, ui.scope_id().with("hole"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if missing.is_empty() { "Every module is already on your wall".to_string() } else { format!("{} more {} you can add", missing.len(), if missing.len() == 1 { "module" } else { "modules" }) });
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Add module")); slot(&q, r, resp.hovered()); if resp.clicked() { self.adding = true; }
            }
            if !f.is_empty() && !wall.is_empty() && !wall.iter().any(|m| hit(m)) { ui.add_space(20.0); ui.label(egui::RichText::new("No module matches that. Press Enter to look for a file with that name.").size(14.0).color(theme::BONE3)); }
            ui.add_space(40.0);
        }); });
        if let Some(pr) = panel {
            float_card(&p, pr);
            ui.scope_builder(egui::UiBuilder::new().max_rect(pr.shrink2(vec2(18.0, 18.0))), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                ui.add_space(14.0);
                ui.horizontal(|ui| { theme::segmented(ui, &mut self.shelf_mode, &[(false, "Recent", "Files you saved or opened in any module"), (true, "Shelf", "Every Kiln document inside a folder or game project, from all modules")]);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add(egui::Button::new(egui::RichText::new("Open…").small()).frame(false)).on_hover_text("Open any Kiln file (Ctrl+O)").clicked() { acts.push(Act::OpenDialog); } }); });
                if self.shelf_mode { ui.horizontal(|ui| {
                    if self.collections.is_empty() { ui.label(egui::RichText::new("Add a folder (or open a game in the Engine) to gather its documents from every module here.").size(12.0).color(theme::BONE3)); }
                    else { let cur = self.collection.min(self.collections.len() - 1); egui::ComboBox::from_id_salt("home_collection").selected_text(self.collections[cur].clone()).width(260.0).show_ui(ui, |ui| { for (i, n) in self.collections.iter().enumerate() { if ui.selectable_label(i == cur, n).clicked() { acts.push(Act::PickCollection(i)); } } }); if ui.small_button("Remove").on_hover_text("Forget this collection (the files stay)").clicked() { acts.push(Act::RemoveCollection(cur)); } }
                    if ui.small_button("Add folder…").on_hover_text("A collection is just a folder: every Kiln document inside it shows up here").clicked() { acts.push(Act::AddCollection); } }); }
                ui.add_space(4.0);
                let rows: Vec<&(SystemTime, PathBuf, &'static suite::Module)> = recent.iter().filter(|x| f.is_empty() || file_name(&x.1).to_lowercase().contains(&f) || x.2.title.to_lowercase().contains(&f)).collect();
                if rows.is_empty() { ui.add_space(6.0); ui.label(egui::RichText::new(if recent.is_empty() { if self.shelf_mode { "Nothing from the Kiln modules in this collection yet." } else { "Files you save or open in any module show up here." } } else { "No recent file matches." }).color(theme::BONE3)); }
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

fn float_card(p: &Painter, r: Rect) {
    p.add(Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(r, 12)); p.rect_filled(r, 12.0, theme::INK1);
    p.rect_stroke(r, 12.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 16)), egui::StrokeKind::Inside);
}
fn mark_well(p: &Painter, r: Rect, m: &suite::Module) {
    let g = hearth::glaze(m.id); p.rect_filled(r, 8.0, theme::INK0); p.rect_filled(r, 8.0, Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), 20));
    p.line_segment([r.left_top() + vec2(6.0, 0.5), r.right_top() + vec2(-6.0, 0.5)], Stroke::new(1.0, Color32::from_black_alpha(160)));
    p.line_segment([r.left_bottom() + vec2(6.0, -0.5), r.right_bottom() + vec2(-6.0, -0.5)], Stroke::new(1.0, Color32::from_white_alpha(12)));
    hearth::mark(p, m.id, r.center(), r.height() / 36.0 * 0.66, g);
}
fn brick_tile(p: &Painter, r: Rect, m: &suite::Module, hot: bool, down: bool, sub: Option<&str>, lit: bool) {
    p.add(Shadow { offset: [0, 3], blur: 10, spread: 0, color: Color32::from_black_alpha(if hot { 120 } else { 90 }) }.as_shape(r, 9));
    p.rect_filled(r, 9.0, if down { Color32::from_rgb(36, 28, 26) } else if hot { theme::INK3 } else { theme::INK2 });
    p.line_segment([r.left_top() + vec2(9.0, 0.5), r.right_top() + vec2(-9.0, 0.5)], Stroke::new(1.0, Color32::from_white_alpha(if down { 6 } else { 24 })));
    p.line_segment([r.left_bottom() + vec2(9.0, -0.5), r.right_bottom() + vec2(-9.0, -0.5)], Stroke::new(1.0, Color32::from_black_alpha(150)));
    let g = hearth::glaze(m.id);
    p.rect_stroke(r, 9.0, if hot { Stroke::new(1.5, theme::a_ember(190)) } else if lit { Stroke::new(1.0, theme::a_ember(110)) } else { Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 236, 220, 16)) }, egui::StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(r.left_top() + vec2(0.0, 12.0), vec2(3.5, r.height() - 24.0)), 2.0, Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), if hot { 255 } else { 190 }));
    let wd: f32 = (r.height() - 24.0).clamp(40.0, 56.0); let well = Rect::from_min_size(pos2(r.left() + 14.0, r.center().y - wd * 0.5), vec2(wd, wd)); mark_well(p, well, m);
    let clip = p.with_clip_rect(Rect::from_min_max(r.min, r.max - vec2(8.0, 0.0)).intersect(p.clip_rect())); let tx = well.right() + 14.0;
    clip.text(pos2(tx, r.center().y - 11.0), egui::Align2::LEFT_CENTER, m.title, egui::FontId::new(16.5, theme::medium()), if hot { Color32::WHITE } else { theme::BONE });
    clip.text(pos2(tx, r.center().y + 12.0), egui::Align2::LEFT_CENTER, sub.unwrap_or(m.tagline), egui::FontId::proportional(13.0), if sub.is_some() { theme::EMBER_HI } else { theme::BONE2 });
}
fn nice_group(label: &str) -> String { match label { "3D" => "3D".to_string(), l => { let mut c = l.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()).unwrap_or_default() } } }
fn slot(p: &Painter, r: Rect, hot: bool) {
    p.rect_filled(r, 8.0, Color32::from_rgba_unmultiplied(12, 9, 8, 210));
    p.line_segment([r.left_top() + vec2(8.0, 0.5), r.right_top() + vec2(-8.0, 0.5)], Stroke::new(1.0, Color32::from_black_alpha(200)));
    p.rect_stroke(r, 8.0, Stroke::new(1.0, if hot { theme::a_ember(170) } else { theme::LINE }), egui::StrokeKind::Inside);
    let col = if hot { theme::EMBER_HI } else { theme::BONE2 }; let g = p.layout_no_wrap("Add module".into(), egui::FontId::new(13.0, theme::medium()), col);
    let x = r.center().x - (g.size().x + 22.0) * 0.5; theme::glyph(p, "plus", pos2(x + 7.0, r.center().y), col); p.galley(pos2(x + 22.0, r.center().y - g.size().y * 0.5), g, col);
}

#[cfg(test)]
mod tests { #[test] fn ago_reads_naturally() { let now = std::time::SystemTime::now(); assert_eq!(super::ago(now), "just now"); assert_eq!(super::ago(now - std::time::Duration::from_secs(7200)), "2 h ago"); assert_eq!(super::ago(now - std::time::Duration::from_secs(100_000)), "yesterday"); } }
