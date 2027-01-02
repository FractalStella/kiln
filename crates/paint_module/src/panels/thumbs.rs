//! The small pictures of layers and of their masks. One is made again only when the pixels changed, and not in every frame.
use egui::{Context, TextureHandle, TextureOptions};
use kiln_layers::{Layer, Pixels, shows};
use kiln_nodes::id::Id;
use std::collections::HashMap;
use std::time::Duration;

/// The shortest time between two pictures of the same layer, while it is painted on.
const EVERY: Duration = Duration::from_millis(250);
/// At most how many pixels across and down are looked at for one of the small picture. A large canvas has far more.
const LOOKS: u32 = 4;

struct Thumb {
    of: Pixels,
    made: f64,
    picture: TextureHandle,
}

/// See the top of the file.
#[derive(Default)]
pub(crate) struct Thumbs {
    /// By the layer, and whether it is its mask.
    made: HashMap<(Id, bool), Thumb>,
}

impl Thumbs {
    /// The picture of a layer, `side` pixels at its longest. None for one without pixels of its own.
    pub fn layer(&mut self, ctx: &Context, layer: &Layer, side: u32) -> Option<TextureHandle> {
        Some(self.fresh(ctx, (layer.id, false), layer.pixels()?, |pixels| small(pixels, side)))
    }

    /// That of its mask: white where the layer shows.
    pub fn mask(&mut self, ctx: &Context, layer: &Layer, side: u32) -> Option<TextureHandle> {
        let pixels = &layer.mask.as_ref()?.pixels;
        Some(self.fresh(ctx, (layer.id, true), pixels, |pixels| {
            let (size, rgba) = small(pixels, side);
            let grey = rgba.into_iter().map(|pixel| [shows(pixel); 3]).map(|[r, g, b]| [r, g, b, 255]).collect();
            (size, grey)
        }))
    }

    /// Lets go of the pictures of layers that are not there any more.
    pub fn keep(&mut self, is_there: impl Fn(Id) -> bool) {
        self.made.retain(|(id, _), _| is_there(*id));
    }

    fn fresh(
        &mut self,
        ctx: &Context,
        key: (Id, bool),
        pixels: &Pixels,
        make: impl FnOnce(&Pixels) -> ([u32; 2], Vec<[u8; 4]>),
    ) -> TextureHandle {
        let now = ctx.input(|i| i.time);
        if let Some(thumb) = self.made.get(&key) {
            let wait = EVERY.as_secs_f64() - (now - thumb.made);
            // Squares that are the same ones are not compared, so this is quick.
            if thumb.of == *pixels {
                return thumb.picture.clone();
            }
            if wait > 0.0 {
                ctx.request_repaint_after(Duration::from_secs_f64(wait));
                return thumb.picture.clone();
            }
        }
        let (size, rgba) = make(pixels);
        let options = TextureOptions::LINEAR;
        let picture = kiln_work::picture::upload(ctx, "paint_layer", size.map(|side| side as usize), rgba.as_flattened(), options);
        self.made.insert(key, Thumb { of: pixels.clone(), made: now, picture: picture.clone() });
        picture
    }
}

/// A small picture, each pixel the mean of a few of those that it stands for.
pub(crate) fn small(pixels: &Pixels, side: u32) -> ([u32; 2], Vec<[u8; 4]>) {
    let [w, h] = pixels.size();
    let times = (w.max(h) as f32 / side as f32).max(1.0);
    let size = [w, h].map(|side| ((side as f32 / times).round() as u32).max(1));
    let looks = (times.ceil() as u32).clamp(1, LOOKS);
    let mut all = Vec::with_capacity((size[0] * size[1]) as usize);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let mut sum = [0.0_f32; 4];
            for look in 0..looks * looks {
                // The middle of each part of what this pixel stands for.
                let within = |at: u32, part: u32, of: u32, to: u32| {
                    ((at as f32 + (part as f32 + 0.5) / looks as f32) * of as f32 / to as f32) as i32
                };
                let [r, g, b, a] = pixels.get([within(x, look % looks, w, size[0]), within(y, look / looks, h, size[1])]).map(f32::from);
                // What is see-through gives no colour to what is beside it.
                for (sum, part) in sum.iter_mut().zip([r * a, g * a, b * a, a]) {
                    *sum += part;
                }
            }
            let alpha = sum[3].max(f32::MIN_POSITIVE);
            all.push([sum[0] / alpha, sum[1] / alpha, sum[2] / alpha, sum[3] / (looks * looks) as f32].map(|part| part.round() as u8));
        }
    }
    (size, all)
}
