//! The pictures of the board. An item keeps its picture as the file it came from (`Packed`), shared with the undo
//! steps. What the screen needs is unpacked from that in the background, and let go and made again as needed.
use super::Item;
use super::tools::adjusted;
use crate::ui::texture;
use eframe::egui;
use std::collections::HashMap;
use std::sync::{
    Arc,
    mpsc::{Receiver, Sender, channel},
};

/// How many pictures are unpacked at once: each takes its full size in memory meanwhile.
const AT_ONCE: usize = 4;
/// The longest side of the small copy, shown while the full picture is being worked on.
const SMALL: u32 = 512;
/// How much the pictures unpacked for the eyedropper may take; the newest always stays.
const UNPACKED_BYTES: usize = 256 << 20;

/// A picture as the file it came from.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Packed(Arc<Vec<u8>>);

impl std::fmt::Debug for Packed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Packed({} bytes)", self.0.len())
    }
}

impl Packed {
    pub(super) fn new(bytes: Vec<u8>) -> Packed {
        Packed(Arc::new(bytes))
    }
    pub(super) fn bytes(&self) -> &[u8] {
        &self.0
    }
    /// The kind of file it is: "JPEG".
    pub(super) fn kind(&self) -> &'static str {
        use image::ImageFormat as F;
        match image::guess_format(&self.0) {
            Ok(F::Png) => "PNG",
            Ok(F::Jpeg) => "JPEG",
            Ok(F::WebP) => "WebP",
            Ok(F::Gif) => "GIF",
            Ok(F::Bmp) => "BMP",
            Ok(F::Tiff) => "TIFF",
            _ => "Picture",
        }
    }
    pub(super) fn unpack(&self) -> Option<Pixels> {
        crate::imgfmt::decode_rgba(&self.0).map(|(w, h, rgba)| Pixels { w, h, rgba })
    }
    fn same(&self, other: &Packed) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// An unpacked picture, RGBA.
#[derive(Default)]
pub(super) struct Pixels {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Pixels {
    /// The pixel at (u, v), each 0 to 1.
    pub(super) fn at(&self, u: f32, v: f32) -> Option<[u8; 4]> {
        let side = |t: f32, n: u32| ((t * n as f32).max(0.0) as usize).min(n.saturating_sub(1) as usize);
        let i = (side(v, self.h) * self.w as usize + side(u, self.w)) * 4;
        self.rgba.get(i..i + 4).map(|c| [c[0], c[1], c[2], c[3]])
    }
    fn small(&self) -> Option<Pixels> {
        let by = (SMALL as f32 / self.w.max(self.h).max(1) as f32).min(1.0);
        let (w, h) = (((self.w as f32 * by) as u32).max(1), ((self.h as f32 * by) as u32).max(1));
        let all = image::ImageBuffer::<image::Rgba<u8>, &[u8]>::from_raw(self.w, self.h, &self.rgba)?;
        Some(Pixels { w, h, rgba: image::imageops::thumbnail(&all, w, h).into_raw() })
    }
    fn image(&self, (grey, contrast): Look, most: usize) -> egui::ColorImage {
        let rgba = adjusted(&self.rgba, grey, contrast as f32);
        texture::prepare([self.w as usize, self.h as usize], &rgba, most)
    }
}

/// What changes a picture's pixels: greyscale and contrast.
type Look = (bool, i32);

fn look(it: &Item) -> Look {
    (it.grey, it.contrast.round() as i32)
}

/// What the screen has of one picture.
struct Shown {
    file: Packed,
    /// The texture, the look it was made with, and whether it is the full picture or the small copy.
    tex: Option<(egui::TextureHandle, Look, bool)>,
    small: Option<Pixels>,
    making: bool,
    broken: bool,
    /// The colours it is mostly made of, once asked for.
    colours: Option<Vec<[u8; 3]>>,
}

enum Made {
    Picture { id: u32, file: Packed, look: Look, made: Option<(egui::ColorImage, Option<Pixels>)> },
    Unpacked { file: Packed, pixels: Pixels },
}

/// What the board draws for a picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum View {
    Ready(egui::TextureId),
    Reading,
    Broken,
}

pub(super) struct Pictures {
    shown: HashMap<u32, Shown>,
    unpacked: Vec<(Packed, Arc<Pixels>)>,
    unpacking: Option<Packed>,
    working: usize,
    send: Sender<Made>,
    made: Receiver<Made>,
}

impl Default for Pictures {
    fn default() -> Self {
        let (send, made) = channel();
        Pictures { shown: HashMap::new(), unpacked: Vec::new(), unpacking: None, working: 0, send, made }
    }
}

impl Pictures {
    fn work(&self, ctx: &egui::Context, job: impl FnOnce() -> Made + Send + 'static) {
        let (send, ctx) = (self.send.clone(), ctx.clone());
        std::thread::spawn(move || {
            // Refused only when the board was closed meanwhile.
            let _ = send.send(job());
            ctx.request_repaint();
        });
    }

    /// Takes what the background made, and lets go of pictures that are no longer on the board. Once a frame.
    pub(super) fn receive(&mut self, ctx: &egui::Context, items: &[Item]) {
        while let Ok(made) = self.made.try_recv() {
            match made {
                Made::Picture { id, file, look, made } => {
                    self.working -= 1;
                    let Some(s) = self.shown.get_mut(&id).filter(|s| s.file.same(&file)) else { continue };
                    s.making = false;
                    match made {
                        Some((image, small)) => {
                            s.tex = Some((ctx.load_texture(format!("ref_{id}"), image, egui::TextureOptions::LINEAR), look, true));
                            s.small = small;
                        }
                        None => s.broken = true,
                    }
                }
                Made::Unpacked { file, pixels } => {
                    self.unpacking = None;
                    self.unpacked.push((file, Arc::new(pixels)));
                    while self.unpacked.len() > 1 && self.unpacked.iter().map(|p| p.1.rgba.len()).sum::<usize>() > UNPACKED_BYTES {
                        self.unpacked.remove(0);
                    }
                }
            }
        }
        if self.shown.len() + self.unpacked.len() > 0 {
            let on_board: std::collections::HashSet<u32> = items.iter().map(|i| i.id).collect();
            self.shown.retain(|id, _| on_board.contains(id));
            self.unpacked.retain(|(file, _)| items.iter().any(|i| i.file.as_ref().is_some_and(|f| f.same(file))));
        }
    }

    /// The picture of `it` for the board. While its look is being changed (`settled` is false) the small copy stands in.
    pub(super) fn view(&mut self, ctx: &egui::Context, it: &Item, settled: bool) -> View {
        let Some(file) = &it.file else { return View::Broken };
        let fresh = || Shown { file: file.clone(), tex: None, small: None, making: false, broken: false, colours: None };
        let s = self.shown.entry(it.id).or_insert_with(fresh);
        // Undo and a new picture can give a number to another picture.
        if !s.file.same(file) {
            *s = fresh();
        }
        if s.broken {
            return View::Broken;
        }
        let want = look(it);
        let has = |s: &Shown, full: bool| s.tex.as_ref().is_some_and(|t| t.1 == want && (t.2 || !full));
        if !has(s, false)
            && let Some(small) = &s.small
        {
            let image = small.image(want, SMALL as usize);
            s.tex = Some((ctx.load_texture(format!("ref_{}", it.id), image, egui::TextureOptions::LINEAR), want, false));
        }
        let view = s.tex.as_ref().map_or(View::Reading, |t| View::Ready(t.0.id()));
        if !has(s, true) && !s.making && (settled || s.tex.is_none()) && self.working < AT_ONCE {
            s.making = true;
            self.working += 1;
            let (id, file, most) = (it.id, file.clone(), texture::most(ctx));
            self.work(ctx, move || {
                let made = file.unpack().map(|p| (p.image(want, most), p.small()));
                Made::Picture { id, file, look: want, made }
            });
        }
        view
    }

    pub(super) fn texture(&self, id: u32) -> Option<&egui::TextureHandle> {
        self.shown.get(&id)?.tex.as_ref().map(|t| &t.0)
    }

    /// The picture's own pixels, for the eyedropper; None while they are being unpacked.
    pub(super) fn pixels(&mut self, ctx: &egui::Context, file: &Packed) -> Option<Arc<Pixels>> {
        if let Some(k) = self.unpacked.iter().position(|(f, _)| f.same(file)) {
            let found = self.unpacked.remove(k);
            let pixels = found.1.clone();
            self.unpacked.push(found);
            return Some(pixels);
        }
        if self.unpacking.is_none() {
            self.unpacking = Some(file.clone());
            let file = file.clone();
            self.work(ctx, move || {
                // One that cannot be read has no pixels: asked once, not every frame.
                let pixels = file.unpack().unwrap_or_default();
                Made::Unpacked { file, pixels }
            });
        }
        None
    }

    /// Up to `n` colours the picture is mostly made of, dark to light; None until it has been read.
    pub(super) fn colours(&mut self, id: u32, n: usize) -> Option<&[[u8; 3]]> {
        let s = self.shown.get_mut(&id)?;
        if s.colours.is_none() {
            let mut found = crate::util::color::main_colours(&s.small.as_ref()?.rgba, n);
            // So that alike colours stand together.
            found.sort_by_key(|c| (c.iter().map(|v| *v as u32).sum::<u32>(), *c));
            found.dedup();
            s.colours = Some(found);
        }
        s.colours.as_deref()
    }

    /// Pictures being read now.
    #[cfg(test)]
    pub(super) fn busy(&self) -> bool {
        self.working > 0 || self.unpacking.is_some()
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/refboard/tabs/refboard/pictures/tests.rs"]
mod tests;
