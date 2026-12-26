use super::carets::{Op, apply_carets};
use super::text::convert_indent;
use super::{drag::*, fold::*, refactor::*, spelling::*};
use eframe::egui::{self, FontId};
use std::collections::BTreeSet;

#[test]
fn a_folded_block_hides_its_body() {
    let text: &str = "func a():\n\tpass\n\n\tpass\nfunc b():\n\tpass";
    let folds: BTreeSet<usize> = [0].into_iter().collect();
    assert_eq!(hidden_lines(text, &folds).into_iter().collect::<Vec<_>>(), vec![1, 2, 3]);
}

#[test]
fn folded_rows_take_almost_no_height() {
    let ctx = egui::Context::default();
    let text: String = "func a():\n\tpass\n\tpass\n\tpass\nvar x = 1".into();
    let mut heights: Vec<f32> = vec![];
    let mut output = ctx.run_ui(Default::default(), |ui| {
        for folds in [BTreeSet::new(), [0].into_iter().collect()] {
            let mut job = super::highlight::highlight(&text, super::widget::Style::Indented, false, FontId::monospace(13.0));
            hide_lines(&mut job, &hidden_lines(&text, &folds));
            heights.push(ui.ctx().fonts_mut(|fonts| fonts.layout_job(job)).size().y);
        }
    });
    output.textures_delta.clear();
    assert!(heights[1] < heights[0] * 0.55, "{heights:?}");
}

#[test]
fn the_empty_last_line_keeps_its_height_under_a_folded_block() {
    let ctx = egui::Context::default();
    let text: String = "func a():\n\tpass\n".into();
    let mut heights: Vec<f32> = vec![];
    let mut output = ctx.run_ui(Default::default(), |ui| {
        let mut job = super::highlight::highlight(&text, super::widget::Style::Indented, false, FontId::monospace(13.0));
        hide_lines(&mut job, &hidden_lines(&text, &[0].into_iter().collect()));
        heights = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job)).rows.iter().map(|r| r.height()).collect();
    });
    output.textures_delta.clear();
    assert_eq!(heights.len(), 3);
    assert!(heights[1] < 1.0 && (heights[2] - heights[0]).abs() < 0.5, "{heights:?}");
}

#[test]
fn every_caret_gets_the_same_edit() {
    let mut text: String = "aa\nbb".into();
    let mut carets: Vec<usize> = vec![2, 5];
    apply_carets(&mut text, &mut carets, &Op::Insert("!".into()));
    assert_eq!(text, "aa!\nbb!");
    assert_eq!(carets, vec![3, 7]);
    apply_carets(&mut text, &mut carets, &Op::Backspace);
    assert_eq!(text, "aa\nbb");
}

#[test]
fn marks_move_with_the_lines() {
    let mut marks: BTreeSet<usize> = [0, 3].into_iter().collect();
    shift_marks("a\nb\nc\nd", "a\nnew\nb\nc\nd", &mut marks);
    assert_eq!(marks.into_iter().collect::<Vec<_>>(), vec![0, 4]);
}

#[test]
fn indents_convert_both_ways() {
    assert_eq!(convert_indent("    a\n        b", true, 4), "\ta\n\t\tb");
    assert_eq!(convert_indent("\ta", false, 2), "  a");
}

#[test]
fn callers_and_definitions_are_told_apart() {
    assert!(calls("\tvar x = heal(3)", "heal"));
    assert!(calls("\tcallback.call(heal(1))", "heal"));
    assert!(!calls("func heal(amount):", "heal"));
    assert!(!calls("\tvar healer = 1", "heal"));
    assert!(!calls("# heal(3) later", "heal"));
    assert!(defines("func heal(amount: int) -> void:", "heal"));
    assert!(defines("static func heal():", "heal"));
    assert!(defines("public void Heal(int amount)", "Heal"));
    assert!(!defines("\theal(3)", "heal"));
}

#[test]
fn a_selection_becomes_a_function_with_the_locals_it_uses() {
    let text = "extends Node\n\nfunc f(speed: int) -> void:\n\tvar boost = 2\n\tvar total = speed * boost\n\tprint(total)\n\tprint(\"done\")\n\nfunc g() -> void:\n\tpass\n";
    let from = text.find("\tvar total").unwrap();
    let to = text.find("\tprint(\"done\")").unwrap();
    let made = extract_function(text, from, to, "show_total").unwrap();
    assert!(made.contains("\tshow_total(speed, boost)\n\tprint(\"done\")"), "{made}");
    assert!(made.contains("func show_total(speed, boost) -> void:\n\tvar total = speed * boost\n\tprint(total)\n"), "{made}");
    assert!(made.contains("func g() -> void:"), "{made}");
    let used_after = text.find("\tvar total").unwrap();
    let end = text.find("\tprint(total)").unwrap();
    assert!(extract_function(text, used_after, end, "x").is_err());
    assert!(extract_function(text, 0, 5, "x").is_err());
}

#[test]
fn moving_text_lands_where_it_is_dropped() {
    assert_eq!(moved_text("abcdef", 0, 2, 4), Some(("cdabef".to_string(), 2, 4)));
    assert_eq!(moved_text("abcdef", 4, 6, 0), Some(("efabcd".to_string(), 0, 2)));
    assert_eq!(moved_text("abcdef", 1, 3, 2), None);
    assert_eq!(moved_text("abcdef", 1, 1, 4), None);
}

#[test]
fn spelling_checks_only_comments_and_text() {
    let words = crate::util::proof::Dictionary::from_list("the\nplayer\nwins\nhello\nworld\n");
    let text = "var plaeyr = 1 # the plaeyr wins\nprint(\"hello wrold\")\nvar url = \"res://some/pathh.png\"";
    let found: Vec<String> =
        misspelled(text, super::widget::Style::Indented, &words).iter().map(|(a, b)| text.chars().skip(*a).take(b - a).collect()).collect();
    assert_eq!(found, vec!["plaeyr", "wrold"]);
    assert_eq!(prose_spans("x = 'a' // b", super::widget::Style::Braces), vec![(5, 6), (10, 12)]);
}

#[test]
fn dragging_selected_text_moves_it() {
    use egui_kittest::Harness;
    struct State {
        text: String,
        top: egui::Pos2,
        galley: Option<std::sync::Arc<egui::Galley>>,
    }
    let id = egui::Id::unique("drag_text_test");
    let mut h = Harness::builder().with_size(egui::vec2(400.0, 120.0)).with_accessibility_check(false).build_ui_state(
        move |ui, s: &mut State| {
            let out = egui::TextEdit::multiline(&mut s.text).id(id).font(egui::TextStyle::Monospace).show(ui);
            let galley = out.galley.clone();
            drag_text(ui.ctx(), id, &out.response, &galley, out.galley_pos, &mut s.text, out.cursor_range);
            s.top = out.galley_pos;
            s.galley = Some(galley);
        },
        State { text: "one two three".into(), top: egui::Pos2::ZERO, galley: None },
    );
    h.run();
    let at = |h: &Harness<State>, index: usize| {
        let s = h.state();
        s.top + s.galley.as_ref().unwrap().pos_from_cursor(egui::text::CCursor::new(index)).center().to_vec2()
    };
    let ctx = h.ctx.clone();
    ctx.memory_mut(|m| m.request_focus(id));
    h.run();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(4))));
    state.store(&ctx, id);
    h.run();
    h.run();
    let (from, to) = (at(&h, 2), at(&h, 13));
    h.drag_at(from);
    h.run();
    h.hover_at(egui::pos2((from.x + to.x) * 0.5, from.y));
    h.run();
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    h.run();
    assert_eq!(h.state().text, "two threeone ");
}
