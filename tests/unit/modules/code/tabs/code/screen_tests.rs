//! Code drawn without a window: what each state of it shows, and that a sample project can be opened, edited and run.
use super::*;
use crate::modules::Shared;

const W: f32 = 1920.0;
const H: f32 = 1080.0;

struct Screen {
    code: Code,
    ctx: egui::Context,
    shared: Shared,
    texts: Vec<(String, egui::Rect)>,
    time: f64,
}

fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect())),
        egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
        _ => {}
    }
}

impl Screen {
    fn new(code: Code) -> Screen {
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        Screen { code, ctx, shared: Shared::default(), texts: Vec::new(), time: 0.0 }
    }

    /// Draws until the layout has settled.
    fn draw(&mut self) {
        self.press(vec![]);
    }

    fn write(&mut self, text: &str) {
        self.press(vec![egui::Event::Text(text.into())]);
    }

    /// `events` come in the first of the drawn passes.
    fn press(&mut self, mut events: Vec<egui::Event>) {
        let (gpu, rs) = crate::test_support::gpu::headless();
        for _ in 0..5 {
            self.time += 0.016;
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(W, H));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(self.time),
                events: std::mem::take(&mut events),
                ..Default::default()
            };
            let (code, shared) = (&mut self.code, &mut self.shared);
            let out = crate::theme::run_headless(&self.ctx, input, |ui| {
                let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut *shared, dt: 0.016 };
                Tab::ui(code, ui, &mut cx);
            });
            self.texts.clear();
            for c in &out.shapes {
                walk(&c.shape, &mut self.texts);
            }
        }
    }

    fn has(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _)| t == text)
    }

    fn count(&self, text: &str) -> usize {
        self.texts.iter().filter(|(t, _)| t.contains(text)).count()
    }

    fn at(&self, text: &str) -> egui::Rect {
        self.texts.iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("no {text:?} in {:?}", self.texts)).1
    }
}

/// A new folder on every call: tests run side by side, and one must not clear another's files.
fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("kiln_code_screen_{name}_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir
}

fn script() -> (PathBuf, Screen) {
    let dir = folder("script", &[("walk.gd", "extends Node\nvar speed = 1\nfunc start():\n\tpass\n"), ("notes.txt", "hello\n")]);
    let mut code = Code::new();
    code.open_folder(dir.clone());
    assert!(code.open_file(&dir.join("walk.gd"), None));
    let mut s = Screen::new(code);
    s.draw();
    (dir, s)
}

#[test]
fn the_empty_page_offers_a_folder_and_opens_the_settings() {
    let mut s = Screen::new(Code::new());
    s.draw();
    assert!(s.has("No folder open") && s.has("Open folder") && s.has("New project"));
    assert!(!s.has("Output"), "no panels before there is a folder");
    s.code.run_command("code_settings");
    s.draw();
    assert!(s.has("Editor settings") && s.has("Done") && s.has("Cancel"));
}

#[test]
fn the_panels_stand_around_the_code() {
    let (_, s) = script();
    let code = s.at("walk.gd");
    assert!(s.at("Files").left() < code.left().max(1.0) + W / 2.0);
    assert!(s.at("Outline").left() > W / 2.0, "the outline is on the right");
    assert!(s.at("Terminal").top() > H / 2.0, "the terminal is along the bottom");
    assert!(s.has("start") && s.has("speed"), "the outline lists the script");
    assert_eq!(s.count("Input file"), 0, "only the Output panel has it");
    assert!(s.has("Find") && s.has("Split") && s.has("Show"));
}

#[test]
fn a_panel_stays_where_it_is_put() {
    use crate::ui::dock::{host, tree};
    let (_, mut s) = script();
    let mut t = docks::tree(&s.ctx);
    t.move_panel(docks::OUTPUT, tree::Drop::Edge(tree::Side::Right), crate::theme::size::DOCK_SIDE.default);
    host::write(&s.ctx, docks::MODULE, &t);
    s.draw();
    assert!(s.at("Output").left() > W / 2.0 && s.at("Output").top() < H / 2.0);
    assert!(s.has("Input file"), "and it draws there");
}

#[test]
fn a_missing_language_is_said_once() {
    let dir = folder("missing", &[("Program.cs", "class A {}\n")]);
    let mut code = Code::new();
    code.open_folder(dir.clone());
    code.open_file(&dir.join("Program.cs"), None);
    if !code.csharp_missing() {
        return;
    }
    let mut s = Screen::new(code);
    s.draw();
    if s.code.runs() == bar::Runs::Yes {
        return;
    }
    assert_eq!(s.count("not installed"), 1, "{:?}", s.texts);
    assert!(s.has("Install C#"));
    s.code.missing_closed = true;
    s.draw();
    assert!(!s.has("Install C#"), "it can be closed");
    assert_eq!(s.count("not installed"), 1, "and stays a line in the status bar");
}

#[test]
fn what_a_search_found_shows_in_the_one_search_panel() {
    let (dir, mut s) = script();
    s.code.folder.q.text = "hello".into();
    s.code.find_in_folder();
    let row = Row { file: dir.join("walk.gd"), line: 2, col: 0, text: "func start():".into(), warn: false };
    s.code.list_places("Uses of start".into(), vec![row]);
    s.draw();
    assert!(s.has("Uses of start") && s.has("walk.gd:3  func start():"));
    assert!(!s.has("Delete the matches in 1 line"), "Replace leaves the rows alone that are out of view");
    s.code.folder.q.text = "hello".into();
    s.code.find_in_folder();
    s.draw();
    assert!(!s.has("Uses of start") && s.has("notes.txt:1  hello"), "the next search takes its place");
}

#[test]
fn a_clicked_terminal_keeps_the_keyboard() {
    let (_, mut s) = script();
    s.code.show_panel(docks::TERMINAL);
    s.draw();
    let at = s.at("Terminal").center_bottom() + egui::vec2(0.0, 60.0);
    let button =
        |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    s.press(vec![egui::Event::PointerMoved(at), button(true), button(false)]);
    let focused = s.ctx.memory(|m| m.focused());
    assert!(focused.is_some() && focused == s.code.term_focus);
    assert!(focused.is_some_and(crate::modules::is_keyboard_owner), "else Kiln takes the keyboard back at once");
}

#[test]
fn a_changed_terminal_key_works_in_the_terminal() {
    use crate::modules::code::key_lists::CODE;
    use crate::ui::keymap;
    let (_, mut s) = script();
    s.code.show_panel(docks::TERMINAL);
    s.draw();
    s.draw();
    let terminal = s.code.term_focus.unwrap_or_else(|| egui::Id::unique("a_terminal_with_the_keyboard"));
    s.code.term_focus = Some(terminal);
    s.ctx.memory_mut(|m| m.request_focus(terminal));
    let action = CODE.find("terminal").unwrap();
    keymap::set(CODE.id, action, Some(egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F8)));
    let ctx = s.ctx.clone();
    let mut wants = |events: Vec<egui::Event>| {
        s.code.want_panel = None;
        let input = egui::RawInput { events, ..Default::default() };
        crate::theme::run_headless(&ctx, input, |ui| {
            ui.ctx().memory_mut(|m| m.request_focus(terminal));
            s.code.keys(ui.ctx());
        });
        s.code.want_panel
    };
    let mut with_shift = command(egui::Key::F8);
    if let egui::Event::Key { modifiers, .. } = &mut with_shift[0] {
        modifiers.shift = true;
    }
    let (old, new, shifted) = (wants(command(egui::Key::Backtick)), wants(command(egui::Key::F8)), wants(with_shift));
    keymap::set(CODE.id, action, action.keys);
    assert_eq!(old, None, "the old key does nothing any more");
    assert_eq!(new, Some(docks::OUTPUT));
    assert_eq!(shifted, None, "other keys belong to the shell");
}

fn command(key: egui::Key) -> Vec<egui::Event> {
    let modifiers = egui::Modifiers::COMMAND | egui::Modifiers::CTRL;
    vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]
}

#[test]
fn typing_in_a_find_field_opened_again_replaces_the_old_text() {
    let (dir, mut s) = script();
    let typed = |s: &Screen| s.code.find.as_ref().map(|f| f.q.text.clone()).unwrap_or_default();
    s.press(command(egui::Key::F));
    s.write("speed");
    s.press(command(egui::Key::F));
    s.write("walk");
    assert_eq!(typed(&s), "walk");
    s.press(command(egui::Key::G));
    s.write("3");
    assert_eq!(typed(&s), ":3", "the colon of go to line stays");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_other_tabs_asks_about_the_changed_ones_only() {
    let (dir, mut s) = script();
    s.code.open_file(&dir.join("notes.txt"), None);
    s.code.docs[0].text.push_str("# more\n");
    let paths = s.code.docs.iter().map(|d| d.path.clone()).collect();
    s.code.close_tabs(paths);
    s.draw();
    assert!(s.has("Save changes?") && s.has("Don't save"));
    assert_eq!(s.code.docs.len(), 2, "nothing closes before the answer");
    s.code.save_all();
    s.draw();
    assert!(s.code.docs.is_empty() && s.code.leave.is_none());
}

#[test]
fn the_breakpoint_card_opens_beside_its_line() {
    let (_, mut s) = script();
    let at = egui::pos2(300.0, 200.0);
    s.code.edit_breakpoint(1, Some(at));
    s.draw();
    let title = s.at("Breakpoint, line 2");
    assert!(title.top() > at.y && title.left() > at.x, "{title:?} covers the line at {at:?}");
    assert!(s.has("e.g. count > 3") && !s.has("e.g. 5"), "a script's debugger knows conditions only");
}

#[test]
fn an_open_question_takes_the_keyboard_from_the_file() {
    let (_, mut s) = script();
    let editor = s.code.docs[0].id();
    s.ctx.memory_mut(|m| m.request_focus(editor));
    s.draw();
    s.write("x");
    let typed = s.code.docs[0].text.clone();
    assert!(typed.contains('x'), "the file has the keyboard: {typed:?}");
    s.code.close_tabs(vec![s.code.docs[0].path.clone()]);
    s.draw();
    s.write("y");
    assert!(s.has("Save changes?"));
    assert_eq!(s.code.docs[0].text, typed, "typed into the file behind the question");
    s.code.leave = None;

    s.ctx.memory_mut(|m| m.request_focus(editor));
    s.code.edit_breakpoint(1, None);
    s.draw();
    s.write("z");
    assert_eq!(s.code.docs[0].text, typed, "typed into the file behind the breakpoint card");
    assert_eq!(s.code.dbg.edit.as_ref().map(|(_, b)| b.condition.as_str()), Some("z"), "its first field has the keyboard");
}

#[cfg(unix)]
#[test]
fn a_sample_project_opens_changes_and_runs() {
    let dir = folder("run", &[("hello.sh", "echo one\n"), ("input.txt", "in\n")]);
    let mut code = Code::new();
    code.open_folder(dir.clone());
    code.open_file(&dir.join("hello.sh"), None);
    assert_eq!(code.runs(), bar::Runs::Yes);
    code.docs[0].text = "echo two\n".into();
    // With an input file the program runs in the Output panel instead of the terminal.
    code.stdin_file = Some(dir.join("input.txt"));
    let mut s = Screen::new(code);
    let ctx = s.ctx.clone();
    s.code.run(&ctx);
    assert_eq!(std::fs::read_to_string(dir.join("hello.sh")).unwrap(), "echo two\n", "Run saves first");
    for _ in 0..100 {
        s.code.pump_runner();
        if !s.code.running() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    s.draw();
    assert!(s.has("two"), "the output shows in its panel: {:?}", s.code.output);
}
