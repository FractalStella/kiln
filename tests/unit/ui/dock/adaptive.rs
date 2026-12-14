use super::*;
use crate::theme::size;

#[test]
fn breakpoints_without_history_follow_the_mockup() {
    assert_eq!(fit_at(1920.0), Fit::Wide);
    assert_eq!(fit_at(1600.0), Fit::Wide);
    assert_eq!(fit_at(1599.0), Fit::Laptop);
    assert_eq!(fit_at(1366.0), Fit::Laptop);
    assert_eq!(fit_at(1200.0), Fit::Laptop);
    assert_eq!(fit_at(1199.0), Fit::Narrow);
    assert_eq!(fit_at(900.0), Fit::Narrow);
    assert_eq!(fit_for(1366.0, None), Fit::Laptop);
}

#[test]
fn hysteresis_keeps_the_layout_near_a_breakpoint() {
    for w in [1580.0, 1599.0, 1600.0, 1620.0] {
        assert_eq!(fit_for(w, Some(Fit::Laptop)), if w >= size::WIDE + size::BREAK_SLACK { Fit::Wide } else { Fit::Laptop }, "{w}");
    }
    assert_eq!(fit_for(size::WIDE + size::BREAK_SLACK, Some(Fit::Laptop)), Fit::Wide);
    assert_eq!(fit_for(size::WIDE - 1.0, Some(Fit::Wide)), Fit::Wide);
    assert_eq!(fit_for(size::WIDE - size::BREAK_SLACK, Some(Fit::Wide)), Fit::Wide);
    assert_eq!(fit_for(size::WIDE - size::BREAK_SLACK - 1.0, Some(Fit::Wide)), Fit::Laptop);
    assert_eq!(fit_for(size::LAPTOP - 1.0, Some(Fit::Laptop)), Fit::Laptop);
    assert_eq!(fit_for(size::LAPTOP - size::BREAK_SLACK - 1.0, Some(Fit::Laptop)), Fit::Narrow);
    assert_eq!(fit_for(size::LAPTOP + 1.0, Some(Fit::Narrow)), Fit::Narrow);
    assert_eq!(fit_for(size::LAPTOP + size::BREAK_SLACK, Some(Fit::Narrow)), Fit::Laptop);
}

#[test]
fn a_big_jump_skips_a_layout() {
    assert_eq!(fit_for(1920.0, Some(Fit::Narrow)), Fit::Wide);
    assert_eq!(fit_for(900.0, Some(Fit::Wide)), Fit::Narrow);
}

#[test]
fn a_slow_drag_across_a_breakpoint_changes_the_layout_once_each_way() {
    let mut fit = Some(Fit::Wide);
    let mut changes = 0;
    let mut w = 1700.0;
    let steps: Vec<f32> = (0..400).map(|i| if i % 2 == 0 { -3.0 } else { 2.0 }).collect();
    for s in steps {
        w += s;
        let now = fit_for(w, fit);
        if Some(now) != fit {
            changes += 1;
        }
        fit = Some(now);
    }
    assert_eq!(fit, Some(Fit::Laptop));
    assert_eq!(changes, 1);
}

fn need(width: f32, left: Option<f32>, right: Option<f32>) -> Need {
    Need { width, fixed: 48.0, left, right }
}

#[test]
fn wide_docks_both_sides() {
    let n = need(1920.0, Some(260.0), Some(260.0));
    let p = plan(Fit::Wide, n, false);
    assert_eq!(p.left, Side::Dock { width: 260.0, tabbed: false });
    assert_eq!(p.right, Side::Dock { width: 260.0, tabbed: false });
    assert!(p.work(&n) >= n.width * size::WORK_SHARE);
}

#[test]
fn laptop_tabs_the_right_dock_and_strips_the_left() {
    let p = plan(Fit::Laptop, need(1366.0, Some(260.0), Some(260.0)), false);
    assert_eq!(p.left, Side::Strip);
    assert_eq!(p.right, Side::Dock { width: 260.0, tabbed: true });
}

#[test]
fn narrow_shows_icon_strips_only() {
    let p = plan(Fit::Narrow, need(900.0, Some(260.0), Some(260.0)), false);
    assert_eq!((p.left, p.right), (Side::Strip, Side::Strip));
    assert_eq!(Side::Strip.width(), size::STRIP);
}

#[test]
fn a_side_with_no_panel_takes_no_room() {
    let p = plan(Fit::Wide, need(1920.0, None, Some(260.0)), false);
    assert_eq!(p.left, Side::Off);
    let p = plan(Fit::Narrow, need(900.0, None, None), false);
    assert_eq!((p.left, p.right), (Side::Off, Side::Off));
}

#[test]
fn the_work_area_never_drops_under_its_share() {
    let n = need(1700.0, Some(420.0), Some(520.0));
    let p = plan(Fit::Wide, n, false);
    assert_eq!(p.left, Side::Strip, "the left dock closes first");
    assert!(matches!(p.right, Side::Dock { .. }));
    assert!(p.work(&n) >= n.width * size::WORK_SHARE);
    let n = need(1600.0, Some(420.0), Some(840.0));
    let p = plan(Fit::Wide, n, false);
    assert_eq!((p.left, p.right), (Side::Strip, Side::Strip));
    let n = need(1250.0, Some(260.0), Some(520.0));
    let p = plan(Fit::Laptop, n, false);
    assert_eq!(p.right, Side::Strip);
    for w in [800.0, 900.0, 1200.0, 1366.0, 1600.0, 1920.0, 2560.0] {
        let n = need(w, Some(300.0), Some(560.0));
        let p = plan(fit_at(w), n, false);
        assert!(p.work(&n) >= w * size::WORK_SHARE, "{w}: {p:?}");
    }
}

#[test]
fn tab_hides_every_panel() {
    let n = need(1920.0, Some(260.0), Some(260.0));
    let p = plan(Fit::Wide, n, true);
    assert!(p.hidden);
    assert_eq!((p.left, p.right), (Side::Off, Side::Off));
    assert_eq!(p.work(&n), n.width - n.fixed);
}

#[test]
fn the_tokens_match_the_mockup() {
    assert_eq!((size::WIDE, size::LAPTOP, size::WORK_SHARE), (1600.0, 1200.0, 0.6));
    assert!(size::BREAK_SLACK > 0.0 && size::BREAK_SLACK < (size::WIDE - size::LAPTOP) / 2.0);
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
