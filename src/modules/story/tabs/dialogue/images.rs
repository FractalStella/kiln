//! The pictures of the characters, shared with the project's textures.
use super::model::Character;
use eframe::egui;
use std::collections::HashMap;
use std::sync::Arc;

pub struct Img {
    pub id: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub rgba: Arc<Vec<u8>>,
    pub tex: Option<egui::TextureHandle>,
    pub shared: Option<u32>,
    pub rev: u32,
}

/// A picture without its place in the list: what a file is made of, whenever that is.
#[derive(Clone)]
pub struct Pixels {
    w: u32,
    h: u32,
    rgba: Arc<Vec<u8>>,
}
impl Pixels {
    pub fn png(&self) -> Option<Vec<u8>> {
        crate::imgfmt::png(self.w, self.h, &self.rgba, image::ExtendedColorType::Rgba8).ok()
    }
}

#[derive(Default)]
pub struct Images {
    pub list: Vec<Img>,
    pub next: u32,
}
impl Images {
    pub fn add(&mut self, name: &str, w: u32, h: u32, rgba: Vec<u8>) -> u32 {
        self.next += 1;
        let id = self.next;
        self.list.push(Img { id, name: name.into(), w, h, rgba: Arc::new(rgba), tex: None, shared: None, rev: 0 });
        id
    }
    pub fn link(&mut self, id: u32, shared: u32, rev: u32) {
        if let Some(i) = self.list.iter_mut().find(|i| i.id == id) {
            i.shared = Some(shared);
            i.rev = rev;
        }
    }
    pub fn tex(&mut self, ctx: &egui::Context, id: u32) -> Option<egui::TextureId> {
        let im = self.list.iter_mut().find(|i| i.id == id)?;
        if im.tex.is_none() {
            let ci = egui::ColorImage::from_rgba_unmultiplied([im.w as usize, im.h as usize], &im.rgba);
            im.tex = Some(ctx.load_texture(format!("dlg_img_{id}"), ci, egui::TextureOptions::NEAREST));
        }
        im.tex.as_ref().map(|t| t.id())
    }
    pub fn pixels(&self) -> HashMap<u32, Pixels> {
        self.list.iter().map(|i| (i.id, Pixels { w: i.w, h: i.h, rgba: i.rgba.clone() })).collect()
    }
    pub fn png(&self, id: u32) -> Option<Vec<u8>> {
        let i = self.list.iter().find(|i| i.id == id)?;
        Pixels { w: i.w, h: i.h, rgba: i.rgba.clone() }.png()
    }
}

/// The picture of a speaker for a mood, or any picture it has.
pub fn portrait_tex(speaker: Option<&Character>, expr: &str) -> Option<u32> {
    let c = speaker?;
    let named = c.portraits.iter().find(|p| p.name == expr && p.tex.is_some());
    named.or_else(|| c.portraits.iter().find(|p| p.tex.is_some())).and_then(|p| p.tex)
}
