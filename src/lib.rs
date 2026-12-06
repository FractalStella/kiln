pub mod app;
pub mod audio;
pub mod formats;
pub mod gfx;
pub mod lang;
pub mod platform;
pub mod services;
mod svgprev;
pub mod ui;
pub use app::{backdrop, hearth, home, home_guide, loader, overview, shell, suite, wallpaper};
pub use audio::sfx;
pub use formats::{export, godot_props, import, psd, rigasset};
pub use gfx::{gpu, screenfx, texgen};
#[cfg(feature = "m-engine")]
pub use lang::dap;
pub use lang::{ember, lint_worker, lsp, lsp_engine};
pub use platform::{blender_scripts, engine_command, ffmpeg, github_login, open_target, secret, update, winsetup};
pub use project::{auto_export, team, workspace};
pub use services::{csharp, server};
#[cfg(any(feature = "accesskit", test))]
pub use ui::a11y;
pub use ui::{forge_ui, theme};
pub use util::{geom, imgfmt};
pub mod blender;
#[path = "modules/rig2d/doc.rs"]
pub mod doc;
pub mod inject;
#[path = "modules/rig2d/import_types.rs"]
pub mod model;
pub mod modules;
pub mod project;
#[path = "modules/rig2d/runtime/mod.rs"]
pub mod rig;
pub use modules as tabs;
#[cfg(test)]
#[path = "../tests/unit/support/mod.rs"]
pub(crate) mod test_support;
pub mod util;
use eframe::wgpu;

pub fn shot(input: &str, out: &str) -> anyhow::Result<()> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster_block(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))?;
    println!("GPU: {} ({:?})", adapter.get_info().name, adapter.get_info().backend);
    let mut limits = wgpu::Limits::default();
    let al = adapter.limits();
    limits.max_texture_dimension_2d = al.max_texture_dimension_2d;
    limits.max_buffer_size = al.max_buffer_size;
    limits.max_storage_buffer_binding_size = al.max_storage_buffer_binding_size;
    let (device, queue) =
        pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() }))?;
    let g = gpu::Gpu { device, queue };
    let t = std::time::Instant::now();
    let imp = import::open(std::path::Path::new(input), &model::ImportOpts::default())?;
    let t_imp = t.elapsed();
    let doc = doc::Doc::from_import(&g, imp);
    let t_up = t.elapsed();
    let mut comp = gpu::Compositor::new(&g);
    comp.resize(doc.width, doc.height);
    let (w, h) = (doc.width as f32, doc.height as f32);
    let (list, _pose) = doc.draw_list(None, 0.0, false, &|p| [p[0] + w / 2.0, h / 2.0 - p[1]]);
    comp.compose(&list, [0.078, 0.067, 0.055], false);
    let px = comp.read_display();
    let t_all = t.elapsed();
    println!("import {:?} · upload {:?} · compose+readback {:?} ({} layers)", t_imp, t_up - t_imp, t_all - t_up, list.len());
    image::save_buffer(out, &px, doc.width, doc.height, image::ColorType::Rgba8)?;
    Ok(())
}
pub fn pollster_block<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VT)
    }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VT)) };
    let mut cx = Context::from_waker(&waker);
    let mut f = Box::pin(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

// Dev hooks (KILN_* variables, --shot, --probe, --auto-shot) only work under `cargo test` or a `--features dev`
// build; shipped builds ignore them. KILN_AUDIO and KILN_DATA_DIR are read directly and stay available.
pub fn dev_env(name: &str) -> Result<String, std::env::VarError> {
    if cfg!(any(test, feature = "dev")) { std::env::var(name) } else { Err(std::env::VarError::NotPresent) }
}

pub fn pl(text: String) -> String {
    if !text.contains("(s)") {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(i) = rest.find("(s)") {
        let (head, tail) = rest.split_at(i);
        out.push_str(head);
        rest = &tail[3..];
        if !head.ends_with(|c: char| c.is_alphabetic()) {
            out.push_str("(s)");
            continue;
        }
        let one = out.split_whitespace().rev().take(4).find(|w| w.chars().any(|c| c.is_ascii_digit())).is_some_and(|w| w == "1");
        if !one {
            out.push('s');
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[path = "../tests/unit/fx_script_lint.rs"]
mod fx_script_lint;
#[cfg(test)]
#[path = "../tests/unit/text_tests.rs"]
mod text_tests;
