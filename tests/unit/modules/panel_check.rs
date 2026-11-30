#[test]
#[ignore]
fn panel_overflow() {
    use eframe::egui;
    let (gpu, rs) = crate::test_support::gpu::headless();
    for (engine, (sw, sh)) in [(0u8, (1600.0f32, 900.0f32)), (1, (1600.0, 900.0)), (0, (1280.0, 720.0))] {
        crate::unity::set_engine(engine);
        for i in 0..crate::shell::n_tabs() {
            let mut tab = crate::shell::make_tab(i, &gpu, &rs);
            let mut shared = super::Shared::default();
            let title = tab.title();
            for stage in ["empty", "sample"] {
                if stage == "sample" && engine != 0 {
                    continue;
                }
                if stage == "sample" {
                    let mut cx = super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.test_scenario(&mut cx))).is_err() {
                        println!("{title}: sample content panicked, skipped");
                        continue;
                    }
                }
                let ctx = egui::Context::default();
                crate::theme::PANEL_OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).clear();
                for f in 0..6 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(sw, sh))),
                        time: Some(f as f64 * 0.016),
                        ..Default::default()
                    };
                    let out = crate::theme::run_headless(&ctx, input, |ui| {
                        let mut cx = super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
                        tab.ui(ui, &mut cx);
                    });
                    if f == 5 {
                        for c in &out.shapes {
                            if let egui::Shape::Text(t) = &c.shape {
                                let over = t.visual_bounding_rect().max.x - c.clip_rect.max.x;
                                if over > 1.0 {
                                    println!(
                                        "CUT {sw} {title} [{stage}] x{:.0} y{:.0} {over:.0}px: {:?}",
                                        c.clip_rect.min.x,
                                        t.pos.y,
                                        t.galley.text().chars().take(40).collect::<String>()
                                    );
                                }
                            }
                        }
                    }
                }
                let mut seen: Vec<(i32, i32)> = crate::theme::PANEL_OVERFLOW
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .map(|(x, o)| (*x as i32, *o as i32))
                    .collect();
                seen.sort();
                seen.dedup();
                for (x, o) in seen {
                    println!(
                        "OVERFLOW {sw} engine {engine} {title} [{stage}] {} panel: {o}px too wide",
                        if (x as f32) < sw / 2.0 { "left" } else { "right" }
                    );
                }
            }
        }
    }
    println!("panel check done");
}
