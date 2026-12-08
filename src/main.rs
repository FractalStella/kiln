#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use eframe::wgpu;
use kiln_rs::{gfx::rig2d::model, import, shell, shot};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    // git runs Kiln as its merge driver for every merged file (kiln_merge::install_driver_once).
    if args.get(1).map(String::as_str) == Some(kiln_rs::modules::git::tabs::projects::kiln_merge::DRIVER_FLAG) {
        std::process::exit(kiln_rs::modules::git::tabs::projects::kiln_merge::run_driver(&args[2..]));
    }
    if cfg!(windows)
        && let Ok(exe) = std::env::current_exe()
        && kiln_rs::winsetup::handle(kiln_rs::winsetup::asked(&exe, &args), kiln_rs::update::VERSION)
    {
        return Ok(());
    }
    if cfg!(feature = "dev") && args.len() >= 4 && args[1] == "--shot" {
        return shot(&args[2], &args[3]);
    }
    if cfg!(feature = "dev") && args.len() >= 3 && args[1] == "--probe" {
        let t = std::time::Instant::now();
        let doc = import::open(std::path::Path::new(&args[2]), &model::ImportOpts::default())?;
        fn count(n: &[model::ImpNode], c: &mut [usize; 5]) {
            for x in n {
                match x {
                    model::ImpNode::Group { children, .. } => {
                        c[1] += 1;
                        count(children, c)
                    }
                    model::ImpNode::Layer { masks, clip_base, rgba, blend, .. } => {
                        c[0] += 1;
                        c[2] += masks.len();
                        c[3] += clip_base.is_some() as usize;
                        c[4] += rgba.len();
                        let _ = blend;
                    }
                }
            }
        }
        let mut c = [0usize; 5];
        count(&doc.nodes, &mut c);
        println!(
            "{}x{} · {} layers, {} groups, {} masks, {} clipped · {:.0} MB pixels · {:?}",
            doc.width,
            doc.height,
            c[0],
            c[1],
            c[2],
            c[3],
            c[4] as f64 / 1e6,
            t.elapsed()
        );
        for n in doc.notes.iter().take(5) {
            println!("note: {n}");
        }
        return Ok(());
    }
    let (mut open, mut auto, mut tab) = (None, None, None);
    let mut module = None;
    if args.len() >= 2 && args[1] == "--lsp" {
        let stdin = std::io::stdin();
        kiln_rs::lsp::serve(stdin.lock(), std::io::stdout());
        return Ok(());
    }
    #[cfg(feature = "m-engine")]
    if args.len() >= 2 && args[1] == "--dap" {
        kiln_rs::dap::serve(std::io::BufReader::new(std::io::stdin()), std::io::stdout());
        return Ok(());
    }
    if args.len() >= 2 && args[1] == "--serve" {
        let mut port = 8787u16;
        let mut data = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default().join(".local/share/kiln-server");
        let mut host = "0.0.0.0".to_string();
        let (mut certificate, mut key) = (None, None);
        let mut i = 2;
        while i < args.len() {
            match args[i].as_str() {
                "--port" if i + 1 < args.len() => {
                    port = args[i + 1].parse().unwrap_or(port);
                    i += 1;
                }
                "--data" if i + 1 < args.len() => {
                    data = args[i + 1].clone().into();
                    i += 1;
                }
                "--tls-cert" if i + 1 < args.len() => {
                    certificate = Some(std::path::PathBuf::from(&args[i + 1]));
                    i += 1;
                }
                "--tls-key" if i + 1 < args.len() => {
                    key = Some(std::path::PathBuf::from(&args[i + 1]));
                    i += 1;
                }
                "--host" if i + 1 < args.len() => {
                    host = args[i + 1].clone();
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
        return kiln_rs::server::serve(&format!("{host}:{port}"), &data, certificate.zip(key)).map_err(|e| anyhow::anyhow!(e));
    }
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--auto-shot" => {
                let p = it.next().map(std::path::PathBuf::from);
                if cfg!(feature = "dev") {
                    auto = p;
                }
            }
            "--tab" => tab = it.next().cloned(),
            "--module" => module = it.next().cloned(),
            _ => open = Some(std::path::PathBuf::from(a)),
        }
    }
    let test_mode = auto.is_some() || kiln_rs::dev_env("KILN_INPUT").is_ok();
    let data_dir = shell::data_dir(test_mode);
    shell::install_panic_hook(data_dir.clone().or_else(|| shell::data_dir(false)));
    let prefs = data_dir.as_deref().map(shell::Prefs::load).unwrap_or_default();
    let mut options = eframe::NativeOptions::default();
    let (size, pos) = shell::restore_geometry(&prefs);
    let mut vp = eframe::egui::ViewportBuilder::default().with_inner_size(size).with_title("Kiln").with_maximized(prefs.maximized);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/icons/kiln-256.png"))) {
        vp = vp.with_icon(std::sync::Arc::new(icon));
    }
    if let Some(p) = pos {
        vp = vp.with_position(p);
    }
    options.viewport = vp;
    options.persist_window = false;
    options.renderer = eframe::Renderer::Wgpu;
    let cfg = &mut options.wgpu_options;
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(c) = &mut cfg.wgpu_setup {
        c.power_preference = wgpu::PowerPreference::HighPerformance;
        c.device_descriptor = std::sync::Arc::new(|adapter| {
            let a = adapter.limits();
            wgpu::DeviceDescriptor {
                label: Some("kiln"),
                required_limits: wgpu::Limits {
                    max_texture_dimension_2d: a.max_texture_dimension_2d,
                    max_buffer_size: a.max_buffer_size,
                    max_storage_buffer_binding_size: a.max_storage_buffer_binding_size,
                    ..wgpu::Limits::default()
                },
                ..Default::default()
            }
        });
    }
    let r = eframe::run_native(
        "Kiln",
        options,
        Box::new(move |cc| Ok(Box::new(shell::Shell::new(cc, open.clone(), tab.clone(), module.clone(), auto.clone(), data_dir.clone())))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"));
    if let Err(e) = &r {
        eprintln!("{e}");
    }
    std::process::exit(if r.is_ok() { 0 } else { 1 })
}
