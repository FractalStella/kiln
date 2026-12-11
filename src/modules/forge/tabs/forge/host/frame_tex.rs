use super::host::Frame;
use eframe::{egui, egui_wgpu, wgpu};

/// An engine picture on screen. Frames are written straight into one wgpu texture: an egui-managed image cost a
/// converted copy (`ColorImage`) and a second copy on upload, every frame.
pub struct FrameTexture {
    rs: egui_wgpu::RenderState,
    texture: wgpu::Texture,
    id: egui::TextureId,
    size: (u32, u32),
}

impl FrameTexture {
    pub fn id(&self) -> egui::TextureId {
        self.id
    }

    /// Shows `frame` in `slot`, making the texture when there is none or the size changed. `opaque` drops alpha (3D
    /// views and games); otherwise alpha is kept and premultiplied, as egui expects.
    pub fn show(slot: &mut Option<FrameTexture>, rs: &egui_wgpu::RenderState, frame: &mut Frame, opaque: bool, nearest_up: bool) {
        let size: (u32, u32) = (frame.w as u32, frame.h as u32);
        if size.0 == 0 || size.1 == 0 || frame.rgba.len() < frame.w * frame.h * 4 {
            return;
        }
        if slot.as_ref().is_none_or(|t| t.size != size) {
            *slot = Some(Self::make(rs, size, nearest_up));
        }
        let Some(target) = slot.as_ref() else { return };
        prepare(&mut frame.rgba, opaque);
        rs.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &frame.rgba[..frame.w * frame.h * 4],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * 4), rows_per_image: Some(size.1) },
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        );
    }

    fn make(rs: &egui_wgpu::RenderState, size: (u32, u32), nearest_up: bool) -> FrameTexture {
        let texture: wgpu::Texture = rs.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("engine-frame"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view: wgpu::TextureView = texture.create_view(&Default::default());
        let sampler = wgpu::SamplerDescriptor {
            label: Some("engine-frame"),
            mag_filter: if nearest_up { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear },
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        };
        let id: egui::TextureId = rs.renderer.write().register_native_texture_with_sampler_options(&rs.device, &view, sampler);
        FrameTexture { rs: rs.clone(), texture, id, size }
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
