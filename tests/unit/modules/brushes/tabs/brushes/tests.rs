use super::*;
use crate::gfx::brush::settings::{Dyn, K, SOURCES};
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
/// A brush with every setting away from its default, so every row shows Back to default and every dynamics row its
/// second line. `high` puts numbers at the top of their range (the widest values), else near the bottom, where
/// logarithmic sliders show decimals.
fn every_setting_changed(high: bool) -> Brush {
    let mut b = model::preset("Inking pen");
    let every_source = SOURCES.iter().fold(0, |all, s| all | s.0);
    for s in TABLE {
        match s.k {
            K::N(lo, hi, def, _) => {
                let x = if high { hi } else { lo + (hi - lo) * 0.004 };
                b.vals.n.insert(s.id.into(), if (x - def).abs() > 1e-3 { x } else { (lo + hi) / 2.0 });
            }
            K::C(opts, def) => {
                b.vals.n.insert(s.id.into(), ((def as usize + 1) % opts.len()) as f32);
            }
            K::B(def) => {
                b.vals.n.insert(s.id.into(), if def { 0.0 } else { 1.0 });
            }
            K::D(..) => {
                b.vals.d.insert(
                    s.id.into(),
                    Dyn { src: every_source, min: 0.25, curve: 2.0, jitter: 0.75, reverse: false, mix: 1, ..Dyn::default() },
                );
            }
            K::Img(_) => {}
        }
    }
    b
}

/// The panel check only sees the first section of a fresh tab, without Kiln's theme. This opens every section and
/// the search, themed (solid scroll bars, Kiln's spacing), for a fresh brush and for brushes with every setting
/// changed.
#[test]
#[ignore = "slow: drives the tab headless, run by tools/test.sh window"]
fn every_settings_section_fits_its_panel() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = crate::modules::Shared::default();
    let mut bad = vec![];
    for (sw, sh) in [(1600.0f32, 900.0f32), (1280.0, 720.0)] {
        for (look, brush) in [
            ("fresh", None),
            ("all changed, high", Some(every_setting_changed(true))),
            ("all changed, low", Some(every_setting_changed(false))),
        ] {
            for i in 0..=SECTIONS.len() {
                let mut tab = Brushes::fresh();
                if let Some(b) = &brush {
                    tab.set = vec![b.clone()];
                }
                tab.section = i.min(SECTIONS.len() - 1);
                if i == SECTIONS.len() {
                    tab.search = "e".into();
                }
                let ctx = egui::Context::default();
                crate::theme::apply(&ctx);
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
                    bad.push(format!("{sw}x{sh} {what} ({look}): panel at x{x:.0} is {over:.1} px too wide"));
                }
            }
        }
    }
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
