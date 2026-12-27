use eframe::{egui, egui_wgpu, wgpu};
use std::sync::Arc;

static INSTANCE: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();

/// One wgpu instance for the whole test process: parallel tests that each start Vulkan crash the loader. PRIMARY leaves out GL: its EGL setup fails with BadAccess when tests start it together.
pub(crate) fn instance() -> wgpu::Instance {
    take_gpu_turn();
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

/// Windows CI has no GPU, so wgpu runs on WARP, Microsoft's software renderer. With several tests' devices working at once,
/// a WARP worker thread now and then reads freed memory inside d3d10warp.dll and the whole test run dies with
/// STATUS_ACCESS_VIOLATION (caught by support/crash.rs, docs/status/broken.md). wgpu waits for the queue before a device
/// goes, so it is WARP's own race: on Windows, GPU tests take turns. Every test reaches the GPU through instance(), on its
/// own test thread, so the turn is taken there and kept until the thread ends, after the test's device is gone. A helper
/// that hands out a cached device (blend_test::test_gpu) calls this itself.
pub(crate) fn take_gpu_turn() {
    #[cfg(windows)]
    take_turn();
}
#[cfg(windows)]
fn take_turn() {
    static GPU_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    thread_local! {
        static TURN: std::cell::RefCell<Option<std::sync::MutexGuard<'static, ()>>> = const { std::cell::RefCell::new(None) };
    }
    TURN.with(|t| {
        let mut t = t.borrow_mut();
        if t.is_none() {
            *t = Some(GPU_TURN.lock().unwrap_or_else(|e| e.into_inner()));
        }
    });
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
