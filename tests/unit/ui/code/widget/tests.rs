use super::*;

#[test]
fn languages_come_from_the_extension() {
    assert_eq!(lang_of(Path::new("Day01.cs")), Lang::Cs);
    assert_eq!(lang_of(Path::new("player.gd")), Lang::Gd);
    assert_eq!(lang_of(Path::new("player.ember")), Lang::Ember);
    assert_eq!(lang_of(Path::new("main.rs")), Lang::CLike);
    assert_eq!(lang_of(Path::new("notes.txt")), Lang::Plain);
    assert!(!Lang::Plain.is_code());
    assert_eq!(Lang::Cs.style(""), Style::Cs);
    assert_eq!(Lang::Plain.style(""), Style::Gd);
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
fn unused_code_is_faint_and_has_no_line_under_it() {
    let faded = Diag { faded: true, warn: true, ..Diag::err(1, 4, "nobody uses it") };
    let spans = super::super::view::faded_spans("class A\nint left = 1;\n", &[Diag::err(0, 0, "bad"), Diag { end: 8, ..faded }]);
    assert_eq!(spans, vec![(12, 16, crate::theme::TEXT_MUTED)]);
}
