use eframe::egui::{self, pos2, Color32, Rect, TextureHandle, TextureOptions};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashMap, path::{Path, PathBuf}, sync::Mutex, time::SystemTime};

pub const SLOTS: [(&str, &str); 10] = [
    ("all", "Everywhere without its own wallpaper"),
    ("home", "Home screen, behind the module wall"),
    ("engine_start", "Engine start page"),
    ("engine_home", "Engine project overview"),
    ("engine_scene", "Engine, when no scene is open"),
    ("engine_code", "Engine code page"),
    ("engine_settings", "Engine settings and packages"),
    ("engine_ship", "Engine ship and export page"),
    ("engine_story", "Engine story pages (Content package)"),
    ("loading", "Boot screen while a game loads"),
];
pub const BUILTIN: [(&str, &str, &[u8]); 1] = [("forge_smith", "Ember by Fractal", include_bytes!("../assets/backgrounds/forge_smith.jpg"))];
thread_local! { static BUILTIN_CACHE: RefCell<HashMap<String, Option<TextureHandle>>> = RefCell::new(HashMap::new()); }

pub fn builtin_texture(ctx: &egui::Context, id: &str) -> Option<TextureHandle> {
    BUILTIN_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(tex) = cache.get(id) { return tex.clone(); }
        let tex: Option<TextureHandle> = BUILTIN.iter().find(|b| b.0 == id).and_then(|b| image::load_from_memory(b.2).ok()).map(|img| { let rgba = img.to_rgba8(); ctx.load_texture(format!("builtin_{id}"), egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()), TextureOptions::LINEAR) });
        cache.insert(id.to_string(), tex.clone()); tex
    })
}

static CONTEXT: Mutex<String> = Mutex::new(String::new());
pub fn set_context(key: &str) { if let Ok(mut c) = CONTEXT.lock() { if *c != key { *c = key.to_string(); } } }
pub fn draw_here(ui: &egui::Ui, rect: Rect) { let key = CONTEXT.lock().map(|c| c.clone()).unwrap_or_default(); if !key.is_empty() { draw(ui, rect, &key); } }

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub on: bool,
    pub opacity: f32,
    #[serde(default = "one")]
    pub zoom: f32,
    #[serde(default = "yes")]
    pub heat: bool,
    #[serde(default)]
    pub hidden: Vec<String>,
    #[serde(default = "balanced")]
    pub view_quality: u8,
    #[serde(default)]
    pub builtin: String,
    #[serde(default = "faint")]
    pub builtin_opacity: f32,
}
fn faint() -> f32 { 0.12 }
fn balanced() -> u8 { 1 }
fn one() -> f32 { 1.0 }
fn yes() -> bool { true }
impl Default for Config { fn default() -> Self { Config { on: true, opacity: 0.35, zoom: 1.0, heat: true, hidden: vec![], view_quality: 1, builtin: String::new(), builtin_opacity: 0.12 } } }

static CFG: Mutex<Option<Config>> = Mutex::new(None);
thread_local! { static CACHE: RefCell<HashMap<String, (Option<SystemTime>, Option<TextureHandle>)>> = RefCell::new(HashMap::new()); }

fn dir() -> Option<PathBuf> { crate::shell::data_dir(false).map(|d| d.join("wallpaper")) }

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

pub fn path_of(key: &str) -> Option<PathBuf> { dir().map(|d| d.join(format!("{key}.png"))) }
pub fn has(key: &str) -> bool { path_of(key).is_some_and(|p| p.is_file()) }

pub fn set(key: &str, src: &Path) -> Result<(), String> {
    let img = image::open(src).map_err(|_| "That file is not a picture Kiln can read".to_string())?;
    let img = if img.width() > 2560 { img.resize(2560, (2560.0 * img.height() as f32 / img.width() as f32) as u32, image::imageops::FilterType::Lanczos3) } else { img };
    let to = path_of(key).ok_or("No data folder")?;
    if let Some(d) = to.parent() { let _ = std::fs::create_dir_all(d); }
    img.save_with_format(to, image::ImageFormat::Png).map_err(|e| e.to_string())
}

pub fn remove(key: &str) { if let Some(p) = path_of(key) { let _ = std::fs::remove_file(p); } }

pub fn texture(ctx: &egui::Context, key: &str) -> Option<TextureHandle> {
    let path = path_of(key)?; let stamp: Option<SystemTime> = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((seen, tex)) = cache.get(key) { if *seen == stamp { return tex.clone(); } }
        let tex: Option<TextureHandle> = if stamp.is_some() { image::open(&path).ok().map(|img| { let rgba = img.to_rgba8(); ctx.load_texture(format!("wallpaper_{key}"), egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()), TextureOptions::LINEAR) }) } else { None };
        cache.insert(key.to_string(), (stamp, tex.clone())); tex
    })
}

pub fn draw(ui: &egui::Ui, rect: Rect, key: &str) { draw_on(&ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())), ui.ctx(), rect, key); }

pub fn draw_on(painter: &egui::Painter, ctx: &egui::Context, rect: Rect, key: &str) {
    let cfg = config();
    if !cfg.on || rect.width() < 40.0 || rect.height() < 40.0 { return; }
    let shown = |k: &str| !cfg.hidden.iter().any(|h| h == k) && has(k);
    let hidden_here: bool = cfg.hidden.iter().any(|h| h == key);
    let own: Option<&str> = if shown(key) { Some(key) } else if !hidden_here && shown("all") { Some("all") } else { None };
    let tex: Option<TextureHandle> = match own { Some(k) => texture(ctx, k), None => if !hidden_here && !cfg.builtin.is_empty() { builtin_texture(ctx, &cfg.builtin) } else { None } };
    let Some(tex) = tex else { return };
    let size = tex.size_vec2(); let k: f32 = (rect.width() / size.x).max(rect.height() / size.y);
    let shown_size = size * k; let uv_w = rect.width() / shown_size.x; let uv_h = rect.height() / shown_size.y;
    let uv = Rect::from_min_max(pos2((1.0 - uv_w) * 0.5, (1.0 - uv_h) * 0.5), pos2((1.0 + uv_w) * 0.5, (1.0 + uv_h) * 0.5));
    let strength: f32 = if own.is_none() { cfg.builtin_opacity.clamp(0.02, 0.6) } else { cfg.opacity.clamp(0.05, 1.0) };
    painter.image(tex.id(), rect, uv, Color32::WHITE.gamma_multiply(strength));
}

pub fn apply_look(ctx: &egui::Context) {
    let c = config();
    if (ctx.zoom_factor() - c.zoom).abs() > 0.001 { ctx.set_zoom_factor(c.zoom.clamp(0.7, 1.8)); }
    crate::theme::set_heat(c.heat);
}
