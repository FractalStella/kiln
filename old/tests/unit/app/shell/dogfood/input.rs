use super::*;
use crate::modules::forge::tabs::forge::newgame;
use egui::{Event, Key, Modifiers};
use egui_kittest::{Harness, kittest::Queryable};

pub(super) struct EnvGuard;
impl Drop for EnvGuard {
    fn drop(&mut self) {
        unsafe {
            for k in ["KILN_ENGINE_SHOT"] {
                std::env::remove_var(k);
            }
        }
    }
}

struct Played {
    h: Harness<'static, Rig>,
    marker: PathBuf,
    proj: PathBuf,
    runs: usize,
    _env: EnvGuard,
}

const LOGGER: &str = "extends Node2D\nconst P := \"MARKER\"\nvar st := {}\nvar sz := Vector2()\nfunc w(l):\n\tvar f = FileAccess.open(P, FileAccess.READ_WRITE if FileAccess.file_exists(P) else FileAccess.WRITE)\n\tf.seek_end()\n\tf.store_line(l)\n\tf.close()\nfunc _ready():\n\tw(\"READY\")\n\tw(\"VP %d,%d\" % [get_viewport().get_visible_rect().size.x, get_viewport().get_visible_rect().size.y])\n\tfor a in [\"jump\", \"sprint\"]:\n\t\tInputMap.add_action(a)\n\tvar j := InputEventKey.new()\n\tj.physical_keycode = KEY_SPACE\n\tInputMap.action_add_event(\"jump\", j)\n\tvar s := InputEventKey.new()\n\ts.physical_keycode = KEY_SHIFT\n\tInputMap.action_add_event(\"sprint\", s)\n\tif FileAccess.file_exists(\"res://capture.flag\"):\n\t\tInput.mouse_mode = Input.MOUSE_MODE_CAPTURED\n\t\tw(\"MODE %d\" % Input.mouse_mode)\nfunc _input(e):\n\tif e is InputEventKey:\n\t\tw(\"K %d %s %s phys=%d uni=%d shift=%d ctrl=%d\" % [e.keycode, \"dn\" if e.pressed else \"up\", \"echo\" if e.echo else \"new\", e.physical_keycode, e.unicode, int(e.shift_pressed), int(e.ctrl_pressed)])\n\telif e is InputEventMouseButton:\n\t\tw(\"B %d %s %.2f %.0f,%.0f\" % [e.button_index, \"dn\" if e.pressed else \"up\", e.factor, e.position.x, e.position.y])\n\telif e is InputEventMouseMotion:\n\t\tw(\"M %.0f,%.0f rel=%.0f,%.0f\" % [e.position.x, e.position.y, e.relative.x, e.relative.y])\nfunc _process(_d):\n\tvar keys := {\"SPACE\": KEY_SPACE, \"W\": KEY_W, \"A\": KEY_A, \"ONE\": KEY_1, \"SHIFT\": KEY_SHIFT, \"CTRL\": KEY_CTRL}\n\tfor n in keys:\n\t\tvar on: bool = Input.is_key_pressed(keys[n]) or Input.is_physical_key_pressed(keys[n])\n\t\tif on != st.get(n, false):\n\t\t\tst[n] = on\n\t\t\tw(n + (\"+\" if on else \"-\"))\n\tfor n in [\"jump\", \"sprint\"]:\n\t\tvar on2: bool = Input.is_action_pressed(n)\n\t\tif on2 != st.get(n, false):\n\t\t\tst[n] = on2\n\t\t\tw(\"act:\" + n + (\"+\" if on2 else \"-\"))\n\tvar s2 := Vector2(get_window().size)\n\tif s2 != sz:\n\t\tsz = s2\n\t\tw(\"SZ %d,%d\" % [s2.x, s2.y])\n";

fn boot(tag: &str, capture: bool) -> Option<Played> {
    let Some(bin) = std::env::var_os("KILN_GODOT") else {
        eprintln!("skipped: set KILN_GODOT");
        return None;
    };
    let dir = std::env::temp_dir().join(format!("kiln-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let t = newgame::TEMPLATES.iter().find(|t| t.id == "two_d").unwrap();
    let proj = newgame::create(&dir, "ShellGame", t, false).unwrap();
    let marker = dir.join("log.txt");
    std::fs::write(proj.join("k.gd"), LOGGER.replace("MARKER", &marker.display().to_string())).unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://k.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    if capture {
        std::fs::write(proj.join("capture.flag"), "1").unwrap();
    }
    unsafe {
        std::env::set_var("KILN_ENGINE_SHOT", &proj);
        std::env::set_var("KILN_GODOT", &bin);
    }
    let mut r = rig();
    r.app.switch_to(suite::module("engine"));
    let h = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, r: &mut Rig| {
                let mut frame = eframe::Frame::_new_kittest();
                eframe::App::ui(&mut r.app, ui, &mut frame);
            },
            r,
        );
    let mut p = Played { h, marker, proj, runs: 0, _env: EnvGuard };
    let t0 = std::time::Instant::now();
    while p.h.query_all_by_label("Play").next().is_none() {
        p.h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(t0.elapsed().as_secs() < 90, "the Engine never became ready inside the Shell");
    }
    Some(p)
}

const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

fn key(k: Key, pressed: bool, mods: Modifiers) -> Event {
    Event::Key { key: k, physical_key: Some(k), pressed, repeat: false, modifiers: mods }
}

impl Played {
    fn settle(&mut self, ms: u64) {
        let t = std::time::Instant::now();
        while t.elapsed().as_millis() < ms as u128 {
            self.h.run_steps(1);
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.h.input_mut().events.extend(events);
        self.h.run_steps(1);
    }
    fn lines(&self) -> Vec<String> {
        std::fs::read_to_string(&self.marker).unwrap_or_default().lines().map(String::from).collect()
    }
    fn wait_for(&mut self, what: &str, secs: u64, f: impl Fn(&[String]) -> bool) {
        let t = std::time::Instant::now();
        loop {
            self.settle(60);
            let l = self.lines();
            if f(&l) {
                return;
            }
            assert!(t.elapsed().as_secs() < secs, "timed out waiting for {what}; the game log is {l:?}");
        }
    }
    /// Opens a script of the game in Code, as Forge's links do.
    fn open_code(&mut self, name: &str) {
        crate::modules::scripting::open_in_code(&self.proj, &self.proj.join(name), None);
        self.settle(3000);
    }
    fn play(&mut self) {
        self.runs += 1;
        let n = self.runs;
        self.h.query_all_by_label("Play").next().expect("no Play button").click();
        self.h.run_steps(3);
        self.wait_for("the game to start", 40, |l| l.iter().filter(|x| *x == "READY").count() >= n);
        self.settle(1500);
    }
    fn click_label(&mut self, label: &str) {
        self.h.query_all_by_label(label).next().unwrap_or_else(|| panic!("no widget labelled {label}")).click();
        self.h.run_steps(3);
    }
    /// A click on text of the status bar that does nothing: it only takes the keyboard from the game.
    fn click_away(&mut self) {
        self.h.query_all_by_label_contains(" selected").last().expect("no selection count in the status bar").click();
        self.h.run_steps(3);
    }
    /// Maximise, in the Game menu of the row above the game. On a narrow row the menu is only an icon, named by its tooltip.
    fn toggle_maximise(&mut self) {
        let folded = self.h.query_all_by_label_contains("Speed, screen shape").next();
        // The last one: the tab of the running game has the same name and comes first.
        let menu = folded.or_else(|| self.h.query_all_by_label("Game").last());
        menu.expect("no Game menu above the game").click();
        self.h.run_steps(3);
        self.settle(200);
        self.click_label("Maximise");
    }
    fn has_label(&self, label: &str) -> bool {
        self.h.query_all_by_label(label).next().is_some()
    }
    // A real keyboard sends Key and then Text for one press, in the same frame: send both, or tests miss what users hit.
    fn tap(&mut self, k: Key, mods: Modifiers, text: Option<&str>) {
        let mut down = vec![];
        if mods != Modifiers::NONE {
            // egui only updates Shift/Ctrl through ModifiersChanged, never from the modifiers carried by a key event.
            down.push(Event::ModifiersChanged(mods));
        }
        down.push(key(k, true, mods));
        if let Some(t) = text {
            down.push(Event::Text(t.into()));
        }
        self.frame(down);
        self.settle(90);
        let mut up = vec![key(k, false, mods)];
        if mods != Modifiers::NONE {
            up.push(Event::ModifiersChanged(Modifiers::NONE));
        }
        self.frame(up);
        self.settle(150);
    }
    fn count(&self, exact: &str) -> usize {
        self.lines().iter().filter(|l| l.as_str() == exact).count()
    }
    fn starts(&self, prefix: &str) -> usize {
        self.lines().iter().filter(|l| l.starts_with(prefix)).count()
    }
    fn go_home(&mut self) {
        let i = self.h.state_mut().idx("engine");
        self.h.state_mut().app.tabs[i].run_command("go:forge");
    }
    fn pane(&self) -> egui::Rect {
        self.h.ctx.read_response(egui::Id::unique("kiln_game_pane")).expect("the game pane was not drawn").rect
    }
    fn index_of(&self, exact: &str) -> Option<usize> {
        self.lines().iter().position(|l| l == exact)
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_game_gets_keys_the_way_a_real_keyboard_sends_them() {
    let Some(mut p) = boot("winit", false) else { return };
    p.play();
    let shift = Modifiers::SHIFT;
    p.frame(vec![Event::ModifiersChanged(shift)]);
    p.settle(500);
    p.frame(vec![key(Key::Space, true, shift), Event::Text(" ".into())]);
    for _ in 0..5 {
        p.settle(150);
        p.frame(vec![key(Key::Space, true, shift), Event::Text(" ".into())]);
    }
    p.settle(300);
    p.frame(vec![key(Key::Space, false, shift)]);
    p.settle(300);
    p.frame(vec![key(Key::A, true, shift), Event::Text("A".into())]);
    for _ in 0..3 {
        p.settle(150);
        p.frame(vec![key(Key::A, true, shift), Event::Text("A".into())]);
    }
    p.settle(300);
    p.frame(vec![key(Key::A, false, shift)]);
    p.settle(300);
    p.frame(vec![key(Key::Num1, true, Modifiers::NONE), Event::Text("1".into())]);
    p.settle(400);
    p.frame(vec![key(Key::Num1, false, Modifiers::NONE)]);
    p.settle(300);
    p.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    p.settle(600);
    let l = p.lines();
    println!("game log:\n{}", l.join("\n"));
    assert_eq!(p.count("SPACE+"), 1, "holding Space must press it once, not toggle it: {l:?}");
    assert_eq!(p.count("SPACE-"), 1, "{l:?}");
    assert!(p.index_of("SPACE+") < p.index_of("SPACE-"));
    assert_eq!((p.count("act:jump+"), p.count("act:jump-")), (1, 1), "the jump action flickered: {l:?}");
    assert_eq!(p.starts("K 32 dn new"), 1, "{l:?}");
    assert!(p.starts("K 32 dn echo") >= 3, "key repeat must arrive as echo events: {l:?}");
    assert!(
        l.iter().any(|x| x.starts_with("K 32 dn new") && x.contains("uni=32")),
        "the typed character should ride on the key event: {l:?}"
    );
    assert_eq!((p.count("SHIFT+"), p.count("SHIFT-")), (1, 1), "Shift alone never reached the game as a key: {l:?}");
    assert_eq!((p.count("act:sprint+"), p.count("act:sprint-")), (1, 1), "a Shift-bound action did not fire once: {l:?}");
    assert_eq!((p.count("A+"), p.count("A-")), (1, 1), "Shift+A toggled the A key through its text: {l:?}");
    assert_eq!((p.count("ONE+"), p.count("ONE-")), (1, 1), "{l:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_game_receives_every_key_except_escape_and_the_shell_keeps_out() {
    let Some(mut p) = boot("shortcuts", false) else { return };
    p.play();
    let (c, a, n) = (CTRL, Modifiers::ALT, Modifiers::NONE);
    let combos: [(Key, Modifiers, i64, &str); 13] = [
        (Key::F1, n, 4194332, "F1"),
        (Key::F3, n, 4194334, "F3"),
        (Key::K, c, 75, "Ctrl+K"),
        (Key::P, c, 80, "Ctrl+P"),
        (Key::S, c, 83, "Ctrl+S"),
        (Key::O, c, 79, "Ctrl+O"),
        (Key::N, c, 78, "Ctrl+N"),
        (Key::W, c, 87, "Ctrl+W"),
        (Key::ArrowLeft, a, 4194319, "Alt+Left"),
        (Key::P, Modifiers { shift: true, ..c }, 80, "Ctrl+Shift+P"),
        (Key::Tab, c, 4194306, "Ctrl+Tab"),
        (Key::Space, Modifiers::SHIFT, 32, "Shift+Space"),
        (Key::Space, c, 32, "Ctrl+Space"),
    ];
    for (k, m, _, _) in combos {
        p.tap(k, m, None);
    }
    let l = p.lines();
    for (_, m, code, name) in combos {
        assert!(
            l.iter().any(|x| x.starts_with(&format!("K {code} dn new")) && (!m.ctrl || x.contains("ctrl=1"))),
            "the game never saw {name}: {l:?}"
        );
    }
    let s = &p.h.state().app;
    assert!(s.palette.is_none(), "Ctrl+K, Ctrl+P or F3 opened the palette over a playing game");
    assert!(s.help.is_none(), "F1 opened Help over a playing game");
    assert_eq!(s.module.map(|m| m.id), Some("engine"), "a global shortcut moved away from the playing game");
    assert!(s.popped.is_empty() && s.unsaved.is_none(), "Ctrl+Shift+P or Ctrl+W acted on the Engine while playing");
    p.click_away();
    p.settle(200);
    p.tap(Key::K, c, None);
    assert!(p.h.state().app.palette.is_some(), "once the game does not have the keyboard, Ctrl+K must open the palette again");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_second_run_gets_the_keyboard_after_stop_and_play() {
    let Some(mut p) = boot("replay", false) else { return };
    p.play();
    p.tap(Key::Q, Modifiers::NONE, Some("q"));
    assert!(p.starts("K 81 dn") >= 1, "first run: {:?}", p.lines());
    p.tap(Key::Escape, Modifiers::NONE, None);
    p.settle(800);
    assert!(p.has_label("Play"), "Esc did not stop the game");
    p.play();
    p.tap(Key::Z, Modifiers::NONE, Some("z"));
    let l = p.lines();
    let second = l.iter().rposition(|x| x == "READY").unwrap();
    assert!(
        l[second..].iter().any(|x| x.starts_with("K 90 dn")),
        "the second run never got a key (focus was not given back to the game pane): {l:?}"
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_keys_never_stay_pressed_in_the_game() {
    let Some(mut p) = boot("stuck", false) else { return };
    p.play();
    p.frame(vec![key(Key::W, true, Modifiers::NONE), Event::Text("w".into())]);
    p.settle(500);
    assert_eq!(p.count("W+"), 1, "{:?}", p.lines());
    p.frame(vec![Event::WindowFocused(false)]);
    p.settle(500);
    assert_eq!(p.count("W-"), 1, "losing the window did not release the held key: {:?}", p.lines());
    p.frame(vec![key(Key::W, false, Modifiers::NONE), Event::WindowFocused(true)]);
    p.settle(300);
    p.click_away();
    p.settle(200);
    let pane = p.pane();
    p.frame(vec![
        Event::PointerMoved(pane.center()),
        Event::PointerButton { pos: pane.center(), button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
    ]);
    p.frame(vec![Event::PointerButton {
        pos: pane.center(),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
    p.settle(300);
    p.frame(vec![key(Key::W, true, Modifiers::NONE), Event::Text("w".into())]);
    p.settle(500);
    assert_eq!(p.count("W+"), 2, "{:?}", p.lines());
    p.click_away();
    p.settle(300);
    assert_eq!(p.count("W-"), 2, "clicking away from the game did not release the held key: {:?}", p.lines());
    p.frame(vec![key(Key::W, false, Modifiers::NONE)]);
    let pane = p.pane();
    p.frame(vec![
        Event::PointerMoved(pane.center()),
        Event::PointerButton { pos: pane.center(), button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
    ]);
    p.frame(vec![Event::PointerButton {
        pos: pane.center(),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
    p.settle(300);
    p.frame(vec![key(Key::W, true, Modifiers::NONE), Event::Text("w".into())]);
    p.settle(500);
    assert_eq!(p.count("W+"), 3, "{:?}", p.lines());
    p.go_home();
    p.settle(500);
    assert_eq!(p.count("W-"), 3, "leaving the Stage while a key is held left it pressed in the game: {:?}", p.lines());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_leaving_the_engine_tab_releases_held_keys_and_coming_back_gives_the_keyboard_back() {
    let Some(mut p) = boot("tabaway", false) else { return };
    p.play();
    p.frame(vec![key(Key::W, true, Modifiers::NONE), Event::Text("w".into())]);
    p.settle(500);
    assert_eq!(p.count("W+"), 1, "{:?}", p.lines());
    p.h.state_mut().app.switch_to(suite::module("paint"));
    p.settle(600);
    assert_eq!(p.count("W-"), 1, "a key held while another module was shown stayed pressed in the game: {:?}", p.lines());
    p.frame(vec![key(Key::W, false, Modifiers::NONE)]);
    p.h.state_mut().app.switch_to(suite::module("engine"));
    p.settle(1200);
    p.frame(vec![key(Key::W, true, Modifiers::NONE), Event::Text("w".into())]);
    p.settle(500);
    assert_eq!(p.count("W+"), 2, "coming back to the playing game did not give it the keyboard back: {:?}", p.lines());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_held_key_is_released_in_the_engine_when_the_game_stops() {
    let Some(mut p) = boot("stopheld", false) else { return };
    p.play();
    p.frame(vec![key(Key::W, true, Modifiers::NONE), Event::Text("w".into())]);
    p.settle(500);
    assert_eq!(p.count("W+"), 1);
    p.tap(Key::Escape, Modifiers::NONE, None);
    p.settle(800);
    assert!(p.has_label("Play"));
    p.play();
    p.settle(500);
    let l = p.lines();
    let second = l.iter().rposition(|x| x == "READY").unwrap();
    assert!(!l[second..].iter().any(|x| x == "W+"), "a key held when the game stopped is still pressed in the next run: {l:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_mouse_reaches_the_game_where_it_is_drawn_with_buttons_wheel_and_relative_motion() {
    let Some(mut p) = boot("mouse", false) else { return };
    p.play();
    p.settle(2500);
    let pane = p.pane();
    let a = pane.center();
    let b = a + egui::vec2(30.0, 10.0);
    p.frame(vec![Event::PointerMoved(a)]);
    p.settle(200);
    p.frame(vec![Event::PointerMoved(b)]);
    p.settle(300);
    let btn = |button, pressed| Event::PointerButton { pos: b, button, pressed, modifiers: Modifiers::NONE };
    for button in [egui::PointerButton::Primary, egui::PointerButton::Secondary, egui::PointerButton::Middle] {
        p.frame(vec![btn(button, true)]);
        p.settle(120);
        p.frame(vec![btn(button, false)]);
        p.settle(120);
    }
    p.frame(vec![Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    }]);
    p.settle(150);
    p.frame(vec![Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -4.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    }]);
    p.settle(150);
    let outside = egui::pos2(20.0, 400.0);
    p.frame(vec![Event::PointerMoved(outside)]);
    p.settle(100);
    p.frame(vec![Event::PointerButton { pos: outside, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    p.settle(100);
    p.frame(vec![Event::PointerButton { pos: outside, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    p.settle(400);
    let l = p.lines();
    println!("pane {pane:?}\ngame log:\n{}", l.join("\n"));
    let nums = |s: &str, after: &str| -> Vec<f32> {
        s.split(after).nth(1).unwrap_or("").split(' ').next().unwrap_or("").split(',').filter_map(|v| v.parse().ok()).collect()
    };
    let vp = l.iter().find(|x| x.starts_with("VP ")).map(|x| nums(x, "VP ")).unwrap_or_default();
    assert_eq!(vp.len(), 2, "{l:?}");
    let motion: Vec<&String> = l.iter().filter(|x| x.starts_with("M ")).collect();
    let first = motion.first().map(|m| nums(m, "M ")).unwrap_or_default();
    assert!(
        first.len() == 2 && (first[0] - vp[0] / 2.0).abs() < 4.0 && (first[1] - vp[1] / 2.0).abs() < 4.0,
        "the middle of the game pane must be the middle of the game (clicks land where the picture is drawn, also when the pane and the game have different shapes): the game saw {first:?}, its screen is {vp:?}, the pane is {pane:?}"
    );
    // In the game's own pixels: the pane may show the game smaller than it is.
    let second = motion.get(1).map(|m| nums(m, "M ")).unwrap_or_default();
    let rel = motion.get(1).map(|m| nums(m, "rel=")).unwrap_or_default();
    assert!(
        rel.len() == 2 && second.len() == 2 && rel[0] > 25.0 && rel[1] > 8.0 && (0..2).all(|i| (second[i] - first[i] - rel[i]).abs() < 2.0),
        "mouse motion never carried its relative movement (look and drag controls need it): {motion:?}"
    );
    for (i, name) in [(1, "left"), (2, "right"), (3, "middle")] {
        assert!(p.starts(&format!("B {i} dn")) == 1 && p.starts(&format!("B {i} up")) == 1, "{name} button: {l:?}");
    }
    assert!(l.iter().any(|x| x.starts_with("B 4 dn 1.00")), "one wheel notch up should be factor 1: {l:?}");
    assert!(l.iter().any(|x| x.starts_with("B 5 dn 0.1")), "a touchpad scroll of 4 points must be a small fraction of a notch: {l:?}");
    assert_eq!(p.starts("B 1 dn"), 1, "a click outside the game pane was sent to the game: {l:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_game_reports_and_applies_its_mouse_mode() {
    let Some(mut p) = boot("mousemode", true) else { return };
    p.play();
    assert_eq!(p.count("MODE 2"), 1, "a game that captures the mouse reads the mode back as something else: {:?}", p.lines());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_game_keeps_the_keyboard_through_maximise_restore_and_resize() {
    let Some(mut p) = boot("layout", false) else { return };
    p.play();
    p.tap(Key::Q, Modifiers::NONE, Some("q"));
    let q0 = p.starts("K 81 dn");
    p.toggle_maximise();
    p.settle(900);
    assert!(!p.has_label("Properties"), "Maximise did not take effect");
    p.tap(Key::Q, Modifiers::NONE, Some("q"));
    assert!(p.starts("K 81 dn") > q0, "the keyboard did not follow the game into the maximised view: {:?}", p.lines());
    p.tap(Key::Space, Modifiers::SHIFT, Some(" "));
    assert!(
        p.lines().iter().any(|x| x.starts_with("K 32 dn new") && x.contains("shift=1")),
        "Shift+Space (sprint and jump) never reached the game"
    );
    assert!(!p.has_label("Properties"), "Shift+Space changed the layout while the game had the keyboard");
    let e0 = p.starts("K 69 dn");
    p.toggle_maximise();
    p.settle(900);
    p.tap(Key::E, Modifiers::NONE, Some("e"));
    assert!(p.starts("K 69 dn") > e0, "the keyboard did not follow the game back out of the maximised view");
    let big = p.pane().size();
    p.h.set_size(egui::vec2(1300.0, 760.0));
    p.settle(1500);
    let small = p.pane().size();
    assert!(small.y < big.y - 50.0, "the pane did not follow the window size: {big:?} -> {small:?}");
    let sz = p.lines().iter().rev().find(|x| x.starts_with("SZ ")).cloned().unwrap_or_default();
    let dims: Vec<f32> = sz.trim_start_matches("SZ ").split(',').filter_map(|v| v.parse().ok()).collect();
    assert!(
        dims.len() == 2 && (dims[0] / dims[1] - 16.0 / 9.0).abs() < 0.03 && dims[0] <= small.x + 2.0 && dims[1] <= small.y + 2.0,
        "the game window must keep the project's shape and fit the pane: the game says {sz:?}, the pane is {small:?} (was {big:?}), sizes so far {:?}",
        p.lines().iter().filter(|x| x.starts_with("SZ ") || x.starts_with("VP ")).collect::<Vec<_>>()
    );
    let r0 = p.starts("K 82 dn");
    p.tap(Key::R, Modifiers::NONE, Some("r"));
    assert!(p.starts("K 82 dn") > r0, "the keyboard was lost when the window was resized");
    p.tap(Key::Escape, Modifiers::NONE, None);
    p.settle(800);
    assert!(!p.has_label("Stop"), "Esc did not stop the game after the layout changes");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_ctrl_s_saves_the_open_scene_in_the_engine() {
    let Some(mut p) = boot("ctrls", false) else { return };
    p.settle(3000);
    let scene = p.proj.join("scenes/main.tscn");
    let before = std::fs::metadata(&scene).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1200));
    p.tap(Key::S, CTRL, None);
    let t = std::time::Instant::now();
    let mut changed = false;
    while t.elapsed().as_secs() < 10 {
        p.settle(100);
        if std::fs::metadata(&scene).unwrap().modified().unwrap() > before {
            changed = true;
            break;
        }
    }
    assert!(changed, "Ctrl+S did not save the scene: the Shell takes the shortcut for the file modules and the Engine never sees it");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_ctrl_s_saves_a_script_in_the_code_editor() {
    let Some(mut p) = boot("ctrlscode", false) else { return };
    p.open_code("k.gd");
    let file = p.proj.join("k.gd");
    let before = std::fs::read_to_string(&file).unwrap();
    p.h.query_by_role(egui::Role::MultilineTextInput).expect("the code editor is not showing").focus();
    p.settle(300);
    p.frame(vec![Event::Text("# typed in the editor\n".into())]);
    p.settle(300);
    p.tap(Key::S, CTRL, None);
    p.settle(800);
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("# typed in the editor") && after != before,
        "Ctrl+S in the code editor did not write the script: the Shell takes the shortcut before the editor sees it"
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_ctrl_shift_p_pops_the_module_out_and_ctrl_shift_tab_goes_back() {
    let mut r = rig();
    r.app.switch_to(suite::module("paint"));
    r.app.switch_to(suite::module("foley"));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, r: &mut Rig| {
                let mut frame = eframe::Frame::_new_kittest();
                eframe::App::ui(&mut r.app, ui, &mut frame);
            },
            r,
        );
    h.run_steps(3);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Tab);
    h.run_steps(3);
    assert_eq!(h.state().app.module.map(|m| m.id), Some("paint"), "Ctrl+Shift+Tab went forward instead of back");
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::P);
    h.run_steps(3);
    assert!(h.state().app.palette.is_none(), "Ctrl+Shift+P opened the palette instead of popping the workspace out");
    assert_eq!(h.state().app.popped.len(), 1, "Ctrl+Shift+P did not pop the module out");
}

#[test]
fn ctrl_shift_z_is_redo_only_and_a_shortcut_is_taken_once() {
    let ctx = egui::Context::default();
    let mut seen = (false, false, false);
    let mut raw = egui::RawInput::default();
    raw.events = vec![Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND | Modifiers::SHIFT,
    }];
    let _ = crate::theme::run_headless(&ctx, raw, |ui| {
        let c = ui.ctx().clone();
        seen.0 = take_key(&c, Modifiers::COMMAND, Key::Z);
        seen.1 = take_key(&c, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        seen.2 = take_key(&c, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    });
    assert_eq!(seen, (false, true, false), "Ctrl+Shift+Z must be redo only, and a shortcut is taken once");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_code_editor_closes_brackets_and_quotes_and_types_over_them() {
    let Some(mut p) = boot("autoclose", false) else { return };
    p.open_code("k.gd");
    let file = p.proj.join("k.gd");
    p.h.query_by_role(egui::Role::MultilineTextInput).expect("the code editor is not showing").focus();
    p.settle(300);
    for t in ["print", "(", "\"", "hi", "\"", ")", "\n", "var a = [", "1", "]", "\n", "var s = \"x\"", "\n"] {
        if t == "\n" {
            p.tap(Key::Enter, Modifiers::NONE, None);
        } else {
            p.frame(vec![Event::Text(t.into())]);
        }
        p.settle(120);
    }
    p.tap(Key::S, CTRL, None);
    p.settle(800);
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("print(\"hi\")\n") && after.contains("var a = [1]\n") && after.contains("var s = \"x\"\n"),
        "brackets and quotes were not closed and typed over cleanly:\n{after}"
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_code_editor_indents_after_a_colon_and_keeps_indent_on_enter() {
    let Some(mut p) = boot("autoindent", false) else { return };
    p.open_code("k.gd");
    let file = p.proj.join("k.gd");
    p.h.query_by_role(egui::Role::MultilineTextInput).expect("the code editor is not showing").focus();
    p.settle(300);
    for t in ["func hello():", "\n", "print(1)", "\n", "print(2)"] {
        if t == "\n" {
            p.tap(Key::Enter, Modifiers::NONE, None);
        } else {
            p.frame(vec![Event::Text(t.into())]);
        }
        p.settle(120);
    }
    p.tap(Key::S, CTRL, None);
    p.settle(800);
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(after.contains("func hello():\n\tprint(1)\n\tprint(2)"), "no auto-indent:\n{after}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_shell_code_editor_completes_names_with_ctrl_space_and_enter() {
    let Some(mut p) = boot("complete", false) else { return };
    p.open_code("k.gd");
    let file = p.proj.join("k.gd");
    p.h.query_by_role(egui::Role::MultilineTextInput).expect("the code editor is not showing").focus();
    p.settle(300);
    p.frame(vec![Event::Text("\nfunc t():\n\tqueue_fre".into())]);
    p.settle(300);
    p.tap(Key::Space, CTRL, None);
    p.settle(500);
    p.tap(Key::Enter, Modifiers::NONE, None);
    p.settle(300);
    p.tap(Key::S, CTRL, None);
    p.settle(800);
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(after.contains("queue_free"), "completion did not insert the name:\n{after}");
    assert!(!after.contains("queue_fre\n") && !after.contains("queue_frequeue"), "completion mangled the word:\n{after}");
}
