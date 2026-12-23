use super::*;
use std::path::{Path, PathBuf};

pub const THUMB: (u32, u32) = (120, 200);

static PICKED: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

pub fn pick(path: PathBuf) {
    if let Ok(mut held) = PICKED.lock() {
        *held = Some(path);
    }
}

pub fn take_picked() -> Option<PathBuf> {
    PICKED.lock().ok()?.take()
}

pub fn dir() -> Option<PathBuf> {
    crate::workspace::library_dir(crate::shell::data_dir(cfg!(test)).map(|d| d.join("characters")), "characters")
}

/// What a .kchar file says it is (docs/file-formats.md 2.12).
pub const KIND: &str = "pose/character";

pub fn record(p: &Prop) -> serde_json::Value {
    serde_json::json!({"kiln": KIND, "format": 1, "figure": p.figure, "height": p.height, "build": p.build,
        "color": p.color, "body": p.body, "look": p.look, "pose": p.pose, "morphs": p.morphs})
}

pub fn list(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|all| all.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "kchar")).collect())
        .unwrap_or_default();
    found.sort();
    found
}

pub fn thumbnail(p: &Prop) -> Option<image::RgbaImage> {
    let h = body_of(p)?;
    let mut still = p.clone();
    still.pos = [0.0; 3];
    still.rot = [0.0; 3];
    let (body, body_n) = skin(&still, h);
    let rest = bulged(&still, h);
    let (_, mats) = human_mats(&still, h);
    let mut tris: Vec<([Vec3; 3], Vec3, [f32; 3])> = vec![];
    for (k, t) in h.t.iter().enumerate() {
        if super::detail::replaces(&still.look, h, k) {
            continue;
        }
        let own = h.cols.as_ref().map(|c| rgbf(c[k])).filter(|_| still.color == [255, 255, 255]);
        tris.push((t.map(|i| body[i as usize]), body_n[t[0] as usize], own.unwrap_or_else(|| rgbf(still.color))));
    }
    for piece in pieces(&still, h, &rest) {
        let (v, n) = piece.posed(&mats);
        for t in &piece.t {
            tris.push((t.map(|i| v[i as usize]), n[t[0] as usize], piece.color));
        }
    }
    Some(raster(&tris, THUMB.0, THUMB.1))
}

pub fn raster(tris: &[([Vec3; 3], Vec3, [f32; 3])], wide: u32, high: u32) -> image::RgbaImage {
    let mut img = image::RgbaImage::from_pixel(wide, high, image::Rgba([34, 30, 28, 255]));
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (v, _, _) in tris {
        for q in v {
            lo = lo.min(*q);
            hi = hi.max(*q);
        }
    }
    if lo.x > hi.x {
        return img;
    }
    let fit = ((wide as f32 - 8.0) / (hi.x - lo.x).max(1e-4)).min((high as f32 - 8.0) / (hi.y - lo.y).max(1e-4));
    let mid = (lo + hi) * 0.5;
    let to = |q: Vec3| Vec3::new(wide as f32 * 0.5 + (q.x - mid.x) * fit, high as f32 * 0.5 - (q.y - mid.y) * fit, q.z);
    let mut depth = vec![f32::MIN; (wide * high) as usize];
    let light = Vec3::new(0.35, 0.5, 0.8).normalize();
    for (v, n, c) in tris {
        let [a, b, d] = v.map(to);
        let area = (b.x - a.x) * (d.y - a.y) - (b.y - a.y) * (d.x - a.x);
        if area.abs() < 1e-6 {
            continue;
        }
        let shade = 0.45 + 0.55 * n.dot(light).abs();
        let paint = image::Rgba([0, 1, 2, 3].map(|i| if i == 3 { 255 } else { (c[i] * shade * 255.0).clamp(0.0, 255.0) as u8 }));
        let from_x = a.x.min(b.x).min(d.x).floor().max(0.0) as u32;
        let to_x = a.x.max(b.x).max(d.x).ceil().min(wide as f32 - 1.0) as u32;
        let from_y = a.y.min(b.y).min(d.y).floor().max(0.0) as u32;
        let to_y = a.y.max(b.y).max(d.y).ceil().min(high as f32 - 1.0) as u32;
        for y in from_y..=to_y {
            for x in from_x..=to_x {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((b.x - px) * (d.y - py) - (b.y - py) * (d.x - px)) / area;
                let w1 = ((d.x - px) * (a.y - py) - (d.y - py) * (a.x - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 {
                    continue;
                }
                let z = a.z * w0 + b.z * w1 + d.z * w2;
                let slot = (y * wide + x) as usize;
                if z > depth[slot] {
                    depth[slot] = z;
                    img.put_pixel(x, y, paint);
                }
            }
        }
    }
    img
}

pub fn keep(folder: &Path, name: &str, p: &Prop) -> anyhow::Result<PathBuf> {
    let clean: String = name.trim().chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let stem = if clean.is_empty() { "character".to_string() } else { clean };
    std::fs::create_dir_all(folder)?;
    let path = folder.join(format!("{stem}.kchar"));
    crate::util::files::save_file(&path, crate::project::canonical::to_vec(&record(p)))?;
    if let Some(picture) = thumbnail(p) {
        picture.save(folder.join(format!("{stem}.png")))?;
    }
    Ok(path)
}

pub fn ui(ui: &mut egui::Ui, p: &Prop) {
    let Some(folder) = dir() else { return };
    let name_id = egui::Id::unique("character_library_name");
    let mut name = ui.data_mut(|d| d.get_temp::<String>(name_id)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.add(crate::theme::kit::TextEdit::singleline(&mut name).hint_text("Name").desired_width(120.0));
        if crate::theme::btn(ui, "Keep in library").clicked() {
            if let Err(why) = keep(&folder, &name, p) {
                crate::modules::notify(crate::modules::Level::Warn, format!("{why:#}"));
            }
            ui.ctx().forget_all_images();
        }
    });
    ui.data_mut(|d| d.insert_temp(name_id, name));
    ui.horizontal_wrapped(|ui| {
        for path in list(&folder) {
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let picture = path.with_extension("png");
            let stamp = std::fs::metadata(&picture).and_then(|m| m.modified()).ok();
            let key = egui::Id::unique(("character_thumb", &picture, stamp));
            let texture = ui.data_mut(|d| d.get_temp::<egui::TextureHandle>(key)).or_else(|| {
                let img = image::open(&picture).ok()?.to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                let colour = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                let made = ui.ctx().load_texture(stem.clone(), colour, Default::default());
                ui.data_mut(|d| d.insert_temp(key, made.clone()));
                Some(made)
            });
            ui.vertical(|ui| {
                ui.set_width(66.0);
                let clicked = match &texture {
                    Some(t) => {
                        ui.add(crate::theme::kit::Button::image(egui::Image::new(t).fit_to_exact_size(egui::vec2(60.0, 100.0)))).clicked()
                    }
                    None => {
                        ui.add_sized([60.0, 100.0], crate::theme::kit::Button::new(egui::RichText::new("No picture").small())).clicked()
                    }
                };
                if clicked {
                    pick(path.clone());
                }
                ui.add(egui::Label::new(egui::RichText::new(&stem).small().color(theme::TEXT_SECONDARY)).truncate());
            });
        }
    });
}
