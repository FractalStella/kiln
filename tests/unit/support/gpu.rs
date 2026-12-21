use eframe::{egui, egui_wgpu, wgpu};
use std::sync::Arc;

static INSTANCE: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();

/// One wgpu instance for the whole test process: parallel tests that each start Vulkan crash the loader. PRIMARY leaves out GL: its EGL setup fails with BadAccess when tests start it together.
pub(crate) fn instance() -> wgpu::Instance {
    INSTANCE
        .get_or_init(|| {
            #[cfg(windows)]
            super::crash::install();
            wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::PRIMARY,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            })
        })
        .clone()
}

pub(crate) fn headless() -> (crate::gpu::Gpu, egui_wgpu::RenderState) {
    let instance = instance();
    let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
    let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES,
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .expect("device");
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let renderer = Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, format, Default::default())));
    let rs = egui_wgpu::RenderState {
        instance,
        adapter: adapter.clone(),
        available_adapters: vec![adapter].into(),
        device: device.clone(),
        queue: queue.clone(),
        target_format: format,
        renderer,
    };
    (crate::gpu::Gpu { device, queue }, rs)
}
