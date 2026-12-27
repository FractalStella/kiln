use eframe::{egui, egui_wgpu, wgpu};

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub struct Target {
    pub color: wgpu::Texture,
    pub color_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,
    pub size: (u32, u32),
    pub id: egui::TextureId,
}
impl Target {
    pub fn ensure(slot: &mut Option<Target>, device: &wgpu::Device, rs: &egui_wgpu::RenderState, size: (u32, u32)) {
        if slot.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let ext = wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 };
        let make = |label, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: ext,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let color = make(
            "gfx3d-color",
            COLOR_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let depth = make("gfx3d-depth", DEPTH_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let color_view = color.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        let mut r = rs.renderer.write();
        if let Some(t) = slot.take() {
            r.free_texture(&t.id);
        }
        let id = r.register_native_texture(device, &color_view, wgpu::FilterMode::Linear);
        *slot = Some(Target { color, color_view, depth_view, size, id });
    }
}
