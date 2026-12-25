use super::Code;
use crate::ui::canvas2d::{Anchor, View2D};
use crate::ui::theme;
use eframe::egui::{self, Rect, RichText, TextureHandle, TextureOptions, pos2, vec2};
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

pub struct Shown {
    pub path: PathBuf,
    pub kind: Kind,
    pub bytes: u64,
    pub size: Option<[usize; 2]>,
    pub texture: Option<TextureHandle>,
    pub error: String,
    pub view: View2D,
    /// The picture being read in the background.
    reading: Option<std::sync::mpsc::Receiver<Result<Picture, String>>>,
}

/// A read picture: its real size and the pixels to show, no larger than the graphics card takes.
type Picture = ([usize; 2], egui::ColorImage);

fn read_picture(path: &Path, max: u32) -> Result<Picture, String> {
    let img = image::open(path).map_err(|e| e.to_string())?;
    let real = [img.width() as usize, img.height() as usize];
    let img = if img.width().max(img.height()) > max { img.thumbnail(max, max) } else { img };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok((real, egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw())))
}

pub fn load(ctx: &egui::Context, path: &Path, kind: Kind) -> Shown {
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let mut view = View2D::new(Anchor::Center, 1.0, 0.05, 16.0);
    view.request_fit();
    let mut shown = Shown { path: path.to_path_buf(), kind, bytes, size: None, texture: None, error: String::new(), view, reading: None };
    if kind == Kind::Image {
        let (tx, rx) = std::sync::mpsc::channel();
        let (path, wake) = (path.to_path_buf(), ctx.clone());
        let max = ctx.input(|i| i.max_texture_side) as u32;
        std::thread::spawn(move || {
            let _ = tx.send(read_picture(&path, max));
            wake.request_repaint();
        });
        shown.reading = Some(rx);
    }
    shown
}

impl Shown {
    fn take(&mut self, ctx: &egui::Context) {
        let Some(Ok(read)) = self.reading.as_ref().map(|r| r.try_recv()) else { return };
        self.reading = None;
        match read {
            Ok((real, pixels)) => {
                self.size = Some(real);
                let name = format!("code_preview_{}", self.path.display());
                self.texture = Some(ctx.load_texture(name, pixels, TextureOptions::LINEAR));
            }
            Err(e) => self.error = e,
        }
    }
}

fn checker(painter: &egui::Painter, rect: Rect) {
    let cell = 12.0;
    painter.rect_filled(rect, 0.0, theme::DOCK);
    let (cols, rows) = ((rect.width() / cell).ceil() as i32, (rect.height() / cell).ceil() as i32);
    for y in 0..rows {
        for x in 0..cols {
            if (x + y) % 2 == 0 {
                let r = Rect::from_min_size(pos2(rect.left() + x as f32 * cell, rect.top() + y as f32 * cell), vec2(cell, cell))
                    .intersect(rect);
                painter.rect_filled(r, 0.0, theme::BAR);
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
        shown.take(&ctx);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut open_system = false;
        let mut reload = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&name).strong().color(theme::TEXT));
            ui.label(RichText::new(crate::util::text::size_text(shown.bytes)).color(theme::TEXT_MUTED));
            if let Some([w, h]) = shown.size {
                ui.label(RichText::new(format!("{w} × {h}")).color(theme::TEXT_MUTED));
            }
            if kind == Kind::Image {
                if theme::quiet_button(ui, "Fit", "Fit the picture to the window").clicked() {
                    shown.view.request_fit();
                }
                if theme::quiet_button(ui, "100%", "Show the real pixels").clicked() {
                    (shown.view.zoom, shown.view.pan) = (1.0, egui::Vec2::ZERO);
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
                let size = vec2(w as f32, h as f32);
                let (rect, resp) = ui.allocate_exact_size(area.size(), egui::Sense::drag());
                checker(&ui.painter_at(rect), rect);
                if shown.view.fit_pending {
                    // A small picture is not blown up to fill the window.
                    shown.view.fit(rect, size, 0.0);
                    shown.view.zoom = shown.view.zoom.min(1.0);
                }
                if !shown.view.input(ui, &resp, rect) && resp.dragged() {
                    shown.view.pan += resp.drag_delta();
                }
                let target = shown.view.content_rect(rect, size);
                ui.painter_at(rect).image(tex.id(), target, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
            }
            _ => {
                ui.add_space(24.0);
                let text = if shown.reading.is_some() {
                    "Reading the picture…".to_string()
                } else if !shown.error.is_empty() {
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
                ui.label(RichText::new(text).color(theme::TEXT_SECONDARY));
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
#[path = "../../../../../tests/unit/modules/code/tabs/code/preview/tests.rs"]
mod tests;
