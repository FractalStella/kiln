use super::*;
use crate::theme::size;
use egui::{Rect, pos2, vec2};

const TABS: [PanelTab<'static>; 2] = [
    PanelTab { glyph: "layers", name: "Layers", colour: crate::theme::GROUP_6 },
    PanelTab { glyph: "undo", name: "History", colour: crate::theme::GROUP_7 },
];

fn spec(control_rows: usize, footer: bool) -> PanelSpec<'static> {
    PanelSpec { id: "test", tabs: &TABS, active: 0, menu: true, fold: true, control_rows, footer }
}

fn frame() -> Rect {
    Rect::from_min_size(pos2(100.0, 50.0), vec2(300.0, 500.0))
}

#[test]
fn the_header_is_28_px_and_spans_the_frame() {
    let r = layout(frame(), &spec(0, false), &[40.0, 50.0], false);
    assert_eq!(r.header, Rect::from_min_size(pos2(100.0, 50.0), vec2(300.0, size::HEADER)));
    assert_eq!(size::HEADER, 28.0);
}

#[test]
fn fold_sits_at_the_right_edge_and_menu_before_it() {
    let r = layout(frame(), &spec(0, false), &[40.0, 50.0], false);
    let (fold, menu) = (r.fold.unwrap(), r.menu.unwrap());
    assert_eq!(fold.right(), 400.0 - size::INSET);
    assert_eq!(menu.right(), fold.left() - size::GAP_S);
    assert_eq!(fold.size(), vec2(size::CONTROL, size::CONTROL));
    assert!((fold.center().y - r.header.center().y).abs() < 0.01);
}

#[test]
fn tabs_start_at_the_inset_and_never_reach_the_buttons() {
    let r = layout(frame(), &spec(0, false), &[40.0, 50.0], false);
    assert_eq!(r.tabs[0].left(), 100.0 + size::INSET);
    assert_eq!(r.tabs[0].width(), tab_width(40.0));
    assert_eq!(r.tabs[1].left(), r.tabs[0].right() + size::GAP_M);
    let narrow = layout(Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 300.0)), &spec(0, false), &[80.0, 80.0], false);
    let menu = narrow.menu.unwrap();
    assert!(narrow.tabs.iter().all(|t| t.right() <= menu.left()), "{narrow:?}");
}

#[test]
fn tabs_that_do_not_fit_keep_only_their_icon_and_the_shown_one_its_name() {
    let r = layout(Rect::from_min_size(pos2(0.0, 0.0), vec2(260.0, 300.0)), &spec(0, false), &[90.0, 90.0], false);
    assert_eq!(r.tabs[0].width(), tab_width(90.0));
    assert_eq!(r.tabs[1].width(), icon_tab_width());
}

#[test]
fn the_body_fills_the_frame_between_header_controls_and_footer() {
    let r = layout(frame(), &spec(2, true), &[40.0, 50.0], false);
    let controls = r.controls.unwrap();
    let footer = r.footer.unwrap();
    assert_eq!(controls.top(), r.header.bottom() + size::GAP_S);
    assert_eq!(controls.height(), 2.0 * size::CONTROL + size::GAP_S);
    assert_eq!(footer.height(), size::FOOTER);
    assert_eq!(footer.bottom(), 550.0);
    assert_eq!(r.body.top(), controls.bottom() + size::GAP_S);
    assert_eq!(r.body.bottom(), footer.top());
    assert_eq!(r.body.left(), 100.0 + size::INSET);
    assert_eq!(r.body.right(), 400.0 - size::INSET);
}

#[test]
fn the_body_grows_with_its_panel() {
    let small = layout(frame(), &spec(0, false), &[40.0], false);
    let tall = layout(Rect::from_min_size(pos2(100.0, 50.0), vec2(300.0, 800.0)), &spec(0, false), &[40.0], false);
    assert_eq!(tall.body.height() - small.body.height(), 300.0);
    assert_eq!(small.body.bottom(), 550.0 - size::INSET);
}

#[test]
fn a_folded_panel_shows_only_its_header() {
    let r = layout(frame(), &spec(2, true), &[40.0, 50.0], true);
    assert_eq!(r.body.height(), 0.0);
    assert!(r.controls.is_none() && r.footer.is_none());
    assert_eq!(folded_height(), size::HEADER + size::SPLIT);
}

#[test]
fn a_tiny_frame_never_gives_inverted_rectangles() {
    let r = layout(Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0)), &spec(3, true), &[200.0, 200.0], false);
    for rect in [r.header, r.body].into_iter().chain(r.tabs.iter().copied()).chain(r.controls).chain(r.footer) {
        assert!(rect.width() >= 0.0 && rect.height() >= 0.0, "{rect:?}");
    }
}

#[test]
fn strip_buttons_stack_from_the_top_one_tool_button_each() {
    let strip = Rect::from_min_size(pos2(0.0, 100.0), vec2(size::STRIP, 600.0));
    let s = strip_slots(strip, 3);
    assert_eq!(s.len(), 3);
    assert_eq!(s[0].top(), 100.0 + size::GAP_S);
    assert_eq!(s[1].top(), s[0].bottom() + size::GAP_S);
    assert!(s.iter().all(|r| r.size() == vec2(size::TOOL_BUTTON, size::TOOL_BUTTON) && strip.contains_rect(*r)));
}

#[test]
fn a_card_opens_beside_its_strip_toward_the_work_and_stays_on_screen() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0));
    let left = Rect::from_min_size(pos2(4.0, 50.0), vec2(32.0, 32.0));
    let c = card_rect(left, true, screen);
    assert_eq!(c.left(), left.right() + size::GAP_S);
    assert_eq!(c.size(), vec2(size::CARD_W, size::CARD_H));
    let right = Rect::from_min_size(pos2(864.0, 500.0), vec2(32.0, 32.0));
    let c = card_rect(right, false, screen);
    assert_eq!(c.right(), right.left() - size::GAP_S);
    assert!(screen.contains_rect(c), "{c:?}");
    let tiny = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 150.0));
    assert!(tiny.contains_rect(card_rect(left, true, tiny)));
}

#[test]
fn a_strip_click_opens_a_card_and_a_second_click_closes_it() {
    let mut s = CardState::default();
    s.toggle(1);
    assert_eq!(s.open, Some(1));
    s.pinned = true;
    s.toggle(2);
    assert_eq!(s, CardState { open: Some(2), pinned: true });
    s.toggle(2);
    assert_eq!(s, CardState::default());
}

#[test]
fn a_tab_count_adds_its_width_and_gaps_and_no_count_adds_nothing() {
    assert_eq!(count_width(0.0), 0.0);
    assert_eq!(count_width(10.0), size::GAP_S + 10.0 + size::GAP_M);
}

#[test]
fn every_dock_token_orders_min_default_max() {
    for d in [size::DOCK_NARROW, size::DOCK_MEDIUM, size::DOCK_WIDE, size::DOCK_CARD, size::DOCK_BOTTOM] {
        assert!(d.min <= d.default && d.default <= d.max, "{d:?}");
    }
}

#[test]
fn dragging_a_tab_reports_the_drag_and_its_end() {
    use egui_kittest::Harness;
    let mut seen = (false, false);
    let mut h = Harness::builder().with_size(vec2(400.0, 300.0)).with_step_dt(0.02).build_ui_state(
        |ui, seen: &mut (bool, bool)| {
            crate::theme::apply(ui.ctx());
            egui::Panel::top("t").frame(crate::theme::flush_dock()).show(ui, |ui| {
                let out = show(ui, &spec(0, false), Parts::default(), |_| {});
                if let Some(d) = out.drag {
                    seen.0 |= d.dragged();
                    seen.1 |= d.drag_stopped();
                }
            });
        },
        seen,
    );
    h.run_steps(3);
    let from = pos2(40.0, 14.0);
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for dx in [10.0, 30.0, 60.0] {
        h.hover_at(from + vec2(dx, 80.0));
        h.run_steps(1);
    }
    h.drop_at(from + vec2(60.0, 80.0));
    h.run_steps(2);
    assert_eq!(*h.state(), (true, true));
    seen = *h.state();
    let _ = seen;
}

#[test]
fn a_drop_docks_to_the_zone_it_lands_in_and_floats_elsewhere() {
    use super::movable::{clamp_float, zone_at, zones};
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 600.0));
    assert_eq!(zone_at(area, pos2(10.0, 300.0)), Some(Edge::Left));
    assert_eq!(zone_at(area, pos2(990.0, 300.0)), Some(Edge::Right));
    assert_eq!(zone_at(area, pos2(500.0, 590.0)), Some(Edge::Bottom));
    assert_eq!(zone_at(area, pos2(500.0, 300.0)), None);
    for (_, r) in zones(area) {
        assert!(area.contains_rect(r));
    }
    let p = clamp_float(pos2(5000.0, -40.0), area);
    assert!(area.contains(p), "{p:?}");
}

#[test]
fn dragging_a_strip_icon_is_reported_under_the_strips_key() {
    use egui_kittest::Harness;
    let mut h = Harness::builder().with_size(vec2(300.0, 300.0)).with_step_dt(0.02).build_ui_state(
        |ui, seen: &mut (bool, bool)| {
            crate::theme::apply(ui.ctx());
            icon_strip(ui, "s", &TABS, None);
            if let Some(t) = movable::tab_drag(ui.ctx(), &strip_tab_id("s", 0)) {
                seen.0 |= t.dragged;
                seen.1 |= t.stopped;
            }
        },
        (false, false),
    );
    h.run_steps(3);
    let from = pos2(150.0, 20.0);
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for dx in [10.0, 40.0, 90.0] {
        h.hover_at(from + vec2(dx, 0.0));
        h.run_steps(1);
    }
    h.drop_at(from + vec2(90.0, 0.0));
    h.run_steps(2);
    assert_eq!(*h.state(), (true, true));
}

#[test]
fn a_dragged_tab_reports_which_tab_it_was() {
    use egui_kittest::Harness;
    let mut h = Harness::builder().with_size(vec2(400.0, 300.0)).with_step_dt(0.02).build_ui_state(
        |ui, seen: &mut Option<usize>| {
            crate::theme::apply(ui.ctx());
            egui::Panel::top("t").frame(crate::theme::flush_dock()).show(ui, |ui| {
                show(ui, &spec(0, false), Parts::default(), |_| {});
            });
            if let Some(t) = movable::tab_drag(ui.ctx(), "test").filter(|t| t.dragged) {
                *seen = Some(t.index);
            }
        },
        None,
    );
    h.run_steps(3);
    let from = pos2(120.0, 14.0);
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for dy in [10.0, 40.0, 90.0] {
        h.hover_at(from + vec2(0.0, dy));
        h.run_steps(1);
    }
    h.drop_at(from + vec2(0.0, 90.0));
    h.run_steps(2);
    assert_eq!(*h.state(), Some(1));
}
