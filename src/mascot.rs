use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Stroke, TextureHandle, TextureOptions};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashMap, path::{Path, PathBuf}, sync::Mutex, time::SystemTime};

#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    pub on: bool,
    pub opacity: f32,
    pub scale: f32,
    pub talk: bool,
    pub hidden: Vec<String>,
    #[serde(default = "one")]
    pub zoom: f32,
    #[serde(default = "yes")]
    pub heat: bool,
}
fn one() -> f32 { 1.0 }
fn yes() -> bool { true }

impl Default for Config {
    fn default() -> Self { Config { on: true, opacity: 1.0, scale: 1.0, talk: true, hidden: vec![], zoom: 1.0, heat: true } }
}

static CFG: Mutex<Option<Config>> = Mutex::new(None);
thread_local! { static CACHE: RefCell<HashMap<String, (Option<SystemTime>, Option<TextureHandle>)>> = RefCell::new(HashMap::new()); }

fn dir() -> Option<PathBuf> { crate::shell::data_dir(false).map(|d| d.join("mascot")) }

pub fn config() -> Config {
    let mut guard = CFG.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        let loaded: Config = dir().and_then(|d| std::fs::read_to_string(d.join("config.json")).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        *guard = Some(loaded);
    }
    guard.clone().unwrap_or_default()
}

pub fn set_config(c: Config) {
    if let Some(d) = dir() { let _ = std::fs::create_dir_all(&d); if let Ok(t) = serde_json::to_string_pretty(&c) { let _ = std::fs::write(d.join("config.json"), t); } }
    *CFG.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
}

pub fn keys() -> Vec<&'static str> { crate::mascot_art::ART.iter().map(|a| a.0).collect() }
pub fn custom_path(key: &str) -> Option<PathBuf> { dir().map(|d| d.join(format!("{key}.png"))) }
pub fn has_custom(key: &str) -> bool { custom_path(key).is_some_and(|p| p.is_file()) }
pub fn visible(key: &str) -> bool { let c = config(); c.on && !c.hidden.iter().any(|h| h == key) }

pub fn set_custom(key: &str, src: &Path) -> Result<(), String> {
    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    image::load_from_memory(&bytes).map_err(|_| "That file is not a picture Kiln can read".to_string())?;
    let to = custom_path(key).ok_or("No data folder")?;
    if let Some(d) = to.parent() { let _ = std::fs::create_dir_all(d); }
    std::fs::write(to, bytes).map_err(|e| e.to_string())
}

pub fn reset(key: &str) { if let Some(p) = custom_path(key) { let _ = std::fs::remove_file(p); } }

fn bytes_of(key: &str) -> Option<Vec<u8>> {
    if let Some(p) = custom_path(key) { if let Ok(b) = std::fs::read(&p) { return Some(b); } }
    crate::mascot_art::ART.iter().find(|a| a.0 == key).map(|a| a.1.to_vec())
}

pub fn texture(ctx: &egui::Context, key: &str) -> Option<TextureHandle> {
    let stamp: Option<SystemTime> = custom_path(key).and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok());
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((seen, tex)) = cache.get(key) { if *seen == stamp { return tex.clone(); } }
        let tex: Option<TextureHandle> = bytes_of(key).and_then(|b| image::load_from_memory(&b).ok()).map(|img| { let rgba = img.to_rgba8(); ctx.load_texture(format!("mascot_{key}"), egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()), TextureOptions::LINEAR) });
        cache.insert(key.to_string(), (stamp, tex.clone())); tex
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Anchor { BottomRight, BottomLeft, BottomCenter }

pub fn peek(ui: &egui::Ui, key: &str, area: Rect, anchor: Anchor, rise: f32) -> Option<Rect> {
    if !visible(key) || area.width() < 40.0 || area.height() < 40.0 { return None; }
    let tex = texture(ui.ctx(), key)?; let cfg = config(); let size = tex.size_vec2();
    let k: f32 = (area.width() / size.x).min(area.height() / size.y).min(3.0) * cfg.scale.clamp(0.4, 1.6);
    let (w, h) = (size.x * k, size.y * k);
    let x = match anchor { Anchor::BottomRight => area.right() - w, Anchor::BottomLeft => area.left(), Anchor::BottomCenter => area.center().x - w * 0.5 };
    let rect = Rect::from_min_size(pos2(x, area.bottom() - h + rise), vec2(w, h));
    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    painter.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(cfg.opacity.clamp(0.1, 1.0)));
    Some(rect)
}

pub fn portrait(ui: &mut egui::Ui, key: &str, side: f32) -> bool {
    if !visible(key) { return false; }
    let Some(tex) = texture(ui.ctx(), key) else { return false };
    let size = tex.size_vec2(); let k = (side / size.x).min(side / size.y);
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), egui::Sense::hover());
    let drawn = Rect::from_center_size(rect.center(), size * k);
    ui.painter().image(tex.id(), drawn, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(config().opacity.clamp(0.1, 1.0)));
    true
}

pub fn bubble(painter: &egui::Painter, at: Rect, text: &str, tail: egui::Pos2, fill: Color32, ink: Color32) {
    if !config().talk { return; }
    painter.rect_filled(at, 12.0, fill);
    painter.rect_stroke(at, 12.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 150, 80, 140)), egui::StrokeKind::Inside);
    let base = if tail.y > at.bottom() { pos2(at.center().x.clamp(at.left() + 24.0, at.right() - 24.0), at.bottom()) } else if tail.x < at.left() { pos2(at.left(), at.center().y) } else { pos2(at.right(), at.center().y) };
    let pts = if tail.y > at.bottom() { vec![base + vec2(-8.0, -1.0), base + vec2(8.0, -1.0), tail] } else { vec![base + vec2(0.0, -8.0), base + vec2(0.0, 8.0), tail] };
    painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
    let galley = painter.layout(text.to_string(), FontId::proportional(13.0), ink, at.width() - 20.0);
    painter.galley(at.min + vec2(10.0, (at.height() - galley.size().y) * 0.5), galley, ink);
}

pub fn say(context: &str, seed: u64) -> String {
    let pick = |lines: &[&str]| lines[(seed as usize) % lines.len()].to_string();
    match context {
        "home" => { let hour: u64 = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) / 3600 + 1) % 24; if hour < 5 { pick(&["Still up? The kiln stays warm.", "Late night forge. Mind the sparks."]) } else if hour < 12 { pick(&["Morning! What are we firing today?", "Fresh coals, fresh ideas."]) } else if hour < 18 { pick(&["Good to see you. Pick a brick.", "The kiln is hot. Let's build."]) } else { pick(&["Evening shift! What's cooking?", "Golden hour glaze. Let's make something."]) } }
        "start" => pick(&["Pick a project, or start a new one.", "New game? I'll hold the tongs."]),
        "loading" => pick(&["Warming up the kiln…", "Stoking the fire, one moment."]),
        "error" => "Something cracked. Here is what the engine said.".to_string(),
        "library" => "Nothing here yet. Drop files in, or use + New.".to_string(),
        "scene" => "No scene open. Double-click one in the Library, or make a new one.".to_string(),
        "output" => "All quiet. Messages from your game show up here.".to_string(),
        "ok" => pick(&["Fired clean. Nice work!", "Out of the kiln, looking good."]),
        "fail" => "That one cracked. The log has the reason.".to_string(),
        "wall" => "An empty wall. Add the tools you want and they stay.".to_string(),
        _ => String::new(),
    }
}

pub fn scene(ui: &egui::Ui, area: Rect, key: &str, context: &str, extra: Option<&str>) {
    let seed: u64 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400);
    let art = Rect::from_min_max(pos2(area.right() - (area.width() * 0.42).min(420.0), area.bottom() - (area.height() * 0.78).min(520.0)), area.right_bottom());
    let drawn = peek(ui, key, art, Anchor::BottomRight, 0.0);
    let text: String = match extra { Some(e) if !e.is_empty() => format!("{}  {}", say(context, seed), e), _ => say(context, seed) };
    if text.is_empty() { return; }
    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    let (head_x, head_y): (f32, f32) = drawn.map_or((area.right() - 60.0, area.bottom() - 90.0), |r| (r.center().x, r.top() + r.height() * 0.2));
    let width: f32 = (area.width() * 0.5).clamp(200.0, 340.0);
    let at = Rect::from_min_size(pos2((head_x - width - 24.0).max(area.left() + 12.0), (head_y - 30.0).max(area.top() + 12.0)), vec2(width, 62.0));
    bubble(&painter, at, &text, pos2(at.right() + 14.0, at.center().y + 6.0), theme_fill(), theme_ink());
}
fn theme_fill() -> Color32 { Color32::from_rgb(44, 34, 31) }
fn theme_ink() -> Color32 { Color32::from_rgb(240, 226, 208) }

pub fn apply_look(ctx: &egui::Context) {
    let c = config();
    if (ctx.zoom_factor() - c.zoom).abs() > 0.001 { ctx.set_zoom_factor(c.zoom.clamp(0.7, 1.8)); }
    crate::theme::set_heat(c.heat);
}
