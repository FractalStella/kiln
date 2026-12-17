use super::*;
use crate::theme::size;

fn need(width: f32, left: Option<f32>, right: Option<f32>) -> Need {
    Need { width, fixed: 48.0, left, right, left_min: 240.0, right_min: 240.0 }
}

#[test]
fn room_enough_docks_both_sides_at_their_width() {
    let n = need(1920.0, Some(260.0), Some(260.0));
    let p = plan(Fit::Auto, n, false);
    assert_eq!(p.left, Side::Dock { width: 260.0 });
    assert_eq!(p.right, Side::Dock { width: 260.0 });
    assert!(p.work(&n) >= n.width * size::WORK_SHARE);
}

#[test]
fn docks_narrow_before_they_fold() {
    // 1366 - 48 = 1318; the work area wants 820, so 498 for two docks that want 520: both narrow a little.
    let n = need(1366.0, Some(260.0), Some(260.0));
    let p = plan(Fit::Auto, n, false);
    let (Side::Dock { width: l }, Side::Dock { width: r }) = (p.left, p.right) else { panic!("{p:?}") };
    assert!(l < 260.0 && r < 260.0 && l >= 240.0 && r >= 240.0);
    assert!((p.work(&n) - n.width * size::WORK_SHARE).abs() < 0.01);
}

#[test]
fn icon_strips_show_icon_strips_only() {
    let p = plan(Fit::Strips, need(1920.0, Some(260.0), Some(260.0)), false);
    assert_eq!((p.left, p.right), (Side::Strip, Side::Strip));
    assert_eq!(Side::Strip.width(), size::STRIP);
}

#[test]
fn a_side_with_no_panel_takes_no_room() {
    let p = plan(Fit::Auto, need(1920.0, None, Some(260.0)), false);
    assert_eq!(p.left, Side::Off);
    let p = plan(Fit::Strips, need(900.0, None, None), false);
    assert_eq!((p.left, p.right), (Side::Off, Side::Off));
}

#[test]
fn the_work_area_never_drops_under_its_share() {
    // Narrowing both to 240 is not enough here (472 px for two docks): the left folds first.
    let n = need(1300.0, Some(420.0), Some(520.0));
    let p = plan(Fit::Auto, n, false);
    assert_eq!(p.left, Side::Strip, "the left dock folds first");
    assert!(matches!(p.right, Side::Dock { .. }));
    assert!(p.work(&n) >= n.width * size::WORK_SHARE - 0.5);
    let n = need(800.0, Some(300.0), Some(300.0));
    assert_eq!(plan(Fit::Auto, n, false).right, Side::Strip);
    // Any window width, not a few breakpoints.
    for w in (700..2800).step_by(37).map(|w| w as f32) {
        let n = need(w, Some(300.0), Some(560.0));
        let p = plan(Fit::Auto, n, false);
        assert!(p.work(&n) >= w * size::WORK_SHARE - 0.5, "{w}: {p:?}");
    }
}

#[test]
fn docks_never_fold_when_picked() {
    let n = need(800.0, Some(300.0), Some(300.0));
    let p = plan(Fit::Docks, n, false);
    assert_eq!((p.left, p.right), (Side::Dock { width: 240.0 }, Side::Dock { width: 240.0 }));
}

#[test]
fn tab_hides_every_panel() {
    let n = need(1920.0, Some(260.0), Some(260.0));
    let p = plan(Fit::Auto, n, true);
    assert!(p.hidden);
    assert_eq!((p.left, p.right), (Side::Off, Side::Off));
    assert_eq!(p.work(&n), n.width - n.fixed);
}

#[test]
fn the_work_share_matches_the_mockup() {
    assert_eq!(size::WORK_SHARE, 0.6);
}

#[test]
fn tab_with_nothing_focused_flips_hidden() {
    let ctx = egui::Context::default();
    let mut flips = Vec::new();
    for _ in 0..2 {
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let _ = ctx.run_ui(input, |ui| flips.push(tab_hides(ui.ctx())));
    }
    assert_eq!(flips, vec![true, false]);
}
