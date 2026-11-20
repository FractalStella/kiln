// no console window behind the app on Windows release builds
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! The Kiln program: starts the window. Everything else is in the engine library (`lib.rs`).
use eframe::wgpu;
use kiln_rs::{import, model, shell, shot, plugins};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if cfg!(feature = "dev") && args.len() >= 4 && args[1] == "--shot" { return shot(&args[2], &args[3]); }
    if cfg!(feature = "dev") && args.len() >= 3 && args[1] == "--probe" {
        let t = std::time::Instant::now();
        let doc = import::open(std::path::Path::new(&args[2]), &model::ImportOpts::default())?;
        fn count(n: &[model::ImpNode], c: &mut [usize; 5]) { for x in n { match x { model::ImpNode::Group { children, .. } => { c[1] += 1; count(children, c) } model::ImpNode::Layer { masks, clip_base, rgba, blend, .. } => { c[0] += 1; c[2] += masks.len(); c[3] += clip_base.is_some() as usize; c[4] += rgba.len(); let _ = blend; } } } }
        let mut c = [0usize; 5]; count(&doc.nodes, &mut c);
        println!("{}x{} · {} layers, {} groups, {} masks, {} clipped · {:.0} MB pixels · {:?}", doc.width, doc.height, c[0], c[1], c[2], c[3], c[4] as f64 / 1e6, t.elapsed());
        for n in doc.notes.iter().take(5) { println!("note: {n}"); }
        return Ok(());
    }
    // `--check-modules <dir>`: load every module file in a folder and list what each provides, without opening a window
    if args.len() >= 3 && args[1] == "--check-modules" {
        let mut n = 0; for e in std::fs::read_dir(&args[2])?.flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "so" || x == "dll") { match plugins::load(&p) { Ok(id) => { n += 1; println!("ok    {id:<9} {}", p.display()); } Err(e) => println!("FAIL  {}: {e}", p.display()) } } }
        let built: Vec<&str> = kiln_rs::suite::MODULES.iter().filter(|m| kiln_rs::suite::built(m.id)).map(|m| m.id).collect(); println!("{n} module files loaded; modules available: {}", built.join(" ")); return Ok(());
    }
    let (mut open, mut auto, mut tab) = (None, None, None); let mut module = None;
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() { match a.as_str() { "--auto-shot" => { let p = it.next().map(std::path::PathBuf::from); if cfg!(feature = "dev") { auto = p; } } "--tab" => tab = it.next().cloned(), "--module" => module = it.next().cloned(), _ => open = Some(std::path::PathBuf::from(a)) } }
    let test_mode = auto.is_some() || kiln_rs::dev_env("KILN_INPUT").is_ok();
    let data_dir = shell::data_dir(test_mode);
    shell::install_panic_hook(data_dir.clone().or_else(|| shell::data_dir(false)));
    // module files (Linux plugins build): load what is already downloaded; ones built for another version are fetched again later
    if let Some(d) = &data_dir { for (file, why) in plugins::load_all(d) { eprintln!("module {file}: {why}"); } }
    let prefs = data_dir.as_deref().map(shell::Prefs::load).unwrap_or_default();
    let mut options = eframe::NativeOptions::default();
    // window geometry comes only from our prefs (eframe's own window persistence is off so the two never fight)
    let (size, pos) = shell::restore_geometry(&prefs);
    let mut vp = eframe::egui::ViewportBuilder::default().with_inner_size(size).with_title("Kiln").with_maximized(prefs.maximized);
    // the Kiln logo on the taskbar / title bar (Windows and X11 take it from the window; the .exe also carries it, see build.rs)
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/kiln-256.png")) { vp = vp.with_icon(std::sync::Arc::new(icon)); }
    if let Some(p) = pos { vp = vp.with_position(p); }
    options.viewport = vp; options.persist_window = false;
    options.renderer = eframe::Renderer::Wgpu;
    let cfg = &mut options.wgpu_options;
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(c) = &mut cfg.wgpu_setup {
        c.power_preference = wgpu::PowerPreference::HighPerformance;
        // big skinned meshes / texture readbacks need more than the 256 MiB buffer / 128 MiB storage-binding defaults: take what the adapter offers
        c.device_descriptor = std::sync::Arc::new(|adapter| { let a = adapter.limits(); wgpu::DeviceDescriptor { label: Some("kiln"), required_limits: wgpu::Limits { max_texture_dimension_2d: a.max_texture_dimension_2d, max_buffer_size: a.max_buffer_size, max_storage_buffer_binding_size: a.max_storage_buffer_binding_size, ..wgpu::Limits::default() }, ..Default::default() } });
    }
    let r = eframe::run_native("Kiln", options, Box::new(move |cc| Ok(Box::new(shell::Shell::new(cc, open.clone(), tab.clone(), module.clone(), auto.clone(), data_dir.clone()))))).map_err(|e| anyhow::anyhow!("{e}"));
    // end the process right here: worker threads (audio, file watchers, exports) or a slow GPU / audio driver teardown must never keep an
    // invisible Kiln alive holding files open (Windows then refuses to delete the folders it used)
    if let Err(e) = &r { eprintln!("{e}"); }
    std::process::exit(if r.is_ok() { 0 } else { 1 })
}

