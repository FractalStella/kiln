//! Gives the graphics card of the window to what draws pictures on it.
use eframe::egui_wgpu::RenderState;
use eframe::wgpu::{FilterMode, SamplerDescriptor};
use egui::{Context, TextureId};
use kiln_gpu::{Card, Picture};
use kiln_work::card::{self, Screen};
use std::sync::Arc;

/// The card that egui draws the window with.
struct Window {
    card: Card,
    state: RenderState,
}

/// Call it when the window opens.
pub fn give(ctx: &Context, state: &RenderState) {
    let card = Card { device: state.device.clone(), queue: state.queue.clone() };
    card::give(ctx, Arc::new(Window { card, state: state.clone() }));
}

impl Screen for Window {
    fn card(&self) -> &Card {
        &self.card
    }

    fn add(&self, picture: &Picture, is_sharp: bool) -> TextureId {
        let mag_filter = if is_sharp { FilterMode::Nearest } else { FilterMode::Linear };
        let sampler = SamplerDescriptor { label: Some("picture"), mag_filter, min_filter: FilterMode::Linear, ..Default::default() };
        let mut renderer = self.state.renderer.write();
        renderer.register_native_texture_with_sampler_options(&self.card.device, picture.view(), sampler)
    }

    fn remove(&self, shown: TextureId) {
        self.state.renderer.write().free_texture(&shown);
    }
}
