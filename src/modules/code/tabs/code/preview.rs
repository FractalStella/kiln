use super::Code;
use crate::ui::theme;
use eframe::egui::{self, Color32, Rect, RichText, TextureHandle, TextureOptions, pos2, vec2};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Image,
    Audio,
    Video,
    Model,
    Archive,
    Binary,
}

pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tga" | "tif" | "tiff" | "qoi" => Kind::Image,
        "wav" | "ogg" | "mp3" | "flac" | "opus" | "m4a" => Kind::Audio,
        "mp4" | "webm" | "mov" | "avi" | "mkv" => Kind::Video,
        "glb" | "gltf" | "fbx" | "blend" | "obj" | "dae" => Kind::Model,
        "zip" | "tar" | "gz" | "7z" | "rar" | "nupkg" | "kasset" => Kind::Archive,
        "dll" | "exe" | "so" | "pdb" | "o" | "a" | "lib" | "bin" | "pck" | "db" | "sqlite" | "ttf" | "otf" | "psd" | "pdf" => Kind::Binary,
        _ => return None,
    })
}

pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} bytes")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / 1048576.0)
    }
}

pub struct Shown {
    pub path: PathBuf,
    pub kind: Kind,
    pub bytes: u64,
    pub size: Option<[usize; 2]>,
    pub texture: Option<TextureHandle>,
    pub error: String,
    pub zoom: f32,
}

pub fn load(ctx: &egui::Context, path: &Path, kind: Kind) -> Shown {
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let mut shown = Shown { path: path.to_path_buf(), kind, bytes, size: None, texture: None, error: String::new(), zoom: 0.0 };
    if kind == Kind::Image {
        match image::open(path) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                shown.size = Some(size);
                let pixels = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                shown.texture = Some(ctx.load_texture(format!("code_preview_{}", path.display()), pixels, TextureOptions::LINEAR));
            }
            Err(e) => shown.error = e.to_string(),
        }
    }
    shown
}

fn checker(painter: &egui::Painter, rect: Rect) {
    let cell = 12.0;
    painter.rect_filled(rect, 0.0, Color32::from_gray(30));
    let (cols, rows) = ((rect.width() / cell).ceil() as i32, (rect.height() / cell).ceil() as i32);
    for y in 0..rows {
        for x in 0..cols {
            if (x + y) % 2 == 0 {
                let r = Rect::from_min_size(pos2(rect.left() + x as f32 * cell, rect.top() + y as f32 * cell), vec2(cell, cell))
                    .intersect(rect);
                painter.rect_filled(r, 0.0, Color32::from_gray(40));
            }
        }
    }
}

impl Code {
    pub(super) fn preview_ui(&mut self, ui: &mut egui::Ui, path: &Path, kind: Kind) {
        let ctx = ui.ctx().clone();
        let fresh = self.previews.get(path).is_none_or(|s| s.kind != kind);
        if fresh {
            let shown = load(&ctx, path, kind);
            self.previews.insert(path.to_path_buf(), shown);
        }
        let Some(shown) = self.previews.get_mut(path) else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut open_system = false;
        let mut reload = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&name).strong().color(theme::BONE));
            ui.label(RichText::new(size_text(shown.bytes)).color(theme::BONE3));
            if let Some([w, h]) = shown.size {
                ui.label(RichText::new(format!("{w} x {h}")).color(theme::BONE3));
            }
            if kind == Kind::Image {
                if theme::quiet_button(ui, "Fit", "Fit the picture to the window").clicked() {
                    shown.zoom = 0.0;
                }
                if theme::quiet_button(ui, "100%", "Show the real pixels").clicked() {
                    shown.zoom = 1.0;
                }
                if theme::quiet_button(ui, "Reload", "Read the file again").clicked() {
                    reload = true;
                }
            }
            if theme::quiet_button(ui, "Open with the system", "Open it in the program your computer uses for this file").clicked() {
                open_system = true;
            }
        });
        let area = ui.available_rect_before_wrap();
        match (&shown.texture, kind) {
            (Some(tex), Kind::Image) => {
                let [w, h] = shown.size.unwrap_or([1, 1]);
                let fit = (area.width() / w as f32).min(area.height() / h as f32).min(1.0).max(0.01);
                let scale = if shown.zoom <= 0.0 { fit } else { shown.zoom };
                let (rect, resp) = ui.allocate_exact_size(area.size(), egui::Sense::drag());
                checker(&ui.painter_at(rect), rect);
                if resp.hovered() {
                    let wheel = ui.input(|i| i.smooth_scroll_delta.y);
                    if wheel.abs() > 0.5 {
                        shown.zoom = (scale * (1.0 + wheel * 0.002)).clamp(0.05, 16.0);
                    }
                }
                let size = vec2(w as f32 * scale, h as f32 * scale);
                let target = Rect::from_center_size(rect.center(), size);
                ui.painter_at(rect).image(tex.id(), target, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            _ => {
                ui.add_space(24.0);
                let text = if !shown.error.is_empty() {
                    format!("This file could not be shown: {}", shown.error)
                } else {
                    match kind {
                        Kind::Audio => "A sound file. Open it with the system to listen.".to_string(),
                        Kind::Video => "A video file. Open it with the system to watch.".to_string(),
                        Kind::Model => "A 3D file. The Model or Level module can open it.".to_string(),
                        Kind::Archive => "An archive. It has no text to show.".to_string(),
                        _ => "This file is not text.".to_string(),
                    }
                };
                ui.label(RichText::new(text).color(theme::BONE2));
            }
        }
        if reload {
            self.previews.remove(path);
        }
        if open_system {
            let _ = crate::platform::open_target::open_target(&path.display().to_string());
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/preview_tests.rs"]
mod tests;
