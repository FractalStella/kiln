use super::*;
use egui_kittest::kittest::Queryable;

#[test]
fn the_scale_is_kept_between_90_and_150_percent() {
    assert_eq!(clamp_scale(0.5), 0.9);
    assert_eq!(clamp_scale(2.0), 1.5);
    assert_eq!(clamp_scale(1.25), 1.25);
    assert_eq!(clamp_scale(f32::NAN), 1.0);
}

#[test]
fn the_default_visuals_use_the_focus_ring_width() {
    let ctx = egui::Context::default();
    apply(&ctx);
    assert_eq!(ctx.global_style().visuals.selection.stroke.width, FOCUS_RING_WIDTH);
}

fn card(kind: StateKind, buttons: &'static [&'static str], at_scale: f32) -> egui_kittest::Harness<'static> {
    let mut h = egui_kittest::Harness::builder()
        .with_size(vec2(600.0, 400.0))
        .with_context_setup(move |c| {
            apply(c);
            c.set_zoom_factor(at_scale);
        })
        .build_ui(move |ui| {
            let r = ui.max_rect();
            state_card(ui, r, kind, "", "Something happened", "What to do next.", buttons, "A note", "");
        });
    h.run();
    h
}

#[test]
fn every_state_shows_its_title_and_buttons_inside_the_panel_at_every_scale() {
    for kind in [StateKind::Empty, StateKind::Error, StateKind::Offline, StateKind::Missing] {
        for scale in [UI_SCALE_MIN, 1.0, UI_SCALE_MAX] {
            let h = card(kind, &["Try again", "Leave blank"], scale);
            let panel = vec2(600.0, 400.0);
            for l in ["Something happened", "Try again", "Leave blank", "A note"] {
                let r = h.get_by_label(l).rect();
                assert!(r.min.x >= 0.0 && r.min.y >= 0.0 && r.max.x <= panel.x && r.max.y <= panel.y, "{kind:?} {scale} {l}: {r:?}");
            }
        }
    }
}

#[test]
fn the_primary_button_of_a_state_is_clickable() {
    let mut hit = false;
    let mut h = egui_kittest::Harness::builder().with_size(vec2(600.0, 400.0)).with_context_setup(|c| apply(c)).build_ui(|ui| {
        let r = ui.max_rect();
        hit |= missing_file_state(ui, r, "fox_run.png", "Level uses it in 3 places.", "art/fox_run.png") == Some(0);
    });
    h.run();
    h.get_by_label("Find file…").click();
    h.run();
    drop(h);
    assert!(hit);
}

#[test]
fn loading_reports_cancel() {
    let mut cancelled = false;
    let mut h = egui_kittest::Harness::builder().with_size(vec2(500.0, 300.0)).with_context_setup(|c| apply(c)).build_ui(|ui| {
        cancelled |= loading_state(ui, "Reading project", "212 of 340 files", Some(0.6), 6);
    });
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    drop(h);
    assert!(cancelled);
}

#[test]
fn the_kinds_have_their_own_symbols_and_inks() {
    let kinds = [StateKind::Empty, StateKind::Loading, StateKind::Error, StateKind::Offline, StateKind::Missing];
    for (i, a) in kinds.iter().enumerate() {
        for b in &kinds[i + 1..] {
            assert_ne!(a.glyph(), b.glyph());
            assert_ne!(a.ink(), b.ink());
        }
    }
}
