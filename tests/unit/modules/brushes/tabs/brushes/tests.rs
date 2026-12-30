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

#[test]
fn undo_covers_the_brushes_and_nothing_else() {
    let mut b = Brushes::fresh();
    b.set.push(model::preset("Chalk"));
    b.keep_step();
    b.info = SetInfo { cur: 1, main: [1, 2, 3], ..b.info.clone() };
    b.playing = false;
    b.keep_step();
    assert_eq!(b.undo.next(&b.set, false, |_, _| String::new()), UndoNext::Step("add brush".into()));
    b.set[1].name = "Soft chalk".into();
    assert!(b.undo_step(false));
    assert_eq!((b.set[1].name.as_str(), b.info.cur, b.playing), ("Chalk", 1, false));
    b.undo_step(false);
    assert_eq!((b.set.len(), b.info.cur, b.info.main), (1, 0, [1, 2, 3]));
}

#[test]
fn a_file_that_cannot_be_read_adds_nothing_and_moves_nowhere() {
    let dir = tempfile::tempdir().unwrap();
    let (good, bad) = (dir.path().join("a.kbrush"), dir.path().join("b.kbrush"));
    std::fs::write(&good, model::preset("Pencil").to_zip()).unwrap();
    std::fs::write(&bad, b"not a brush").unwrap();
    let mut b = Brushes::fresh();
    b.set.push(model::preset("Chalk"));
    b.take_files(read_files(&[bad.clone(), dir.path().join("gone.kbrush")]));
    assert_eq!((b.set.len(), b.info.cur), (2, 0));
    b.take_files(read_files(&[good.clone(), bad]));
    assert_eq!((b.set.len(), b.info.cur), (3, 2));
    // Again: it is there already.
    b.info.cur = 0;
    b.take_files(read_files(&[good]));
    assert_eq!((b.set.len(), b.info.cur), (3, 2));
}

#[test]
fn save_all_leaves_the_starting_brush_and_what_my_brushes_has() {
    let (chalk, pencil) = (model::preset("Chalk"), model::preset("Pencil"));
    let mut changed_in_paint = pencil.clone();
    changed_in_paint.name = "My pencil".into();
    let set = [model::preset("Inking pen"), chalk.clone(), pencil];
    assert_eq!(new_ones(&set, &[(Default::default(), changed_in_paint)]), [chalk]);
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
    let sizes = [(1600.0f32, 900.0f32), (1280.0, 720.0)];
    for (density, (sw, sh)) in crate::theme::DENSITIES.iter().flat_map(|d| sizes.map(|size| (d, size))) {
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
                crate::theme::set_density(&ctx, density.0);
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
                    bad.push(format!("{} {sw}x{sh} {what} ({look}): panel at x{x:.0} is {over:.1} px too wide", density.1));
                }
            }
        }
    }
    crate::theme::set_density(&egui::Context::default(), 0);
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
