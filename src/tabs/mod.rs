//! Workspace tabs. Every tab implements `Tab`; the shell owns the window, the rail, undo-free project IO and the shared texture library.
use crate::gpu::Gpu;
use eframe::{egui, egui_wgpu};
use std::{collections::HashMap, path::Path, sync::Arc};

pub mod animate; pub mod build; pub mod dialogue; pub mod generate; pub mod library; pub mod music; pub mod nodes; pub mod paint; pub mod patterns; pub mod rig2d; pub mod shaders; pub mod world;

/// A named RGBA8 image (straight alpha) visible to every tab: Paint / Generate / Patterns publish textures, Build / Shaders / Library consume them.
#[derive(Clone)]
pub struct SharedTex { pub id: u32, pub name: String, pub w: u32, pub h: u32, pub rgba: Arc<Vec<u8>>, pub rev: u32 }
#[derive(Default)]
pub struct Shared { pub textures: Vec<SharedTex>, pub next_id: u32 }
impl Shared {
    pub fn add_texture(&mut self, name: &str, w: u32, h: u32, rgba: Vec<u8>) -> u32 {
        self.next_id += 1; let id = self.next_id; let mut n = name.to_string(); let mut i = 2;
        while self.textures.iter().any(|t| t.name == n) { n = format!("{name}_{i}"); i += 1; }
        self.textures.push(SharedTex { id, name: n, w, h, rgba: Arc::new(rgba), rev: 1 }); id
    }
    /// Replace the pixels of an existing texture (bumps `rev` so consumers re-upload).
    pub fn update_texture(&mut self, id: u32, w: u32, h: u32, rgba: Vec<u8>) { if let Some(t) = self.textures.iter_mut().find(|t| t.id == id) { t.w = w; t.h = h; t.rgba = Arc::new(rgba); t.rev += 1; } }
    pub fn remove_texture(&mut self, id: u32) { self.textures.retain(|t| t.id != id); }
    pub fn rename_texture(&mut self, id: u32, name: &str) { if let Some(t) = self.textures.iter_mut().find(|t| t.id == id) { t.name = name.to_string(); } }
    pub fn texture(&self, id: u32) -> Option<&SharedTex> { self.textures.iter().find(|t| t.id == id) }
}

pub struct TabCtx<'a> { pub gpu: &'a Gpu, pub rs: &'a egui_wgpu::RenderState, pub shared: &'a mut Shared, pub dt: f32 }

pub trait Tab {
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    /// Draw the whole workspace into `ui` (the area right of the rail). Use egui::Panel / CentralPanel inside it.
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx);
    /// A file was opened / dropped. Return true if this tab took it.
    fn open_path(&mut self, _p: &Path, _cx: &mut TabCtx) -> bool { false }
    /// Project IO: named binary entries stored (namespaced by tab id) inside the `.kiln` zip.
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { vec![] }
    fn load_entries(&mut self, _entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {}
    /// Assets this tab can export, published to the Library (polled by the shell once a second; only re-published when the list changes).
    fn assets(&self) -> Vec<library::Provided> { vec![] }
    /// True once the tab has something to show (gates the headless screenshot).
    fn ready(&self) -> bool { true }
    /// Scripted editing session used by headless tests (`KILN_SCENARIO=1`).
    fn test_scenario(&mut self, _cx: &mut TabCtx) {}
}

/// Placeholder for tabs that are not ported yet.
pub struct Placeholder { pub id: &'static str, pub title: &'static str }
impl Tab for Placeholder {
    fn id(&self) -> &'static str { self.id }
    fn title(&self) -> &'static str { self.title }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) { ui.centered_and_justified(|ui| { ui.label(format!("{} — not ported to the native app yet", self.title)); }); }
}
