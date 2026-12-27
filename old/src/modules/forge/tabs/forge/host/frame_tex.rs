use super::host::Frame;
use crate::gfx::gpu::{Gpu, GpuTex};
use eframe::{egui, egui_wgpu, wgpu};

/// An engine picture on screen. Frames are written straight into one wgpu texture: an egui-managed image cost a
/// converted copy (`ColorImage`) and a second copy on upload, every frame.
pub struct FrameTexture {
    rs: egui_wgpu::RenderState,
    tex: GpuTex,
    id: egui::TextureId,
}

impl FrameTexture {
    pub fn id(&self) -> egui::TextureId {
        self.id
    }

    /// Shows `frame` in `slot`, making the texture when there is none or the size changed. `opaque` drops alpha (3D
    /// views and games); otherwise alpha is kept and premultiplied, as egui expects. `nearest_up` keeps pixels sharp
    /// when the picture is enlarged.
    pub fn show(
        slot: &mut Option<FrameTexture>,
        gpu: &Gpu,
        rs: &egui_wgpu::RenderState,
        frame: &mut Frame,
        opaque: bool,
        nearest_up: bool,
    ) {
        let (w, h): (u32, u32) = (frame.w as u32, frame.h as u32);
        let bytes: usize = frame.w * frame.h * 4;
        if w == 0 || h == 0 || frame.rgba.len() < bytes {
            return;
        }
        prepare(&mut frame.rgba[..bytes], opaque);
        match slot.as_ref() {
            Some(shown) if shown.tex.w == w && shown.tex.h == h => shown.tex.write_rgba8(gpu, &frame.rgba[..bytes]),
            _ => *slot = Some(Self::make(GpuTex::rgba8(gpu, w, h, &frame.rgba[..bytes]), gpu, rs, nearest_up)),
        }
    }

    fn make(tex: GpuTex, gpu: &Gpu, rs: &egui_wgpu::RenderState, nearest_up: bool) -> FrameTexture {
        let sampler = wgpu::SamplerDescriptor {
            label: Some("engine-frame"),
            mag_filter: if nearest_up { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear },
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        };
        let id: egui::TextureId = rs.renderer.write().register_native_texture_with_sampler_options(&gpu.device, &tex.view, sampler);
        FrameTexture { rs: rs.clone(), tex, id }
    }
}

impl Drop for FrameTexture {
    fn drop(&mut self) {
        self.rs.renderer.write().free_texture(&self.id);
    }
}

/// In place, so the frame buffer is reused: opaque sets alpha to 255, otherwise colour is multiplied by alpha.
pub fn prepare(rgba: &mut [u8], opaque: bool) {
    for pixel in rgba.chunks_exact_mut(4) {
        if opaque {
            pixel[3] = 255;
        } else if pixel[3] != 255 {
            let alpha: u32 = pixel[3] as u32;
            for channel in &mut pixel[..3] {
                *channel = ((*channel as u32 * alpha + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/frame_tex/tests.rs"]
mod tests;
