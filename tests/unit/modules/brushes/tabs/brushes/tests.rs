use super::*;
use crate::gfx::brush::settings::{Dyn, K, SOURCES, TABLE};
#[test]
fn a_brush_saves_and_opens_as_a_kbrush() {
    let b = model::preset("Pencil");
    assert_eq!(Brush::from_zip(&b.to_zip()).as_ref(), Some(&b));
}

#[test]
fn no_setting_names_another_program() {
    let names = ["clip studio", "csp", "photoshop", "procreate", "(ps", "ps:", "krita"];
    let choices = TABLE.iter().flat_map(|s| if let K::C(o, _) = s.k { o } else { &[] }.iter().copied());
    let text = TABLE.iter().flat_map(|s| [s.label, s.help]).chain(choices).chain(crate::gfx::brush::settings::TEX_BLENDS.iter().copied());
    for t in text {
        let low = t.to_lowercase();
        assert!(!names.iter().any(|n| low.contains(n)), "names another program: {t}");
    }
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

/// The panel check only sees the first section of a fresh tab, without Kiln's theme. This opens every group and
/// the search, themed (solid scroll bars, Kiln's spacing), for a fresh brush and for brushes with every setting
/// changed.
#[test]
#[ignore = "slow: drives the tab headless, run by tools/test.sh window"]
fn every_settings_group_fits_its_panel() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = crate::modules::Shared::default();
    let mut bad = vec![];
    for (sw, sh) in [(1600.0f32, 900.0f32), (1280.0, 720.0)] {
        for (look, brush) in [
            ("fresh", None),
            ("all changed, high", Some(every_setting_changed(true))),
            ("all changed, low", Some(every_setting_changed(false))),
        ] {
            for i in 0..=panel::groups().count() {
                let mut tab = Brushes::fresh();
                if let Some(b) = &brush {
                    tab.set = vec![b.clone()];
                }
                let group = panel::groups().nth(i);
                match group {
                    Some(name) => tab.editor.go_to(name),
                    None => tab.editor.find("e"),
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
                let what = group.unwrap_or("search");
                for (x, over) in crate::theme::PANEL_OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).iter() {
                    bad.push(format!("{sw}x{sh} {what} ({look}): panel at x{x:.0} is {over:.1} px too wide"));
                }
            }
        }
    }
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_two_pictures_fill_a_narrow_panel_and_keep_their_shape_in_a_wide_one() {
    // The preview panel at 1024 by 700, and at 1600 by 900.
    let shown = |width: f32, room: f32| 2.0 * picture_h(width, room) as f32 * width / CW as f32;
    let (narrow, wide) = (shown(376.0, 480.0), shown(952.0, 680.0));
    assert!(narrow <= 480.0 && narrow > 480.0 - 2.0 * CH_STEP, "{narrow}");
    assert!(wide <= 680.0, "{wide}");
    // Never flatter than it was, however little room: the panel scrolls then.
    assert_eq!(picture_h(900.0, 0.0), CH_LEAST);
    assert_eq!(picture_h(0.0, 900.0), CH_MOST);
}
