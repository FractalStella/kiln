use eframe::egui::{self, Color32, ColorImage, Rect, TextureId, pos2, vec2};
use std::path::Path;
use std::sync::{Arc, Mutex};

type Slot<T> = Arc<Mutex<Option<Option<T>>>>;

#[derive(Clone)]
enum State<T> {
    Pending(Slot<T>),
    Ready(Option<T>),
}

fn cached<T: Clone + Send + Sync + 'static>(
    ctx: &egui::Context,
    id: egui::Id,
    make: impl FnOnce() -> Option<T> + Send + 'static,
) -> Option<T> {
    match ctx.data(|d| d.get_temp::<State<T>>(id)) {
        Some(State::Ready(value)) => return value,
        Some(State::Pending(slot)) => {
            let got = slot.lock().ok().and_then(|mut s| s.take());
            if let Some(value) = got {
                ctx.data_mut(|d| d.insert_temp(id, State::Ready(value.clone())));
                return value;
            }
            return None;
        }
        None => {}
    }
    let slot: Slot<T> = Arc::new(Mutex::new(None));
    let (job, context) = (slot.clone(), ctx.clone());
    rayon::spawn(move || {
        // A broken sound or font file must not take Kiln down with it.
        let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make)).ok().flatten();
        if let Ok(mut guard) = job.lock() {
            *guard = Some(value);
        }
        context.request_repaint();
    });
    ctx.data_mut(|d| d.insert_temp(id, State::Pending(slot)));
    None
}

fn stamp(path: &Path) -> std::time::SystemTime {
    path.metadata().and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::UNIX_EPOCH)
}

fn ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

pub(super) fn is_sound(path: &Path) -> bool {
    matches!(ext(path).as_str(), "wav" | "ogg" | "mp3")
}

pub(super) fn is_font(path: &Path) -> bool {
    matches!(ext(path).as_str(), "ttf" | "otf")
}

/// Loudness bars (0 to 1) of a sound file, worked out in the background.
pub(super) fn waveform(ctx: &egui::Context, path: &Path) -> Option<Vec<f32>> {
    let id = egui::Id::unique(("lib_wave", path, stamp(path)));
    let file = path.to_path_buf();
    cached(ctx, id, move || {
        if file.metadata().ok()?.len() > 40_000_000 {
            return None;
        }
        let bytes = std::fs::read(&file).ok()?;
        let (samples, _) = crate::audio::decode::decode_audio(&bytes).ok()?;
        if samples.is_empty() {
            return None;
        }
        const BARS: usize = 48;
        let step = (samples.len() / BARS).max(1);
        let mut bars: Vec<f32> = (0..BARS)
            .map(|i| samples[(i * step).min(samples.len())..((i + 1) * step).min(samples.len())].iter().fold(0.0f32, |m, s| m.max(s.abs())))
            .collect();
        let top = bars.iter().cloned().fold(0.0f32, f32::max).max(0.0001);
        for b in &mut bars {
            *b = (*b / top).clamp(0.04, 1.0);
        }
        Some(bars)
    })
}

fn font_image(file: std::path::PathBuf) -> Option<ColorImage> {
    use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};
    let font = FontArc::try_from_vec(std::fs::read(&file).ok()?).ok()?;
    let scale = PxScale::from(46.0);
    let scaled = font.as_scaled(scale);
    let (w, h) = (170usize, 66usize);
    let mut pixels = vec![0u8; w * h * 4];
    let mut x = 6.0f32;
    let base = 8.0 + scaled.ascent();
    for ch in "Aa Gg".chars() {
        let glyph_id = font.glyph_id(ch);
        let glyph = glyph_id.with_scale_and_position(scale, point(x, base));
        x += scaled.h_advance(glyph_id);
        if let Some(outline) = font.outline_glyph(glyph) {
            let b = outline.px_bounds();
            outline.draw(|gx, gy, c| {
                let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let i = (py as usize * w + px as usize) * 4;
                    let a = (c * 255.0) as u8;
                    let keep = pixels[i + 3].max(a);
                    pixels[i..i + 4].copy_from_slice(&[255, 255, 255, keep]);
                }
            });
        }
    }
    Some(ColorImage::from_rgba_unmultiplied([w, h], &pixels))
}

/// "Aa Gg" drawn in the font, as a texture.
pub(super) fn font_sample(ctx: &egui::Context, path: &Path) -> Option<(TextureId, egui::Vec2)> {
    let id = egui::Id::unique(("lib_font", path, stamp(path)));
    let file = path.to_path_buf();
    let image: ColorImage = cached(ctx, id, move || font_image(file))?;
    let size = vec2(image.size[0] as f32, image.size[1] as f32);
    let tex_id = id.with("tex");
    let handle = match ctx.data(|d| d.get_temp::<egui::TextureHandle>(tex_id)) {
        Some(h) => h,
        None => {
            let h = ctx.load_texture(format!("fontsample:{}", path.display()), image, egui::TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(tex_id, h.clone()));
            h
        }
    };
    Some((handle.id(), size))
}

pub(super) fn paint_bars(painter: &egui::Painter, area: Rect, bars: &[f32], colour: Color32) {
    let n = bars.len().max(1) as f32;
    let slot = area.width() / n;
    for (i, b) in bars.iter().enumerate() {
        let h = (area.height() * b).max(2.0);
        let x = area.left() + slot * (i as f32 + 0.5);
        painter.rect_filled(Rect::from_center_size(pos2(x, area.center().y), vec2((slot * 0.62).max(1.0), h)), 1.0, colour);
    }
}

/// Fills a Files tile with a sound's waveform or a font's sample. False when the file has neither (or it is still loading).
pub(super) fn paint_tile(ctx: &egui::Context, painter: &egui::Painter, area: Rect, path: &Path, colour: Color32) -> bool {
    if is_sound(path) {
        if let Some(bars) = waveform(ctx, path) {
            painter.rect_filled(area, 4.0, crate::theme::BACKGROUND);
            paint_bars(painter, area.shrink2(vec2(8.0, 14.0)), &bars, colour.gamma_multiply(0.9));
            return true;
        }
    } else if is_font(path) {
        if let Some((id, size)) = font_sample(ctx, path) {
            painter.rect_filled(area, 4.0, crate::theme::BACKGROUND);
            let inner = area.shrink(6.0);
            let scale = (inner.width() / size.x).min(inner.height() / size.y);
            painter.image(
                id,
                Rect::from_center_size(area.center(), size * scale),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                colour,
            );
            return true;
        }
    }
    false
}

/// A bigger version for the hover card.
pub(super) fn hover(ui: &mut egui::Ui, path: &Path, colour: Color32) -> bool {
    let size = vec2(220.0, 70.0);
    if is_sound(path) {
        if let Some(bars) = waveform(ui.ctx(), path) {
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            ui.painter().rect_filled(rect, 4.0, crate::theme::BACKGROUND);
            paint_bars(ui.painter(), rect.shrink2(vec2(6.0, 8.0)), &bars, colour);
            return true;
        }
    } else if is_font(path) {
        if let Some((id, s)) = font_sample(ui.ctx(), path) {
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            ui.painter().rect_filled(rect, 4.0, crate::theme::BACKGROUND);
            let scale = ((rect.width() - 10.0) / s.x).min((rect.height() - 10.0) / s.y);
            ui.painter().image(
                id,
                Rect::from_center_size(rect.center(), s * scale),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                colour,
            );
            return true;
        }
    }
    false
}
