//! A shader drawn by the engine on a small picture, asked for again as its text changes. Forge's visual shaders and Code's shader files show it.

use super::text::hash_of;
use crate::ui::theme;
use eframe::egui::{self, Align2, FontId, Rect, Sense, pos2, vec2};
use std::path::Path;
use std::time::{Duration, Instant};

/// The engine draws one picture at a time; asking faster than this only queues them.
const ASK_EVERY: Duration = Duration::from_millis(450);

#[derive(Default)]
pub struct ShaderPreview {
    /// The res:// path of the picture the engine wrote.
    pub file: String,
    texture: Option<(std::time::SystemTime, egui::TextureHandle)>,
    asked_hash: u64,
    pub asked_at: Option<Instant>,
}

impl ShaderPreview {
    /// True when the engine should be asked to draw this text now; the question counts as sent.
    pub fn should_ask(&mut self, code: &str, force: bool) -> bool {
        let hash = hash_of(code);
        let waited = self.asked_at.is_none_or(|at| at.elapsed() > ASK_EVERY);
        if !waited || !(force || hash != self.asked_hash) {
            return false;
        }
        self.asked_hash = hash;
        self.asked_at = Some(Instant::now());
        true
    }

    pub fn picture(&mut self, ui: &mut egui::Ui, project: &Path, side: f32) {
        let file = project.join(self.file.trim_start_matches("res://"));
        let written = std::fs::metadata(&file).and_then(|m| m.modified()).ok().filter(|_| !self.file.is_empty());
        if let Some(changed) = written
            && self.texture.as_ref().is_none_or(|(at, _)| *at != changed)
            && let Ok(picture) = crate::imgfmt::open(&file)
        {
            let rgba = picture.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let handle = crate::ui::texture::upload(ui.ctx(), "shader_preview", size, rgba.as_raw(), egui::TextureOptions::LINEAR);
            self.texture = Some((changed, handle));
        }
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        ui.painter().rect_filled(rect, 4.0, theme::BACKGROUND);
        match &self.texture {
            Some((_, handle)) => {
                ui.painter().image(handle.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
            }
            None => {
                let font = FontId::proportional(theme::text::BODY);
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Drawing…", font, theme::TEXT_MUTED);
            }
        }
        ui.ctx().request_repaint_after(Duration::from_millis(300));
    }
}
