use super::*;
use super::hub;
use eframe::egui::{pos2, vec2, Color32, Rect, RichText, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Station { Forge, Cast, Moments, Flow, Ledger, Fire, Stage, Code, Systems, Anvil }

pub(super) const STATIONS: &[(Station, &str, &str)] = &[
    (Station::Forge, "Home", "Project overview: scenes, changes, builds"),
    (Station::Stage, "Stage", "Build scenes: parts, traits, library, timeline"),
    (Station::Code, "Code", "Scripts, problems, debugger"),
    (Station::Anvil, "Play", "Run the game"),
    (Station::Fire, "Build", "Export for each platform and store"),
    (Station::Systems, "Project", "Input, layers, autoloads and packages"),
    (Station::Cast, "Cast", "Content package: characters, outfits, expressions, voices"),
    (Station::Moments, "Moments", "Content package: scenes, CGs and cutscenes with variants and tags"),
    (Station::Flow, "Flow", "Content package: the story map"),
    (Station::Ledger, "Ledger", "Content package: what the player can unlock"),
];

pub(super) fn station_of_path(rel: &str) -> Station {
    let r = rel.replace('\\', "/");
    if r == "kiln/cast.json" { Station::Cast } else if r == "kiln/moments.json" || r == "kiln/ledger.json" { Station::Moments } else if r.starts_with("events/") || r.ends_with(".kdlg") { Station::Flow } else if r == "kiln/fire.json" || r == "export_presets.cfg" || r.starts_with("store/") { Station::Fire }
    else if r.ends_with(".gd") || r.ends_with(".kn") || r.ends_with(".cs") { Station::Code } else if r.ends_with(".tscn") || r.ends_with(".scn") || r.ends_with(".tres") || r.ends_with(".res") { Station::Stage } else if r.starts_with("kiln/") || r == "project.godot" { Station::Systems } else { Station::Moments }
}

#[derive(Default, Clone)]
pub(super) struct Heat { pub last_fire: u64, pub hot: Vec<(String, Station, u64)>, pub total: usize, pub at: Option<Instant> }

impl Heat {
    pub fn count(&self, s: Station) -> usize { self.hot.iter().filter(|h| h.1 == s).count() }
    pub fn level(&self) -> f32 { if self.hot.is_empty() { 0.0 } else { ((self.hot.len() as f32).ln_1p() / 4.0).clamp(0.08, 1.0) } }
}

pub(super) fn secs(t: std::time::SystemTime) -> u64 { t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

pub(super) fn compute_heat(proj: &Path) -> Heat {
    let last_fire = std::fs::read_to_string(proj.join("kiln").join("builds.json")).ok().and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok()).and_then(|a| a.iter().filter_map(|b| b["time"].as_u64()).max()).unwrap_or(0);
    let mut h = Heat { last_fire, ..Default::default() };
    fn walk(root: &Path, dir: &Path, h: &mut Heat) { for e in std::fs::read_dir(dir).into_iter().flatten().flatten() { let p = e.path(); let n = e.file_name().to_string_lossy().into_owned(); if n.starts_with('.') || matches!(n.as_str(), "builds" | "addons" | "node_modules" | "target") { continue; } if p.is_dir() { walk(root, &p, h); continue; } if n.ends_with(".import") || n.ends_with(".uid") || n == "builds.json" { continue; } h.total += 1; let Some(m) = e.metadata().ok().and_then(|m| m.modified().ok()).map(secs) else { continue }; if m > h.last_fire { let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().into_owned(); let st = station_of_path(&rel); h.hot.push((rel, st, m)); } } }
    walk(proj, proj, &mut h); h.hot.sort_by(|a, b| b.2.cmp(&a.2)); h.at = Some(Instant::now()); h
}

/// A glyph for each station, drawn from lines and circles so the rail has its own look.
pub(super) fn glyph(p: &egui::Painter, c: egui::Pos2, s: Station, col: Color32) {
    let st = Stroke::new(1.6, col); let r = 8.0;
    match s {
        Station::Forge | Station::Fire => { p.add(egui::Shape::convex_polygon(vec![c + vec2(0.0, -r), c + vec2(r * 0.8, r * 0.1), c + vec2(r * 0.45, r), c + vec2(-r * 0.45, r), c + vec2(-r * 0.8, r * 0.1)], col.gamma_multiply(0.25), st)); p.circle_filled(c + vec2(0.0, r * 0.35), 2.6, col); }
        Station::Cast => { p.circle_stroke(c + vec2(0.0, -3.5), 3.8, st); p.add(egui::Shape::line(vec![c + vec2(-7.0, 8.0), c + vec2(-6.0, 3.0), c + vec2(6.0, 3.0), c + vec2(7.0, 8.0)], st)); }
        Station::Moments => { p.rect_stroke(Rect::from_center_size(c, vec2(16.0, 12.0)), 2.0, st, egui::StrokeKind::Middle); for x in [-5.0, 0.0, 5.0] { p.circle_filled(c + vec2(x, -3.0), 1.2, col); } p.line_segment([c + vec2(-3.0, 2.0), c + vec2(3.0, 2.0)], st); }
        Station::Flow => { let a = c + vec2(-7.0, 5.0); let b = c + vec2(0.0, -6.0); let d = c + vec2(7.0, 5.0); p.line_segment([a, b], st); p.line_segment([b, d], st); for n in [a, b, d] { p.circle_filled(n, 2.6, col); } }
        Station::Ledger => { for (x, y, on) in [(-4.5, -4.5, true), (4.5, -4.5, false), (-4.5, 4.5, false), (4.5, 4.5, true)] { let r2 = Rect::from_center_size(c + vec2(x, y), vec2(7.0, 7.0)); if on { p.rect_filled(r2, 1.5, col); } else { p.rect_stroke(r2, 1.5, st, egui::StrokeKind::Middle); } } }
        Station::Stage => { p.add(egui::Shape::line(vec![c + vec2(-8.0, 6.0), c + vec2(-5.0, -5.0), c + vec2(5.0, -5.0), c + vec2(8.0, 6.0), c + vec2(-8.0, 6.0)], st)); p.circle_filled(c + vec2(0.0, 0.0), 2.4, col); }
        Station::Code => { p.add(egui::Shape::line(vec![c + vec2(-3.0, -5.0), c + vec2(-8.0, 0.0), c + vec2(-3.0, 5.0)], st)); p.add(egui::Shape::line(vec![c + vec2(3.0, -5.0), c + vec2(8.0, 0.0), c + vec2(3.0, 5.0)], st)); }
        Station::Systems => { p.circle_stroke(c, 4.0, st); for i in 0..6 { let a = i as f32 * std::f32::consts::TAU / 6.0; p.line_segment([c + vec2(a.cos(), a.sin()) * 5.5, c + vec2(a.cos(), a.sin()) * 8.0], Stroke::new(2.2, col)); } }
        Station::Anvil => { p.add(egui::Shape::convex_polygon(vec![c + vec2(-9.0, -5.0), c + vec2(6.0, -5.0), c + vec2(9.0, -2.0), c + vec2(3.0, 0.0), c + vec2(3.0, 3.0), c + vec2(6.0, 8.0), c + vec2(-6.0, 8.0), c + vec2(-3.0, 3.0), c + vec2(-3.0, 0.0), c + vec2(-9.0, -2.0)], col.gamma_multiply(0.25), st)); }
    }
}

pub(super) fn is_content(station: Station) -> bool { matches!(station, Station::Cast | Station::Moments | Station::Flow | Station::Ledger) }

pub(super) fn rail(ui: &mut egui::Ui, cur: Station, heat: &Heat, live: bool, content: bool) -> Option<Station> {
    let mut go = None;
    egui::Panel::left("kiln_rail").exact_size(76.0).frame(egui::Frame::NONE.fill(theme::INK0).inner_margin(egui::Margin::symmetric(4, 8))).show_separator_line(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (s, name, tip) in STATIONS {
            if is_content(*s) && !content { continue; }
            if matches!(*s, Station::Stage | Station::Fire | Station::Cast) { ui.add_space(6.0); ui.separator(); ui.add_space(4.0); }
            let (rect, resp) = ui.allocate_exact_size(vec2(68.0, 52.0), egui::Sense::click()); let on = *s == cur; let hot = heat.count(*s);
            let pa = ui.painter(); if on { pa.rect_filled(rect, 6.0, theme::INK2); pa.rect_filled(Rect::from_min_size(rect.left_top() + vec2(0.0, 8.0), vec2(3.0, rect.height() - 16.0)), 1.5, theme::EMBER); } else if resp.hovered() { pa.rect_filled(rect, 6.0, theme::INK1); }
            let col = if on { theme::EMBER_HI } else if hot > 0 { theme::EMBER } else { theme::BONE3 };
            if hot > 0 && !on { pa.circle_filled(rect.center_top() + vec2(0.0, 20.0), 16.0 + (hot as f32).min(6.0), theme::EMBER.gamma_multiply(0.14)); }
            glyph(pa, rect.center_top() + vec2(0.0, 20.0), *s, col); pa.text(rect.center_bottom() + vec2(0.0, -10.0), egui::Align2::CENTER_CENTER, *name, egui::FontId::proportional(11.5), if on { theme::BONE } else { theme::BONE2 });
            if hot > 0 { pa.circle_filled(rect.center_top() + vec2(13.0, 8.0), 3.0, theme::EMBER); }
            if *s == Station::Anvil && live { pa.circle_filled(rect.center_top() + vec2(13.0, 8.0), 3.5, Color32::from_rgb(90, 190, 255)); }
            if resp.on_hover_text(*tip).clicked() { go = Some(*s); }
        }
    });
    go
}

/// The Fire gauge: climbs with how much changed since the last build.
pub(super) fn gauge(ui: &mut egui::Ui, level: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 16.0), egui::Sense::hover()); let pa = ui.painter(); pa.rect_filled(rect, 8.0, theme::INK1); pa.rect_stroke(rect, 8.0, Stroke::new(1.0, theme::INK3), egui::StrokeKind::Inside);
    let fill = Rect::from_min_size(rect.min, vec2((rect.width() * level).max(if level > 0.0 { 10.0 } else { 0.0 }), rect.height()));
    let col = |t: f32| { let (a, b, c) = (Color32::from_rgb(110, 100, 96), theme::EMBER, Color32::from_rgb(255, 238, 200)); if t < 0.5 { lerp(a, b, t * 2.0) } else { lerp(b, c, (t - 0.5) * 2.0) } };
    let steps = 24; for i in 0..steps { let x0 = fill.left() + fill.width() * i as f32 / steps as f32; let x1 = fill.left() + fill.width() * (i + 1) as f32 / steps as f32; pa.rect_filled(Rect::from_min_max(pos2(x0, fill.top() + 2.0), pos2(x1 + 0.5, fill.bottom() - 2.0)), if i == 0 { 6.0 } else { 0.0 }, col(i as f32 / steps as f32 * level.max(0.2))); }
    for i in 1..10 { let x = rect.left() + rect.width() * i as f32 / 10.0; pa.line_segment([pos2(x, rect.bottom() - 4.0), pos2(x, rect.bottom() - 1.0)], Stroke::new(1.0, theme::INK3)); }
}
fn lerp(a: Color32, b: Color32, t: f32) -> Color32 { let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8; Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b())) }

pub(super) fn ago(now: u64, t: u64) -> String { let d = now.saturating_sub(t); match d { 0..=59 => "just now".into(), 60..=3599 => format!("{} min ago", d / 60), 3600..=86399 => format!("{} h ago", d / 3600), _ => format!("{} d ago", d / 86400) } }


// ---------------------------------------------------------------- Ledger wall
fn thumb(ctx: &egui::Context, proj: &Path, rel: &str) -> Option<egui::TextureId> {
    let id = egui::Id::new(("wall_thumb", rel)); if let Some(t) = ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) { return t.map(|h| h.id()); }
    let path = proj.join(rel.trim_start_matches("res://")); let tex = image::open(&path).ok().map(|im| { let im = im.thumbnail(220, 150).to_rgba8(); ctx.load_texture(format!("wall:{rel}"), egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], im.as_raw()), egui::TextureOptions::LINEAR) });
    let out = tex.as_ref().map(|t| t.id()); ctx.data_mut(|d| d.insert_temp(id, tex)); out
}

pub(super) fn wall(ui: &mut egui::Ui, hs: &hub::HubState, proj: &Path, heat: &Heat) -> Option<usize> {
    let ctx = ui.ctx().clone(); let fid = egui::Id::new("wall_filter"); let (mut q, mut tag, mut profile): (String, String, usize) = ctx.data(|d| d.get_temp(fid)).unwrap_or_default();
    let tags: Vec<String> = { let mut t: Vec<String> = hs.ledger.iter().flat_map(|r| r.2.clone()).collect(); t.sort(); t.dedup(); t };
    ui.horizontal_wrapped(|ui| { ui.add(egui::TextEdit::singleline(&mut q).hint_text("find a moment").desired_width(160.0)); if ui.selectable_label(tag.is_empty(), "all").clicked() { tag.clear(); } for t in &tags { if ui.selectable_label(&tag == t, t).clicked() { tag = if &tag == t { String::new() } else { t.clone() }; } }
        if !hs.fire.is_empty() { ui.separator(); ui.label(RichText::new("as a player of").color(theme::BONE3).size(11.5)); egui::ComboBox::from_id_salt("wall_profile").selected_text(if profile == 0 { "everything".to_string() } else { hs.fire.get(profile - 1).and_then(|p| p["name"].as_str()).unwrap_or("?").to_string() }).show_ui(ui, |ui| { if ui.selectable_label(profile == 0, "everything").clicked() { profile = 0; } for (i, p) in hs.fire.iter().enumerate() { if ui.selectable_label(profile == i + 1, p["name"].as_str().unwrap_or("profile")).clicked() { profile = i + 1; } } }); } });
    ctx.data_mut(|d| d.insert_temp(fid, (q.clone(), tag.clone(), profile)));
    let excluded: Vec<String> = if profile > 0 { hs.fire.get(profile - 1).and_then(|p| p["exclude_tags"].as_array()).map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default() } else { vec![] };
    let (tw, th) = (158.0, 112.0); let cols = ((ui.available_width() / (tw + 10.0)).floor() as usize).max(1); let mut clicked = None; let lit_n = hs.ledger.iter().filter(|r| !r.3.is_empty()).count();
    ui.label(RichText::new(format!("{} of {} lit: the rest have no event that unlocks them", lit_n, hs.ledger.len())).color(theme::BONE3).size(11.5)); ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt("wall_scroll").auto_shrink([false, false]).show(ui, |ui| { ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        for (i, (id, title, tgs, src)) in hs.ledger.iter().enumerate() {
            if !q.is_empty() && !title.to_lowercase().contains(&q.to_lowercase()) && !id.to_lowercase().contains(&q.to_lowercase()) { continue; } if !tag.is_empty() && !tgs.contains(&tag) { continue; }
            let m = hs.moments.iter().find(|m| m["id"].as_str() == Some(id)).cloned().unwrap_or(Value::Null); let hidden = tgs.iter().any(|t| excluded.contains(t)); let lit = !src.is_empty() && !hidden;
            let (rect, resp) = ui.allocate_exact_size(vec2(tw, th), egui::Sense::click()); let pa = ui.painter(); pa.rect_filled(rect, 8.0, theme::INK2);
            let img_rect = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(tw - 8.0, th - 36.0)); let rel = m["thumb"].as_str().filter(|s| !s.is_empty()).or_else(|| m["path"].as_str().filter(|s| !s.is_empty())).unwrap_or("");
            match (!rel.is_empty()).then(|| thumb(&ctx, proj, rel)).flatten() { Some(t) => { pa.image(t, img_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), if lit { Color32::WHITE } else { Color32::from_gray(70) }); } None => { pa.rect_filled(img_rect, 6.0, if lit { theme::EMBER_DIM.gamma_multiply(0.6) } else { theme::INK1 }); pa.text(img_rect.center(), egui::Align2::CENTER_CENTER, title.chars().next().unwrap_or('?').to_uppercase().to_string(), egui::FontId::proportional(30.0), if lit { theme::BONE2 } else { theme::INK3 }); } }
            if !lit { pa.rect_filled(img_rect, 6.0, Color32::from_black_alpha(if hidden { 150 } else { 90 })); pa.text(img_rect.center() + vec2(0.0, 22.0), egui::Align2::CENTER_CENTER, if hidden { "left out of this build" } else { "never unlocked" }, egui::FontId::proportional(10.5), theme::BONE3); }
            pa.rect_stroke(rect, 8.0, Stroke::new(if lit { 1.6 } else { 1.0 }, if lit { theme::EMBER } else { theme::INK3 }), egui::StrokeKind::Inside);
            pa.text(rect.left_bottom() + vec2(8.0, -22.0), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(12.0), if lit { theme::BONE } else { theme::BONE3 });
            let mut x = rect.left() + 8.0; for t in tgs.iter().take(2) { let g = pa.layout_no_wrap(t.clone(), egui::FontId::proportional(9.5), theme::BONE3); let w = g.size().x; pa.rect_filled(Rect::from_min_size(pos2(x, rect.bottom() - 15.0), vec2(w + 8.0, 12.0)), 3.0, theme::INK1); pa.galley(pos2(x + 4.0, rect.bottom() - 14.0), g, theme::BONE3); x += w + 12.0; }
            if let Some(tier) = m["tier"].as_str().filter(|t| !t.is_empty()) { pa.text(rect.right_bottom() + vec2(-8.0, -9.0), egui::Align2::RIGHT_CENTER, tier, egui::FontId::proportional(10.0), theme::EMBER_HI); }
            let is_hot = [m["path"].as_str(), m["thumb"].as_str()].iter().flatten().any(|p| heat.hot.iter().any(|h| h.0 == p.trim_start_matches("res://"))); if is_hot { pa.circle_filled(rect.right_top() + vec2(-10.0, 10.0), 4.0, theme::EMBER); }
            if resp.on_hover_text(format!("{id}: {}", if src.is_empty() { "no event unlocks this".to_string() } else { format!("unlocked by {}", src.join(", ")) })).clicked() { clicked = Some(i); } } }); });
    clicked
}

// ---------------------------------------------------------------- Flow map
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FlowNode { pub kind: u8, pub name: String, pub file: Option<PathBuf> }
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FlowEdge { pub from: usize, pub to: usize, pub why: &'static str }

fn commands_of(v: &Value, out: &mut Vec<Value>) { match v { Value::Object(o) => { if o.contains_key("c") { out.push(v.clone()); } for x in o.values() { commands_of(x, out); } } Value::Array(a) => for x in a { commands_of(x, out); }, _ => {} } }

pub(super) fn build_flow(project: &Path) -> (Vec<FlowNode>, Vec<FlowEdge>) {
    let mut nodes: Vec<FlowNode> = vec![]; let mut edges: Vec<FlowEdge> = vec![]; let mut idx: HashMap<(u8, String), usize> = HashMap::new();
    let mut get = |nodes: &mut Vec<FlowNode>, kind: u8, name: String, file: Option<PathBuf>| -> usize { *idx.entry((kind, name.clone())).or_insert_with(|| { nodes.push(FlowNode { kind, name, file }); nodes.len() - 1 }) };
    let mut files = vec![]; super::hub::walk_files_pub(project, &project.join("events"), &mut files, &["json"]); files.sort();
    let moments: Vec<Value> = std::fs::read_to_string(project.join("kiln").join("moments.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for m in &moments { if let Some(id) = m["id"].as_str() { get(&mut nodes, 2, id.to_string(), None); } }
    for f in &files { let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(); get(&mut nodes, 1, stem, Some(f.clone())); }
    for f in &files { let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(); let me = get(&mut nodes, 1, stem, Some(f.clone())); let Ok(t) = std::fs::read_to_string(f) else { continue }; let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
        if let Some(sc) = v["map"].as_str().or_else(|| v["scene"].as_str()) { let n = get(&mut nodes, 0, sc.rsplit('/').next().unwrap_or(sc).to_string(), None); edges.push(FlowEdge { from: n, to: me, why: "starts" }); }
        let mut cmds = vec![]; commands_of(&v, &mut cmds);
        for c in cmds { match c["c"].as_str().unwrap_or("") {
            "unlock" => if let Some(m) = c["moment"].as_str() { let n = get(&mut nodes, 2, m.to_string(), None); edges.push(FlowEdge { from: me, to: n, why: "unlocks" }); },
            "moment" => if let Some(m) = c["id"].as_str() { let n = get(&mut nodes, 2, m.to_string(), None); edges.push(FlowEdge { from: me, to: n, why: "plays" }); },
            "common" => if let Some(n) = c["name"].as_str() { let t = get(&mut nodes, 1, n.to_string(), None); if t != me { edges.push(FlowEdge { from: me, to: t, why: "runs" }); } },
            "warp" => if let Some(s) = c["scene"].as_str() { let n = get(&mut nodes, 0, s.rsplit('/').next().unwrap_or(s).to_string(), None); edges.push(FlowEdge { from: me, to: n, why: "warps to" }); },
            "dialogue" => if let Some(d) = c["file"].as_str() { let n = get(&mut nodes, 3, d.rsplit('/').next().unwrap_or(d).to_string(), None); edges.push(FlowEdge { from: me, to: n, why: "plays dialogue" }); },
            _ => {} } } }
    edges.sort_by(|a, b| (a.from, a.to, a.why).cmp(&(b.from, b.to, b.why))); edges.dedup(); (nodes, edges)
}

pub(super) fn flow_ui(ui: &mut egui::Ui, nodes: &[FlowNode], edges: &[FlowEdge], open: &mut Option<PathBuf>, hover_id: egui::Id) {
    let cols = [("Maps", 0u8), ("Events", 1), ("Moments", 2), ("Dialogues", 3)]; let h = 26.0; let gap = 8.0; let colw = (ui.available_width() / 4.0).clamp(150.0, 230.0);
    let per: Vec<Vec<usize>> = cols.iter().map(|c| nodes.iter().enumerate().filter(|(_, n)| n.kind == c.1).map(|(i, _)| i).collect()).collect(); let rows = per.iter().map(|p| p.len()).max().unwrap_or(1).max(1);
    let (rect, resp) = ui.allocate_exact_size(vec2(colw * 4.0 + 30.0, 30.0 + rows as f32 * (h + gap) + 10.0), egui::Sense::click()); let pa = ui.painter();
    let mut pos: HashMap<usize, Rect> = HashMap::new();
    for (ci, (title, _)) in cols.iter().enumerate() { let x = rect.left() + 10.0 + ci as f32 * colw; pa.text(pos2(x + 4.0, rect.top() + 12.0), egui::Align2::LEFT_CENTER, title.to_uppercase(), egui::FontId::proportional(10.5), theme::BONE3); for (ri, ni) in per[ci].iter().enumerate() { pos.insert(*ni, Rect::from_min_size(pos2(x, rect.top() + 30.0 + ri as f32 * (h + gap)), vec2(colw - 40.0, h))); } }
    let hover: Option<usize> = ui.data(|d| d.get_temp(hover_id)); let mut now_hover = None;
    let ptr = resp.hover_pos(); let colr = |k: u8| match k { 0 => Color32::from_rgb(130, 150, 170), 1 => Color32::from_rgb(120, 170, 240), 2 => theme::EMBER, _ => Color32::from_rgb(170, 130, 220) };
    for e in edges { let (Some(a), Some(b)) = (pos.get(&e.from), pos.get(&e.to)) else { continue }; let (p0, p3) = (a.right_center(), b.left_center()); let dx = (p3.x - p0.x).abs().max(40.0) * 0.5; let (p1, p2) = (p0 + vec2(dx, 0.0), p3 - vec2(dx, 0.0)); let lit = hover.is_some_and(|h| h == e.from || h == e.to);
        pa.add(egui::epaint::CubicBezierShape::from_points_stroke([p0, p1, p2, p3], false, Color32::TRANSPARENT, Stroke::new(if lit { 2.2 } else { 1.2 }, if lit { theme::EMBER_HI } else { Color32::from_white_alpha(46) }))); }
    for (i, n) in nodes.iter().enumerate() { let Some(r) = pos.get(&i) else { continue }; let over = ptr.is_some_and(|p| r.contains(p)); if over { now_hover = Some(i); } let lit = hover == Some(i) || over;
        pa.rect_filled(*r, 6.0, if lit { theme::INK3 } else { theme::INK2 }); pa.rect_stroke(*r, 6.0, Stroke::new(if lit { 1.6 } else { 1.0 }, colr(n.kind).gamma_multiply(if lit { 1.0 } else { 0.6 })), egui::StrokeKind::Inside); pa.circle_filled(r.left_center() + vec2(9.0, 0.0), 3.0, colr(n.kind));
        pa.text(r.left_center() + vec2(19.0, 0.0), egui::Align2::LEFT_CENTER, &n.name, egui::FontId::proportional(12.0), if n.file.is_some() || n.kind != 1 { theme::BONE } else { theme::BONE3 }); if over && resp.clicked() { if let Some(f) = &n.file { *open = Some(f.clone()); } } }
    ui.data_mut(|d| d.insert_temp(hover_id, now_hover)); if now_hover != hover { ui.ctx().request_repaint(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_four_stations_belong_to_the_content_package() { let count = STATIONS.iter().filter(|s| is_content(s.0)).count(); assert_eq!(count, 4); assert!(!is_content(Station::Forge) && !is_content(Station::Stage) && !is_content(Station::Fire)); for (i, s) in STATIONS.iter().enumerate() { assert!(STATIONS.iter().skip(i + 1).all(|o| o.0 != s.0)); } assert_eq!(STATIONS[0].0, Station::Forge); }
    #[test] fn paths_belong_to_stations() { assert_eq!(station_of_path("kiln/cast.json"), Station::Cast); assert_eq!(station_of_path("events/intro.json"), Station::Flow); assert_eq!(station_of_path("scripts/a.gd"), Station::Code); assert_eq!(station_of_path("maps/town.tscn"), Station::Stage); assert_eq!(station_of_path("kiln/gacha.json"), Station::Systems); assert_eq!(station_of_path("art/cg1.png"), Station::Moments); }
    #[test] fn heat_counts_changes_after_the_last_fire() {
        let d = std::env::temp_dir().join(format!("kiln-heat-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("kiln")).unwrap(); std::fs::create_dir_all(d.join("events")).unwrap();
        std::fs::write(d.join("events/a.json"), "[]").unwrap(); let h = compute_heat(&d); assert_eq!(h.count(Station::Flow), 1); assert!(h.level() > 0.0);
        let future = secs(std::time::SystemTime::now()) + 1000; std::fs::write(d.join("kiln/builds.json"), format!("[{{\"time\": {future}}}]")).unwrap(); let c = compute_heat(&d); assert!(c.hot.is_empty() && c.level() == 0.0); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn flow_links_events_moments_and_maps() {
        let d = std::env::temp_dir().join(format!("kiln-flow-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("kiln")).unwrap(); std::fs::create_dir_all(d.join("events")).unwrap();
        std::fs::write(d.join("kiln/moments.json"), r#"[{"id":"cg1"},{"id":"lonely"}]"#).unwrap(); std::fs::write(d.join("events/intro.json"), r#"{"map":"res://maps/town.tscn","commands":[{"c":"text","text":"x"},{"c":"unlock","moment":"cg1"},{"c":"common","name":"shop"},{"c":"warp","scene":"res://maps/cave.tscn"}]}"#).unwrap(); std::fs::write(d.join("events/shop.json"), r#"{"commands":[]}"#).unwrap();
        let (n, e) = build_flow(&d); let id = |k: u8, nm: &str| n.iter().position(|x| x.kind == k && x.name == nm).unwrap(); assert!(e.iter().any(|x| x.from == id(1, "intro") && x.to == id(2, "cg1") && x.why == "unlocks")); assert!(e.iter().any(|x| x.from == id(1, "intro") && x.to == id(1, "shop") && x.why == "runs")); assert!(e.iter().any(|x| x.from == id(0, "town.tscn") && x.to == id(1, "intro"))); assert!(e.iter().any(|x| x.why == "warps to")); assert!(!e.iter().any(|x| x.to == id(2, "lonely"))); let _ = std::fs::remove_dir_all(&d);
    }
}


impl Engine {
    pub(super) fn content_installed(&mut self) -> bool {
        if self.xf.x.content_at.elapsed() > Duration::from_secs(2) {
            self.xf.x.content_at = Instant::now();
            self.xf.x.content_on = self.project().is_some_and(|project| super::hub::kit_state(&project, "hub") == "Installed");
        }
        self.xf.x.content_on
    }

    pub(super) fn station_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.xf.station == Station::Forge { self.forge_home(ui, ctx); } else { self.hub_ui(ctx, Some(ui)); }
    }

    pub(super) fn anvil_page(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let ready = self.host.as_ref().is_some_and(|h| h.is_ready());
        let has_output: bool = self.host.as_ref().is_some_and(|h| h.log.lock().map(|l| l.iter().any(|m| !m.trim().is_empty())).unwrap_or(false));
        if self.playing || has_output {
            egui::Panel::bottom("game_output").resizable(true).default_size(170.0).size_range(60.0..=520.0).frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::symmetric(8, 4))).show_inside(ui, |ui| {
                ui.horizontal(|ui| { ui.label(RichText::new("Output").size(11.5).color(theme::BONE2)); });
                self.output_panel(ui, acts);
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::from_rgb(14, 11, 10))).show_inside(ui, |ui| {
            if !ready { ui.centered_and_justified(|ui| { ui.label(RichText::new("Warming up the kiln…").color(theme::BONE3)); }); }
            else if self.playing { self.game_pane_ui(ui, acts); }
            else {
                let mut start: bool = false;
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.42).max(40.0));
                    ui.label(RichText::new("The game shows here while it runs.").size(14.0).color(theme::BONE3));
                    ui.add_space(10.0);
                    if ui.add(egui::Button::new(RichText::new("Play the game  F5").size(14.0).color(Color32::WHITE)).fill(theme::EMBER).min_size(vec2(170.0, 34.0))).clicked() { start = true; }
                });
                if start { self.play(None); }
            }
        });
    }

    fn forge_home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(proj) = self.project() else { return }; let name = proj.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let heat = self.xf.heat.clone(); let now = secs(std::time::SystemTime::now());
        let (cast_n, mom_n, ev_n, prof_n, lit, problems, cast_names) = self.hub.as_ref().map(|h| (h.cast.len(), h.moments.len(), h.events.len(), h.fire.len(), h.ledger.iter().filter(|r| !r.3.is_empty()).count(), h.ledger_problems.len(), h.cast.iter().filter_map(|c| c["name"].as_str().filter(|s| !s.is_empty()).or(c["id"].as_str())).take(3).collect::<Vec<_>>().join(", "))).unwrap_or_default();
        let content_on: bool = self.content_installed(); let recent_scenes: Vec<PathBuf> = self.recent_scenes(); let mut open_recent: Option<String> = None; let scenes = super::panels::scenes_in(&proj).len(); let kits = super::hub::KITS.iter().filter(|k| super::hub::kit_state(&proj, k.0) == "Installed").count(); let mut go: Option<Station> = None; let mut light = false; let mut switch: bool = false;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::INK1).inner_margin(egui::Margin::same(22))).show_inside(ui, |ui| { crate::wallpaper::draw_here(ui, ui.max_rect()); egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            theme::heat_lines(ui, ui.max_rect(), 0.5);
            ui.horizontal(|ui| { ui.vertical(|ui| { ui.label(RichText::new(&name).size(30.0).strong().color(theme::BONE)); ui.label(RichText::new(if heat.last_fire == 0 { "never built".to_string() } else { format!("last built {}", ago(now, heat.last_fire)) }).size(12.5).color(theme::BONE3)); });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if theme::quiet_button(ui, "Switch project", "Open another project or create a new one").clicked() { switch = true; } }); });
            ui.add_space(10.0); ui.horizontal(|ui| { gauge(ui, heat.level(), (ui.available_width() - 130.0).clamp(160.0, 640.0)); ui.label(RichText::new(if heat.hot.is_empty() { "nothing changed since the last build".to_string() } else { format!("{} file(s) changed since the last build", heat.hot.len()) }).size(12.5).color(if heat.hot.is_empty() { theme::BONE3 } else { theme::EMBER_HI })); });
            ui.add_space(18.0);
            ui.add_space(14.0);
            let mut cards: Vec<(Station, String, String)> = vec![
                (Station::Stage, format!("{scenes} scene{}", if scenes == 1 { "" } else { "s" }), "Parts, traits, library".into()),
                (Station::Code, format!("{} problem(s)", self.project_diags.len()), "Scripts and the debugger".into()),
                (Station::Fire, format!("{prof_n} build profile{}", if prof_n == 1 { "" } else { "s" }), "Export for each platform".into()),
                (Station::Systems, format!("{kits} package{} added", if kits == 1 { "" } else { "s" }), "Input, layers, autoloads and packages".into()),
            ];
            if content_on { cards.splice(0..0, [
                (Station::Cast, format!("{cast_n} character{}", if cast_n == 1 { "" } else { "s" }), if cast_names.is_empty() { "Character cards".into() } else { cast_names.clone() }),
                (Station::Moments, format!("{mom_n} moment{}", if mom_n == 1 { "" } else { "s" }), "Scenes, CGs and cutscenes".into()),
                (Station::Flow, format!("{ev_n} event{}", if ev_n == 1 { "" } else { "s" }), "The story map".into()),
                (Station::Ledger, format!("{lit} of {mom_n} lit"), if problems > 0 { format!("{problems} problem(s) to fix") } else { "everything is reachable".into() }),
            ]); }
            let per_row: usize = [4usize, 3, 2].into_iter().find(|c| cards.len() % c == 0 && (ui.available_width() - (*c as f32 - 1.0) * 12.0) / *c as f32 >= 230.0).unwrap_or(2);
            let cw = ((ui.available_width() - (per_row as f32 - 1.0) * 12.0) / per_row as f32 - 1.0).max(200.0);
            ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(12.0, 12.0); for (s, big, small) in &cards { let (rect, resp) = ui.allocate_exact_size(vec2(cw, 92.0), egui::Sense::click()); let pa = ui.painter(); let hot = heat.count(*s);
                pa.rect_filled(rect, 10.0, if resp.hovered() { theme::INK3 } else { theme::INK2 }); pa.rect_stroke(rect, 10.0, Stroke::new(1.0, if hot > 0 { theme::EMBER_DIM } else { theme::INK3 }), egui::StrokeKind::Inside); if hot > 0 { pa.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 14.0), vec2(3.0, rect.height() - 28.0)), 1.5, theme::EMBER); }
                glyph(pa, rect.left_top() + vec2(26.0, 28.0), *s, if hot > 0 { theme::EMBER_HI } else { theme::BONE2 }); let nm = STATIONS.iter().find(|x| x.0 == *s).map(|x| x.1).unwrap_or(""); pa.text(rect.left_top() + vec2(46.0, 24.0), egui::Align2::LEFT_CENTER, nm, egui::FontId::proportional(13.0), theme::BONE2);
                pa.text(rect.left_top() + vec2(18.0, 54.0), egui::Align2::LEFT_CENTER, big, egui::FontId::proportional(19.0), theme::BONE); pa.text(rect.left_top() + vec2(18.0, 76.0), egui::Align2::LEFT_CENTER, small, egui::FontId::proportional(11.5), theme::BONE3);
                if hot > 0 { pa.text(rect.right_top() + vec2(-14.0, 22.0), egui::Align2::RIGHT_CENTER, format!("{hot} hot"), egui::FontId::proportional(11.0), theme::EMBER); } if resp.clicked() { go = Some(*s); } } });
            ui.add_space(18.0); theme::section(ui, "Recent scenes"); if recent_scenes.is_empty() { ui.label(RichText::new("No scenes. Create one on the Stage.").color(theme::BONE3)); } for scene in &recent_scenes { let relative: String = res_path(&proj, scene); if ui.add(egui::Label::new(RichText::new(relative.trim_start_matches("res://")).size(12.5).color(theme::BONE)).sense(egui::Sense::click())).on_hover_text("Open it on the Stage").clicked() { open_recent = Some(relative); } }
            ui.add_space(18.0); theme::section(ui, "Changed since the last build");
            if heat.hot.is_empty() { ui.label(RichText::new("No changes since the last build.").color(theme::BONE3)); }
            for (rel, st0, t) in heat.hot.iter().take(12) { let st: &Station = &(if is_content(*st0) && !content_on { Station::Systems } else { *st0 }); ui.horizontal(|ui| { ui.label(RichText::new("●").color(theme::EMBER).size(11.0)); if ui.add(egui::Label::new(RichText::new(rel).size(12.5).color(theme::BONE)).sense(egui::Sense::click())).clicked() { go = Some(*st); } ui.label(RichText::new(STATIONS.iter().find(|x| x.0 == *st).map(|x| x.1).unwrap_or("")).size(11.0).color(theme::BONE3)); ui.label(RichText::new(ago(now, *t)).size(11.0).color(theme::BONE3)); }); }
            if heat.hot.len() > 12 { ui.label(RichText::new(format!("and {} more", heat.hot.len() - 12)).size(11.5).color(theme::BONE3)); }
        }); });
        let _ = ctx; if let Some(scene) = open_recent { self.xf.station = Station::Stage; self.open_scene(scene); } if switch { self.xf.x.start_open = true; } if light { self.xf.station = Station::Anvil; if !self.playing { self.play(None); } } else if let Some(s) = go { self.xf.station = s; }
    }
}
