use super::*;
#[test]
fn exports_every_format() {
    let set: Vec<Brush> = PRESETS.iter().map(|p| model::preset(p)).collect();
    for b in &set {
        assert!(procreate::brush(b).starts_with(b"PK"));
        assert!(sut::write(b).unwrap().starts_with(b"SQLite"));
    }
    assert!(procreate::brushset("Test", &set).starts_with(b"PK"));
    assert_eq!(&abr::write(&set)[..4], &[0, 6, 0, 2]);
    let b = &set[1];
    assert_eq!(Brush::from_zip(&b.to_zip()).as_ref(), Some(b));
}
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn dump_exports() {
    let Ok(d) = std::env::var("KILN_BRUSH_DUMP") else { return };
    let d = std::path::PathBuf::from(d);
    let set: Vec<Brush> = PRESETS.iter().map(|p| model::preset(p)).collect();
    std::fs::write(d.join("pencil.brush"), procreate::brush(&set[1])).unwrap();
    std::fs::write(d.join("set.brushset"), procreate::brushset("Set", &set)).unwrap();
    std::fs::write(d.join("set.abr"), abr::write(&set)).unwrap();
    std::fs::write(d.join("pen.sut"), sut::write(&set[0]).unwrap()).unwrap();
}
/// The panel check only sees the first section of a fresh tab; this opens every section, for a fresh brush and for
/// changed ones (their rows grow a "Back to default" button), and searches everything at once.
#[test]
#[ignore = "slow: drives the tab headless, run by tools/test.sh window"]
fn every_settings_section_fits_its_panel() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = crate::modules::Shared::default();
    let mut bad = vec![];
    for (sw, sh) in [(1600.0f32, 900.0f32), (1280.0, 720.0)] {
        for changed in [false, true] {
            for i in 0..=SECTIONS.len() {
                let mut tab = Brushes::fresh();
                if changed {
                    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
                    tab.test_scenario(&mut cx);
                }
                tab.section = i.min(SECTIONS.len() - 1);
                if i == SECTIONS.len() {
                    tab.search = "e".into();
                }
                let ctx = egui::Context::default();
                crate::theme::PANEL_OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).clear();
                for f in 0..6 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(sw, sh))),
                        time: Some(f as f64 * 0.016),
                        ..Default::default()
                    };
                    crate::theme::run_headless(&ctx, input, |ui| {
                        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
                        tab.ui(ui, &mut cx);
                    });
                }
                let what = if i == SECTIONS.len() { "search" } else { SECTIONS[i] };
                for (x, over) in crate::theme::PANEL_OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).iter() {
                    bad.push(format!("{sw}x{sh} {what} (changed: {changed}): panel at x{x:.0} is {over:.1} px too wide"));
                }
            }
        }
    }
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
