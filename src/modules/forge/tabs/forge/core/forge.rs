use super::hub;
use super::*;
use eframe::egui::{Color32, Rect, RichText, Stroke, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Station {
    Forge,
    Cast,
    Moments,
    Flow,
    Ledger,
    Fire,
    Stage,
    Code,
    Systems,
    Anvil,
}

pub(super) const STATIONS: &[(Station, &str, &str)] = &[
    (Station::Forge, "Home", "Project overview: scenes, changes, builds"),
    (Station::Stage, "Stage", "Build scenes: nodes, properties, library, timeline"),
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
    if r == "kiln/cast.json" {
        Station::Cast
    } else if r == "kiln/moments.json" || r == "kiln/ledger.json" {
        Station::Moments
    } else if r.starts_with("events/") || r.ends_with(".kdlg") {
        Station::Flow
    } else if r == "kiln/fire.json" || r == "export_presets.cfg" || r.starts_with("store/") {
        Station::Fire
    } else if r.ends_with(".gd") || r.ends_with(".kn") || r.ends_with(".cs") {
        Station::Code
    } else if r.ends_with(".tscn") || r.ends_with(".scn") || r.ends_with(".tres") || r.ends_with(".res") {
        Station::Stage
    } else if r.starts_with("kiln/") || r == "project.godot" {
        Station::Systems
    } else {
        Station::Moments
    }
}

#[derive(Default, Clone)]
pub(crate) struct Heat {
    pub last_fire: u64,
    pub hot: Vec<(String, Station, u64)>,
    pub total: usize,
    pub at: Option<Instant>,
}

impl Heat {
    #[cfg(test)]
    pub fn count(&self, s: Station) -> usize {
        self.hot.iter().filter(|h| h.1 == s).count()
    }
    pub fn level(&self) -> f32 {
        if self.hot.is_empty() { 0.0 } else { ((self.hot.len() as f32).ln_1p() / 4.0).clamp(0.08, 1.0) }
    }
}

pub(super) fn secs(t: std::time::SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub(super) fn compute_heat(proj: &Path) -> Heat {
    let last_fire = std::fs::read_to_string(proj.join("kiln").join("builds.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
        .and_then(|a| a.iter().filter_map(|b| b["time"].as_u64()).max())
        .unwrap_or(0);
    let mut h = Heat { last_fire, ..Default::default() };
    fn walk(root: &Path, dir: &Path, h: &mut Heat) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with('.') || matches!(n.as_str(), "builds" | "addons" | "node_modules" | "target") {
                continue;
            }
            if p.is_dir() {
                walk(root, &p, h);
                continue;
            }
            if n.ends_with(".import") || n.ends_with(".uid") || n == "builds.json" {
                continue;
            }
            h.total += 1;
            let Some(m) = e.metadata().ok().and_then(|m| m.modified().ok()).map(secs) else { continue };
            if m > h.last_fire {
                let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().into_owned();
                let st = station_of_path(&rel);
                h.hot.push((rel, st, m));
            }
        }
    }
    walk(proj, proj, &mut h);
    h.hot.sort_by(|a, b| b.2.cmp(&a.2));
    h.at = Some(Instant::now());
    h
}

pub(super) fn is_content(station: Station) -> bool {
    matches!(station, Station::Cast | Station::Moments | Station::Flow | Station::Ledger)
}

/// The Fire gauge: climbs with how much changed since the last build.
pub(super) fn gauge(ui: &mut egui::Ui, level: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 16.0), egui::Sense::hover());
    let pa = ui.painter();
    pa.rect_filled(rect, 8.0, theme::SURFACE_SUNKEN);
    pa.rect_stroke(rect, 8.0, Stroke::new(1.0, theme::SURFACE_RAISED), egui::StrokeKind::Inside);
    let fill = Rect::from_min_size(rect.min, vec2((rect.width() * level).max(if level > 0.0 { 10.0 } else { 0.0 }), rect.height()));
    let col = |t: f32| {
        let (a, b, c) = (crate::theme::BORDER, theme::ACCENT, crate::theme::TEXT);
        if t < 0.5 { lerp(a, b, t * 2.0) } else { lerp(b, c, (t - 0.5) * 2.0) }
    };
    let steps = 24;
    for i in 0..steps {
        let x0 = fill.left() + fill.width() * i as f32 / steps as f32;
        let x1 = fill.left() + fill.width() * (i + 1) as f32 / steps as f32;
        pa.rect_filled(
            Rect::from_min_max(pos2(x0, fill.top() + 2.0), pos2(x1 + 0.5, fill.bottom() - 2.0)),
            if i == 0 { 6.0 } else { 0.0 },
            col(i as f32 / steps as f32 * level.max(0.2)),
        );
    }
    for i in 1..10 {
        let x = rect.left() + rect.width() * i as f32 / 10.0;
        pa.line_segment([pos2(x, rect.bottom() - 4.0), pos2(x, rect.bottom() - 1.0)], Stroke::new(1.0, theme::SURFACE_RAISED));
    }
}
fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub(super) fn ago(now: u64, t: u64) -> String {
    let d = now.saturating_sub(t);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86399 => format!("{} h ago", d / 3600),
        _ => format!("{} d ago", d / 86400),
    }
}

// ---------------------------------------------------------------- Ledger wall
fn thumb(ctx: &egui::Context, proj: &Path, rel: &str) -> Option<egui::TextureId> {
    let id = egui::Id::unique(("wall_thumb", rel));
    if let Some(t) = ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) {
        return t.map(|h| h.id());
    }
    let path = proj.join(rel.trim_start_matches("res://"));
    let tex = crate::imgfmt::open(&path).ok().map(|im| {
        let im = im.thumbnail(220, 150).to_rgba8();
        crate::ui::texture::upload(
            ctx,
            format!("wall:{rel}"),
            [im.width() as usize, im.height() as usize],
            im.as_raw(),
            egui::TextureOptions::LINEAR,
        )
    });
    let out = tex.as_ref().map(|t| t.id());
    ctx.data_mut(|d| d.insert_temp(id, tex));
    out
}

pub(super) fn wall(ui: &mut egui::Ui, hs: &hub::HubState, proj: &Path, heat: &Heat) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let fid = egui::Id::unique("wall_filter");
    let (mut q, mut tag, mut profile): (String, String, usize) = ctx.data(|d| d.get_temp(fid)).unwrap_or_default();
    let tags: Vec<String> = {
        let mut t: Vec<String> = hs.ledger.iter().flat_map(|r| r.2.clone()).collect();
        t.sort();
        t.dedup();
        t
    };
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut q).hint_text("find a moment").desired_width(160.0));
        if ui.selectable_label(tag.is_empty(), "all").clicked() {
            tag.clear();
        }
        for t in &tags {
            if ui.selectable_label(&tag == t, t).clicked() {
                tag = if &tag == t { String::new() } else { t.clone() };
            }
        }
        if !hs.fire.is_empty() {
            ui.separator();
            ui.label(RichText::new("as a player of").color(theme::TEXT_MUTED).size(crate::theme::text::BODY));
            egui::ComboBox::from_id_salt("wall_profile")
                .selected_text(if profile == 0 {
                    "everything".to_string()
                } else {
                    hs.fire.get(profile - 1).and_then(|p| p["name"].as_str()).unwrap_or("?").to_string()
                })
                .show_ui(ui, |ui| {
                    if ui.selectable_label(profile == 0, "everything").clicked() {
                        profile = 0;
                    }
                    for (i, p) in hs.fire.iter().enumerate() {
                        if ui.selectable_label(profile == i + 1, p["name"].as_str().unwrap_or("profile")).clicked() {
                            profile = i + 1;
                        }
                    }
                });
        }
    });
    ctx.data_mut(|d| d.insert_temp(fid, (q.clone(), tag.clone(), profile)));
    let excluded: Vec<String> = if profile > 0 {
        hs.fire
            .get(profile - 1)
            .and_then(|p| p["exclude_tags"].as_array())
            .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
            .unwrap_or_default()
    } else {
        vec![]
    };
    let (tw, th) = (158.0, 112.0);
    let _cols = ((ui.available_width() / (tw + 10.0)).floor() as usize).max(1);
    let mut clicked = None;
    let lit_n = hs.ledger.iter().filter(|r| !r.3.is_empty()).count();
    ui.label(
        RichText::new(format!("{} of {} lit: the rest have no event that unlocks them", lit_n, hs.ledger.len()))
            .color(theme::TEXT_MUTED)
            .size(crate::theme::text::BODY),
    );
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt("wall_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for (i, (id, title, tgs, src)) in hs.ledger.iter().enumerate() {
                if !q.is_empty() && !title.to_lowercase().contains(&q.to_lowercase()) && !id.to_lowercase().contains(&q.to_lowercase()) {
                    continue;
                }
                if !tag.is_empty() && !tgs.contains(&tag) {
                    continue;
                }
                let m = hs.moments.iter().find(|m| m["id"].as_str() == Some(id)).cloned().unwrap_or(Value::Null);
                let hidden = tgs.iter().any(|t| excluded.contains(t));
                let lit = !src.is_empty() && !hidden;
                let (rect, resp) = ui.allocate_exact_size(vec2(tw, th), egui::Sense::click());
                let pa = ui.painter();
                pa.rect_filled(rect, 8.0, theme::SURFACE);
                let img_rect = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(tw - 8.0, th - 36.0));
                let rel =
                    m["thumb"].as_str().filter(|s| !s.is_empty()).or_else(|| m["path"].as_str().filter(|s| !s.is_empty())).unwrap_or("");
                match (!rel.is_empty()).then(|| thumb(&ctx, proj, rel)).flatten() {
                    Some(t) => {
                        pa.image(
                            t,
                            img_rect,
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            if lit { crate::theme::TEXT } else { crate::theme::BORDER },
                        );
                    }
                    None => {
                        pa.rect_filled(img_rect, 6.0, if lit { theme::ACCENT_FILL.gamma_multiply(0.6) } else { theme::SURFACE_SUNKEN });
                        pa.text(
                            img_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            title.chars().next().unwrap_or('?').to_uppercase().to_string(),
                            egui::FontId::proportional(crate::theme::text::DISPLAY),
                            if lit { theme::TEXT_SECONDARY } else { theme::SURFACE_RAISED },
                        );
                    }
                }
                if !lit {
                    pa.rect_filled(img_rect, 6.0, crate::theme::a(crate::theme::BACKGROUND, if hidden { 150 } else { 90 }));
                    pa.text(
                        img_rect.center() + vec2(0.0, 22.0),
                        egui::Align2::CENTER_CENTER,
                        if hidden { "left out of this build" } else { "never unlocked" },
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        theme::TEXT_MUTED,
                    );
                }
                pa.rect_stroke(
                    rect,
                    8.0,
                    Stroke::new(if lit { 1.6 } else { 1.0 }, if lit { theme::ACCENT } else { theme::SURFACE_RAISED }),
                    egui::StrokeKind::Inside,
                );
                pa.text(
                    rect.left_bottom() + vec2(8.0, -22.0),
                    egui::Align2::LEFT_CENTER,
                    title,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    if lit { theme::TEXT } else { theme::TEXT_MUTED },
                );
                let mut x = rect.left() + 8.0;
                for t in tgs.iter().take(2) {
                    let g = pa.layout_no_wrap(t.clone(), egui::FontId::proportional(crate::theme::text::SMALL), theme::TEXT_MUTED);
                    let w = g.size().x;
                    pa.rect_filled(Rect::from_min_size(pos2(x, rect.bottom() - 15.0), vec2(w + 8.0, 12.0)), 3.0, theme::SURFACE_SUNKEN);
                    pa.galley(pos2(x + 4.0, rect.bottom() - 14.0), g, theme::TEXT_MUTED);
                    x += w + 12.0;
                }
                if let Some(tier) = m["tier"].as_str().filter(|t| !t.is_empty()) {
                    pa.text(
                        rect.right_bottom() + vec2(-8.0, -9.0),
                        egui::Align2::RIGHT_CENTER,
                        tier,
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        theme::ACCENT,
                    );
                }
                let is_hot = [m["path"].as_str(), m["thumb"].as_str()]
                    .iter()
                    .flatten()
                    .any(|p| heat.hot.iter().any(|h| h.0 == p.trim_start_matches("res://")));
                if is_hot {
                    pa.circle_filled(rect.right_top() + vec2(-10.0, 10.0), 4.0, theme::ACCENT);
                }
                if resp
                    .on_hover_text(format!(
                        "{id}: {}",
                        if src.is_empty() { "no event unlocks this".to_string() } else { format!("unlocked by {}", src.join(", ")) }
                    ))
                    .clicked()
                {
                    clicked = Some(i);
                }
            }
        });
    });
    clicked
}

// ---------------------------------------------------------------- Flow map
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FlowNode {
    pub kind: u8,
    pub name: String,
    pub file: Option<PathBuf>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FlowEdge {
    pub from: usize,
    pub to: usize,
    pub why: &'static str,
}

fn commands_of(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::Object(o) => {
            if o.contains_key("c") {
                out.push(v.clone());
            }
            for x in o.values() {
                commands_of(x, out);
            }
        }
        Value::Array(a) => {
            for x in a {
                commands_of(x, out);
            }
        }
        _ => {}
    }
}

pub(super) fn build_flow(project: &Path) -> (Vec<FlowNode>, Vec<FlowEdge>) {
    let mut nodes: Vec<FlowNode> = vec![];
    let mut edges: Vec<FlowEdge> = vec![];
    let mut idx: HashMap<(u8, String), usize> = HashMap::new();
    let mut get = |nodes: &mut Vec<FlowNode>, kind: u8, name: String, file: Option<PathBuf>| -> usize {
        *idx.entry((kind, name.clone())).or_insert_with(|| {
            nodes.push(FlowNode { kind, name, file });
            nodes.len() - 1
        })
    };
    let mut files = vec![];
    super::hub::walk_files_pub(project, &project.join("events"), &mut files, &["json"]);
    files.sort();
    let moments: Vec<Value> = std::fs::read_to_string(project.join("kiln").join("moments.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    for m in &moments {
        if let Some(id) = m["id"].as_str() {
            get(&mut nodes, 2, id.to_string(), None);
        }
    }
    for f in &files {
        let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        get(&mut nodes, 1, stem, Some(f.clone()));
    }
    for f in &files {
        let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let me = get(&mut nodes, 1, stem, Some(f.clone()));
        let Ok(t) = std::fs::read_to_string(f) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
        if let Some(sc) = v["map"].as_str().or_else(|| v["scene"].as_str()) {
            let n = get(&mut nodes, 0, sc.rsplit('/').next().unwrap_or(sc).to_string(), None);
            edges.push(FlowEdge { from: n, to: me, why: "starts" });
        }
        let mut cmds = vec![];
        commands_of(&v, &mut cmds);
        for c in cmds {
            match c["c"].as_str().unwrap_or("") {
                "unlock" => {
                    if let Some(m) = c["moment"].as_str() {
                        let n = get(&mut nodes, 2, m.to_string(), None);
                        edges.push(FlowEdge { from: me, to: n, why: "unlocks" });
                    }
                }
                "moment" => {
                    if let Some(m) = c["id"].as_str() {
                        let n = get(&mut nodes, 2, m.to_string(), None);
                        edges.push(FlowEdge { from: me, to: n, why: "plays" });
                    }
                }
                "common" => {
                    if let Some(n) = c["name"].as_str() {
                        let t = get(&mut nodes, 1, n.to_string(), None);
                        if t != me {
                            edges.push(FlowEdge { from: me, to: t, why: "runs" });
                        }
                    }
                }
                "warp" => {
                    if let Some(s) = c["scene"].as_str() {
                        let n = get(&mut nodes, 0, s.rsplit('/').next().unwrap_or(s).to_string(), None);
                        edges.push(FlowEdge { from: me, to: n, why: "warps to" });
                    }
                }
                "dialogue" => {
                    if let Some(d) = c["file"].as_str() {
                        let n = get(&mut nodes, 3, d.rsplit('/').next().unwrap_or(d).to_string(), None);
                        edges.push(FlowEdge { from: me, to: n, why: "plays dialogue" });
                    }
                }
                "battle" => {
                    let troop = c["troop"].as_str().unwrap_or("");
                    let n = get(&mut nodes, 4, format!("battle: {troop}"), None);
                    edges.push(FlowEdge { from: me, to: n, why: "fights" });
                }
                "shop" => {
                    let name = c["id"].as_str().or_else(|| c["title"].as_str()).unwrap_or("shop");
                    let n = get(&mut nodes, 4, format!("shop: {name}"), None);
                    edges.push(FlowEdge { from: me, to: n, why: "opens shop" });
                }
                "quest" => {
                    let id = c["id"].as_str().unwrap_or("");
                    let n = get(&mut nodes, 4, format!("quest: {id}"), None);
                    edges.push(FlowEdge { from: me, to: n, why: "quest" });
                }
                "cutscene" => {
                    let id = c["id"].as_str().or_else(|| c["file"].as_str()).unwrap_or("");
                    let n = get(&mut nodes, 4, format!("cutscene: {}", id.rsplit('/').next().unwrap_or(id)), None);
                    edges.push(FlowEdge { from: me, to: n, why: "plays cutscene" });
                }
                _ => {}
            }
        }
    }
    let mut stories = vec![];
    super::hub::walk_files_pub(project, project, &mut stories, &["kdlg"]);
    stories.sort();
    for file in &stories {
        let Some(v) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let short = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let file_node = get(&mut nodes, 3, short.clone(), Some(file.clone()));
        let graphs = v["graphs"].as_array().cloned().unwrap_or_default();
        let label = |g: &Value| g["name"].as_str().or_else(|| g["id"].as_str()).unwrap_or("").to_string();
        for g in &graphs {
            let me = get(&mut nodes, 3, format!("{short} · {}", label(g)), Some(file.clone()));
            edges.push(FlowEdge { from: file_node, to: me, why: "has" });
            for n in g["nodes"].as_object().into_iter().flat_map(|o| o.values()) {
                match n["type"].as_str().unwrap_or("") {
                    "jump" => {
                        let target = n["graph"].as_str().unwrap_or("");
                        if let Some(t) = graphs.iter().find(|x| x["id"].as_str() == Some(target) || x["name"].as_str() == Some(target)) {
                            let to = get(&mut nodes, 3, format!("{short} · {}", label(t)), Some(file.clone()));
                            edges.push(FlowEdge { from: me, to, why: "jumps to" });
                        }
                    }
                    "call" => {
                        let name = n["fn"].as_str().unwrap_or("");
                        if !name.is_empty() {
                            let to = get(&mut nodes, 4, format!("call: {name}"), None);
                            edges.push(FlowEdge { from: me, to, why: "calls" });
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    edges.sort_by(|a, b| (a.from, a.to, a.why).cmp(&(b.from, b.to, b.why)));
    edges.dedup();
    (nodes, edges)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Coverage {
    pub file: String,
    pub graph: String,
    pub seen: usize,
    pub total: usize,
    pub missed: Vec<String>,
}

pub(super) fn user_dir(project: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(project.join("project.godot")).ok()?;
    let name = text.lines().find_map(|l| l.trim().strip_prefix("config/name=")).map(|v| v.trim().trim_matches('"').to_string())?;
    let custom =
        text.lines().find_map(|l| l.trim().strip_prefix("config/custom_user_dir_name=")).map(|v| v.trim().trim_matches('"').to_string());
    let use_custom = text.lines().any(|l| l.trim() == "config/use_custom_user_dir=true");
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)?
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?
    };
    Some(match (use_custom, custom) {
        (true, Some(c)) if !c.is_empty() => base.join(c),
        _ => base.join(if cfg!(windows) { "Godot" } else { "godot" }).join("app_userdata").join(name),
    })
}

pub(super) fn story_coverage(project: &Path, seen: &Value) -> Vec<Coverage> {
    let mut out = vec![];
    let mut stories = vec![];
    super::hub::walk_files_pub(project, project, &mut stories, &["kdlg"]);
    stories.sort();
    for file in &stories {
        let Some(v) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let res = format!("res://{}", file.strip_prefix(project).unwrap_or(file).to_string_lossy().replace('\\', "/"));
        for g in v["graphs"].as_array().into_iter().flatten() {
            let id = g["id"].as_str().unwrap_or("").to_string();
            let reached: Vec<String> =
                seen[&res][&id].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let mut total = 0;
            let mut missed = vec![];
            for (node_id, n) in g["nodes"].as_object().into_iter().flatten() {
                let kind = n["type"].as_str().unwrap_or("");
                if matches!(kind, "comment" | "start") {
                    continue;
                }
                total += 1;
                if !reached.contains(node_id) {
                    let text = n["text"].as_str().or_else(|| n["expr"].as_str()).unwrap_or(kind);
                    missed.push(format!("{kind}: {}", text.chars().take(60).collect::<String>()));
                }
            }
            out.push(Coverage {
                file: file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                graph: g["name"].as_str().unwrap_or(&id).to_string(),
                seen: total - missed.len(),
                total,
                missed,
            });
        }
    }
    out
}

pub(super) fn coverage_ui(ui: &mut egui::Ui, project: &Path) {
    let file = user_dir(project).map(|d| d.join("kiln_story_seen.json"));
    let seen: Value =
        file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    if seen.is_null() {
        ui.label(RichText::new("Play the game (debug build) to record which Story lines are reached.").color(theme::TEXT_MUTED));
        return;
    }
    for c in story_coverage(project, &seen) {
        let share = if c.total == 0 { 100 } else { c.seen * 100 / c.total };
        egui::CollapsingHeader::new(format!("{} · {}   {}% ({} of {})", c.file, c.graph, share, c.seen, c.total))
            .id_salt(("cov", &c.file, &c.graph))
            .show(ui, |ui| {
                for m in c.missed.iter().take(40) {
                    ui.label(RichText::new(format!("not reached: {m}")).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                }
            });
    }
    if let Some(f) = &file {
        if crate::theme::btn_any(ui, crate::theme::danger("Forget what was reached")).clicked() {
            let _ = std::fs::remove_file(f);
        }
    }
}

pub(super) fn flow_ui(ui: &mut egui::Ui, nodes: &[FlowNode], edges: &[FlowEdge], open: &mut Option<PathBuf>, hover_id: egui::Id) {
    let cols = [("Maps", 0u8), ("Events", 1), ("Moments", 2), ("Dialogues", 3), ("Systems", 4)];
    let h = 26.0;
    let gap = 8.0;
    let colw = (ui.available_width() / 5.0).clamp(150.0, 230.0);
    let per: Vec<Vec<usize>> =
        cols.iter().map(|c| nodes.iter().enumerate().filter(|(_, n)| n.kind == c.1).map(|(i, _)| i).collect()).collect();
    let rows = per.iter().map(|p| p.len()).max().unwrap_or(1).max(1);
    let (rect, resp) = ui.allocate_exact_size(vec2(colw * 5.0 + 30.0, 30.0 + rows as f32 * (h + gap) + 10.0), egui::Sense::click());
    let pa = ui.painter();
    let mut pos: HashMap<usize, Rect> = HashMap::new();
    for (ci, (title, _)) in cols.iter().enumerate() {
        let x = rect.left() + 10.0 + ci as f32 * colw;
        pa.text(
            pos2(x + 4.0, rect.top() + 12.0),
            egui::Align2::LEFT_CENTER,
            title.to_uppercase(),
            egui::FontId::proportional(crate::theme::text::SMALL),
            theme::TEXT_MUTED,
        );
        for (ri, ni) in per[ci].iter().enumerate() {
            pos.insert(*ni, Rect::from_min_size(pos2(x, rect.top() + 30.0 + ri as f32 * (h + gap)), vec2(colw - 40.0, h)));
        }
    }
    let hover: Option<usize> = ui.data(|d| d.get_temp(hover_id));
    let mut now_hover = None;
    let ptr = resp.hover_pos();
    let colr = |k: u8| match k {
        0 => crate::theme::TEXT_MUTED,
        1 => crate::theme::GROUP_6,
        2 => theme::ACCENT,
        3 => crate::theme::GROUP_7,
        _ => crate::theme::GROUP_4,
    };
    for e in edges {
        let (Some(a), Some(b)) = (pos.get(&e.from), pos.get(&e.to)) else { continue };
        let (p0, p3) = (a.right_center(), b.left_center());
        let dx = (p3.x - p0.x).abs().max(40.0) * 0.5;
        let (p1, p2) = (p0 + vec2(dx, 0.0), p3 - vec2(dx, 0.0));
        let lit = hover.is_some_and(|h| h == e.from || h == e.to);
        pa.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [p0, p1, p2, p3],
            false,
            Color32::TRANSPARENT,
            Stroke::new(if lit { 2.2 } else { 1.2 }, if lit { theme::ACCENT } else { crate::theme::a(crate::theme::TEXT, 46) }),
        ));
    }
    for (i, n) in nodes.iter().enumerate() {
        let Some(r) = pos.get(&i) else { continue };
        let over = ptr.is_some_and(|p| r.contains(p));
        if over {
            now_hover = Some(i);
        }
        let lit = hover == Some(i) || over;
        pa.rect_filled(*r, 6.0, if lit { theme::SURFACE_RAISED } else { theme::SURFACE });
        pa.rect_stroke(
            *r,
            6.0,
            Stroke::new(if lit { 1.6 } else { 1.0 }, colr(n.kind).gamma_multiply(if lit { 1.0 } else { 0.6 })),
            egui::StrokeKind::Inside,
        );
        pa.circle_filled(r.left_center() + vec2(9.0, 0.0), 3.0, colr(n.kind));
        pa.text(
            r.left_center() + vec2(19.0, 0.0),
            egui::Align2::LEFT_CENTER,
            &n.name,
            egui::FontId::proportional(crate::theme::text::BODY),
            if n.file.is_some() || n.kind != 1 { theme::TEXT } else { theme::TEXT_MUTED },
        );
        if over && resp.clicked() {
            if let Some(f) = &n.file {
                *open = Some(f.clone());
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(hover_id, now_hover));
    if now_hover != hover {
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/forge/tests.rs"]
mod tests;

impl Engine {
    pub(super) fn content_installed(&mut self) -> bool {
        if self.xf.x.content_at.elapsed() > Duration::from_secs(2) {
            self.xf.x.content_at = Instant::now();
            self.xf.x.content_on = self.project().is_some_and(|project| super::hub::kit_state(&project, "hub") == "Installed");
        }
        self.xf.x.content_on
    }

    pub(super) fn page_window(&mut self, ctx: &egui::Context) {
        let st: Station = self.xf.station;
        let title: &str = super::docking::WORKSPACES[self.workspace_now().min(6)].0;
        let whole: egui::Rect = ctx.content_rect();
        let area: egui::Rect = egui::Rect::from_min_max(egui::pos2(whole.left(), whole.top() + 100.0), whole.max);
        let default: egui::Vec2 = self.xf.x.page_size.map(|v| vec2(v.x.min(1200.0), v.y)).unwrap_or_else(|| {
            vec2(
                (area.width() * 0.6).clamp(520.0, 1100.0).min(area.width() - 24.0),
                (area.height() * 0.8).clamp(380.0, 1000.0).min(area.height() - 24.0),
            )
        });
        let mut open: bool = true;
        let mut next: Station = st;
        let resp = egui::Window::new(title)
            .id(egui::Id::unique("engine_page_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .max_width(1280.0)
            .default_size(default)
            .default_pos(area.center() - default * 0.5)
            .constrain_to(area.shrink(6.0))
            .frame(egui::Frame::window(&ctx.global_style()))
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                if is_content(st) {
                    theme::segmented(
                        ui,
                        &mut next,
                        &[
                            (Station::Cast, "Cast", "Characters, outfits, expressions, voices"),
                            (Station::Moments, "Moments", "Scenes, CGs and cutscenes"),
                            (Station::Flow, "Flow", "The story map"),
                            (Station::Ledger, "Ledger", "What the player can unlock"),
                        ],
                    );
                    ui.add_space(4.0);
                }
                self.station_page(ui, ctx);
            });
        if let Some(r) = resp {
            self.xf.x.page_size = Some(r.response.rect.size());
        }
        if next != st {
            self.xf.station = next;
        }
        if !open || (theme::esc_pressed(ctx) && !ctx.egui_wants_keyboard_input()) {
            self.xf.station = self.xf.x.under;
        }
    }

    pub(super) fn station_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.xf.station == Station::Forge {
            self.project_home(ui, ctx);
        } else {
            self.hub_ui(ctx, Some(ui));
        }
    }

    pub(super) fn anvil_page(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let ready = self.host.as_ref().is_some_and(|h| h.is_ready());
        let has_output: bool = self.visible_log().iter().any(|m| !m.trim().is_empty());
        if self.playing || has_output {
            egui::Panel::bottom("game_output")
                .resizable(true)
                .default_size(170.0)
                .size_range(60.0..=520.0)
                .frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::symmetric(8, 4)))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Output").size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
                    });
                    self.output_panel(ui, acts);
                });
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(crate::theme::BACKGROUND)).show(ui, |ui| {
            if !ready {
                let rect: egui::Rect = ui.max_rect();
                let status: String = self.status.lines().next().unwrap_or("").to_string();
                crate::loader::paint(ui, rect, "Warming up the kiln…", &status);
            } else if self.playing {
                self.game_pane_ui(ui, acts);
            } else {
                let mut start: bool = false;
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.42).max(40.0));
                    ui.label(RichText::new("The game shows here while it runs.").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                    ui.add_space(10.0);
                    if ui
                        .add_sized(
                            [170.0, 34.0],
                            egui::Button::new(RichText::new("Play the game").size(crate::theme::text::BODY).color(crate::theme::TEXT))
                                .wrap_mode(egui::TextWrapMode::Extend)
                                .fill(theme::PLAY)
                                .min_size(vec2(170.0, 34.0)),
                        )
                        .on_hover_text("Run the game (F5)")
                        .clicked()
                    {
                        start = true;
                    }
                });
                if start {
                    self.play(None);
                }
            }
        });
    }
}
