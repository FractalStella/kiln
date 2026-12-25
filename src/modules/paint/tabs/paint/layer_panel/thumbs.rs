//! The small pictures of layers and masks in the Layers list, made again only when the pixels changed.
use super::super::{Doc, Paint, layers, ops};
use super::PREVIEW;
use eframe::egui;
use std::time::{Duration, Instant};

/// Mask previews share the layer preview cache under this bit, beside their layer's uid.
const MASK_THUMB: u32 = 1 << 31;

impl Paint {
    /// The mask's preview, remade when the mask changes; None for a layer with no mask.
    pub(super) fn mask_preview(&mut self, ctx: &egui::Context, d: &Doc, k: usize, uid: u32) -> Option<egui::TextureHandle> {
        let mask = d.stack.mask_px(k, &d.buf)?;
        let key = (d.id, uid | MASK_THUMB);
        if let Some(t) = self.fresh_thumb(ctx, key, mask.version) {
            return Some(t);
        }
        // Sample first, then turn into grey: the whole mask is never walked.
        let (tw, th, small) = ops::thumb(mask.w as usize, mask.h as usize, &mask.px, PREVIEW as usize * 2);
        let values: Vec<u8> = small.chunks_exact(4).map(layers::mask_value).collect();
        let px = layers::values_to_mask(&values);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        let t = ctx.load_texture(format!("paint_mask_{}_{uid}", d.id), img, egui::TextureOptions::LINEAR);
        self.layer_list.layer_thumbs.insert(key, Thumb { version: mask.version, made: Instant::now(), tex: t.clone() });
        Some(t)
    }

    /// The layer's preview, remade when its pixels change (the version counts every stroke).
    pub(super) fn layer_preview(&mut self, ctx: &egui::Context, d: &Doc, k: usize, uid: u32, version: u64) -> Option<egui::TextureHandle> {
        let key = (d.id, uid);
        if let Some(t) = self.fresh_thumb(ctx, key, version) {
            return Some(t);
        }
        let pixels = if k == d.stack.active && !d.stack.editing_mask() { Some(&d.buf) } else { d.stack.list[k].buf.as_ref() }?;
        let (tw, th, px) = ops::thumb(pixels.w as usize, pixels.h as usize, &pixels.px, PREVIEW as usize * 2);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        let t = ctx.load_texture(format!("paint_layer_{}_{uid}", d.id), img, egui::TextureOptions::LINEAR);
        self.layer_list.layer_thumbs.insert(key, Thumb { version, made: Instant::now(), tex: t.clone() });
        Some(t)
    }

    /// The cached preview when it shows `version`, or when it was made under `THUMB_EVERY` ago: a stroke bumps the
    /// version every dab, and remaking the preview (plus its texture upload) per frame slowed painting (B1). A
    /// repaint is asked for so the last change still shows once the stroke stops.
    fn fresh_thumb(&self, ctx: &egui::Context, key: (u32, u32), version: u64) -> Option<egui::TextureHandle> {
        let t = self.layer_list.layer_thumbs.get(&key)?;
        match thumb_wait(t.version, t.made.elapsed(), version) {
            ThumbWait::Ready => Some(t.tex.clone()),
            ThumbWait::Later(left) => {
                ctx.request_repaint_after(left);
                Some(t.tex.clone())
            }
            ThumbWait::Remake => None,
        }
    }

    /// Drops previews of other canvases and of layers that are gone (uids repeat across canvases, B19).
    pub(super) fn prune_thumbs(&mut self, d: &Doc) {
        let uids: std::collections::HashSet<u32> = d.stack.list.iter().map(|l| l.uid).collect();
        self.layer_list.layer_thumbs.retain(|(doc, uid), _| *doc == d.id && uids.contains(&(uid & !MASK_THUMB)));
    }
}

/// One cached layer or mask preview.
pub(in super::super) struct Thumb {
    version: u64,
    made: Instant,
    tex: egui::TextureHandle,
}

/// The shortest time between two remakes of a changing preview.
pub(super) const THUMB_EVERY: Duration = Duration::from_millis(250);

#[derive(Debug, PartialEq)]
pub(super) enum ThumbWait {
    /// The cached preview shows the current pixels.
    Ready,
    /// It is out of date but was made too recently: keep it, look again after this long.
    Later(Duration),
    /// Remake it now.
    Remake,
}

/// Whether a preview made `age` ago for `cached` pixels can stand for `version`.
pub(super) fn thumb_wait(cached: u64, age: Duration, version: u64) -> ThumbWait {
    if cached == version {
        ThumbWait::Ready
    } else if age < THUMB_EVERY {
        ThumbWait::Later(THUMB_EVERY - age)
    } else {
        ThumbWait::Remake
    }
}
