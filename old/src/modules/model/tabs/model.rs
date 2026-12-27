// The Model tab: the 3D editor in gfx/scene3d, in model mode.
use crate::gpu::Gpu;
use crate::modules::Tab;
use eframe::egui_wgpu;

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    crate::gfx::scene3d::new_model(gpu, rs)
}
