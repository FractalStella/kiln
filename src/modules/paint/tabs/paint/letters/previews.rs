//! Small pictures for the settings: styles, bubbles and shapes drawn by the lettering engine itself, and the names of fonts
//! in their own letters. Each is kept until what it shows changes.
use crate::gfx::lettering::path::Area;
use crate::gfx::lettering::{Block, Lettering, draw, fonts};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;

#[derive(Default)]
pub struct Previews {
    blocks: HashMap<String, (Block, u64, TextureHandle)>,
    names: HashMap<String, TextureHandle>,
}

impl Previews {
    /// `b` in the middle of a picture of `w` by `h` pixels; `key` is the place it is shown in.
    pub fn block(&mut self, ctx: &Context, key: &str, b: &Block, (w, h): (i32, i32)) -> TextureHandle {
        let turn = fonts::turn();
        if let Some((_, _, t)) = self.blocks.get(key).filter(|(was, then, _)| was == b && *then == turn) {
            return t.clone();
        }
        let area = Area { x: -w / 2, y: -h / 2, w, h };
        let px = draw::picture(&Lettering::of(b.clone()), area, area);
        let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
        let t = ctx.load_texture(format!("paint text {key}"), image, TextureOptions::LINEAR);
        self.blocks.insert(key.to_string(), (b.clone(), turn, t.clone()));
        t
    }
    /// The name of font `id` in its own letters, in the text colour; None until it is ready.
    pub fn name(&mut self, ctx: &Context, id: &str, em: f32) -> Option<TextureHandle> {
        /// More than this many go at once, when a long list was looked through.
        const MOST: usize = 400;
        if let Some(t) = self.names.get(id) {
            return Some(t.clone());
        }
        let s = fonts::sample(id, em)?;
        // In the text's colour here, so the picture is drawn untinted like every other.
        let [r, g, b, _] = crate::theme::TEXT.to_array();
        let px: Vec<u8> = s.cover.iter().flat_map(|c| [r, g, b, *c]).collect();
        let image = ColorImage::from_rgba_unmultiplied([s.w, s.h], &px);
        let t = ctx.load_texture(format!("font name {id}"), image, TextureOptions::LINEAR);
        if self.names.len() >= MOST {
            self.names.clear();
        }
        self.names.insert(id.to_string(), t.clone());
        Some(t)
    }
}
