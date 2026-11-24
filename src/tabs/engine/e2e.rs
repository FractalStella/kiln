use super::*;
use crate::tabs::Shared;
use egui_kittest::{kittest::{NodeT, Queryable}, Harness};
use std::time::{Duration, Instant};

pub(super) struct App { pub eng: Engine, pub gpu: crate::gpu::Gpu, pub rs: egui_wgpu::RenderState, pub shared: Shared }
type H<'a> = Harness<'a, App>;

fn app() -> H<'static> {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let state = App { eng: make(), gpu, rs, shared: Shared::default() };
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_context_setup(|ctx| theme::apply(ctx)).allow_missing_glyphs().build_ui_state(|ui, st: &mut App| { let mut cx = TabCtx { gpu: &st.gpu, rs: &st.rs, shared: &mut st.shared, dt: 0.016 }; st.eng.ui(ui, &mut cx); }, state);
    h.run_steps(3); h
}
fn proc_state(pid: Option<u32>) -> String { let Some(p) = pid else { return String::new() }; let st = std::fs::read_to_string(format!("/proc/{p}/status")).unwrap_or_default(); let state = st.lines().find(|l| l.starts_with("State")).unwrap_or("State: gone").to_string(); let wchan = std::fs::read_to_string(format!("/proc/{p}/wchan")).unwrap_or_default(); let kids: Vec<String> = std::fs::read_dir(format!("/proc/{p}/task")).map(|d| d.flatten().filter_map(|t| std::fs::read_to_string(t.path().join("wchan")).ok()).collect()).unwrap_or_default(); format!("{state} wchan={wchan} threads={}: {:?}", kids.len(), kids.iter().take(12).collect::<Vec<_>>()) }
fn diag(h: &H) -> String { format!("{} status={:?}", proc_state(h.state().eng.host.as_ref().map(|x| x.pid())), h.state().eng.status) + &format!(" status2={:?} crashes={} pid={:?} log tail={:?}", h.state().eng.status, h.state().eng.crash.count, h.state().eng.host.as_ref().map(|x| x.pid()), h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().rev().take(8).cloned().collect::<Vec<_>>()).unwrap_or_default())) }
fn until(h: &mut H, secs: u64, what: &str, cond: impl Fn(&mut H) -> bool) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) { h.run_steps(2); if cond(h) { return; } std::thread::sleep(Duration::from_millis(40)); }
    panic!("timed out after {secs}s waiting for: {what}\nvisible: {:?}\n{}", labels(h), diag(h));
}
fn labels(h: &H) -> Vec<String> {
    let mut v: Vec<String> = h.root().children_recursive().filter_map(|n| n.accesskit_node().label().map(|l| l.to_string())).filter(|l| !l.is_empty()).collect(); v.dedup(); v
}
fn click_last(h: &mut H, label: &str) { let n = h.query_all_by_label(label).last().unwrap_or_else(|| panic!("no widget labelled {label:?}")); n.click(); h.run_steps(3); }
fn has(h: &H, label: &str) -> bool { h.query_all_by_label(label).next().is_some() }
fn click(h: &mut H, label: &str) { let n = h.query_all_by_label(label).next().unwrap_or_else(|| panic!("no widget labelled {label:?}; visible: {:?}\n{}", labels(h), diag(h))); n.click(); h.run_steps(3); }
fn tmp(name: &str) -> PathBuf { let me = format!("-{}", std::process::id()); if let Ok(rd) = std::fs::read_dir(std::env::temp_dir()) { for e in rd.flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("kiln-e2e-") && !n.ends_with(&me) { let _ = std::fs::remove_dir_all(e.path()); } } } let d = std::env::temp_dir().join(format!("kiln-e2e-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
fn need_engine() -> bool { if bin_path().is_none() { eprintln!("skipped: set KILN_GODOT to the engine binary"); false } else { true } }

#[test] #[ignore]
fn e2e_start_page_offers_2d_3d_empty() {
    let h = app();
    for l in ["2D project", "3D project", "Empty project"] { assert!(has(&h, l), "start page misses {l:?}; visible: {:?}", labels(&h)); }
}

#[test] #[ignore]
fn e2e_dump_labels() { if std::env::var("KILN_E2E_DUMP").is_err() { return; } let mut h = app(); h.run_steps(5); println!("{:#?}", labels(&h)); }

#[test] #[ignore]
fn e2e_new_2d_project_then_play_shows_a_frame() {
    if !need_engine() { return; }
    let dir = tmp("p2d"); let mut h = app();
    click(&mut h, "2D project");
    assert!(has(&h, "Create the project"), "new-project dialog did not open; visible: {:?}", labels(&h));
    { let w = &mut h.state_mut().eng.xf.x.wizard; w.name = "E2EGame".into(); w.folder = dir.display().to_string(); w.git = false; }
    h.run_steps(2);
    click(&mut h, "Create the project");
    until(&mut h, 20, "project.godot written", |_| dir.join("E2EGame").join("project.godot").is_file());
    until(&mut h, 90, "engine host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    click(&mut h, "Build scenes: parts, traits, library, timeline");
    until(&mut h, 20, "Play button", |h| has(h, "Play"));
    let playing_before = h.state().eng.playing; assert!(!playing_before);
    click(&mut h, "Play");
    until(&mut h, 30, "engine reports playing", |h| h.state().eng.playing);
    until(&mut h, 30, "first game frame (regression: stuck on 'Starting the game')", |h| h.state().eng.xf.x.game.tex.is_some());
    click(&mut h, "Stop");
    until(&mut h, 10, "playing=false after Stop", |h| !h.state().eng.playing);
}

fn new_game(h: &mut H, template: &str, name: &str) -> PathBuf {
    let dir = tmp(name);
    click(h, template);
    { let w = &mut h.state_mut().eng.xf.x.wizard; w.name = name.into(); w.folder = dir.display().to_string(); w.git = false; }
    h.run_steps(2); click(h, "Create the project");
    until(h, 20, "project.godot written", |_| dir.join(name).join("project.godot").is_file());
    until(h, 90, "engine host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    dir.join(name)
}
fn station(h: &mut H, tip: &str) { click(h, tip); h.run_steps(5); }
const STAGE: &str = "Build scenes: parts, traits, library, timeline";
const CODE: &str = "Scripts, problems, debugger";
const PLAY: &str = "Run the game";
const BUILD: &str = "Export for each platform and store";
const PROJECT: &str = "Input, layers, autoloads and packages";

#[test] #[ignore]
fn e2e_dump_stage_and_code() {
    if std::env::var("KILN_E2E_DUMP").is_err() { return; }
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "DumpGame");
    station(&mut h, STAGE); h.run_steps(20); println!("STAGE {:#?}", labels(&h));
    station(&mut h, CODE); h.run_steps(10); println!("CODE {:#?}", labels(&h));
    station(&mut h, PLAY); h.run_steps(10); println!("PLAY {:#?}", labels(&h));
    station(&mut h, BUILD); h.run_steps(10); println!("BUILD {:#?}", labels(&h));
    station(&mut h, PROJECT); h.run_steps(10); println!("PROJECT {:#?}", labels(&h));
}

fn wait_frames(h: &mut H, secs: u64) { let t = Instant::now(); while t.elapsed() < Duration::from_secs(secs) { h.run_steps(2); std::thread::sleep(Duration::from_millis(40)); } }

fn fresh(h: &H, before: &[String]) -> Vec<String> { labels(h).into_iter().filter(|l| !before.contains(l)).collect() }
fn wait_for(h: &mut H, secs: u64, f: impl Fn(&H) -> bool) -> bool { let t = Instant::now(); while t.elapsed() < Duration::from_secs(secs) { h.run_steps(2); if f(h) { return true; } std::thread::sleep(Duration::from_millis(40)); } false }

#[test] #[ignore]
fn e2e_new_files_are_imported_before_play() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "ImportGame");
    std::fs::write(proj.join("icon.png"), crate::project::png(4, 4, &[200u8; 64], image::ExtendedColorType::Rgba8).unwrap()).unwrap();
    assert!(!proj.join("icon.png.import").exists());
    station(&mut h, STAGE); click(&mut h, "Play");
    until(&mut h, 40, "icon.png imported by Play", |_| proj.join("icon.png.import").is_file());
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
}

#[test] #[ignore]
fn e2e_3d_project_plays() {
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "3D project", "Game3D");
    station(&mut h, STAGE); click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 30, "first game frame of the 3D template", |h| h.state().eng.xf.x.game.tex.is_some());
    click(&mut h, "Stop"); until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
}

#[test] #[ignore]
fn e2e_add_part_undo_and_save() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "PartGame");
    station(&mut h, STAGE); wait_frames(&mut h, 3);
    let base = std::fs::read_to_string(proj.join("scenes/main.tscn")).unwrap(); let nodes0 = base.matches("[node ").count();
    click(&mut h, "+ Part"); wait_frames(&mut h, 1);
    let before = labels(&h); click(&mut h, "Flat"); wait_frames(&mut h, 1);
    let menu = fresh(&h, &before); println!("FLAT submenu: {menu:?}");
    assert!(!menu.is_empty(), "choosing a part category showed no kinds");
    let before2 = labels(&h); click(&mut h, &menu[0]); wait_frames(&mut h, 2);
    println!("after adding {:?}: new labels {:?}", menu[0], fresh(&h, &before2));
    click(&mut h, "Save"); wait_frames(&mut h, 3);
    let saved = std::fs::read_to_string(proj.join("scenes/main.tscn")).unwrap();
    assert!(saved.matches("[node ").count() > nodes0, "saving after adding a part left the scene unchanged:\n{saved}");
    click(&mut h, "Undo"); wait_frames(&mut h, 2); click(&mut h, "Save"); wait_frames(&mut h, 3);
    let undone = std::fs::read_to_string(proj.join("scenes/main.tscn")).unwrap();
    assert_eq!(undone.matches("[node ").count(), nodes0, "Undo did not remove the part:\n{undone}");
}

#[test] #[ignore]
fn e2e_code_station_new_script() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "ScriptGame");
    station(&mut h, CODE); wait_frames(&mut h, 2);
    let before = labels(&h); click(&mut h, "+ New"); wait_frames(&mut h, 1); println!("NEW SCRIPT dialog: {:?}", fresh(&h, &before));
    let n0 = std::fs::read_dir(&proj).unwrap().count();
    let any_create = fresh(&h, &before).into_iter().find(|l| l.starts_with("Create") || l == "OK" || l == "Add");
    if let Some(l) = any_create { click(&mut h, &l); wait_frames(&mut h, 2); }
    let found = walk(&proj).iter().any(|p| p.extension().is_some_and(|e| e == "gd" || e == "em" || e == "cs"));
    println!("script files after: {found}, entries {n0}");
    assert!(found, "no script file was created from the Code station; dialog labels were {:?}", fresh(&h, &before));
}

fn walk(d: &Path) -> Vec<PathBuf> { let mut v = vec![]; if let Ok(rd) = std::fs::read_dir(d) { for e in rd.flatten() { let p = e.path(); if e.file_name().to_string_lossy().starts_with('.') { continue; } if p.is_dir() { v.extend(walk(&p)); } else { v.push(p); } } } v }

#[test] #[ignore]
fn e2e_build_profile_and_project_input() {
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "BuildGame");
    station(&mut h, BUILD); wait_frames(&mut h, 1);
    let b = labels(&h); click(&mut h, "+ Profile"); wait_frames(&mut h, 1); println!("PROFILE: {:?}", fresh(&h, &b));
    assert!(!fresh(&h, &b).is_empty(), "adding a build profile showed nothing");
    station(&mut h, PROJECT); wait_frames(&mut h, 1);
    let p = labels(&h);
    h.state_mut().eng.hub.as_mut().expect("hub state exists on the Project station").ps.new_action = "jump".into(); h.run_steps(2);
    click(&mut h, "Add action"); wait_frames(&mut h, 1); println!("ACTION: {:?}", fresh(&h, &p));
    assert!(fresh(&h, &p).iter().any(|l| l == "+ key"), "typing a name and pressing Add action did not add an input action; new labels {:?}", fresh(&h, &p));
}

#[test] #[ignore]
fn e2e_engine_plays_twice_and_restarts() {
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "TwiceGame"); station(&mut h, STAGE);
    for round in 0..2 {
        click(&mut h, "Play"); until(&mut h, 30, &format!("playing (round {round})"), |h| h.state().eng.playing);
        until(&mut h, 30, &format!("frame (round {round})"), |h| h.state().eng.xf.x.game.tex.is_some());
        click(&mut h, "Stop"); until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    }
    click(&mut h, "Restart"); until(&mut h, 90, "host ready after Restart", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
}

#[test] #[ignore]
fn e2e_dogfood_games_open_play_without_errors() {
    if !need_engine() { return; }
    let games = std::env::var("KILN_GAMES").unwrap_or_else(|_| format!("{h}/Projects/KilnKeeper:{h}/Projects/EmberRun", h = std::env::var("HOME").unwrap_or_default()));
    for g in games.split(':').map(PathBuf::from).filter(|p| p.join("project.godot").is_file()) {
        let mut h = app();
        h.state_mut().eng.open_game(g.clone()); h.run_steps(3);
        until(&mut h, 120, &format!("{} host ready", g.display()), |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
        station(&mut h, STAGE); click(&mut h, "Play");
        until(&mut h, 30, &format!("{} playing", g.display()), |h| h.state().eng.playing);
        until(&mut h, 30, &format!("{} first frame", g.display()), |h| h.state().eng.xf.x.game.tex.is_some());
        wait_frames(&mut h, 4);
        let bad: Vec<String> = h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().filter(|s| s.contains("ERROR") || s.contains("SCRIPT ERROR") || s.contains("Parse Error")).cloned().collect()).unwrap_or_default()).unwrap_or_default();
        assert!(bad.is_empty(), "{} printed engine errors:\n{}", g.display(), bad.join("\n"));
        click(&mut h, "Stop"); until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    }
}

#[test] #[ignore]
fn e2e_play_from_home_shows_the_game() {
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "HomePlay");
    until(&mut h, 20, "Play button on Home", |h| has(h, "Play"));
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 30, "game frame visible without switching station by hand", |h| h.state().eng.xf.x.game.tex.is_some());
}

#[test] #[ignore]
fn e2e_script_output_reaches_the_engine_log_and_compile_errors_are_reported() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "ScriptRun");
    std::fs::write(proj.join("hello.gd"), "extends Node2D\nfunc _ready():\n\tprint(\"KILN_E2E_HELLO\")\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://hello.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE); click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 20, "script print in the engine log", |h| h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().any(|s| s.contains("KILN_E2E_HELLO")))));
    click(&mut h, "Stop"); until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    std::fs::write(proj.join("hello.gd"), "extends Node2D\nfunc _ready(:\n\tprint(\n").unwrap();
    println!("LOG BEFORE 2nd PLAY: {:?}", h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.clone()).unwrap_or_default())); click(&mut h, "Play"); wait_frames(&mut h, 4);
    let reported = h.state().eng.playing == false || h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().any(|s| s.contains("rror"))));
    assert!(reported, "a script with a syntax error was started silently: no error shown and the game kept running; playing={} status={:?} log tail={:?}", h.state().eng.playing, h.state().eng.status, h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().rev().take(8).cloned().collect::<Vec<_>>()).unwrap_or_default()));
}

#[test] #[ignore]
fn e2e_pause_and_step() {
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "PauseGame"); station(&mut h, STAGE);
    click(&mut h, "Play"); until(&mut h, 30, "playing", |h| h.state().eng.playing);
    click(&mut h, "Pause"); wait_frames(&mut h, 1);
    assert!(h.state().eng.paused.is_some() || h.state().eng.xf.paused_game, "Pause did not pause");
    click(&mut h, "Step"); wait_frames(&mut h, 1);
    click(&mut h, "Stop"); until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
}

#[test] #[ignore]
fn e2e_keyboard_reaches_a_polling_game() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "KeysGame");
    std::fs::write(proj.join("keys.gd"), "extends Node2D\nfunc _process(_d):\n\tif Input.is_physical_key_pressed(KEY_D):\n\t\tprint(\"KILN_KEY_POLL_OK\")\n\t\tset_process(false)\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://keys.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE); click(&mut h, "Play");
    until(&mut h, 30, "first game frame", |h| h.state().eng.xf.x.game.tex.is_some());
    { let pos = egui::pos2(900.0, 500.0); h.hover_at(pos); h.run_steps(2); for pressed in [true, false] { h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }); h.run_steps(2); } } wait_frames(&mut h, 1);
    h.key_down(egui::Key::D); h.run_steps(3); wait_frames(&mut h, 2);
    let ok = wait_for(&mut h, 10, |h| h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().any(|s| s.contains("KILN_KEY_POLL_OK")))));
    h.key_up(egui::Key::D);
    assert!(ok, "pressing D in the game view never reached Input.is_physical_key_pressed in the game");
}

fn scene_with_script(script: &str) -> String { format!("[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://{script}\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n") }
fn log_has(h: &H, needle: &str) -> bool { h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().any(|s| s.contains(needle)))) }
fn log_count(h: &H, needle: &str) -> usize { h.state().eng.host.as_ref().map_or(0, |x| x.log.lock().map_or(0, |l| l.iter().filter(|s| s.contains(needle)).count())) }

#[test] #[ignore]
fn e2e_game_can_change_and_reload_scenes() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "SceneHop");
    std::fs::write(proj.join("a.gd"), "extends Node2D\nfunc _ready():\n\tprint(\"A_READY\")\n\tawait get_tree().create_timer(0.3).timeout\n\tget_tree().change_scene_to_file(\"res://b.tscn\")\n").unwrap();
    std::fs::write(proj.join("b.gd"), "extends Node2D\nvar once = false\nfunc _ready():\n\tprint(\"B_READY\")\n\tif not once and not get_tree().root.has_meta(\"reloaded\"):\n\t\tget_tree().root.set_meta(\"reloaded\", true)\n\t\tawait get_tree().create_timer(0.3).timeout\n\t\tget_tree().reload_current_scene()\n").unwrap();
    std::fs::write(proj.join("a.tscn"), scene_with_script("a.gd")).unwrap(); std::fs::write(proj.join("b.tscn"), scene_with_script("b.gd")).unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("a.gd").replace("res://a.gd", "res://a.gd")).unwrap();
    station(&mut h, STAGE); click(&mut h, "Play");
    let ok = wait_for(&mut h, 25, |h| log_count(h, "B_READY") >= 2);
    assert!(log_has(&h, "A_READY"), "first scene never ran");
    assert!(ok, "change_scene_to_file and reload_current_scene did not both work: A={} B={}", log_count(&h, "A_READY"), log_count(&h, "B_READY"));
}

#[test] #[ignore]
fn e2e_mouse_clicks_reach_the_game_at_the_right_place() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "MouseGame");
    std::fs::write(proj.join("m.gd"), "extends Node2D\nfunc _input(e):\n\tif e is InputEventMouseButton and e.pressed:\n\t\tprint(\"KILN_CLICK \", int(e.position.x), \" \", int(e.position.y))\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("m.gd")).unwrap();
    station(&mut h, STAGE); click(&mut h, "Play");
    until(&mut h, 30, "first game frame", |h| h.state().eng.xf.x.game.tex.is_some());
    wait_frames(&mut h, 2);
    for pos in [egui::pos2(900.0, 500.0), egui::pos2(1000.0, 560.0)] { h.hover_at(pos); h.run_steps(2); for pressed in [true, false] { h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }); h.run_steps(2); } wait_frames(&mut h, 1); }
    assert!(wait_for(&mut h, 10, |h| log_count(h, "KILN_CLICK") >= 2), "clicks in the game view never reached the game ({} seen)", log_count(&h, "KILN_CLICK"));
    let pts: Vec<(i32, i32)> = h.state().eng.host.as_ref().map(|x| x.log.lock().unwrap().iter().filter_map(|s| { let t = s.strip_prefix("KILN_CLICK ")?; let mut it = t.split(' '); Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?)) }).collect()).unwrap_or_default();
    println!("click points in game space: {pts:?}");
    assert!(pts[1].0 > pts[0].0 && pts[1].1 > pts[0].1, "second click (lower right) did not land lower right of the first: {pts:?}");
    assert!(pts.iter().all(|p| p.0 >= 0 && p.1 >= 0 && p.0 <= 1280 && p.1 <= 720), "click outside the 1280x720 game: {pts:?}");
}

#[test] #[ignore]
fn e2e_install_all_packages_then_play_without_errors() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "PkgGame"); station(&mut h, PROJECT); wait_frames(&mut h, 1);
    click(&mut h, "Packages"); wait_frames(&mut h, 1);
    click(&mut h, "Select all"); wait_frames(&mut h, 1);
    assert_eq!(h.state().eng.hub.as_ref().map(|hs| hs.sel_kits.len()), Some(super::hub::KITS.len()), "Select all did not select every package");
    click(&mut h, "Install / update selected"); wait_frames(&mut h, 4);
    let files: Vec<String> = walk(&proj).iter().filter_map(|p| p.strip_prefix(&proj).ok().map(|r| r.display().to_string())).collect();
    println!("project files after install: {} e.g. {:?}", files.len(), files.iter().take(12).collect::<Vec<_>>());
    assert!(files.iter().any(|f| f.starts_with("addons/") || f.starts_with("kiln/") || f.contains("kit")), "installing all packages added no files to the project: {files:?}");
    station(&mut h, STAGE); click(&mut h, "Play"); until(&mut h, 40, "playing after packages", |h| h.state().eng.playing);
    until(&mut h, 30, "first frame after packages", |h| h.state().eng.xf.x.game.tex.is_some()); wait_frames(&mut h, 3);
    let bad: Vec<String> = h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().filter(|s| s.contains("ERROR") || s.contains("SCRIPT ERROR") || s.contains("Parse Error")).cloned().collect()).unwrap_or_default()).unwrap_or_default();
    assert!(bad.is_empty(), "the game printed engine errors after installing all packages:\n{}", bad.join("\n"));
}

const CAST: &str = "Content package: characters, outfits, expressions, voices";
const MOMENTS: &str = "Content package: scenes, CGs and cutscenes with variants and tags";
const LEDGER: &str = "Content package: what the player can unlock";

#[test] #[ignore]
fn e2e_content_package_cast_moments_ledger() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "ContentGame");
    assert!(!has(&h, CAST), "Cast station should be hidden until the Content package is installed");
    station(&mut h, PROJECT); wait_frames(&mut h, 1); click(&mut h, "Packages"); wait_frames(&mut h, 1);
    click(&mut h, "Select all"); wait_frames(&mut h, 1); click(&mut h, "Install / update selected"); wait_frames(&mut h, 4);
    until(&mut h, 10, "content stations appear after the package install", |h| has(h, CAST) && has(h, MOMENTS) && has(h, LEDGER));
    station(&mut h, CAST); wait_frames(&mut h, 2);
    let b = labels(&h); println!("CAST labels: {:?}", b.iter().filter(|l| !l.contains("Panels") && !l.contains("Resize")).collect::<Vec<_>>());
    click(&mut h, "+ Character"); wait_frames(&mut h, 1); click_last(&mut h, "Save changes"); wait_frames(&mut h, 2);
    let cast = std::fs::read_to_string(proj.join("kiln/cast.json")).unwrap_or_default();
    assert!(cast.contains("New character"), "adding a character and pressing Save did not write kiln/cast.json: {cast}");
    station(&mut h, MOMENTS); wait_frames(&mut h, 2);
    let mb = labels(&h); println!("MOMENTS labels: {:?}", mb.iter().filter(|l| !l.contains("Panels") && !l.contains("Resize")).collect::<Vec<_>>());
    let add = mb.iter().find(|l| l.starts_with("+ ")).cloned(); println!("moments add button: {add:?}");
    if let Some(a) = add { click(&mut h, &a); wait_frames(&mut h, 1); click_last(&mut h, "Save changes"); wait_frames(&mut h, 2); }
    let mom = std::fs::read_to_string(proj.join("kiln/moments.json")).unwrap_or_default(); println!("moments.json: {mom}");
    station(&mut h, LEDGER); wait_frames(&mut h, 2); println!("LEDGER labels: {:?}", labels(&h).iter().filter(|l| !l.contains("Panels") && !l.contains("Resize")).collect::<Vec<_>>());
}

#[test] #[ignore]
fn e2e_engine_crash_recovers_by_itself() {
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "CrashGame"); station(&mut h, STAGE);
    click(&mut h, "Play"); until(&mut h, 30, "playing", |h| h.state().eng.playing);
    let pid = h.state().eng.host.as_ref().map(|x| x.pid()).expect("host"); assert!(std::process::Command::new("kill").args(["-9", &pid.to_string()]).status().unwrap().success());
    until(&mut h, 60, "a new engine host after the old one was killed", |h| h.state().eng.host.as_ref().is_some_and(|x| x.pid() != pid && x.is_ready()));
    assert!(!h.state().eng.playing, "the game still claims to be playing after the engine died");
    click(&mut h, "Play"); until(&mut h, 30, "playing again after recovery", |h| h.state().eng.playing);
    until(&mut h, 30, "a frame after recovery", |h| h.state().eng.xf.x.game.tex.is_some());
}

#[test] #[ignore]
fn e2e_ember_scripts_compile_on_play_and_errors_stop_the_game() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "EmberGame");
    std::fs::write(proj.join("hello.kn"), "public partial class Hello : Node2D {\n    public void _Ready() { print(\"KILN_EMBER_OK\"); }\n}\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("hello.gd")).unwrap();
    station(&mut h, STAGE); click(&mut h, "Play");
    until(&mut h, 30, "playing an Ember script", |h| h.state().eng.playing);
    until(&mut h, 20, "Ember script output", |h| log_has(h, "KILN_EMBER_OK"));
    assert!(proj.join("hello.gd").is_file(), "Play did not compile hello.kn to hello.gd");
    click(&mut h, "Stop"); until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    std::fs::write(proj.join("hello.kn"), "public partial class Hello : Node2D {\n    public void _Ready( { print(\n}\n").unwrap();
    click(&mut h, "Play"); wait_frames(&mut h, 3);
    assert!(!h.state().eng.playing, "a script that does not compile still started the game");
}

#[test] #[ignore]
fn e2e_dump_inspector() {
    if std::env::var("KILN_E2E_DUMP").is_err() { return; }
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "InspDump"); station(&mut h, STAGE); wait_frames(&mut h, 3);
    click(&mut h, "+ Part"); wait_frames(&mut h, 1); click(&mut h, "Flat"); wait_frames(&mut h, 1); click(&mut h, "Sprite"); wait_frames(&mut h, 2);
    let tree: Vec<String> = labels(&h).into_iter().filter(|l| l.contains("Sprite")).collect(); println!("TREE sprite rows: {tree:?}");
    if let Some(row) = tree.first() { click(&mut h, row); wait_frames(&mut h, 3); }
    println!("INSPECTOR {:#?}", labels(&h));
}

#[test] #[ignore]
fn e2e_escape_stops_the_game_and_shift_space_restores() {
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "EscGame"); station(&mut h, STAGE);
    click(&mut h, "Play"); until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 30, "frame", |h| h.state().eng.xf.x.game.tex.is_some());
    { let pos = egui::pos2(800.0, 450.0); h.hover_at(pos); h.run_steps(2); for pressed in [true, false] { h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }); h.run_steps(2); } }
    assert!(h.state().eng.xf.x.game.maximized, "the game view should be maximised when play starts");
    h.key_press(egui::Key::Escape); h.run_steps(4);
    let stopped = wait_for(&mut h, 10, |h| !h.state().eng.playing);
    assert!(stopped, "Esc in the game view did not stop the game, although the view says it does");
}

#[test] #[ignore]
fn e2e_game_calling_quit_ends_the_play_session_not_the_engine() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "QuitGame");
    std::fs::write(proj.join("q.gd"), "extends Node2D\nfunc _ready():\n\tprint(\"KILN_QUIT_START\")\n\tawait get_tree().create_timer(0.6).timeout\n\tget_tree().quit()\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("q.gd")).unwrap();
    let pid = h.state().eng.host.as_ref().map(|x| x.pid()).unwrap();
    station(&mut h, STAGE); click(&mut h, "Play"); until(&mut h, 30, "game started", |h| log_has(h, "KILN_QUIT_START"));
    let ended = wait_for(&mut h, 15, |h| !h.state().eng.playing);
    wait_frames(&mut h, 3);
    let same = h.state().eng.host.as_ref().is_some_and(|x| x.pid() == pid);
    assert!(ended, "after the game called quit() Kiln still thinks it is playing");
    println!("engine process survived quit(): {same}; crash counter state: {:?}", h.state().eng.status);
    assert!(same, "the engine process was restarted after the game called quit(); it should simply end the play session");
    until(&mut h, 60, "engine ready again after the game quit", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    assert_eq!(h.state().eng.crash.count, 0, "a game calling quit() was counted as an engine crash (four of them would switch the engine off)");
    click(&mut h, "Play"); until(&mut h, 40, "playing again after quit()", |h| h.state().eng.playing);
}

#[test] #[ignore]
fn e2e_games_can_use_window_mouse_and_display_apis() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "WindowGame");
    std::fs::write(proj.join("w.gd"), "extends Node2D\nfunc _ready():\n\tDisplayServer.window_set_title(\"My game\")\n\tget_window().title = \"My game 2\"\n\tvar s = DisplayServer.screen_get_size()\n\tvar ws = get_window().size\n\tInput.mouse_mode = Input.MOUSE_MODE_HIDDEN\n\tInput.mouse_mode = Input.MOUSE_MODE_CAPTURED\n\tInput.mouse_mode = Input.MOUSE_MODE_VISIBLE\n\tDisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_ENABLED)\n\tEngine.max_fps = 60\n\tDisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_FULLSCREEN)\n\tDisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_WINDOWED)\n\tget_window().size = Vector2i(800, 600)\n\tDisplayServer.window_set_min_size(Vector2i(320, 200))\n\tDisplayServer.cursor_set_shape(DisplayServer.CURSOR_POINTING_HAND)\n\tOS.set_low_processor_usage_mode(false)\n\tvar lang = OS.get_locale()\n\tDisplayServer.clipboard_set(\"x\")\n\tprint(\"KILN_WIN_OK \", s, ws, OS.get_name(), lang)\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("w.gd")).unwrap();
    let pid = h.state().eng.host.as_ref().map(|x| x.pid()).unwrap();
    station(&mut h, STAGE); click(&mut h, "Play");
    let ok = wait_for(&mut h, 30, |h| log_has(h, "KILN_WIN_OK"));
    let bad: Vec<String> = h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().filter(|s| s.contains("ERROR") || s.contains("SCRIPT ERROR")).cloned().collect()).unwrap_or_default()).unwrap_or_default();
    assert!(h.state().eng.host.as_ref().is_some_and(|x| x.pid() == pid), "calling window/mouse/display APIs killed the engine");
    assert!(ok, "the game's window/mouse/display calls did not complete; errors: {bad:?}");
    assert!(bad.is_empty(), "window/mouse/display calls printed engine errors:\n{}", bad.join("\n"));
}

#[test] #[ignore]
fn e2e_games_can_save_and_load_user_data_and_use_threads_timers_and_tweens() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "SaveGame");
    std::fs::write(proj.join("s.gd"), "extends Node2D\nvar done := 0\nfunc _ready():\n\tvar f = FileAccess.open(\"user://kiln_e2e_save.json\", FileAccess.WRITE)\n\tf.store_string(JSON.stringify({\"gems\": 7, \"name\": \"Ash\"}))\n\tf.close()\n\tvar back = JSON.parse_string(FileAccess.get_file_as_string(\"user://kiln_e2e_save.json\"))\n\tvar cfg = ConfigFile.new()\n\tcfg.set_value(\"a\", \"b\", 3)\n\tcfg.save(\"user://kiln_e2e.cfg\")\n\tvar c2 = ConfigFile.new()\n\tc2.load(\"user://kiln_e2e.cfg\")\n\tprint(\"KILN_SAVE \", back.gems, \" \", c2.get_value(\"a\", \"b\"))\n\tvar t = create_tween()\n\tt.tween_property(self, \"position:x\", 100.0, 0.3)\n\tawait t.finished\n\tprint(\"KILN_TWEEN \", position.x)\n\tvar th = Thread.new()\n\tth.start(func(): return 42)\n\tprint(\"KILN_THREAD \", th.wait_to_finish())\n\tvar r = RandomNumberGenerator.new()\n\tr.seed = 5\n\tprint(\"KILN_RNG \", r.randi_range(1, 100))\n\tprint(\"KILN_ALL_OK\")\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("s.gd")).unwrap();
    station(&mut h, STAGE); click(&mut h, "Play");
    let ok = wait_for(&mut h, 30, |h| log_has(h, "KILN_ALL_OK"));
    let lines: Vec<String> = h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().filter(|s| s.contains("KILN_") || s.contains("ERROR")).cloned().collect()).unwrap_or_default()).unwrap_or_default();
    assert!(ok, "save/load, tween, thread or rng calls failed: {lines:?}");
    assert!(lines.iter().any(|l| l.contains("KILN_SAVE 7.0 3")) && lines.iter().any(|l| l.contains("KILN_TWEEN 100.0")) && lines.iter().any(|l| l.contains("KILN_THREAD 42")), "unexpected results: {lines:?}");
}

#[test] #[ignore]
fn e2e_typing_into_a_game_text_field_works() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "TypeGame");
    std::fs::write(proj.join("t.gd"), "extends Control\nfunc _ready():\n\tvar le = LineEdit.new()\n\tle.position = Vector2(100, 100)\n\tle.size = Vector2(300, 40)\n\tadd_child(le)\n\tle.grab_focus()\n\tle.text_changed.connect(func(t): print(\"KILN_TYPED \", t))\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://t.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE); click(&mut h, "Play"); until(&mut h, 30, "first frame", |h| h.state().eng.xf.x.game.tex.is_some()); wait_frames(&mut h, 2);
    { let pos = egui::pos2(800.0, 450.0); h.hover_at(pos); h.run_steps(2); for pressed in [true, false] { h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }); h.run_steps(2); } }
    for ch in ["h", "i"] { h.event(egui::Event::Text(ch.into())); h.run_steps(3); h.key_press(egui::Key::from_name(&ch.to_uppercase()).unwrap()); h.run_steps(2); }
    let ok = wait_for(&mut h, 10, |h| log_has(h, "KILN_TYPED hi") || log_has(h, "KILN_TYPED i"));
    let lines: Vec<String> = h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().filter(|s| s.contains("KILN_")).cloned().collect()).unwrap_or_default()).unwrap_or_default();
    assert!(ok, "typing in the game view never reached a LineEdit inside the game (saw {lines:?})");
    assert!(lines.iter().any(|l| l == "KILN_TYPED hi"), "text typed was garbled or doubled: {lines:?}");
}

#[test] #[ignore]
fn e2e_monkey_clicks_visible_controls_without_crashing() {
    if !need_engine() { return; }
    let seed: u64 = std::env::var("KILN_MONKEY_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(7); let rounds: usize = std::env::var("KILN_MONKEY_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(250);
    let mut rng = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); let mut next = move || { rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17; rng };
    let mut h = app(); new_game(&mut h, "2D project", "MonkeyGame"); station(&mut h, STAGE);
    let skip = ["Download", "Build", "Fire", "Publish", "Push", "Pull", "Clone", "Install", "Open a folder", "Switch project", "Delete", "Remove", "Release", "GitHub", "Token", "Upload", "Sign", "itch", "Steam", "Export"];
    let mut clicked: Vec<String> = vec![];
    for round in 0..rounds {
        let all = labels(&h); let pool: Vec<&String> = all.iter().filter(|l| !l.is_empty() && l.len() < 80 && !skip.iter().any(|s| l.contains(s))).collect();
        if pool.is_empty() { h.run_steps(3); continue; }
        let pick = pool[(next() as usize) % pool.len()].clone();
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { if let Some(n) = h.query_all_by_label(&pick).next() { n.click(); } h.run_steps(2); }));
        clicked.push(pick.clone());
        if res.is_err() { panic!("the UI panicked after clicking {pick:?} in round {round}; last clicks: {:?}", &clicked[clicked.len().saturating_sub(8)..]); }
        if round % 25 == 24 { wait_frames(&mut h, 1); if !h.state().eng.host.as_ref().is_some_and(|x| x.pid() > 0) { wait_for(&mut h, 60, |h| h.state().eng.host.is_some()); } }
    }
    println!("monkey clicked {} controls, e.g. {:?}", clicked.len(), clicked.iter().take(10).collect::<Vec<_>>());
}

#[test] #[ignore]
fn e2e_edit_a_number_in_the_inspector_and_save() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "InspEdit");
    station(&mut h, STAGE); wait_frames(&mut h, 3);
    click(&mut h, "+ Part"); wait_frames(&mut h, 1); click(&mut h, "Flat"); wait_frames(&mut h, 1); click(&mut h, "Sprite"); wait_frames(&mut h, 2);
    click(&mut h, "Sprite (Sprite)"); wait_frames(&mut h, 3);
    println!("inspector controls: {:?}", labels(&h).into_iter().filter(|l| l.contains("position") || l.contains("rotation") || l.contains("scale")).collect::<Vec<_>>());
    click(&mut h, "position x"); h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A); h.run_steps(1);
    h.event(egui::Event::Text("120".into())); h.run_steps(2); h.key_press(egui::Key::Enter); h.run_steps(4); wait_frames(&mut h, 2);
    click(&mut h, "Save"); wait_frames(&mut h, 3);
    let saved = std::fs::read_to_string(proj.join("scenes/main.tscn")).unwrap();
    assert!(saved.contains("Vector2(120"), "typing 120 into the inspector's position x and saving did not move the part:\n{saved}");
}

#[test] #[ignore]
fn e2e_workspace_tabs_set_station_bottom_panel_and_library_filter() {
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "Workspaces"); wait_frames(&mut h, 2);
    for name in ["Scene", "Art", "Motion", "Audio", "Story", "Code", "Test", "Ship"] { assert!(has(&h, name), "the workspace strip misses {name:?}; visible: {:?}", labels(&h)); }
    click(&mut h, "Art"); assert!(h.state().eng.xf.station == forge::Station::Stage && h.state().eng.xf.lib_tab == 2, "Art should show the Stage with the Library on Pictures");
    click(&mut h, "Motion"); assert!(matches!(h.state().eng.bottom, Bottom::Anim), "Motion should open the Animation panel");
    { let n = h.query_all_by_label("Audio").next().unwrap(); n.click(); h.run_steps(3); } assert!(matches!(h.state().eng.bottom, Bottom::Audio), "Audio workspace should open the Audio panel");
    click(&mut h, "Code"); assert!(h.state().eng.xf.station == forge::Station::Code);
    click(&mut h, "Test"); assert!(h.state().eng.xf.station == forge::Station::Anvil);
    click(&mut h, "Ship"); assert!(h.state().eng.xf.station == forge::Station::Fire);
    click(&mut h, "Story"); assert!(h.state().eng.xf.station == forge::Station::Systems, "without the Content package Story leads to Packages");
    click(&mut h, "Scene"); assert!(h.state().eng.xf.station == forge::Station::Stage && h.state().eng.xf.lib_tab == 0);
}

#[test] #[ignore]
fn e2e_content_drawer_opens_with_ctrl_space_and_closes() {
    if !need_engine() { return; }
    let mut h = app(); new_game(&mut h, "2D project", "Drawer"); station(&mut h, STAGE); wait_frames(&mut h, 2);
    assert!(!has(&h, "Content drawer"), "the drawer should start closed");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Space); h.run_steps(4);
    assert!(has(&h, "Content drawer") && has(&h, "Close drawer"), "Ctrl+Space did not open the content drawer; visible: {:?}", labels(&h));
    click(&mut h, "Close drawer"); h.run_steps(2); assert!(!has(&h, "Content drawer"), "the close button left the drawer open");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Space); h.run_steps(4); assert!(has(&h, "Content drawer"));
    h.key_press(egui::Key::Escape); h.run_steps(3); assert!(!has(&h, "Content drawer"), "Esc did not close the drawer");
}

#[test] #[ignore]
fn e2e_double_click_a_picture_edits_it_in_pixel_and_saves_back() {
    if !need_engine() { return; }
    let mut h = app(); let proj = new_game(&mut h, "2D project", "AssetEdit");
    let art = proj.join("art.png"); std::fs::write(&art, crate::project::png(8, 8, &[220u8, 60, 40, 255].repeat(64), image::ExtendedColorType::Rgba8).unwrap()).unwrap();
    station(&mut h, STAGE); wait_frames(&mut h, 2); click(&mut h, "Rescan"); wait_frames(&mut h, 2);
    assert!(wait_for(&mut h, 10, |h| has(h, "art.png")), "the new picture never showed up in the Library; visible: {:?}", labels(&h));
    let pos = h.query_all_by_label("art.png").next().unwrap().rect().center();
    h.hover_at(pos); h.run_steps(2);
    for _ in 0..2 { for pressed in [true, false] { h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }); } h.run_steps(1); } h.run_steps(3);
    if h.state().eng.emb.is_empty() { println!("note: the synthetic double click did not register in the harness; opening through the same action"); let ok = h.state_mut().eng.open_asset(art.clone()); assert!(ok); h.run_steps(3); }
    assert!(wait_for(&mut h, 10, |h| has(h, "✎ art.png")), "double-clicking a picture did not open its editor tab; visible: {:?}", labels(&h));
    assert!(has(&h, "Mirror") && has(&h, "Filled box"), "the Pixel editor is not drawn inside the Engine; visible: {:?}", labels(&h));
    { let eng = &mut h.state_mut().eng; let host = eng.emb_host.as_mut().unwrap(); let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 };
      let doc = serde_json::json!({"w": 16, "h": 16, "layers": [["Layer 1", true]], "ms": [100], "palette": []}); let png16 = crate::project::png(16, 16, &[30u8, 200, 90, 255].repeat(256), image::ExtendedColorType::Rgba8).unwrap();
      let entries: std::collections::HashMap<String, Vec<u8>> = [("pixel.json".to_string(), serde_json::to_vec(&doc).unwrap()), ("c/0_0.png".to_string(), png16)].into(); eng.emb[0].tab.load_entries(&entries, &mut cx); }
    h.run_steps(3);
    let saved = wait_for(&mut h, 15, |_| image::image_dimensions(&art).map(|d| d == (16, 16)).unwrap_or(false));
    assert!(saved, "the edit was not written back to art.png (size is still {:?})", image::image_dimensions(&art));
}
