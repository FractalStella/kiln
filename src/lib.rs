//! Kiln's engine: everything except `main`. Built as a normal library for the all-in-one program, and as a shared library that
//! module files (`modules/*`) link against when modules are downloaded separately (see `plugins.rs`).
// Internal helpers kept for scripted checks and upcoming features are not all reachable from the app.
#![allow(dead_code)]
// no console window behind the app on Windows release builds
pub mod doc;
pub mod inject;
pub mod shell;
pub mod suite;
pub mod hearth;
pub mod home;
pub mod tabs;
pub mod theme;
pub mod texgen;
pub mod export;
pub mod psd;
pub mod rigasset;
pub mod gpu;
pub mod import;
pub mod model;
pub mod project;
pub mod rig;
pub mod screenfx;
pub mod sfx;
pub mod unity;
pub mod update;
pub mod plugins;
pub mod ffmpeg;
use eframe::wgpu;

/// Headless render of a document to a PNG — used for testing (`--shot in.clip out.png`).
pub fn shot(input: &str, out: &str) -> anyhow::Result<()> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster_block(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() }))?;
    println!("GPU: {} ({:?})", adapter.get_info().name, adapter.get_info().backend);
    let mut limits = wgpu::Limits::default(); let al = adapter.limits(); limits.max_texture_dimension_2d = al.max_texture_dimension_2d; limits.max_buffer_size = al.max_buffer_size; limits.max_storage_buffer_binding_size = al.max_storage_buffer_binding_size;
    let (device, queue) = pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() }))?;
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
    fn noop(_: *const ()) {} fn clone(_: *const ()) -> RawWaker { RawWaker::new(std::ptr::null(), &VT) }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VT)) }; let mut cx = Context::from_waker(&waker);
    let mut f = Box::pin(f);
    loop { if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return v; } std::thread::yield_now(); }
}

/// Test and scripting hooks (KILN_* variables). Only cargo test and `--features dev` builds read them, so a shipped build ignores them.
pub fn dev_env(name: &str) -> Result<String, std::env::VarError> { if cfg!(any(test, feature = "dev")) { std::env::var(name) } else { Err(std::env::VarError::NotPresent) } }
pub fn dev_env_os(name: &str) -> Option<std::ffi::OsString> { if cfg!(any(test, feature = "dev")) { std::env::var_os(name) } else { None } }

/// Resolves "3 key(s)" to "3 keys" and "1 key(s)" to "1 key" in a message: the count is the nearest number within the three words before.
pub fn pl(text: String) -> String {
    if !text.contains("(s)") { return text; }
    let mut out = String::with_capacity(text.len()); let mut rest = text.as_str();
    while let Some(i) = rest.find("(s)") {
        let (head, tail) = rest.split_at(i); out.push_str(head); rest = &tail[3..];
        if !head.ends_with(|c: char| c.is_alphabetic()) { out.push_str("(s)"); continue; }
        let one = out.split_whitespace().rev().take(4).find(|w| w.chars().any(|c| c.is_ascii_digit())).is_some_and(|w| w == "1");
        if !one { out.push('s'); }
    }
    out.push_str(rest); out
}

#[cfg(test)] mod text_tests {
    #[test] fn plurals() { assert_eq!(super::pl("1 key(s) selected".into()), "1 key selected"); assert_eq!(super::pl("3 key(s)".into()), "3 keys"); assert_eq!(super::pl("Imported 1 image(s) and 2 other file(s)".into()), "Imported 1 image and 2 other files"); assert_eq!(super::pl("tail (s)".into()), "tail (s)"); assert_eq!(super::pl("1 option layer(s) to 11 bone(s)".into()), "1 option layer to 11 bones"); }
}
