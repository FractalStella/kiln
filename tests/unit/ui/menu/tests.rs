use super::*;
use crate::ui::menu;

const WINDOW: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1024.0, 700.0) };
const ROWS: usize = 60;

fn area() -> Rect {
    Rect::from_min_max(pos2(4.0, 36.0), pos2(1020.0, 696.0))
}

/// Kiln's own style, so rows, fonts and scroll bars are the real ones.
fn context() -> egui::Context {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    ctx
}

fn frame(ctx: &egui::Context, events: Vec<egui::Event>, mut add: impl FnMut(&mut Ui)) {
    let input = egui::RawInput { screen_rect: Some(WINDOW), events, ..Default::default() };
    let _ = ctx.run_ui(input, |ui| add(ui));
}

/// Where a menu of `rows` rows stands once it is open under (or beside) a button at `at`.
fn opened(at: Rect, rows: usize, beside: bool) -> Rect {
    let ctx = context();
    let mut shown = Rect::NOTHING;
    for turn in 0..6 {
        frame(&ctx, vec![], |ui| {
            let button = ui.interact(at, Id::unique("button"), egui::Sense::click());
            if turn == 0 {
                Popup::open_id(ui.ctx(), Popup::default_response_id(&button));
            }
            let mut m = menu::of(&button).stays_open();
            if beside {
                m = m.beside();
            }
            let out = m.show(|ui| {
                for i in 0..rows {
                    menu::item(ui, "plus", &format!("Row {i}  Ctrl+N"));
                }
            });
            if let Some(out) = out {
                shown = out.response.rect;
            }
        });
    }
    shown
}

fn button(x: f32, y: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(60.0, 22.0))
}

#[test]
fn a_menu_opens_below_unless_only_above_has_room() {
    let high = button(100.0, 40.0);
    let low = button(100.0, 660.0);
    assert_eq!(place(area(), high, 200.0), (true, 696.0 - high.bottom()));
    assert_eq!(place(area(), low, 200.0), (false, low.top() - 36.0));
    // Too tall for either side: the roomier one.
    assert!(place(area(), high, 5000.0).0);
    assert!(!place(area(), low, 5000.0).0);
}

#[test]
fn a_menu_beside_its_row_takes_the_taller_way() {
    assert_eq!(beside_height(area(), button(0.0, 40.0)), 656.0);
    assert_eq!(beside_height(area(), button(0.0, 660.0)), 646.0);
}

#[test]
fn a_tall_menu_stays_in_the_window_and_off_the_top_bar() {
    for at in [button(10.0, 6.0), button(500.0, 340.0), button(960.0, 670.0)] {
        for beside in [false, true] {
            let r = opened(at, ROWS, beside);
            assert!(r.height() > 200.0, "{at:?}: only {r:?}");
            assert!(r.bottom() <= WINDOW.bottom() && r.right() <= WINDOW.right() && r.left() >= 0.0, "{at:?}: {r:?} leaves the window");
            // Beside a row, a menu may start level with it; under a button it starts below.
            let least = size::TOP_BAR.min(if beside { at.top() } else { at.bottom() });
            assert!(r.top() >= least - 1.0, "{at:?}: {r:?} covers the top bar");
        }
    }
}

#[test]
fn a_short_menu_touches_its_button_and_is_compact() {
    let at = button(100.0, 100.0);
    let r = opened(at, 5, false);
    assert!((r.top() - at.bottom()).abs() < 1.5 && (r.left() - at.left()).abs() < 1.5, "{r:?}");
    let rows = 5.0 * (size::MENU_ROW + SPACE_XS);
    assert!(r.height() < rows + 20.0, "{r:?} is taller than five rows");
}

#[test]
fn a_right_click_menu_low_in_the_window_keeps_its_last_rows() {
    let ctx = context();
    let at = pos2(500.0, 650.0);
    let press =
        |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() };
    let mut shown = Rect::NOTHING;
    for turn in 0..8 {
        let events = match turn {
            1 => vec![egui::Event::PointerMoved(at)],
            2 => vec![press(true)],
            3 => vec![press(false)],
            _ => vec![],
        };
        frame(&ctx, events, |ui| {
            let canvas = ui.interact(WINDOW, Id::unique("canvas"), egui::Sense::click());
            let out = menu::right_click(&canvas, |ui| {
                for i in 0..ROWS {
                    menu::item(ui, "", &format!("Row {i}"));
                }
            });
            if let Some(out) = out {
                shown = out.response.rect;
            }
        });
    }
    assert!(shown.is_positive(), "the menu did not open");
    assert!(shown.top() >= size::TOP_BAR - 1.0 && shown.bottom() <= WINDOW.bottom(), "{shown:?}");
}

#[test]
fn an_open_menu_never_changes_size_by_itself() {
    let ctx = context();
    let at = button(100.0, 100.0);
    let mut sizes = vec![];
    for turn in 0..120 {
        let events = if turn == 20 { vec![egui::Event::PointerMoved(pos2(130.0, 150.0))] } else { vec![] };
        frame(&ctx, events, |ui| {
            let button = ui.interact(at, Id::unique("button"), egui::Sense::click());
            if turn == 0 {
                Popup::open_id(ui.ctx(), Popup::default_response_id(&button));
            }
            let out = menu::of(&button).stays_open().show(|ui| {
                for i in 0..ROWS {
                    menu::item(ui, "plus", &format!("Row {i}  Ctrl+N"));
                }
                menu::check(ui, &mut true, "Grid");
                menu::sub(ui, "folder", "Open recent", |ui| menu::item(ui, "", "One"));
            });
            if let Some(out) = out {
                sizes.push(out.response.rect.size());
            }
        });
    }
    let settled = sizes[3];
    assert!(sizes[3..].iter().all(|s| (*s - settled).length() < 0.5), "the menu went from {settled:?} to {:?}", sizes.last());
}

#[test]
fn a_search_finds_names_with_every_word() {
    let names = ["HRB-1  Night version of the dock", "HRB-2  Dock crane", "HRB-3  Rain"];
    assert_eq!(matching(&names, "dock"), [0, 1]);
    assert_eq!(matching(&names, "DOCK night"), [0]);
    assert_eq!(matching(&names, "").len(), 3);
    assert!(matching(&names, "boat").is_empty());
}

#[test]
fn a_name_is_found_by_its_other_words_after_those_called_so() {
    let names = ["Oil paint\nkuwahara blur", "Motion blur\nspeed", "Curves\ntones"];
    assert_eq!(matching(&names, "blur"), [1, 0]);
    assert_eq!(matching(&names, "tones"), [2]);
    assert_eq!(entered(&names, "curves", true), Some(Found::Row(2)), "its own name is all of it");
}

/// Types into an open search list; gives what Enter picks.
fn after_enter(typed: &str, words: &str) -> Option<Found> {
    let ctx = context();
    let mut found = None;
    let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    for events in [vec![], vec![], vec![egui::Event::Text(words.to_string())], vec![enter], vec![]] {
        frame(&ctx, events, |ui| {
            let names = ["Mira", "Tobi"];
            found = found.take().or(find(ui, "Find a person", typed, &names, |ui, i| item(ui, "", names[i])));
        });
    }
    found
}

#[test]
fn enter_picks_from_an_open_list() {
    assert_eq!(after_enter("Use", "tobi"), Some(Found::Row(1)));
    assert_eq!(after_enter("Use", "Juno"), Some(Found::Typed("Juno".into())));
    assert_eq!(after_enter("", "tob"), Some(Found::Row(1)));
    assert_eq!(after_enter("", "Juno"), None);
}

#[test]
fn enter_takes_the_exact_name_and_never_a_half_one_where_names_are_added() {
    let names = ["Artwork", "Art"];
    assert_eq!(entered(&names, " art ", true), Some(Found::Row(1)));
    assert_eq!(entered(&names, "art", false), Some(Found::Row(1)));
    assert_eq!(entered(&names, "wor", true), Some(Found::Typed("wor".into())));
    assert_eq!(entered(&names, "wor", false), Some(Found::Row(0)));
    assert_eq!(entered(&names, " ", true), None);
}

#[test]
fn a_right_click_on_a_drop_down_opens_only_its_own_menu() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let harness = || {
        Harness::builder().with_size(vec2(400.0, 400.0)).build_ui(|ui| {
            crate::theme::apply(ui.ctx());
            let list = crate::theme::kit::ComboBox::from_id_salt("blend").selected_text("Normal").show_ui(ui, |ui| {
                let _ = menu::item(ui, "", "Darken");
            });
            menu::right_click(&list.response, |ui| menu::item(ui, "undo", "Back to default"));
            // What `tip::steady` asks: either menu keeps the tip away.
            if menu::open_on(&list.response) {
                ui.label("A menu is open");
            }
        })
    };
    let at = pos2(30.0, 16.0);
    let click = |h: &mut Harness<'_>, button| {
        h.hover_at(at);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() });
        }
        h.run();
    };
    for (button, open, closed) in
        [(egui::PointerButton::Secondary, "Back to default", "Darken"), (egui::PointerButton::Primary, "Darken", "Back to default")]
    {
        let mut h = harness();
        h.run();
        assert!(h.query_by_label("A menu is open").is_none());
        click(&mut h, button);
        assert!(h.query_by_label(open).is_some(), "{button:?} did not open {open}");
        assert!(h.query_by_label(closed).is_none(), "{button:?} opened {closed} too");
        assert!(h.query_by_label("A menu is open").is_some());
    }
}
