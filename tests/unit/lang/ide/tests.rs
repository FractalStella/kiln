use super::*;

#[test]
fn csharp_files_use_the_csharp_server_and_others_the_language_table() {
    assert_eq!(Ide::key_of(Path::new("a/B.cs")).as_deref(), Some("csharp"));
    assert_eq!(Ide::key_of(Path::new("a/main.rs")).as_deref(), Some("rust"));
    assert_eq!(Ide::key_of(Path::new("a/notes.txt")), None);
}

#[test]
fn a_single_suggestion_equal_to_the_typed_word_closes_the_popup() {
    let s = |t: &str| Suggestion {
        label: t.into(),
        insert: t.into(),
        detail: String::new(),
        kind: 'm',
        sort: String::new(),
        filter: t.into(),
        raw: serde_json::Value::Null,
    };
    assert!(fit_list(vec![], "x").is_none());
    assert!(fit_list(vec![s("Foo")], "Foo").is_none());
    assert_eq!(fit_list(vec![s("Foo")], "Fo").map(|l| l.len()), Some(1));
}

#[test]
fn an_open_call_is_found_by_counting_brackets() {
    assert_eq!(call_depth("Move(a, Get("), 2);
    assert_eq!(call_depth("Move(a)"), 0);
}

#[test]
fn a_peek_shows_three_lines_before_the_target() {
    let text: String = (0..30).map(|i| format!("l{i}\n")).collect();
    let p = peek_of(&text, Path::new("/g/A.cs"), 10);
    assert_eq!((p.first, p.lines.len(), p.lines[3].as_str()), (7, 14, "l10"));
    assert_eq!(peek_of(&text, Path::new("/g/A.cs"), 1).first, 0);
}

#[test]
fn modern_csharp_codes_get_a_plain_reason() {
    assert!(modern_reason("IDE0090").is_some_and(|r| r.contains("new()")));
    assert!(modern_reason("CS1002").is_none());
}

#[test]
fn symbol_search_matches_letters_in_order() {
    assert!(popups::subsequence("pmv", "PlayerMover"));
    assert!(!popups::subsequence("vmp", "PlayerMover"));
}

#[derive(Default)]
struct Mock {
    docs: Vec<(PathBuf, String, usize)>,
    said: Vec<(Level, String)>,
    opened: Vec<(PathBuf, usize, usize)>,
    places: Vec<(String, usize)>,
    saved: Vec<PathBuf>,
    written: Vec<PathBuf>,
    tokens: Vec<(PathBuf, u64, usize)>,
}
impl Host for Mock {
    fn root(&self) -> Option<PathBuf> {
        Some(PathBuf::from("/g"))
    }
    fn current(&self) -> Option<Cur> {
        self.docs.first().map(|(path, text, cursor)| Cur { path: path.clone(), text: text.clone(), cursor: *cursor })
    }
    fn text_of(&self, file: &Path) -> Option<String> {
        self.docs.iter().find(|d| d.0 == file).map(|d| d.1.clone())
    }
    fn set_text(&mut self, file: &Path, text: String) {
        if let Some(d) = self.docs.iter_mut().find(|d| d.0 == file) {
            d.1 = text;
        }
    }
    fn set_caret(&mut self, file: &Path, at: usize) {
        if let Some(d) = self.docs.iter_mut().find(|d| d.0 == file) {
            d.2 = at;
        }
    }
    fn set_diags(&mut self, _: &Path, _: Vec<Diag>) {}
    fn tokens_hash(&self, _: &Path) -> u64 {
        0
    }
    fn set_tokens(&mut self, file: &Path, hash: u64, spans: Vec<(usize, usize, Color32)>) {
        self.tokens.push((file.to_path_buf(), hash, spans.len()));
    }
    fn open_at(&mut self, file: &Path, line: usize, col: usize) {
        self.opened.push((file.to_path_buf(), line, col));
    }
    fn goto_here(&mut self, _: usize) {}
    fn places(&mut self, title: String, rows: Vec<Place>) {
        self.places.push((title, rows.len()));
    }
    fn say(&mut self, level: Level, msg: String) {
        self.said.push((level, msg));
    }
    fn change_files(&mut self, files: Vec<(PathBuf, String)>) -> usize {
        let count = files.len();
        for (file, text) in files {
            self.set_text(&file, text);
            self.written.push(file);
        }
        count
    }
    fn show_completion(&mut self, _: &Path, _: usize, _: &str, _: Vec<Suggestion>) {}
    fn hide_completion(&mut self) {}
    fn save(&mut self, file: &Path) -> anyhow::Result<()> {
        self.saved.push(file.to_path_buf());
        Ok(())
    }
    fn csharp_setup(&self) -> Option<crate::csharp::Setup> {
        None
    }
    fn csharp_project(&self) -> Option<PathBuf> {
        None
    }
}

fn asked_a(text: &str) -> Asked {
    Asked::of([(Path::new("/g/A.cs"), text)])
}

fn edit(from: (u32, u32), to: (u32, u32), text: &str) -> server::Edit {
    server::Edit { from, to, text: text.into(), ticked: None }
}

#[test]
fn a_format_reply_replaces_the_text_then_saves_when_asked() {
    let mut host = Mock { docs: vec![(PathBuf::from("/g/A.cs"), "int  x;".into(), 0)], ..Default::default() };
    let mut ide = Ide::default();
    ide.save_after_format = Some((PathBuf::from("/g/A.cs"), Instant::now()));
    let ctx = egui::Context::default();
    let asked = asked_a("int  x;");
    ide.reply(&ctx, &mut host, Reply::Formatted { file: PathBuf::from("/g/A.cs"), edits: vec![edit((0, 3), (0, 5), " ")], asked });
    assert_eq!(host.docs[0].1, "int x;");
    assert_eq!(host.saved, vec![PathBuf::from("/g/A.cs")]);
    assert!(ide.save_after_format.is_none());
}

#[test]
fn a_definition_opens_the_spot_and_a_missing_one_says_so() {
    let mut host = Mock { docs: vec![(PathBuf::from("/g/A.cs"), "x".into(), 0)], ..Default::default() };
    let mut ide = Ide::default();
    let ctx = egui::Context::default();
    ide.reply(&ctx, &mut host, Reply::Definition { spots: vec![], tell: true });
    assert!(host.opened.is_empty() && host.said.len() == 1);
    let here = std::env::temp_dir().join(format!("kiln-ide-def-{}.cs", std::process::id()));
    std::fs::write(&here, "class A {}").unwrap();
    ide.reply(&ctx, &mut host, Reply::Definition { spots: vec![Spot { file: here.clone(), line: 2, col: 4 }], tell: true });
    assert_eq!(host.opened, vec![(here.clone(), 2, 4)]);
    let _ = std::fs::remove_file(here);
}

#[test]
fn places_report_to_the_host_and_one_implementation_opens_directly() {
    let mut host = Mock::default();
    let mut ide = Ide::default();
    let ctx = egui::Context::default();
    ide.reply(&ctx, &mut host, Reply::Places { title: "Callers of Go".into(), spots: vec![] });
    assert_eq!(host.places, vec![("Callers of Go: none found".to_string(), 0)]);
    let one = Spot { file: PathBuf::from("/g/B.cs"), line: 1, col: 0 };
    ide.reply(&ctx, &mut host, Reply::Places { title: "Where Go is implemented".into(), spots: vec![one] });
    assert_eq!(host.opened.len(), 1);
}

#[test]
fn a_rename_waits_for_the_preview_and_an_empty_one_says_nothing_to_rename() {
    let mut host = Mock::default();
    let mut ide = Ide::default();
    let ctx = egui::Context::default();
    ide.reply(&ctx, &mut host, Reply::Renamed { edits: vec![(PathBuf::from("/g/A.cs"), vec![])], asked: Asked::default() });
    assert!(ide.rename_preview.is_none() && host.said.len() == 1);
    let edits = vec![(PathBuf::from("/g/A.cs"), vec![edit((0, 0), (0, 1), "y")])];
    ide.reply(&ctx, &mut host, Reply::Renamed { edits, asked: Asked::default() });
    assert!(ide.rename_preview.is_some());
}

#[test]
fn applied_edits_change_open_documents_and_ignore_files_outside_the_project() {
    let mut host = Mock { docs: vec![(PathBuf::from("/g/A.cs"), "abc".into(), 0)], ..Default::default() };
    let mut ide = Ide::default();
    let n = ide.apply_files(
        &mut host,
        vec![(PathBuf::from("/g/A.cs"), vec![edit((0, 0), (0, 1), "X")]), (PathBuf::from("/other/B.cs"), vec![edit((0, 0), (0, 1), "Y")])],
        &asked_a("abc"),
    );
    assert_eq!((n, host.docs[0].1.as_str()), (1, "Xbc"));
    assert!(host.said[0].1.contains("B.cs"), "{:?}", host.said);
}

#[test]
fn edits_made_for_an_older_text_are_dropped_and_the_file_is_still_saved() {
    let a = PathBuf::from("/g/A.cs");
    let mut host = Mock { docs: vec![(a.clone(), "int  xy;".into(), 0)], ..Default::default() };
    let mut ide = Ide::default();
    let ctx = egui::Context::default();
    let old = asked_a("int  x;");
    ide.save_after_format = Some((a.clone(), Instant::now()));
    ide.reply(&ctx, &mut host, Reply::Formatted { file: a.clone(), edits: vec![edit((0, 3), (0, 5), " ")], asked: old.clone() });
    assert_eq!((host.docs[0].1.as_str(), host.saved.len()), ("int  xy;", 1));
    assert_eq!(ide.apply_files(&mut host, vec![(a.clone(), vec![edit((0, 0), (0, 1), "X")])], &old), 0);
    assert_eq!(host.docs[0].1, "int  xy;");
    ide.save_after_format = Some((a.clone(), Instant::now()));
    ide.reply(&ctx, &mut host, Reply::Failed { what: "format", message: "no".into() });
    ide.save_after_format = Some((a, Instant::now()));
    ide.pump(&ctx, &mut host);
    assert_eq!((host.saved.len(), ide.save_after_format.is_none()), (3, true));
}

#[test]
fn an_import_is_added_while_the_user_types_on_below_it() {
    let a = PathBuf::from("/g/A.cs");
    let mut host = Mock { docs: vec![(a.clone(), "using X;\nfoo.Bar".into(), 16)], ..Default::default() };
    let mut ide = Ide::default();
    let ctx = egui::Context::default();
    let add = |text: &str| Reply::Extra { file: a.clone(), text: text.into(), edits: vec![edit((0, 0), (0, 0), "using Y;\n")] };
    ide.reply(&ctx, &mut host, add("using X;\nfoo.B"));
    assert_eq!(host.docs[0].1, "using Y;\nusing X;\nfoo.Bar");
    ide.reply(&ctx, &mut host, add("using X;\nfoo.B"));
    assert_eq!(host.docs[0].1, "using Y;\nusing X;\nfoo.Bar");
}

#[test]
fn semantic_tokens_only_apply_to_the_text_they_were_made_for() {
    let mut host = Mock { docs: vec![(PathBuf::from("/g/A.cs"), "class A {}".into(), 0)], ..Default::default() };
    let mut ide = Ide::default();
    let ctx = egui::Context::default();
    let spans = vec![(0u32, 0u32, 5u32, "keyword".to_string())];
    ide.reply(&ctx, &mut host, Reply::Tokens { file: PathBuf::from("/g/A.cs"), hash: 1, spans: spans.clone() });
    assert!(host.tokens.is_empty());
    ide.reply(&ctx, &mut host, Reply::Tokens { file: PathBuf::from("/g/A.cs"), hash: hash_of("class A {}"), spans });
    assert_eq!(host.tokens.len(), 1);
}

#[test]
fn project_symbols_reset_the_picker_selection() {
    let mut host = Mock::default();
    let mut ide = Ide::default();
    ide.open_symbols(true);
    ide.picker.as_mut().unwrap().sel = 5;
    ide.reply(&egui::Context::default(), &mut host, Reply::Symbols { query: "a".into(), items: vec![] });
    assert_eq!(ide.picker.as_ref().unwrap().sel, 0);
}

#[test]
fn a_format_without_a_ready_server_does_not_claim_to_save() {
    let mut host = Mock { docs: vec![(PathBuf::from("/g/A.cs"), "x".into(), 0)], ..Default::default() };
    let mut ide = Ide::default();
    assert!(!ide.format_then_save(&mut host, Path::new("/g/A.cs")));
    assert!(ide.save_after_format.is_none());
}

#[test]
fn the_completion_list_shows_ten_rows_around_the_selection() {
    assert_eq!(popups::completion_window(0, 30), 0..10);
    assert_eq!(popups::completion_window(12, 30), 7..17);
    assert_eq!(popups::completion_window(29, 30), 24..30);
    assert_eq!(popups::completion_window(0, 3), 0..3);
}

#[test]
fn every_completion_kind_has_an_icon_and_a_word() {
    for kind in ['f', 'm', 'p', 'v', 's', 't', 'k'] {
        let (glyph, word) = popups::kind_mark(kind);
        assert!(!glyph.is_empty() && !word.is_empty(), "kind {kind} has no mark");
    }
    assert_eq!(popups::kind_mark('f').1, "func");
    assert_eq!(popups::kind_mark('?').1, "");
}

struct Fixed(usize);
impl Checker for Fixed {
    fn check(&mut self, _: &Path, _: &str) -> Vec<Diag> {
        (0..self.0 as u32).map(|i| Diag::err(i, 0, "x")).collect()
    }
}

#[test]
fn any_checker_can_feed_a_host_and_a_missing_server_reports_nothing() {
    let mut host = Mock::default();
    run_check(&mut host, &mut Fixed(2), Path::new("/g/A.cs"), "x");
    let ide = Ide::default();
    assert!(ServerChecker(&ide).check(Path::new("/g/A.cs"), "x").is_empty());
    assert!(ServerChecker(&ide).check(Path::new("/g/a.txt"), "x").is_empty());
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_rename_with_unsure_places() {
    let text = "class Door : Node\n\nvoid open(Enemy guard, Variant who) {\n    guard.health = 0;\n    who.health = 0;\n}\n";
    let file = PathBuf::from("/g/door.ember");
    crate::test_support::shots::window("code_rename_unsure", |_, _| {
        let mut host = Mock { docs: vec![(file.clone(), text.into(), 0)], ..Default::default() };
        let mut ide = Ide::default();
        let edits = vec![edit((3, 10), (3, 16), "life"), server::Edit { ticked: Some(false), ..edit((4, 8), (4, 14), "life") }];
        ide.rename_preview = Some((vec![(file.clone(), edits)], Asked::of([(file.as_path(), text)])));
        move |ui, _, _| ide.preview_window(ui.ctx(), &mut host)
    });
}

#[test]
fn the_rename_window_shows_the_line_with_its_new_name() {
    let edit = server::Edit { from: (4, 5), to: (4, 10), text: "pace".into(), ticked: None };
    assert_eq!(popups::renamed_line("\tint speed = 2;  ", &edit), ["int ", "pace", " = 2;"]);
}
