#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use kiln_rs::{gfx::rig2d::model, import, shot};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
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
    // Used by tools/build_engine.sh and tools/build_templates.sh: Kiln's logo in place of Godot's default pictures.
    #[cfg(feature = "m-engine")]
    if args.len() >= 3 && args[1] == "--brand-godot" {
        let done = kiln_rs::modules::forge::branding::brand(std::path::Path::new(&args[2]))?;
        println!("Kiln logo written to {} Godot pictures", done.len());
        return Ok(());
    }
    if args.get(1).map(String::as_str) == Some(kiln_rs::lang::dot_ember::SERVER_FLAG) {
        return kiln_rs::lang::dot_ember::serve().map_err(|why| anyhow::anyhow!(why));
    }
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
    // Opening the window is `crates/kiln/src/start.rs` now. What is above waits for its module or for the installer.
    // When the window is closed, the last debug session has to end:
    kiln_rs::lang::dap_client::wait_ended();
    Ok(())
}
