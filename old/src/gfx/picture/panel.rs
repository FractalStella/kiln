//! What every Layers panel shows of a picture's layers: how one mixes with those below it, and the small pictures of
//! layers and masks.
use super::buf::PixBuf;
use super::layers::{self, Layer, LayerKind, Stack};
use super::ops;
use crate::theme::size;
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub mod drag;

/// The blend mode dropdown beside the opacity bar.
const LAYER_MODE_W: f32 = 128.0;
/// The blend modes as indices into `layers::MODES`, like modes together: plain, darkening, lightening, contrast,
/// comparing, and by hue, saturation and lightness.
pub const MODE_GROUPS: [&[u8]; 6] =
    [&[0, 24], &[5, 1, 8, 9, 22], &[6, 2, 7, 4, 23], &[3, 10, 11, 12, 13], &[14, 15, 16, 17], &[18, 19, 20, 21]];

/// The blend mode as the panel names it: a folder that passes its contents through has none of its own.
pub fn mode_shown(l: &Layer) -> &'static str {
    if l.passes_through() { "Pass through" } else { l.mode_name() }
}

/// Why paint tools, locks and pixel selection don't apply to a layer of this kind.
pub fn paintless(kind: LayerKind) -> Option<&'static str> {
    match kind {
        LayerKind::Folder => Some("A folder has no pixels of its own"),
        LayerKind::Correction => Some("A correction layer has no pixels of its own"),
        LayerKind::Rulers => Some("A ruler layer has no pixels"),
        _ => None,
    }
}

/// The blend mode and the opacity of a layer; true when one of them changed.
pub fn mix_row(ui: &mut egui::Ui, l: &mut Layer) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        ui.spacing_mut().combo_width = LAYER_MODE_W;
        crate::ui::menu::drop_down(ui, mode_shown(l), |ui| {
            for (n, group) in MODE_GROUPS.iter().enumerate() {
                if n > 0 {
                    ui.separator();
                }
                for &mode in *group {
                    let row = crate::ui::menu::value(ui, &mut l.mode, mode, layers::MODES[mode as usize]);
                    changed |= row.changed();
                    if row.clicked() {
                        ui.close();
                    }
                }
            }
        })
        .on_hover_text("Blend mode: how this layer mixes with the ones below");
        // The mockup's bar field ("Opacity 100"), filling the rest of the row so it never runs past the dock.
        let mut pct = l.opacity * 100.0;
        let bar = crate::theme::BarSlider::new(&mut pct, 0.0..=100.0, "Opacity").suffix(" %");
        if ui.add_sized([ui.available_width(), size::ROW], bar).on_hover_text("How see-through this layer is").changed() {
            l.opacity = pct / 100.0;
            changed = true;
        }
    });
    changed
}

/// The masks' previews are kept under this bit, beside their layer's number.
const MASK: u32 = 1 << 31;

struct Thumb {
    version: u64,
    made: Instant,
    tex: egui::TextureHandle,
}

/// The shortest time between two remakes of a changing preview.
const THUMB_EVERY: Duration = Duration::from_millis(250);

#[derive(Debug, PartialEq)]
enum ThumbWait {
    /// The cached preview shows the current pixels.
    Ready,
    /// It is out of date but was made too recently: keep it, look again after this long.
    Later(Duration),
    /// Remake it now.
    Remake,
}

/// Whether a preview made `age` ago for `cached` pixels can stand for `version`.
fn thumb_wait(cached: u64, age: Duration, version: u64) -> ThumbWait {
    if cached == version {
        ThumbWait::Ready
    } else if age < THUMB_EVERY {
        ThumbWait::Later(THUMB_EVERY - age)
    } else {
        ThumbWait::Remake
    }
}

/// The small pictures of layers and masks, made again only when the pixels changed. `picture` says which canvas or
/// sheet a stack is, as layers of different ones have the same numbers.
#[derive(Default)]
pub struct Thumbs {
    made: HashMap<(u32, u32), Thumb>,
}

impl Thumbs {
    /// Layer `k`'s own pixels, at most `side` pixels large; None for one that has none of its own.
    pub fn layer(
        &mut self,
        ctx: &egui::Context,
        picture: u32,
        (stack, live): (&Stack, &PixBuf),
        k: usize,
        side: usize,
    ) -> Option<egui::TextureHandle> {
        if stack.list[k].folder || stack.list[k].correction.is_some() {
            return None;
        }
        let pixels = if k == stack.active && !stack.editing_mask() { live } else { stack.list[k].buf.as_ref()? };
        self.fresh(ctx, (picture, stack.list[k].uid), pixels.version, || {
            let (w, h, px) = ops::thumb(pixels.w as usize, pixels.h as usize, &pixels.px, side);
            egui::ColorImage::from_rgba_unmultiplied([w, h], &px)
        })
    }
    /// The mask of layer `k`; None where it has none.
    pub fn mask(
        &mut self,
        ctx: &egui::Context,
        picture: u32,
        (stack, live): (&Stack, &PixBuf),
        k: usize,
        side: usize,
    ) -> Option<egui::TextureHandle> {
        let mask = stack.mask_px(k, live)?;
        self.fresh(ctx, (picture, stack.list[k].uid | MASK), mask.version, || {
            // Sample first, then turn into grey: the whole mask is never walked.
            let (w, h, small) = ops::thumb(mask.w as usize, mask.h as usize, &mask.px, side);
            let values: Vec<u8> = small.chunks_exact(4).map(layers::mask_value).collect();
            egui::ColorImage::from_rgba_unmultiplied([w, h], &layers::values_to_mask(&values))
        })
    }
    /// The kept preview when it shows `version`, or when it was made under `THUMB_EVERY` ago: a stroke bumps the version
    /// every dab, and remaking the preview (plus its texture upload) per frame slowed painting (B1). A repaint is asked
    /// for so the last change still shows once the stroke stops.
    fn fresh(
        &mut self,
        ctx: &egui::Context,
        key: (u32, u32),
        version: u64,
        make: impl FnOnce() -> egui::ColorImage,
    ) -> Option<egui::TextureHandle> {
        if let Some(t) = self.made.get(&key) {
            match thumb_wait(t.version, t.made.elapsed(), version) {
                ThumbWait::Ready => return Some(t.tex.clone()),
                ThumbWait::Later(left) => {
                    ctx.request_repaint_after(left);
                    return Some(t.tex.clone());
                }
                ThumbWait::Remake => {}
            }
        }
        let tex = ctx.load_texture(format!("layer_{}_{}", key.0, key.1), make(), egui::TextureOptions::LINEAR);
        self.made.insert(key, Thumb { version, made: Instant::now(), tex: tex.clone() });
        Some(tex)
    }
    /// Drops the previews of every other picture, and of layers that are gone (B19).
    pub fn prune(&mut self, picture: u32, stack: &Stack) {
        let uids: HashSet<u32> = stack.list.iter().map(|l| l.uid).collect();
        self.made.retain(|(of, uid), _| *of == picture && uids.contains(&(uid & !MASK)));
    }
    pub fn clear(&mut self) {
        self.made.clear();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/panel/tests.rs"]
mod tests;
