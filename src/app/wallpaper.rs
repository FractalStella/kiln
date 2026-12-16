use anyhow::Context as _;
use eframe::egui::{self, Color32, Rect, TextureHandle, TextureOptions, pos2};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

/// The size of Kiln's built-in backgrounds; pictures the user adds are scaled down to its width.
pub const SIZE: [u32; 2] = [2560, 1440];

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
pub const BUILTIN: [(&str, &str, &[u8]); 12] = [
    ("forge_smith", "Ember by Fractal", include_bytes!("../../assets/backgrounds/forge_smith.jpg")),
    ("ember_pauline", "Ember by MissPauline", include_bytes!("../../assets/backgrounds/ember_pauline.jpg")),
    ("ember_sweaterweather", "Ember by SweaterWeather", include_bytes!("../../assets/backgrounds/ember_sweaterweather.jpg")),
    ("ember_itov", "Ember by Itov", include_bytes!("../../assets/backgrounds/ember_itov.jpg")),
    ("ember_nehneh_arms", "Ember by NehNeh", include_bytes!("../../assets/backgrounds/ember_nehneh_arms.jpg")),
    ("ember_nehneh_lounge", "Ember by NehNeh", include_bytes!("../../assets/backgrounds/ember_nehneh_lounge.jpg")),
    ("ember_nehneh_chibi", "Ember by NehNeh", include_bytes!("../../assets/backgrounds/ember_nehneh_chibi.jpg")),
    ("ember_nehneh_goggles", "Ember by NehNeh", include_bytes!("../../assets/backgrounds/ember_nehneh_goggles.jpg")),
    ("ember_nehneh_nsfw", "Ember by NehNeh", include_bytes!("../../assets/backgrounds/ember_nehneh_nsfw.jpg")),
    ("ember_sweaterweather_nsfw", "Ember by SweaterWeather", include_bytes!("../../assets/backgrounds/ember_sweaterweather_nsfw.jpg")),
    ("ember_glow", "Ember glow", &[]),
    ("deep_slate", "Deep slate", &[]),
];

// Backgrounds only shown when "Show adult backgrounds" is on. To add one, put it in BUILTIN and list its id here.
pub const ADULT: [&str; 2] = ["ember_nehneh_nsfw", "ember_sweaterweather_nsfw"];
pub fn is_adult(id: &str) -> bool {
    ADULT.contains(&id)
}

fn gradient_of(id: &str) -> Option<([u8; 3], [u8; 3])> {
    match id {
        "ember_glow" => Some(([150, 52, 22], [14, 6, 5])),
        "deep_slate" => Some(([58, 74, 96], [8, 10, 14])),
        _ => None,
    }
}
thread_local! { static BUILTIN_CACHE: RefCell<HashMap<String, Option<TextureHandle>>> = RefCell::new(HashMap::new()); }

static OWN: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);
fn own_folder() -> Option<PathBuf> {
    dir().map(|d| d.join("own"))
}
fn own_path(id: &str) -> Option<PathBuf> {
    let name = id.strip_prefix("own:")?;
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return None;
    }
    own_folder().map(|d| d.join(format!("{name}.png")))
}
pub fn own_pictures() -> Vec<(String, String)> {
    let Ok(mut held) = OWN.lock() else { return vec![] };
    held.get_or_insert_with(|| {
        let mut found: Vec<(String, String)> = own_folder()
            .and_then(|d| std::fs::read_dir(d).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                if path.extension()?.to_str()? != "png" {
                    return None;
                }
                let name = path.file_stem()?.to_str()?.to_string();
                Some((format!("own:{name}"), name))
            })
            .collect();
        found.sort();
        found
    })
    .clone()
}
fn forget_own() {
    if let Ok(mut held) = OWN.lock() {
        *held = None;
    }
}
fn fit_width(img: image::DynamicImage) -> image::DynamicImage {
    let w = SIZE[0];
    if img.width() > w {
        img.resize(w, (w as f32 * img.height() as f32 / img.width() as f32) as u32, image::imageops::FilterType::Lanczos3)
    } else {
        img
    }
}
pub fn add_own(src: &Path) -> anyhow::Result<String> {
    let folder = own_folder().context("No data folder")?;
    let _ = std::fs::create_dir_all(&folder);
    let img = crate::imgfmt::open(src).map_err(|_| "That file is not a picture Kiln can read".to_string()).map_err(anyhow::Error::msg)?;
    let img = fit_width(img);
    let stem: String = src.file_stem().map_or_else(
        || "picture".to_string(),
        |s| s.to_string_lossy().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(60).collect(),
    );
    let stem = if stem.trim().is_empty() { "picture".to_string() } else { stem.trim().to_string() };
    let mut name = stem.clone();
    let mut n = 2;
    while folder.join(format!("{name}.png")).exists() {
        name = format!("{stem} {n}");
        n += 1;
    }
    img.save_with_format(folder.join(format!("{name}.png")), image::ImageFormat::Png)?;
    forget_own();
    Ok(format!("own:{name}"))
}
pub fn remove_own(id: &str) {
    if let Some(path) = own_path(id) {
        let _ = std::fs::remove_file(path);
    }
    forget_own();
    BUILTIN_CACHE.with(|c| {
        c.borrow_mut().remove(id);
    });
    let mut c = config();
    c.builtin_pool.retain(|p| p != id);
    c.builtin_by.retain(|_, v| v != id);
    if c.builtin == id {
        c.builtin = String::new();
    }
    set_config(c);
}
pub fn choices() -> Vec<(String, String)> {
    choices_for(config().show_adult)
}
pub fn choices_for(show_adult: bool) -> Vec<(String, String)> {
    BUILTIN.iter().filter(|b| show_adult || !is_adult(b.0)).map(|b| (b.0.to_string(), b.1.to_string())).chain(own_pictures()).collect()
}
pub fn builtin_name(id: &str) -> String {
    choices().into_iter().find(|c| c.0 == id).map_or_else(|| id.to_string(), |c| c.1)
}

pub fn builtin_texture(ctx: &egui::Context, id: &str) -> Option<TextureHandle> {
    if is_adult(id) && !config().show_adult {
        return None;
    }
    if let Some(path) = own_path(id) {
        return BUILTIN_CACHE.with(|cache| {
            cache
                .borrow_mut()
                .entry(id.to_string())
                .or_insert_with(|| {
                    crate::imgfmt::open(&path).ok().map(|img| {
                        let rgba = fit_to_gpu(ctx, img).to_rgba8();
                        crate::ui::texture::upload(
                            ctx,
                            format!("own_wallpaper_{id}"),
                            [rgba.width() as usize, rgba.height() as usize],
                            rgba.as_raw(),
                            TextureOptions::LINEAR,
                        )
                    })
                })
                .clone()
        });
    }
    BUILTIN_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(tex) = cache.get(id) {
            return tex.clone();
        }
        let tex: Option<TextureHandle> = if let Some((top, bottom)) = gradient_of(id) {
            let (w, h): (usize, usize) = (8, 256);
            let mut px: Vec<u8> = Vec::with_capacity(w * h * 4);
            for y in 0..h {
                let t: f32 = y as f32 / (h - 1) as f32;
                for _ in 0..w {
                    for c in 0..3 {
                        px.push((top[c] as f32 * (1.0 - t) + bottom[c] as f32 * t) as u8);
                    }
                    px.push(255);
                }
            }
            Some(crate::ui::texture::upload(ctx, format!("builtin_{id}"), [w, h], &px, TextureOptions::LINEAR))
        } else {
            BUILTIN.iter().find(|b| b.0 == id).and_then(|b| crate::imgfmt::load(b.2).ok()).map(|img| {
                let rgba = fit_to_gpu(ctx, img).to_rgba8();
                crate::ui::texture::upload(
                    ctx,
                    format!("builtin_{id}"),
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                    TextureOptions::LINEAR,
                )
            })
        };
        cache.insert(id.to_string(), tex.clone());
        tex
    })
}

static CONTEXT: Mutex<String> = Mutex::new(String::new());
pub fn set_context(key: &str) {
    if let Ok(mut c) = CONTEXT.lock() {
        if *c != key {
            *c = key.to_string();
        }
    }
}
pub fn draw_here(ui: &egui::Ui, rect: Rect) {
    let key = CONTEXT.lock().map(|c| c.clone()).unwrap_or_default();
    if !key.is_empty() {
        draw(ui, rect, &key);
    }
}

/// The Strength sliders run 0 to 1. 0 draws nothing at all; 1 is the most the picture may show while
/// the interface on top stays readable, so the cap is on the alpha and not on the slider.
pub const BUILTIN_MAX_ALPHA: f32 = 0.4;
pub const OWN_MAX_ALPHA: f32 = 0.7;
/// 0.3 of the cap is the old default look (alpha 0.12).
pub const DEFAULT_BUILTIN_STRENGTH: f32 = 0.3;
pub const DEFAULT_OWN_STRENGTH: f32 = 0.5;

/// The picture's alpha for a slider value in 0..=1.
pub fn picture_alpha(strength: f32, max_alpha: f32) -> f32 {
    strength.clamp(0.0, 1.0) * max_alpha
}

/// True when the slider is at the bottom: the picture is not drawn.
pub fn alpha_off(strength: f32) -> bool {
    strength <= 0.0
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub on: bool,
    pub opacity: f32,
    #[serde(default = "one")]
    pub zoom: f32,
    #[serde(default = "yes")]
    pub heat: bool,
    #[serde(default = "yes")]
    pub ligatures: bool,
    #[serde(default = "yes")]
    pub sparks: bool,
    #[serde(default)]
    pub builtin_random: bool,
    #[serde(default)]
    pub builtin_pool: Vec<String>,
    #[serde(default = "first_pattern")]
    pub pattern: String,
    #[serde(default = "one")]
    pub pattern_strength: f32,
    #[serde(default = "yes")]
    pub pattern_inside: bool,
    #[serde(default)]
    pub pattern_by: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub hidden: Vec<String>,
    #[serde(default = "balanced")]
    pub view_quality: u8,
    #[serde(default)]
    pub builtin: String,
    #[serde(default = "faint")]
    pub builtin_strength: f32,
    #[serde(default = "art_off")]
    pub builtin_off: Vec<String>,
    #[serde(default)]
    pub builtin_views: bool,
    #[serde(default)]
    pub builtin_by: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub show_adult: bool,
    /// Set once Paint has been taken out of the "art" group's off switch (QA-0079, QA-0127), so a later choice stays.
    #[serde(default)]
    pub paint_shown: bool,
}
impl Config {
    // Paint shows the background by default (QA-0127). The other art modules stay off, one by one, as before.
    pub fn show_paint_once(&mut self) {
        if self.paint_shown {
            return;
        }
        self.paint_shown = true;
        if !self.builtin_off.iter().any(|g| g == "art") {
            return;
        }
        self.builtin_off.retain(|g| g != "art" && g != "paint");
        for m in crate::suite::MODULES.iter().filter(|m| m.group == "art" && m.id != "paint") {
            if !self.builtin_off.iter().any(|g| g == m.id) {
                self.builtin_off.push(m.id.to_string());
            }
        }
    }
    // With adult backgrounds off, a pick made earlier falls back to the default background and the pool forgets them.
    pub fn drop_adult(&mut self) {
        if self.show_adult {
            return;
        }
        if is_adult(&self.builtin) {
            self.builtin = Config::default().builtin;
        }
        self.builtin_by.retain(|_, v| !is_adult(v));
        self.builtin_pool.retain(|v| !is_adult(v));
    }
}
fn art_off() -> Vec<String> {
    vec!["art".into(), "3d".into(), "levels".into()]
}
fn faint() -> f32 {
    DEFAULT_BUILTIN_STRENGTH
}
fn balanced() -> u8 {
    1
}
fn one() -> f32 {
    1.0
}
fn first_pattern() -> String {
    "contours".into()
}
fn yes() -> bool {
    true
}
impl Default for Config {
    fn default() -> Self {
        Config {
            on: true,
            opacity: DEFAULT_OWN_STRENGTH,
            zoom: 1.0,
            heat: true,
            ligatures: true,
            sparks: true,
            hidden: vec![],
            view_quality: 1,
            builtin: String::new(),
            builtin_strength: DEFAULT_BUILTIN_STRENGTH,
            builtin_off: art_off(),
            builtin_views: false,
            builtin_by: Default::default(),
            show_adult: false,
            paint_shown: false,
            builtin_random: false,
            builtin_pool: vec![],
            pattern: first_pattern(),
            pattern_strength: 1.0,
            pattern_inside: true,
            pattern_by: Default::default(),
        }
    }
}

static CFG: Mutex<Option<Config>> = Mutex::new(None);
thread_local! { static CACHE: RefCell<HashMap<String, (Option<SystemTime>, Option<TextureHandle>)>> = RefCell::new(HashMap::new()); }

fn dir() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("wallpaper"))
}

pub fn config() -> Config {
    let mut guard = CFG.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        let loaded: Config = dir()
            .and_then(|d| std::fs::read_to_string(d.join("config.json")).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut loaded: Config = loaded;
        loaded.drop_adult();
        loaded.show_paint_once();
        *guard = Some(loaded);
    }
    guard.clone().unwrap_or_default()
}

pub fn set_config(mut c: Config) {
    c.drop_adult();
    if let Some(d) = dir() {
        let _ = std::fs::create_dir_all(&d);
        if let Ok(t) = serde_json::to_string_pretty(&c) {
            let _ = std::fs::write(d.join("config.json"), t);
        }
    }
    *CFG.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
}

pub fn path_of(key: &str) -> Option<PathBuf> {
    dir().map(|d| d.join(format!("{key}.png")))
}
pub fn has(key: &str) -> bool {
    path_of(key).is_some_and(|p| p.is_file())
}

pub fn set(key: &str, src: &Path) -> anyhow::Result<()> {
    let img = crate::imgfmt::open(src).map_err(|_| "That file is not a picture Kiln can read".to_string()).map_err(anyhow::Error::msg)?;
    let img = fit_width(img);
    let to = path_of(key).context("No data folder")?;
    if let Some(d) = to.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    img.save_with_format(to, image::ImageFormat::Png).map_err(anyhow::Error::from)
}

pub fn remove(key: &str) {
    if let Some(p) = path_of(key) {
        let _ = std::fs::remove_file(p);
    }
}

pub fn texture(ctx: &egui::Context, key: &str) -> Option<TextureHandle> {
    let path = path_of(key)?;
    let stamp: Option<SystemTime> = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((seen, tex)) = cache.get(key) {
            if *seen == stamp {
                return tex.clone();
            }
        }
        let tex: Option<TextureHandle> = if stamp.is_some() {
            crate::imgfmt::open(&path).ok().map(|img| {
                let rgba = fit_to_gpu(ctx, img).to_rgba8();
                crate::ui::texture::upload(
                    ctx,
                    format!("wallpaper_{key}"),
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                    TextureOptions::LINEAR,
                )
            })
        } else {
            None
        };
        cache.insert(key.to_string(), (stamp, tex.clone()));
        tex
    })
}

pub fn draw(ui: &egui::Ui, rect: Rect, key: &str) {
    draw_on(&ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())), ui.ctx(), rect, key);
}

pub fn draw_on(painter: &egui::Painter, ctx: &egui::Context, rect: Rect, key: &str) {
    let cfg = config();
    if !cfg.on || rect.width() < 40.0 || rect.height() < 40.0 {
        return;
    }
    let shown = |k: &str| !cfg.hidden.iter().any(|h| h == k) && has(k);
    let hidden_here: bool = cfg.hidden.iter().any(|h| h == key);
    let own: Option<&str> = if shown(key) {
        Some(key)
    } else if !hidden_here && shown("all") {
        Some("all")
    } else {
        None
    };
    let tex: Option<TextureHandle> = match own {
        Some(k) => texture(ctx, k),
        None => None,
    };
    let Some(tex) = tex else { return };
    let size = tex.size_vec2();
    let k: f32 = (rect.width() / size.x).max(rect.height() / size.y);
    let shown_size = size * k;
    let uv_w = rect.width() / shown_size.x;
    let uv_h = rect.height() / shown_size.y;
    let uv = Rect::from_min_max(pos2((1.0 - uv_w) * 0.5, (1.0 - uv_h) * 0.5), pos2((1.0 + uv_w) * 0.5, (1.0 + uv_h) * 0.5));
    let alpha: f32 = picture_alpha(cfg.opacity, OWN_MAX_ALPHA);
    if alpha <= 0.0 {
        return;
    }
    painter.image(tex.id(), rect, uv, crate::theme::NO_TINT.gamma_multiply(alpha));
}

pub fn apply_look(ctx: &egui::Context) {
    let c = config();
    if (ctx.zoom_factor() - crate::theme::clamp_scale(c.zoom)).abs() > 0.001 {
        ctx.set_zoom_factor(crate::theme::clamp_scale(c.zoom));
    }
    crate::theme::set_heat(c.heat);
    crate::theme::set_ligatures(ctx, c.ligatures);
}

pub fn adopt_old_ligature_choice() {
    let Some(file) = crate::shell::data_dir(cfg!(test)).map(|d| d.join("story_no_ligatures")) else { return };
    if file.exists() {
        let mut c = config();
        c.ligatures = false;
        set_config(c);
        let _ = std::fs::remove_file(file);
    }
}

static HOLES: Mutex<Vec<Rect>> = Mutex::new(Vec::new());

static DIMS: Mutex<Vec<Rect>> = Mutex::new(Vec::new());

/// A panel that keeps the background but shows it much fainter, so the panel reads as a darker window.
pub fn dim(rect: Rect) {
    if let Ok(mut d) = DIMS.lock() {
        if d.len() < 16 {
            d.push(rect);
        }
    }
}

pub fn take_dims() -> Vec<Rect> {
    DIMS.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default()
}

/// The kinds of area where colour or pixels must be exact, so the picture and the pattern never show there
/// (docs/design.md, Background picture and pattern). Settings lists them as "Where the picture never shows".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Solid {
    Colour,
    Swatches,
    Canvas,
    Viewport,
    Preview,
    Thumbnail,
    TextField,
    Code,
}

pub const SOLIDS: [(Solid, &str); 8] = [
    (Solid::Colour, "Colour wheel and colour sliders"),
    (Solid::Swatches, "Swatches and palettes"),
    (Solid::Canvas, "Canvases"),
    (Solid::Viewport, "3D views and the running game"),
    (Solid::Preview, "Previews"),
    (Solid::Thumbnail, "Thumbnails and layer pictures"),
    (Solid::TextField, "Text fields"),
    (Solid::Code, "Code"),
];

impl Solid {
    /// The opaque surface laid under the area, so nothing behind the see-through chrome shows through its seams.
    pub fn backing(self) -> Color32 {
        match self {
            Solid::TextField | Solid::Code => crate::theme::FIELD,
            Solid::Canvas | Solid::Viewport => crate::theme::BACKGROUND,
            _ => crate::theme::DOCK,
        }
    }
}

/// The most solid areas kept per frame; more are still backed, only not cut out of the picture.
pub const MAX_SOLIDS: usize = 64;

/// Marks `rect` as a solid area: an opaque backing now, under what the caller draws next, and no picture or
/// pattern there from the next frame. Call it before drawing the area.
pub fn solid(ui: &egui::Ui, rect: Rect, kind: Solid) {
    let shown = rect.intersect(ui.clip_rect());
    if shown.width() <= 0.0 || shown.height() <= 0.0 {
        return;
    }
    if crate::theme::see_through() {
        ui.painter().rect_filled(shown, 0.0, kind.backing());
    }
    exclude(shown);
}

/// The backing colour for a solid shape that is not a plain rectangle or comes in large numbers (the colour wheel's
/// ring and square, palette swatches): None when no picture or pattern shows, so nothing needs backing. The caller
/// fills only the shape with it, so the panel around stays see-through; it is not cut out of the picture (many small
/// holes would split the picture into hundreds of pieces), which the opaque backing makes unnecessary.
pub fn solid_fill(kind: Solid) -> Option<Color32> {
    crate::theme::see_through().then(|| kind.backing())
}

/// A solid area whose owner draws it opaque itself (canvases, views); `solid` is the full form.
pub fn exclude(rect: Rect) {
    if let Ok(mut h) = HOLES.lock() {
        if h.len() < MAX_SOLIDS {
            h.push(rect);
        }
    }
}

fn subtract(piece: Rect, hole: Rect) -> Vec<Rect> {
    let cut: Rect = piece.intersect(hole);
    if cut.width() <= 0.0 || cut.height() <= 0.0 {
        return vec![piece];
    }
    let mut out: Vec<Rect> = Vec::new();
    if cut.top() > piece.top() {
        out.push(Rect::from_min_max(piece.left_top(), pos2(piece.right(), cut.top())));
    }
    if cut.bottom() < piece.bottom() {
        out.push(Rect::from_min_max(pos2(piece.left(), cut.bottom()), piece.right_bottom()));
    }
    if cut.left() > piece.left() {
        out.push(Rect::from_min_max(pos2(piece.left(), cut.top()), pos2(cut.left(), cut.bottom())));
    }
    if cut.right() < piece.right() {
        out.push(Rect::from_min_max(pos2(cut.right(), cut.top()), pos2(piece.right(), cut.bottom())));
    }
    out
}

/// What is left of `area` once every solid area is cut out: the rectangles the picture may cover.
pub fn open_pieces(area: Rect, solids: &[Rect]) -> Vec<Rect> {
    solids.iter().fold(vec![area], |pieces, hole| pieces.into_iter().flat_map(|p| subtract(p, *hole)).collect())
}

/// The pattern without its triangles over a solid area: one mesh, so the pattern costs the same however many
/// solid areas there are.
pub fn cut_mesh(mesh: &egui::Mesh, solids: &[Rect]) -> egui::Mesh {
    let mut out = egui::Mesh { texture_id: mesh.texture_id, ..Default::default() };
    if solids.is_empty() {
        return mesh.clone();
    }
    let mut kept: HashMap<u32, u32> = HashMap::new();
    for tri in mesh.indices.chunks_exact(3) {
        let at = |i: u32| mesh.vertices[i as usize].pos;
        let (a, b, c) = (at(tri[0]), at(tri[1]), at(tri[2]));
        let middle = pos2((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0);
        if solids.iter().any(|s| s.contains(middle)) {
            continue;
        }
        for &i in tri {
            let n = *kept.entry(i).or_insert_with(|| {
                out.vertices.push(mesh.vertices[i as usize]);
                out.vertices.len() as u32 - 1
            });
            out.indices.push(n);
        }
    }
    out
}

/// The window's back, under the picture: the chrome over it is see-through while the picture shows.
pub fn paint_base(ctx: &egui::Context) {
    ctx.layer_painter(egui::LayerId::background()).rect_filled(ctx.content_rect(), 0.0, crate::theme::BACKGROUND);
}

/// The built-in background over the whole window, faded, except where something that must keep its true colours was drawn last frame (the scene view and the game).
pub fn context() -> String {
    CONTEXT.lock().map(|c| c.clone()).unwrap_or_default()
}

#[derive(Default)]
pub struct Draws {
    by_module: HashMap<String, String>,
    last: Option<String>,
}

impl Draws {
    pub fn for_module(&mut self, pool: &[String], module: &str, roll: u64) -> Option<String> {
        let pool = usable_pool(pool);
        if let Some(kept) = self.by_module.get(module).filter(|d| pool.contains(d)) {
            return Some(kept.clone());
        }
        let next = draw_from(&pool, self.last.as_deref(), roll)?;
        self.by_module.insert(module.to_string(), next.clone());
        self.last = Some(next.clone());
        Some(next)
    }
    pub fn closed(&mut self, module: &str) {
        self.by_module.remove(module);
    }
    pub fn again(&mut self, pool: &[String], module: &str, roll: u64) {
        let now = self.by_module.get(module).cloned();
        self.by_module.clear();
        self.last = now;
        self.for_module(pool, module, roll);
    }
}

static DRAWN: Mutex<Option<Draws>> = Mutex::new(None);
fn draws<R>(use_them: impl FnOnce(&mut Draws) -> R) -> Option<R> {
    DRAWN.lock().ok().map(|mut d| use_them(d.get_or_insert_with(Draws::default)))
}

pub fn chance() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u8(1);
    hasher.finish()
}

pub fn usable_pool(pool: &[String]) -> Vec<String> {
    choices().into_iter().map(|c| c.0).filter(|id| pool.contains(id)).collect()
}

pub fn draw_from(pool: &[String], avoid: Option<&str>, roll: u64) -> Option<String> {
    let mut from = usable_pool(pool);
    if from.len() > 1
        && let Some(now) = avoid
    {
        from.retain(|id| id != now);
    }
    (!from.is_empty()).then(|| from[(roll % from.len() as u64) as usize].clone())
}

pub fn current_builtin(cfg: &Config, module: &str) -> String {
    if !cfg.builtin_random {
        return cfg.builtin.clone();
    }
    draws(|d| d.for_module(&cfg.builtin_pool, module, chance())).flatten().unwrap_or_default()
}

pub fn module_closed(module: &str) {
    draws(|d| d.closed(module));
}

pub fn draw_another(cfg: &Config, module: &str) {
    draws(|d| d.again(&cfg.builtin_pool, module, chance()));
}

pub fn take_holes() -> Vec<Rect> {
    HOLES.lock().map(|mut h| std::mem::take(&mut *h)).unwrap_or_default()
}

pub fn pattern_for(cfg: &Config, module: &str) -> String {
    cfg.pattern_by.get(module).cloned().unwrap_or_else(|| cfg.pattern.clone())
}

thread_local! { static CUT: RefCell<Option<(usize, Vec<Rect>, std::sync::Arc<egui::Mesh>)>> = const { RefCell::new(None) }; }

/// The pattern over the work area, behind the chrome; false when it is not drawn.
pub fn draw_pattern_behind(painter: &egui::Painter, ctx: &egui::Context, module: &str, area: Rect, solids: &[Rect]) -> bool {
    let cfg = config();
    if !cfg.heat || !crate::theme::heat_on() || !cfg.pattern_inside || module == "home" || area.width() < 40.0 || area.height() < 40.0 {
        return false;
    }
    let pattern = pattern_for(&cfg, module);
    let Some(egui::Shape::Mesh(whole)) = crate::backdrop::shape(ctx, area, &pattern, 0.32 * cfg.pattern_strength.clamp(0.1, 2.5)) else {
        return false;
    };
    let key = std::sync::Arc::as_ptr(&whole) as usize;
    let cut = CUT.with(|c| {
        let mut c = c.borrow_mut();
        if let Some((k, s, made)) = c.as_ref()
            && *k == key
            && s == solids
        {
            return made.clone();
        }
        let made = std::sync::Arc::new(cut_mesh(&whole, solids));
        *c = Some((key, solids.to_vec(), made.clone()));
        made
    });
    painter.with_clip_rect(area).add(egui::Shape::Mesh(cut));
    true
}

/// The built-in picture over the whole window, behind the chrome, except on solid areas; false when not drawn.
pub fn draw_builtin_behind(
    painter: &egui::Painter,
    ctx: &egui::Context,
    group: &str,
    module: &str,
    key: &str,
    seen_holes: &[Rect],
    dims: &[Rect],
) -> bool {
    let mut holes: Vec<Rect> = seen_holes.to_vec();
    let cfg = config();
    if cfg.builtin_views {
        holes.clear();
    }
    let pick: String =
        cfg.builtin_by.get(key).or_else(|| cfg.builtin_by.get(group)).cloned().unwrap_or_else(|| current_builtin(&cfg, module));
    if cfg.builtin_off.iter().any(|g| g == group || g == module)
        || cfg.hidden.iter().any(|h| h == key)
        || !cfg.on
        || pick.is_empty()
        || pick == "none"
    {
        return false;
    }
    if alpha_off(cfg.builtin_strength) {
        return false;
    }
    let Some(tex) = builtin_texture(ctx, &pick) else { return false };
    let full: Rect = ctx.content_rect();
    if full.width() < 40.0 || full.height() < 40.0 {
        return false;
    }
    let size = tex.size_vec2();
    let k: f32 = (full.width() / size.x).max(full.height() / size.y);
    let (uv_w, uv_h) = (full.width() / (size.x * k), full.height() / (size.y * k));
    let (u0, v0) = ((1.0 - uv_w) * 0.5, (1.0 - uv_h) * 0.5);
    let mut pieces: Vec<Rect> = open_pieces(full, &holes);
    let hole_list: Vec<Rect> = holes;
    let alpha: f32 = picture_alpha(cfg.builtin_strength, BUILTIN_MAX_ALPHA);
    let tint: Color32 = crate::theme::NO_TINT.gamma_multiply(alpha);
    let faint: Color32 = crate::theme::TEXT.gamma_multiply(alpha * 0.3);
    let mut faint_pieces: Vec<Rect> = vec![];
    for dim in dims {
        pieces = pieces.into_iter().flat_map(|p| subtract(p, *dim)).collect();
        faint_pieces.extend(open_pieces(dim.intersect(full), &hole_list));
    }
    for piece in faint_pieces {
        let to_u = |x: f32| u0 + (x - full.left()) / full.width() * uv_w;
        let to_v = |y: f32| v0 + (y - full.top()) / full.height() * uv_h;
        painter.image(
            tex.id(),
            piece,
            Rect::from_min_max(pos2(to_u(piece.left()), to_v(piece.top())), pos2(to_u(piece.right()), to_v(piece.bottom()))),
            faint,
        );
    }
    for piece in pieces {
        let to_u = |x: f32| u0 + (x - full.left()) / full.width() * uv_w;
        let to_v = |y: f32| v0 + (y - full.top()) / full.height() * uv_h;
        painter.image(
            tex.id(),
            piece,
            Rect::from_min_max(pos2(to_u(piece.left()), to_v(piece.top())), pos2(to_u(piece.right()), to_v(piece.bottom()))),
            tint,
        );
    }
    true
}

fn fit_to_gpu(ctx: &egui::Context, img: image::DynamicImage) -> image::DynamicImage {
    let max = ctx.input(|i| i.max_texture_side).min(u32::MAX as usize) as u32;
    if img.width() > max || img.height() > max { img.thumbnail(max, max) } else { img }
}

#[cfg(test)]
#[path = "../../tests/unit/app/wallpaper/builtin_tests.rs"]
mod builtin_tests;

#[cfg(test)]
#[path = "../../tests/unit/app/wallpaper/solid_tests.rs"]
mod solid_tests;
