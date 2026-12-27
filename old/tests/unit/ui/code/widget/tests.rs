use super::*;

#[test]
fn languages_come_from_the_extension() {
    assert_eq!(lang_of(Path::new("Day01.cs")), Lang::Cs);
    assert_eq!(lang_of(Path::new("player.gd")), Lang::Gd);
    assert_eq!(lang_of(Path::new("player.ember")), Lang::Ember);
    assert_eq!(lang_of(Path::new("main.rs")), Lang::CLike);
    assert_eq!(lang_of(Path::new("notes.txt")), Lang::Plain);
    assert!(!Lang::Plain.is_code());
    assert_eq!(Lang::Cs.style(), Style::Braces);
    assert_eq!(Lang::Plain.style(), Style::Indented);
}

#[test]
fn a_doc_is_dirty_only_after_an_edit() {
    let mut d = CodeDoc::new(PathBuf::from("a.cs"), "int x;".into());
    assert!(!d.dirty());
    d.text.push('\n');
    assert!(d.dirty());
}

#[test]
fn the_view_draws_and_reports_no_change_without_input() {
    let ctx = egui::Context::default();
    let mut doc = CodeDoc::new(PathBuf::from("a.cs"), "class A {\n  int x;\n}\n".into());
    doc.diags.push(Diag::err(1, 2, "bad"));
    let mut changed = true;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        changed = code_view(ui, &mut doc, &ViewPrefs::default(), Some(1), &[], &mut Plain).changed;
    });
    assert!(!changed);
}

#[test]
fn a_mistake_is_written_beside_its_line_when_the_setting_says_so() {
    let is_written = |file: &str, messages: bool| {
        let mut doc = CodeDoc::new(PathBuf::from(file), "one\ntwo\n".into());
        doc.diags.push(Diag::err(1, 0, "bad"));
        let prefs = ViewPrefs { messages, ..ViewPrefs::default() };
        let drawn = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            code_view(ui, &mut doc, &prefs, None, &[], &mut Plain);
        });
        drawn.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "bad"))
    };
    for file in ["a.cs", "a.gd", "a.ember"] {
        assert!(is_written(file, true), "{file}");
        assert!(!is_written(file, false), "{file}");
    }
}

#[test]
fn unused_code_is_faint_and_has_no_line_under_it() {
    let faded = Diag { faded: true, warn: true, ..Diag::err(1, 4, "nobody uses it") };
    let spans = super::super::view::faded_spans("class A\nint left = 1;\n", &[Diag::err(0, 0, "bad"), Diag { end: 8, ..faded }]);
    assert_eq!(spans, vec![(12, 16)]);
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_ember_code() {
    use crate::ui::tip::{Block, BlockKind, Tip};
    let text = "class Enemy : Node2D\n\n[Export] float speed = 220.0;\nint health = 100;\n\nstate Chase {\n    void enter() => hit(1);\n}\n\n// Nobody uses `from`.\nvoid hit(int power, Node2D from) {\n    int left = health - power;\n    health -= powr;\n    after 0.5s modulate = Color.WHITE;\n}\n";
    crate::test_support::shots::window("code_ember", |_, _| {
        let mut doc = CodeDoc::new(PathBuf::from("enemy.ember"), text.into());
        let unused = |line, col, end| Diag { faded: true, warn: true, end, ..Diag::err(line, col, "nothing uses it") };
        doc.diags = vec![Diag { end: 18, ..Diag::err(12, 14, "there is no \"powr\" here") }, unused(10, 20, 31), unused(11, 4, 12)];
        let parts = |words: &[(&str, &str)]| words.iter().map(|(t, c)| (t.to_string(), super::super::highlight::token_colour(c))).collect();
        let help = Tip::Blocks(vec![
            Block { kind: BlockKind::Code, parts: parts(&[("int", "keyword"), (" health", "property"), (" in Enemy", "")]) },
            Block { kind: BlockKind::Warning, parts: parts(&[("health", "property"), (" is never read", "")]) },
            Block { kind: BlockKind::Hint, parts: parts(&[("Ctrl+click goes to it", "")]) },
        ]);
        move |ui, _, _| {
            for tip in [Tip::mistake("there is no \"powr\" here".into(), false), help.clone()] {
                egui::Frame::popup(ui.style()).show(ui, |ui| tip.show(ui));
            }
            code_view(ui, &mut doc, &ViewPrefs::default(), None, &[], &mut Plain);
        }
    });
}

#[test]
fn escape_leaves_the_keyboard_in_the_code() {
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(400.0, 200.0)).with_accessibility_check(false).build_ui_state(
        |ui, doc: &mut CodeDoc| {
            code_view(ui, doc, &ViewPrefs::default(), None, &[], &mut Plain);
        },
        CodeDoc::new(std::path::PathBuf::from("a.ember"), "int a;".into()),
    );
    let id = h.state().id();
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.ctx.memory(|m| m.has_focus(id)));
}
