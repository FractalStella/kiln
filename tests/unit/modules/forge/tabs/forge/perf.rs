use super::*;
use crate::modules::Shared;
use std::time::Instant as Clock;

fn big_project(root: &Path, folders: usize, per: usize) -> PathBuf {
    let dir = root.join("Big");
    std::fs::create_dir_all(dir.join("scenes")).unwrap();
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(
        dir.join("project.godot"),
        "config_version=5\n[application]\nconfig/name=\"Big\"\nrun/main_scene=\"res://scenes/main.tscn\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("scenes/main.tscn"), "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n").unwrap();
    for f in 0..folders {
        let d = dir.join(format!("art/pack_{f:03}"));
        std::fs::create_dir_all(&d).unwrap();
        for i in 0..per {
            let ext = if i % 5 == 0 {
                "gd"
            } else if i % 7 == 0 {
                "tscn"
            } else {
                "png"
            };
            std::fs::write(d.join(format!("item_{i:04}.{ext}")), if ext == "png" { "x".to_string() } else { "extends Node\n".to_string() })
                .unwrap();
        }
    }
    dir
}

fn ms(t: Clock) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn perf_report() {
    let root = std::env::temp_dir().join(format!("kiln-perf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = big_project(&root, 200, 100);
    println!("project: {} files", 200 * 100 + 2);
    let mut engine: Engine = make();
    engine.proj = Some(dir.clone());
    engine.xf.x.gate.seen = Some(crate::workspace::current_folder());
    let t = Clock::now();
    engine.scan_files();
    println!("scan_files            {:8.1} ms   rows kept {}", ms(t), engine.files.len());
    let t = Clock::now();
    let snap = watch::snapshot(&dir);
    println!("watcher snapshot      {:8.1} ms   ({} entries, background thread, every 1 s)", ms(t), snap.len());
    let t = Clock::now();
    let rows = watch::scan_rows(&dir, &HashSet::new());
    println!("file list (async)     {:8.1} ms   ({} rows, background, only on change)", ms(t), rows.len());
    let t = Clock::now();
    let _ = forge::compute_heat(&dir);
    println!("compute_heat          {:8.1} ms   (was UI thread every 6 s, now background)", ms(t));
    let t = Clock::now();
    let _ = host::needs_import(&dir);
    println!("needs_import          {:8.1} ms", ms(t));
    let t = Clock::now();
    let _ = flags::scan(&dir);
    println!("flags::scan           {:8.1} ms", ms(t));
    let t = Clock::now();
    let _ = lean::report(&dir);
    println!("lean::report          {:8.1} ms", ms(t));
    let t = Clock::now();
    let _ = engine.library_entries_fresh_for_test(&dir);
    println!("library entries       {:8.1} ms", ms(t));
    let t = Clock::now();
    let _e2: Engine = make();
    println!("Engine::new           {:8.1} ms", ms(t));
    let t = Clock::now();
    let found = crate::modules::git::tabs::projects::godot_projects();
    println!("godot_projects scan   {:8.1} ms   ({} found, runs on the start screen)", ms(t), found.len());
    let t = Clock::now();
    let ctx0 = egui::Context::default();
    theme::apply(&ctx0);
    println!("theme::apply          {:8.1} ms", ms(t));
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut shared = Shared::default();
    for (label, station) in [("Home", forge::Station::Forge), ("Stage", forge::Station::Stage)] {
        engine.xf.station = station;
        let mut worst = 0.0f64;
        let mut total = 0.0f64;
        let frames = 60;
        for frame in 0..frames {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                time: Some(frame as f64 * 0.016),
                ..Default::default()
            };
            let t = Clock::now();
            let _ = crate::theme::run_headless(&ctx, input, |ui| {
                let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
                engine.ui(ui, &mut cx);
            });
            let d = ms(t);
            if frame > 2 {
                total += d;
                worst = worst.max(d);
            }
        }
        println!("frame {label:6}        avg {:6.2} ms   worst {:6.2} ms", total / (frames - 3) as f64, worst);
    }
    let _ = std::fs::remove_dir_all(&root);
}
