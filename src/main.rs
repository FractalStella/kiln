// Internal helpers kept for scripted checks and upcoming features are not all reachable from the app.
#![allow(dead_code)]
// no console window behind the app on Windows release builds
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod doc;
mod inject;
mod shell;
mod tabs;
mod theme;
mod texgen;
mod export;
mod gpu;
mod import;
mod model;
mod project;
mod rig;
mod screenfx;
mod sfx;
mod unity;
mod update;
use eframe::wgpu;

/// Headless render of a document to a PNG — used for testing (`--shot in.clip out.png`).
fn shot(input: &str, out: &str) -> anyhow::Result<()> {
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
fn pollster_block<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {} fn clone(_: *const ()) -> RawWaker { RawWaker::new(std::ptr::null(), &VT) }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VT)) }; let mut cx = Context::from_waker(&waker);
    let mut f = Box::pin(f);
    loop { if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return v; } std::thread::yield_now(); }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 4 && args[1] == "--shot" { return shot(&args[2], &args[3]); }
    if args.len() >= 3 && args[1] == "--probe" {
        let t = std::time::Instant::now();
        let doc = import::open(std::path::Path::new(&args[2]), &model::ImportOpts::default())?;
        fn count(n: &[model::ImpNode], c: &mut [usize; 5]) { for x in n { match x { model::ImpNode::Group { children, .. } => { c[1] += 1; count(children, c) } model::ImpNode::Layer { masks, clip_base, rgba, blend, .. } => { c[0] += 1; c[2] += masks.len(); c[3] += clip_base.is_some() as usize; c[4] += rgba.len(); let _ = blend; } } } }
        let mut c = [0usize; 5]; count(&doc.nodes, &mut c);
        println!("{}x{} · {} layers, {} groups, {} masks, {} clipped · {:.0} MB pixels · {:?}", doc.width, doc.height, c[0], c[1], c[2], c[3], c[4] as f64 / 1e6, t.elapsed());
        for n in doc.notes.iter().take(5) { println!("note: {n}"); }
        return Ok(());
    }
    let (mut open, mut auto, mut tab) = (None, None, None);
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() { match a.as_str() { "--auto-shot" => auto = it.next().map(std::path::PathBuf::from), "--tab" => tab = it.next().cloned(), _ => open = Some(std::path::PathBuf::from(a)) } }
    let test_mode = auto.is_some() || std::env::var("KILN_INPUT").is_ok();
    let data_dir = shell::data_dir(test_mode);
    shell::install_panic_hook(data_dir.clone().or_else(|| shell::data_dir(false)));
    let prefs = data_dir.as_deref().map(shell::Prefs::load).unwrap_or_default();
    let mut options = eframe::NativeOptions::default();
    // window geometry comes only from our prefs (eframe's own window persistence is off so the two never fight)
    let (size, pos) = shell::restore_geometry(&prefs);
    let mut vp = eframe::egui::ViewportBuilder::default().with_inner_size(size).with_title("Kiln").with_maximized(prefs.maximized);
    if let Some(p) = pos { vp = vp.with_position(p); }
    options.viewport = vp; options.persist_window = false;
    options.renderer = eframe::Renderer::Wgpu;
    let cfg = &mut options.wgpu_options;
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(c) = &mut cfg.wgpu_setup {
        c.power_preference = wgpu::PowerPreference::HighPerformance;
        // big skinned meshes / texture readbacks need more than the 256 MiB buffer / 128 MiB storage-binding defaults: take what the adapter offers
        c.device_descriptor = std::sync::Arc::new(|adapter| { let a = adapter.limits(); wgpu::DeviceDescriptor { label: Some("kiln"), required_limits: wgpu::Limits { max_texture_dimension_2d: a.max_texture_dimension_2d, max_buffer_size: a.max_buffer_size, max_storage_buffer_binding_size: a.max_storage_buffer_binding_size, ..wgpu::Limits::default() }, ..Default::default() } });
    }
    eframe::run_native("Kiln", options, Box::new(move |cc| Ok(Box::new(shell::Shell::new(cc, open.clone(), tab.clone(), auto.clone(), data_dir.clone()))))).map_err(|e| anyhow::anyhow!("{e}"))
}
