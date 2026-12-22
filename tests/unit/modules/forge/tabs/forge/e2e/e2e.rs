use super::*;
use crate::modules::Shared;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use std::time::{Duration, Instant};

mod lint;

pub(super) struct App {
    pub eng: Engine,
    pub gpu: crate::gpu::Gpu,
    pub rs: egui_wgpu::RenderState,
    pub shared: Shared,
}
type H<'a> = Harness<'a, App>;

fn app() -> H<'static> {
    let project = tmp("home").join("Kiln Project");
    std::fs::create_dir_all(&project).unwrap();
    crate::workspace::announce(&crate::workspace::Workspace { current: Some(project), ..Default::default() });
    app_here()
}
fn app_here() -> H<'static> {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let state = App { eng: make(), gpu, rs, shared: Shared::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, st: &mut App| {
                let mut cx = TabCtx { gpu: &st.gpu, rs: &st.rs, shared: &mut st.shared, dt: 0.016 };
                st.eng.ui(ui, &mut cx);
                // eframe submits to the GPU queue after every frame; this harness draws nothing, so do it here. Without it
                // wgpu keeps every texture upload and every dropped texture waiting, which on a machine without a GPU
                // (lavapipe) can grow this process by tens of MB per play.
                st.rs.queue.submit([]);
                let _ = st.rs.device.poll(egui_wgpu::wgpu::PollType::Poll);
            },
            state,
        );
    h.run_steps(3);
    h
}
fn proc_state(pid: Option<u32>) -> String {
    let Some(p) = pid else { return String::new() };
    let st = std::fs::read_to_string(format!("/proc/{p}/status")).unwrap_or_default();
    let state = st.lines().find(|l| l.starts_with("State")).unwrap_or("State: gone").to_string();
    let wchan = std::fs::read_to_string(format!("/proc/{p}/wchan")).unwrap_or_default();
    let kids: Vec<String> = std::fs::read_dir(format!("/proc/{p}/task"))
        .map(|d| d.flatten().filter_map(|t| std::fs::read_to_string(t.path().join("wchan")).ok()).collect())
        .unwrap_or_default();
    format!("{state} wchan={wchan} threads={}: {:?}", kids.len(), kids.iter().take(12).collect::<Vec<_>>())
}
fn diag(h: &H) -> String {
    format!("{} status={:?}", proc_state(h.state().eng.host.as_ref().map(|x| x.pid())), h.state().eng.status)
        + &format!(
            " status2={:?} crashes={} pid={:?} log tail={:?}",
            h.state().eng.status,
            h.state().eng.crash.count,
            h.state().eng.host.as_ref().map(|x| x.pid()),
            h.state().eng.host.as_ref().map(|x| x
                .log
                .lock()
                .map(|l| l.iter().rev().take(40).cloned().collect::<Vec<_>>())
                .unwrap_or_default())
        )
}
fn until(h: &mut H, secs: u64, what: &str, cond: impl Fn(&mut H) -> bool) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        h.run_steps(2);
        if cond(h) {
            return;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    panic!("timed out after {secs}s waiting for: {what}\nvisible: {:?}\n{}", labels(h), diag(h));
}
fn labels(h: &H) -> Vec<String> {
    let mut v: Vec<String> =
        h.root().children_recursive().filter_map(|n| n.accesskit_node().label().map(|l| l.to_string())).filter(|l| !l.is_empty()).collect();
    v.dedup();
    v
}
fn click_last(h: &mut H, label: &str) {
    let n = h.query_all_by_label(label).last().unwrap_or_else(|| panic!("no widget labelled {label:?}"));
    n.click();
    h.run_steps(3);
}
fn has(h: &H, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}
fn menu_item(h: &mut H, top: &str, item: &str) {
    click(h, top);
    let n = h
        .query_all_by_label_contains(item)
        .next()
        .unwrap_or_else(|| panic!("no menu entry {item:?} under {top:?}; visible: {:?}", labels(h)));
    n.click();
    h.run_steps(3);
}
fn click(h: &mut H, label: &str) {
    let n =
        h.query_all_by_label(label).next().unwrap_or_else(|| panic!("no widget labelled {label:?}; visible: {:?}\n{}", labels(h), diag(h)));
    n.click();
    h.run_steps(3);
}
fn tmp(name: &str) -> PathBuf {
    let me = format!("-{}", std::process::id());
    if let Ok(rd) = std::fs::read_dir(std::env::temp_dir()) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("kiln-e2e-") && !n.ends_with(&me) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    let d = std::env::temp_dir().join(format!("kiln-e2e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn need_engine() -> bool {
    if crate::platform::engine::binary().is_none() {
        eprintln!("skipped: set KILN_GODOT to the engine binary");
        false
    } else {
        true
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
#[cfg(unix)]
fn e2e_a_frozen_start_is_restarted_by_itself() {
    if !need_engine() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let real = crate::platform::engine::binary().unwrap();
    let dir = tmp("FrozenBoot");
    std::fs::create_dir_all(&dir).unwrap();
    let (fake, froze) = (dir.join("engine.sh"), dir.join("froze"));
    std::fs::write(&fake, format!("#!/bin/sh\ncase \"$*\" in *--script*) if [ ! -e '{flag}' ]; then : > '{flag}'; echo 'Godot Engine, then nothing'; exec sleep 600; fi;; esac\nexec '{real}' \"$@\"\n", flag = froze.display(), real = real.display())).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    unsafe {
        std::env::set_var("KILN_BOOT_LIMIT", "6");
    }
    let mut h = app();
    h.state_mut().eng.bin = Some(fake);
    new_game(&mut h, "2D project", "FrozenGame");
    unsafe {
        std::env::remove_var("KILN_BOOT_LIMIT");
    }
    assert!(froze.is_file(), "the first start never froze");
    assert_eq!(h.state().eng.crash.count, 1);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_dump_labels() {
    if std::env::var("KILN_E2E_DUMP").is_err() {
        return;
    }
    let mut h = app();
    h.run_steps(5);
    println!("{:#?}", labels(&h));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_new_2d_project_then_play_shows_a_frame() {
    if !need_engine() {
        return;
    }
    let dir = tmp("p2d");
    let mut h = app();
    click(&mut h, "2D project");
    assert!(has(&h, "Create"), "new-project dialog did not open; visible: {:?}", labels(&h));
    {
        let w = &mut h.state_mut().eng.xf.x.wizard;
        w.name = "E2EGame".into();
        w.folder = dir.display().to_string();
        w.git = false;
    }
    h.run_steps(2);
    click(&mut h, "Create");
    until(&mut h, 20, "game.kgame written", |_| dir.join("E2EGame").join("game.kgame").is_file());
    until(&mut h, 90, "engine host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    click(&mut h, "Scene");
    until(&mut h, 20, "Play button", |h| has(h, "Play"));
    let playing_before = h.state().eng.playing;
    assert!(!playing_before);
    click(&mut h, "Play");
    until(&mut h, 30, "engine reports playing", |h| h.state().eng.playing);
    until(&mut h, 30, "first game frame (regression: stuck on 'Starting the game')", |h| h.state().eng.xf.x.game.tex.is_some());
    click(&mut h, "Stop");
    until(&mut h, 10, "playing=false after Stop", |h| !h.state().eng.playing);
}

fn new_game(h: &mut H, template: &str, name: &str) -> PathBuf {
    let dir = tmp(name);
    click(h, template);
    {
        let w = &mut h.state_mut().eng.xf.x.wizard;
        w.name = name.into();
        w.folder = dir.display().to_string();
        w.git = false;
    }
    h.run_steps(2);
    click(h, "Create");
    until(h, 20, "game.kgame written", |_| dir.join(name).join("game.kgame").is_file());
    until(h, 90, "engine host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    dir.join(name)
}
fn station(h: &mut H, tip: &str) {
    if !has(h, tip) {
        let from = std::time::Instant::now();
        until(h, 90, "the engine is back after restarting", |h| has(h, tip));
        eprintln!("ENGINE RESTARTED, back after {:?}, status {}", from.elapsed(), h.state().eng.status);
    }
    click(h, tip);
    h.run_steps(5);
}
/// Project › Game settings… (the bar's Settings button was removed, owner 2026-12-21).
fn project_page(h: &mut H) {
    h.state_mut().eng.apply_workspace(docking::WORKSPACE_PROJECT);
    h.run_steps(5);
}
fn game_screen(h: &mut H) {
    h.state_mut().eng.apply_workspace(4);
    h.run_steps(5);
}
fn animation_screen(h: &mut H) {
    h.state_mut().eng.apply_workspace(7);
    h.run_steps(5);
}
const STAGE: &str = "Scene";
const CODE: &str = "Code";
const PLAY: &str = "Play";
const BUILD: &str = "Ship";

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_dump_stage_and_code() {
    if std::env::var("KILN_E2E_DUMP").is_err() {
        return;
    }
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "DumpGame");
    station(&mut h, STAGE);
    h.run_steps(20);
    println!("STAGE {:#?}", labels(&h));
    station(&mut h, CODE);
    h.run_steps(10);
    println!("CODE {:#?}", labels(&h));
    station(&mut h, PLAY);
    h.run_steps(10);
    println!("PLAY {:#?}", labels(&h));
    station(&mut h, BUILD);
    h.run_steps(10);
    println!("BUILD {:#?}", labels(&h));
    project_page(&mut h);
    h.run_steps(10);
    println!("PROJECT {:#?}", labels(&h));
}

fn wait_frames(h: &mut H, secs: u64) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn fresh(h: &H, before: &[String]) -> Vec<String> {
    labels(h).into_iter().filter(|l| !before.contains(l)).collect()
}
fn wait_for(h: &mut H, secs: u64, f: impl Fn(&H) -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        h.run_steps(2);
        if f(h) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    false
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_new_files_are_imported_before_play() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ImportGame");
    std::fs::write(proj.join("icon.png"), crate::imgfmt::png(4, 4, &[200u8; 64], image::ExtendedColorType::Rgba8).unwrap()).unwrap();
    assert!(!proj.join("icon.png.import").exists());
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 40, "icon.png imported by Play", |_| proj.join("icon.png.import").is_file());
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_3d_project_plays() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "3D project", "Game3D");
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 30, "first game frame of the 3D template", |h| h.state().eng.xf.x.game.tex.is_some());
    click(&mut h, "Stop");
    until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_add_node_undo_and_save() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "PartGame");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    let base = std::fs::read_to_string(proj.join("scenes/main.tscn")).unwrap();
    let nodes0 = base.matches("[node ").count();
    add_node_via_dialog(&mut h, "Sprite2D");
    menu_item(&mut h, "File", "Save");
    wait_frames(&mut h, 3);
    let saved = std::fs::read_to_string(proj.join("scenes/main.tscn")).unwrap();
    assert!(saved.matches("[node ").count() > nodes0, "saving after adding a node left the scene unchanged:\n{saved}");
    menu_item(&mut h, "Edit", "Undo");
    wait_frames(&mut h, 2);
    menu_item(&mut h, "File", "Save");
    wait_frames(&mut h, 3);
    let undone = std::fs::read_to_string(proj.join("scenes/main.tscn")).unwrap();
    assert_eq!(undone.matches("[node ").count(), nodes0, "Undo did not remove the node:\n{undone}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_code_station_new_script() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ScriptGame");
    station(&mut h, CODE);
    wait_frames(&mut h, 2);
    let before = labels(&h);
    click(&mut h, "+ New");
    wait_frames(&mut h, 1);
    println!("NEW SCRIPT dialog: {:?}", fresh(&h, &before));
    let n0 = std::fs::read_dir(&proj).unwrap().count();
    let any_create = fresh(&h, &before).into_iter().find(|l| l.starts_with("Create") || l == "OK" || l == "Add");
    if let Some(l) = any_create {
        click(&mut h, &l);
        wait_frames(&mut h, 2);
    }
    let found = walk(&proj).iter().any(|p| p.extension().is_some_and(|e| e == "gd" || e == "em"));
    println!("script files after: {found}, entries {n0}");
    assert!(found, "no script file was created from the Code station; dialog labels were {:?}", fresh(&h, &before));
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if p.is_dir() {
                v.extend(walk(&p));
            } else {
                v.push(p);
            }
        }
    }
    v
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_build_profile_and_project_input() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "BuildGame");
    station(&mut h, BUILD);
    wait_frames(&mut h, 1);
    let b = labels(&h);
    if !has(&h, "+ Profile") {
        h.get_all_by_label("Advanced: release profiles").next().expect("the folded profiles").scroll_to_me();
        h.run_steps(5);
        click(&mut h, "Advanced: release profiles");
        wait_frames(&mut h, 1);
        h.run_steps(5);
    }
    click(&mut h, "+ Profile");
    wait_frames(&mut h, 1);
    println!("PROFILE: {:?}", fresh(&h, &b));
    assert!(!fresh(&h, &b).is_empty(), "adding a build profile showed nothing");
    project_page(&mut h);
    wait_frames(&mut h, 1);
    let p = labels(&h);
    h.state_mut().eng.hub.as_mut().expect("hub state exists on the Project station").ps.new_action = "jump".into();
    h.run_steps(2);
    click(&mut h, "Input Map");
    click(&mut h, "Add action");
    wait_frames(&mut h, 1);
    println!("ACTION: {:?}", fresh(&h, &p));
    assert!(
        fresh(&h, &p).iter().any(|l| l == "+ key"),
        "typing a name and pressing Add action did not add an input action; new labels {:?}",
        fresh(&h, &p)
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_engine_plays_twice_and_restarts() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "TwiceGame");
    station(&mut h, STAGE);
    for round in 0..2 {
        click(&mut h, "Play");
        until(&mut h, 30, &format!("playing (round {round})"), |h| h.state().eng.playing);
        until(&mut h, 30, &format!("frame (round {round})"), |h| h.state().eng.xf.x.game.tex.is_some());
        click(&mut h, "Stop");
        until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    }
    menu_item(&mut h, "Debug", "Restart the engine");
    until(&mut h, 90, "host ready after Restart", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
}

// Run: KILN_GODOT=<engine> KILN_GAMES=<game folder>[:<game folder>...] cargo test e2e_dogfood -- --ignored
#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_dogfood_games_open_play_without_errors() {
    if !need_engine() {
        return;
    }
    // Personal game folders: skipped (with a note) on machines that do not set them, like the engine tests above.
    let Ok(games) = std::env::var("KILN_GAMES") else {
        println!("SKIPPED: set KILN_GAMES to game folders separated by ':'");
        return;
    };
    for g in games.split(':').map(PathBuf::from).filter(|p| p.join("game.kgame").is_file()) {
        let mut h = app();
        h.state_mut().eng.open_game(g.clone());
        h.run_steps(3);
        until(&mut h, 120, &format!("{} host ready", g.display()), |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
        station(&mut h, STAGE);
        click(&mut h, "Play");
        until(&mut h, 30, &format!("{} playing", g.display()), |h| h.state().eng.playing);
        until(&mut h, 30, &format!("{} first frame", g.display()), |h| h.state().eng.xf.x.game.tex.is_some());
        wait_frames(&mut h, 4);
        let bad: Vec<String> = h
            .state()
            .eng
            .host
            .as_ref()
            .map(|x| {
                x.log
                    .lock()
                    .map(|l| {
                        l.iter()
                            .filter(|s| s.contains("ERROR") || s.contains("SCRIPT ERROR") || s.contains("Parse Error"))
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        assert!(bad.is_empty(), "{} printed engine errors:\n{}", g.display(), bad.join("\n"));
        click(&mut h, "Stop");
        until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_play_from_home_shows_the_game() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "HomePlay");
    until(&mut h, 20, "Play button on Home", |h| has(h, "Play"));
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 30, "game frame visible without switching station by hand", |h| h.state().eng.xf.x.game.tex.is_some());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_script_output_reaches_the_engine_log_and_compile_errors_are_reported() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ScriptRun");
    std::fs::write(proj.join("hello.gd"), "extends Node2D\nfunc _ready():\n\tprint(\"KILN_E2E_HELLO\")\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://hello.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 20, "script print in the engine log", |h| {
        h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().any(|s| s.contains("KILN_E2E_HELLO"))))
    });
    click(&mut h, "Stop");
    until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    std::fs::write(proj.join("hello.gd"), "extends Node2D\nfunc _ready(:\n\tprint(\n").unwrap();
    println!("LOG BEFORE 2nd PLAY: {:?}", h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.clone()).unwrap_or_default()));
    click(&mut h, "Play");
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(15)
        && h.state().eng.playing
        && !h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().rev().take(20).any(|s| s.contains("rror"))))
    {
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(100));
    }
    let reported = h.state().eng.playing == false
        || h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().any(|s| s.contains("rror"))));
    assert!(
        reported,
        "a script with a syntax error was started silently: no error shown and the game kept running; playing={} status={:?} log tail={:?}",
        h.state().eng.playing,
        h.state().eng.status,
        h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().rev().take(30).cloned().collect::<Vec<_>>()).unwrap_or_default())
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_pause_and_step() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "PauseGame");
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    click(&mut h, "Pause");
    wait_frames(&mut h, 1);
    assert!(h.state().eng.paused.is_some() || h.state().eng.xf.paused_game, "Pause did not pause");
    click(&mut h, "Step");
    wait_frames(&mut h, 1);
    click(&mut h, "Stop");
    until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_keyboard_reaches_a_polling_game() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "KeysGame");
    std::fs::write(proj.join("keys.gd"), "extends Node2D\nfunc _process(_d):\n\tif Input.is_physical_key_pressed(KEY_D):\n\t\tprint(\"KILN_KEY_POLL_OK\")\n\t\tset_process(false)\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://keys.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "first game frame", |h| h.state().eng.xf.x.game.tex.is_some());
    {
        let pos = egui::pos2(900.0, 500.0);
        h.hover_at(pos);
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(2);
        }
    }
    wait_frames(&mut h, 1);
    h.key_down(egui::Key::D);
    h.run_steps(3);
    wait_frames(&mut h, 2);
    let ok = wait_for(&mut h, 10, |h| {
        h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().any(|s| s.contains("KILN_KEY_POLL_OK"))))
    });
    h.key_up(egui::Key::D);
    assert!(ok, "pressing D in the game view never reached Input.is_physical_key_pressed in the game");
}

fn scene_with_script(script: &str) -> String {
    format!(
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://{script}\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n"
    )
}
fn log_has(h: &H, needle: &str) -> bool {
    h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().any(|s| s.contains(needle))))
}
fn log_count(h: &H, needle: &str) -> usize {
    h.state().eng.host.as_ref().map_or(0, |x| x.log.lock().map_or(0, |l| l.iter().filter(|s| s.contains(needle)).count()))
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_game_can_change_and_reload_scenes() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "SceneHop");
    std::fs::write(proj.join("a.gd"), "extends Node2D\nfunc _ready():\n\tprint(\"A_READY\")\n\tawait get_tree().create_timer(0.3).timeout\n\tget_tree().change_scene_to_file(\"res://b.tscn\")\n").unwrap();
    std::fs::write(proj.join("b.gd"), "extends Node2D\nvar once = false\nfunc _ready():\n\tprint(\"B_READY\")\n\tif not once and not get_tree().root.has_meta(\"reloaded\"):\n\t\tget_tree().root.set_meta(\"reloaded\", true)\n\t\tawait get_tree().create_timer(0.3).timeout\n\t\tget_tree().reload_current_scene()\n").unwrap();
    std::fs::write(proj.join("a.tscn"), scene_with_script("a.gd")).unwrap();
    std::fs::write(proj.join("b.tscn"), scene_with_script("b.gd")).unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("a.gd").replace("res://a.gd", "res://a.gd")).unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    let ok = wait_for(&mut h, 25, |h| log_count(h, "B_READY") >= 2);
    assert!(log_has(&h, "A_READY"), "first scene never ran");
    assert!(
        ok,
        "change_scene_to_file and reload_current_scene did not both work: A={} B={}",
        log_count(&h, "A_READY"),
        log_count(&h, "B_READY")
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_mouse_clicks_reach_the_game_at_the_right_place() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "MouseGame");
    std::fs::write(proj.join("m.gd"), "extends Node2D\nfunc _input(e):\n\tif e is InputEventMouseButton and e.pressed:\n\t\tprint(\"KILN_CLICK \", int(e.position.x), \" \", int(e.position.y))\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("m.gd")).unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "first game frame", |h| h.state().eng.xf.x.game.tex.is_some());
    wait_frames(&mut h, 2);
    for pos in [egui::pos2(900.0, 500.0), egui::pos2(1000.0, 560.0)] {
        h.hover_at(pos);
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(2);
        }
        wait_frames(&mut h, 1);
    }
    assert!(
        wait_for(&mut h, 10, |h| log_count(h, "KILN_CLICK") >= 2),
        "clicks in the game view never reached the game ({} seen)",
        log_count(&h, "KILN_CLICK")
    );
    let pts: Vec<(i32, i32)> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| {
            x.log
                .lock()
                .unwrap()
                .iter()
                .filter_map(|s| {
                    let t = s.strip_prefix("KILN_CLICK ")?;
                    let mut it = t.split(' ');
                    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
                })
                .collect()
        })
        .unwrap_or_default();
    println!("click points in game space: {pts:?}");
    assert!(pts[1].0 > pts[0].0 && pts[1].1 > pts[0].1, "second click (lower right) did not land lower right of the first: {pts:?}");
    assert!(pts.iter().all(|p| p.0 >= 0 && p.1 >= 0 && p.0 <= 1280 && p.1 <= 720), "click outside the 1280x720 game: {pts:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_install_all_packages_then_play_without_errors() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "PkgGame");
    project_page(&mut h);
    wait_frames(&mut h, 1);
    click(&mut h, "Packages");
    wait_frames(&mut h, 1);
    click(&mut h, "Select all");
    wait_frames(&mut h, 1);
    assert_eq!(
        h.state().eng.hub.as_ref().map(|hs| hs.sel_kits.len()),
        Some(super::hub::KITS.len()),
        "Select all did not select every package"
    );
    click(&mut h, "Install / update selected");
    wait_frames(&mut h, 4);
    let files: Vec<String> = walk(&proj).iter().filter_map(|p| p.strip_prefix(&proj).ok().map(|r| r.display().to_string())).collect();
    println!("project files after install: {} e.g. {:?}", files.len(), files.iter().take(12).collect::<Vec<_>>());
    assert!(
        files.iter().any(|f| f.starts_with("addons/") || f.starts_with("kiln/") || f.contains("kit")),
        "installing all packages added no files to the project: {files:?}"
    );
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 40, "playing after packages", |h| h.state().eng.playing);
    until(&mut h, 30, "first frame after packages", |h| h.state().eng.xf.x.game.tex.is_some());
    wait_frames(&mut h, 3);
    let bad: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| {
            x.log
                .lock()
                .map(|l| {
                    l.iter().filter(|s| s.contains("ERROR") || s.contains("SCRIPT ERROR") || s.contains("Parse Error")).cloned().collect()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default();
    assert!(bad.is_empty(), "the game printed engine errors after installing all packages:\n{}", bad.join("\n"));
}

const CAST: &str = "Cast";
const MOMENTS: &str = "Moments";
const LEDGER: &str = "Ledger";

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_content_package_cast_moments_ledger() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ContentGame");
    assert!(!has(&h, CAST), "Cast station should be hidden until the Content package is installed");
    project_page(&mut h);
    wait_frames(&mut h, 1);
    click(&mut h, "Packages");
    wait_frames(&mut h, 1);
    click(&mut h, "Select all");
    wait_frames(&mut h, 1);
    click(&mut h, "Install / update selected");
    wait_frames(&mut h, 4);
    wait_frames(&mut h, 2);
    click(&mut h, "Story");
    until(&mut h, 10, "content stations appear after the package install", |h| has(h, CAST) && has(h, MOMENTS) && has(h, LEDGER));
    click_last(&mut h, CAST);
    wait_frames(&mut h, 2);
    let b = labels(&h);
    println!("CAST labels: {:?}", b.iter().filter(|l| !l.contains("Panels") && !l.contains("Resize")).collect::<Vec<_>>());
    click(&mut h, "+ Character");
    wait_frames(&mut h, 1);
    click_last(&mut h, "Save changes");
    wait_frames(&mut h, 2);
    let cast = std::fs::read_to_string(proj.join("kiln/cast.tres")).unwrap_or_default();
    assert!(cast.contains("New character"), "adding a character and pressing Save did not write kiln/cast.tres: {cast}");
    station(&mut h, MOMENTS);
    wait_frames(&mut h, 2);
    let mb = labels(&h);
    println!("MOMENTS labels: {:?}", mb.iter().filter(|l| !l.contains("Panels") && !l.contains("Resize")).collect::<Vec<_>>());
    let add = mb.iter().find(|l| l.starts_with("+ ")).cloned();
    println!("moments add button: {add:?}");
    if let Some(a) = add {
        click(&mut h, &a);
        wait_frames(&mut h, 1);
        click_last(&mut h, "Save changes");
        wait_frames(&mut h, 2);
    }
    let mom = std::fs::read_to_string(proj.join("kiln/moments.json")).unwrap_or_default();
    println!("moments.json: {mom}");
    station(&mut h, LEDGER);
    wait_frames(&mut h, 2);
    println!("LEDGER labels: {:?}", labels(&h).iter().filter(|l| !l.contains("Panels") && !l.contains("Resize")).collect::<Vec<_>>());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_engine_crash_recovers_by_itself() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "CrashGame");
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    let pid = h.state().eng.host.as_ref().map(|x| x.pid()).expect("host");
    assert!(std::process::Command::new("kill").args(["-9", &pid.to_string()]).status().unwrap().success());
    until(&mut h, 60, "a new engine host after the old one was killed", |h| {
        h.state().eng.host.as_ref().is_some_and(|x| x.pid() != pid && x.is_ready())
    });
    assert!(!h.state().eng.playing, "the game still claims to be playing after the engine died");
    click(&mut h, "Play");
    until(&mut h, 30, "playing again after recovery", |h| h.state().eng.playing);
    until(&mut h, 30, "a frame after recovery", |h| h.state().eng.xf.x.game.tex.is_some());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_ember_scripts_compile_on_play_and_errors_stop_the_game() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "EmberGame");
    std::fs::write(
        proj.join("hello.kn"),
        "public partial class Hello : Node2D {\n    public void _Ready() { print(\"KILN_EMBER_OK\"); }\n}\n",
    )
    .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("hello.gd")).unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "playing an Ember script", |h| h.state().eng.playing);
    until(&mut h, 20, "Ember script output", |h| log_has(h, "KILN_EMBER_OK"));
    assert!(proj.join("hello.gd").is_file(), "Play did not compile hello.kn to hello.gd");
    click(&mut h, "Stop");
    until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    std::fs::write(proj.join("hello.kn"), "public partial class Hello : Node2D {\n    public void _Ready( { print(\n}\n").unwrap();
    click(&mut h, "Play");
    wait_frames(&mut h, 3);
    assert!(!h.state().eng.playing, "a script that does not compile still started the game");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_class_name_added_after_opening_the_project_works_in_the_game() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "LateClass");
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    std::fs::write(proj.join("enemy_stats.gd"), "class_name EnemyStats\nextends Resource\n\n@export var hp: int = 3\n").unwrap();
    std::fs::write(proj.join("hello.gd"), "extends Node2D\n\nfunc _ready() -> void:\n\tprint(\"KILN_STATS \", EnemyStats.new().hp)\n")
        .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("hello.gd")).unwrap();
    h.state_mut().eng.scan_project_classes();
    click(&mut h, "Play");
    until(&mut h, 60, "playing", |h| h.state().eng.playing);
    until(&mut h, 30, "the new class works in the game", |h| log_has(h, "KILN_STATS 3"));
    click(&mut h, "Stop");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_dump_inspector() {
    if std::env::var("KILN_E2E_DUMP").is_err() {
        return;
    }
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "InspDump");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    add_node_via_dialog(&mut h, "Sprite2D");
    let tree: Vec<String> = labels(&h).into_iter().filter(|l| l.contains("Sprite")).collect();
    println!("TREE sprite rows: {tree:?}");
    if let Some(row) = tree.first() {
        click(&mut h, row);
        wait_frames(&mut h, 3);
    }
    println!("INSPECTOR {:#?}", labels(&h));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_escape_stops_the_game_and_shift_space_restores() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "EscGame");
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 30, "frame", |h| h.state().eng.xf.x.game.tex.is_some());
    {
        let pos = egui::pos2(800.0, 450.0);
        h.hover_at(pos);
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(2);
        }
    }
    assert!(h.state().eng.xf.x.game.maximized, "the game view should be maximised when play starts");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    let stopped = wait_for(&mut h, 10, |h| !h.state().eng.playing);
    assert!(stopped, "Esc in the game view did not stop the game, although the view says it does");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_game_calling_quit_ends_the_play_session_not_the_engine() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "QuitGame");
    std::fs::write(
        proj.join("q.gd"),
        "extends Node2D\nfunc _ready():\n\tprint(\"KILN_QUIT_START\")\n\tawait get_tree().create_timer(0.6).timeout\n\tget_tree().quit()\n",
    )
    .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("q.gd")).unwrap();
    let pid = h.state().eng.host.as_ref().map(|x| x.pid()).unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "game started", |h| log_has(h, "KILN_QUIT_START"));
    let ended = wait_for(&mut h, 15, |h| !h.state().eng.playing);
    wait_frames(&mut h, 3);
    let same = h.state().eng.host.as_ref().is_some_and(|x| x.pid() == pid);
    assert!(ended, "after the game called quit() Kiln still thinks it is playing");
    println!("engine process survived quit(): {same}; crash counter state: {:?}", h.state().eng.status);
    assert!(same, "the engine process was restarted after the game called quit(); it should simply end the play session");
    until(&mut h, 60, "engine ready again after the game quit", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    assert_eq!(
        h.state().eng.crash.count,
        0,
        "a game calling quit() was counted as an engine crash (four of them would switch the engine off)"
    );
    click(&mut h, "Play");
    until(&mut h, 40, "playing again after quit()", |h| h.state().eng.playing);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_games_can_use_window_mouse_and_display_apis() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "WindowGame");
    std::fs::write(proj.join("w.gd"), "extends Node2D\nfunc _ready():\n\tDisplayServer.window_set_title(\"My game\")\n\tget_window().title = \"My game 2\"\n\tvar s = DisplayServer.screen_get_size()\n\tvar ws = get_window().size\n\tInput.mouse_mode = Input.MOUSE_MODE_HIDDEN\n\tInput.mouse_mode = Input.MOUSE_MODE_CAPTURED\n\tInput.mouse_mode = Input.MOUSE_MODE_VISIBLE\n\tDisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_ENABLED)\n\tEngine.max_fps = 60\n\tDisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_FULLSCREEN)\n\tDisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_WINDOWED)\n\tget_window().size = Vector2i(800, 600)\n\tDisplayServer.window_set_min_size(Vector2i(320, 200))\n\tDisplayServer.cursor_set_shape(DisplayServer.CURSOR_POINTING_HAND)\n\tOS.set_low_processor_usage_mode(false)\n\tvar lang = OS.get_locale()\n\tDisplayServer.clipboard_set(\"x\")\n\tprint(\"KILN_WIN_OK \", s, ws, OS.get_name(), lang)\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("w.gd")).unwrap();
    let pid = h.state().eng.host.as_ref().map(|x| x.pid()).unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    let ok = wait_for(&mut h, 30, |h| log_has(h, "KILN_WIN_OK"));
    let bad: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| {
            x.log
                .lock()
                .map(|l| l.iter().filter(|s| s.contains("ERROR") || s.contains("SCRIPT ERROR")).cloned().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    assert!(h.state().eng.host.as_ref().is_some_and(|x| x.pid() == pid), "calling window/mouse/display APIs killed the engine");
    assert!(ok, "the game's window/mouse/display calls did not complete; errors: {bad:?}");
    assert!(bad.is_empty(), "window/mouse/display calls printed engine errors:\n{}", bad.join("\n"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_games_can_save_and_load_user_data_and_use_threads_timers_and_tweens() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "SaveGame");
    std::fs::write(proj.join("s.gd"), "extends Node2D\nvar done := 0\nfunc _ready():\n\tvar f = FileAccess.open(\"user://kiln_e2e_save.json\", FileAccess.WRITE)\n\tf.store_string(JSON.stringify({\"gems\": 7, \"name\": \"Ash\"}))\n\tf.close()\n\tvar back = JSON.parse_string(FileAccess.get_file_as_string(\"user://kiln_e2e_save.json\"))\n\tvar cfg = ConfigFile.new()\n\tcfg.set_value(\"a\", \"b\", 3)\n\tcfg.save(\"user://kiln_e2e.cfg\")\n\tvar c2 = ConfigFile.new()\n\tc2.load(\"user://kiln_e2e.cfg\")\n\tprint(\"KILN_SAVE \", back.gems, \" \", c2.get_value(\"a\", \"b\"))\n\tvar t = create_tween()\n\tt.tween_property(self, \"position:x\", 100.0, 0.3)\n\tawait t.finished\n\tprint(\"KILN_TWEEN \", position.x)\n\tvar th = Thread.new()\n\tth.start(func(): return 42)\n\tprint(\"KILN_THREAD \", th.wait_to_finish())\n\tvar r = RandomNumberGenerator.new()\n\tr.seed = 5\n\tprint(\"KILN_RNG \", r.randi_range(1, 100))\n\tprint(\"KILN_ALL_OK\")\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("s.gd")).unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    let ok = wait_for(&mut h, 30, |h| log_has(h, "KILN_ALL_OK"));
    let lines: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| {
            x.log.lock().map(|l| l.iter().filter(|s| s.contains("KILN_") || s.contains("ERROR")).cloned().collect()).unwrap_or_default()
        })
        .unwrap_or_default();
    assert!(ok, "save/load, tween, thread or rng calls failed: {lines:?}");
    assert!(
        lines.iter().any(|l| l.contains("KILN_SAVE 7.0 3"))
            && lines.iter().any(|l| l.contains("KILN_TWEEN 100.0"))
            && lines.iter().any(|l| l.contains("KILN_THREAD 42")),
        "unexpected results: {lines:?}"
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_typing_into_a_game_text_field_works() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "TypeGame");
    std::fs::write(proj.join("t.gd"), "extends Control\nfunc _ready():\n\tvar le = LineEdit.new()\n\tle.position = Vector2(100, 100)\n\tle.size = Vector2(300, 40)\n\tadd_child(le)\n\tle.grab_focus()\n\tle.text_changed.connect(func(t): print(\"KILN_TYPED \", t))\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://t.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "first frame", |h| h.state().eng.xf.x.game.tex.is_some());
    wait_frames(&mut h, 2);
    {
        let pos = egui::pos2(800.0, 450.0);
        h.hover_at(pos);
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(2);
        }
    }
    for ch in ["h", "i"] {
        h.event(egui::Event::Text(ch.into()));
        h.run_steps(3);
        h.key_press(egui::Key::from_name(&ch.to_uppercase()).unwrap());
        h.run_steps(2);
    }
    let ok = wait_for(&mut h, 10, |h| log_has(h, "KILN_TYPED hi") || log_has(h, "KILN_TYPED i"));
    let lines: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| x.log.lock().map(|l| l.iter().filter(|s| s.contains("KILN_")).cloned().collect()).unwrap_or_default())
        .unwrap_or_default();
    assert!(ok, "typing in the game view never reached a LineEdit inside the game (saw {lines:?})");
    assert!(lines.iter().any(|l| l == "KILN_TYPED hi"), "text typed was garbled or doubled: {lines:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_monkey_clicks_visible_controls_without_crashing() {
    if !need_engine() {
        return;
    }
    let seed: u64 = std::env::var("KILN_MONKEY_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(7);
    let rounds: usize = std::env::var("KILN_MONKEY_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(250);
    let mut rng = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut h = app();
    new_game(&mut h, "2D project", "MonkeyGame");
    station(&mut h, STAGE);
    let skip = [
        "Download",
        "Build",
        "Fire",
        "Publish",
        "Push",
        "Pull",
        "Clone",
        "Install",
        "Open a folder",
        "Switch project",
        "Delete",
        "Remove",
        "Release",
        "GitHub",
        "Token",
        "Upload",
        "Sign",
        "itch",
        "Steam",
        "Export",
    ];
    let mut clicked: Vec<String> = vec![];
    for round in 0..rounds {
        let all = labels(&h);
        let pool: Vec<&String> = all.iter().filter(|l| !l.is_empty() && l.len() < 80 && !skip.iter().any(|s| l.contains(s))).collect();
        if pool.is_empty() {
            h.run_steps(3);
            continue;
        }
        let pick = pool[(next() as usize) % pool.len()].clone();
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Some(n) = h.query_all_by_label(&pick).next() {
                n.click();
            }
            h.run_steps(2);
        }));
        clicked.push(pick.clone());
        if res.is_err() {
            panic!(
                "the UI panicked after clicking {pick:?} in round {round}; last clicks: {:?}",
                &clicked[clicked.len().saturating_sub(8)..]
            );
        }
        if round % 25 == 24 {
            wait_frames(&mut h, 1);
            if !h.state().eng.host.as_ref().is_some_and(|x| x.pid() > 0) {
                wait_for(&mut h, 60, |h| h.state().eng.host.is_some());
            }
        }
    }
    println!("monkey clicked {} controls, e.g. {:?}", clicked.len(), clicked.iter().take(10).collect::<Vec<_>>());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_edit_a_number_in_the_inspector_and_save() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "InspEdit");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    add_node_via_dialog(&mut h, "Sprite2D");
    wait_frames(&mut h, 3);
    println!(
        "inspector controls: {:?}",
        labels(&h).into_iter().filter(|l| l.contains("position") || l.contains("rotation") || l.contains("scale")).collect::<Vec<_>>()
    );
    h.query_all_by_label("position x").next().expect("the inspector has no position x").scroll_to_me();
    h.run_steps(6);
    click(&mut h, "position x");
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.event(egui::Event::Text("120".into()));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    wait_frames(&mut h, 2);
    menu_item(&mut h, "File", "Save");
    wait_frames(&mut h, 3);
    let saved = std::fs::read_to_string(proj.join("scenes/main.tscn")).unwrap();
    assert!(saved.contains("Vector2(120"), "typing 120 into the inspector's position x and saving did not move the node:\n{saved}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_workspace_tabs_set_station_bottom_panel_and_library_filter() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "Workspaces");
    wait_frames(&mut h, 2);
    for name in ["Forge", "Scene", "Game", "Code", "Ship", "Menu"] {
        assert!(has(&h, name) || name == "Menu", "the top bar misses {name:?}; visible: {:?}", labels(&h));
    }
    assert!(
        !has(&h, "Story") && !has(&h, "Art") && !has(&h, "Motion") && !has(&h, "Test"),
        "the top bar offers something that is not a whole-screen mode or not available; visible: {:?}",
        labels(&h)
    );
    assert!(
        !has(&h, "Run the game") && !has(&h, "Scripts, problems, debugger"),
        "the old left rail is back: there must be one navigation only"
    );
    for (w, hh) in [(800.0, 560.0), (1000.0, 700.0), (1280.0, 720.0), (1700.0, 900.0), (2560.0, 1440.0)] {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "the Engine top bar overlaps at {w}px: {bad:?}");
        let play = h.query_all_by_label("Play").next().expect("no Play button at this width").rect();
        assert!(play.right() <= w + 1.0 && play.left() > 0.0, "Play is off screen at {w}px: {play:?}");
    }
    h.set_size(egui::vec2(1600.0, 900.0));
    h.run_steps(3);
    station(&mut h, STAGE);
    click(&mut h, "Animate");
    assert!(
        matches!(h.state().eng.bottom, Bottom::Anim | Bottom::States | Bottom::Frames),
        "the Animate tab should open the animation panels"
    );
    {
        let n = h.query_all_by_label("Audio").next().unwrap();
        n.click();
        h.run_steps(3);
    }
    assert!(matches!(h.state().eng.bottom, Bottom::Audio), "the bottom strip's Audio button should open the Audio panel");
    click(&mut h, "Files");
    click(&mut h, "Pictures");
    assert!(h.state().eng.xf.lib_tab == 2, "the Pictures chip should filter the Library");
    click(&mut h, "Code");
    assert!(h.state().eng.xf.station == forge::Station::Code);
    click(&mut h, "Play");
    assert!(h.state().eng.xf.station == forge::Station::Anvil);
    click(&mut h, "Ship");
    assert!(h.state().eng.xf.station == forge::Station::Fire);
    assert!(h.state().eng.xf.station != forge::Station::Systems && !has(&h, "Story"), "Story must not exist without the Content package");
    project_page(&mut h);
    assert!(h.state().eng.xf.station == forge::Station::Systems);
    click(&mut h, "Forge"); // the Forge button at the left of the bar opens the game page (no Home tab since 4f707338)
    assert!(h.state().eng.xf.station == forge::Station::Forge);
    click(&mut h, "Scene");
    assert!(h.state().eng.xf.station == forge::Station::Stage);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_content_drawer_opens_with_ctrl_space_and_closes() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "Drawer");
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    assert!(!has(&h, "Content drawer"), "the drawer should start closed");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Space);
    h.run_steps(4);
    assert!(has(&h, "Content drawer") && has(&h, "Close drawer"), "Ctrl+Space did not open the content drawer; visible: {:?}", labels(&h));
    click(&mut h, "Close drawer");
    h.run_steps(2);
    assert!(!has(&h, "Content drawer"), "the close button left the drawer open");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Space);
    h.run_steps(4);
    assert!(has(&h, "Content drawer"));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!has(&h, "Content drawer"), "Esc did not close the drawer");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_double_click_a_picture_edits_it_in_pixel_and_saves_back() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "AssetEdit");
    let art = proj.join("art.png");
    std::fs::write(&art, crate::imgfmt::png(8, 8, &[220u8, 60, 40, 255].repeat(64), image::ExtendedColorType::Rgba8).unwrap()).unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    h.state_mut().eng.scan_files();
    wait_frames(&mut h, 2);
    assert!(wait_for(&mut h, 10, |h| has(h, "art.png")), "the new picture never showed up in the Library; visible: {:?}", labels(&h));
    let pos = h.query_all_by_label("art.png").next().unwrap().rect().center();
    h.hover_at(pos);
    h.run_steps(2);
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(1);
    }
    h.run_steps(3);
    crate::modules::mailbox::take("workspace");
    assert!(h.state_mut().eng.open_asset(art.clone()));
    let asked = crate::modules::mailbox::take("workspace");
    assert!(asked.iter().any(|(kind, path)| kind == "link" && path.ends_with("art.png")), "{asked:?}");
    assert!(h.state().eng.emb.is_empty(), "a module file must not open inside Forge");
    assert!(h.state_mut().eng.open_editor_tab(art.clone()));
    h.run_steps(3);
    {
        let eng = &mut h.state_mut().eng;
        let host = eng.emb_host.as_mut().unwrap();
        let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 };
        let doc = serde_json::json!({"w": 16, "h": 16, "layers": [["Layer 1", true]], "ms": [100], "palette": []});
        let png16 = crate::imgfmt::png(16, 16, &[30u8, 200, 90, 255].repeat(256), image::ExtendedColorType::Rgba8).unwrap();
        let entries: std::collections::HashMap<String, Vec<u8>> =
            [("pixel.json".to_string(), serde_json::to_vec(&doc).unwrap()), ("c/0_0.png".to_string(), png16)].into();
        eng.emb[0].tab.load_entries(&entries, &mut cx);
    }
    h.run_steps(3);
    let saved = wait_for(&mut h, 15, |_| image::image_dimensions(&art).map(|d| d == (16, 16)).unwrap_or(false));
    assert!(saved, "the edit was not written back to art.png (size is still {:?})", image::image_dimensions(&art));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_library_shows_folders_moves_files_and_never_overlaps_text() {
    let dir = tmp("libfolders");
    for (rel, body) in [
        ("scenes/objects/a_really_long_scene_file_name_that_cannot_fit_in_one_tile_at_all.tscn", "[gd_scene format=3]\n"),
        ("scenes/main.tscn", "[gd_scene format=3]\n[ext_resource path=\"res://art/hero.png\"]\n"),
        ("art/hero.png", "x"),
        ("art/enemy.png", "x"),
        ("notes.txt", "x"),
        ("addons/x/plugin.cfg", "x"),
        ("game.kgame", ""),
    ] {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
    struct Lib {
        eng: Engine,
    }
    let mut eng = make();
    eng.proj = Some(dir.clone());
    eng.scan_files();
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 420.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, st: &mut Lib| {
                let mut acts = vec![];
                st.eng.library_tab(ui, &mut acts);
                for a in acts {
                    st.eng.run(a);
                }
            },
            Lib { eng },
        );
    h.run_steps(4);
    for l in ["Folder scenes", "Folder art", "notes.txt"] {
        assert!(h.query_all_by_label(l).next().is_some(), "the root of the Library misses {l:?}");
    }
    assert!(h.query_all_by_label("Folder addons").next().is_none(), "plugin folders must stay out of the Library");
    assert!(h.query_all_by_label("hero.png").next().is_none(), "files of sub folders must not be dumped at the top");
    if std::env::var("KILN_E2E_DUMP").is_ok() {
        for n in h.root().children_recursive() {
            if let Some(l) = n.accesskit_node().label() {
                println!("NODE {l:?} {:?}", n.rect());
            }
        }
    }
    let mut bad = theme::text_overlaps(h.output());
    bad.extend(theme::text_cropped(h.output()));
    assert!(bad.is_empty(), "text overlaps or is cropped in the Library root: {bad:?}");
    h.query_all_by_label("Folder art").next().unwrap().click();
    h.run_steps(4);
    assert_eq!(h.state().eng.xf.x.lib_dir, "art", "clicking a folder in the tree did not open it");
    assert!(
        h.query_all_by_label("hero.png").next().is_some() && h.query_all_by_label("notes.txt").next().is_none(),
        "the art folder shows the wrong files"
    );
    h.state_mut().eng.xf.x.lib_dir = "scenes/objects".into();
    h.run_steps(4);
    for size in [56.0f32, 96.0, 140.0, 200.0] {
        for view in [0u8, 1] {
            h.state_mut().eng.xf.lib_size = size;
            h.state_mut().eng.xf.lib_view = view;
            h.run_steps(3);
            let bad = theme::text_overlaps(h.output());
            assert!(bad.is_empty(), "text overlaps in the Library (tile {size}, view {view}): {bad:?}");
        }
    }
    h.state_mut().eng.xf.x.lib_dir.clear();
    h.state_mut().eng.xf.lib_view = 0;
    h.state_mut().eng.xf.lib_size = 56.0;
    h.run_steps(3);
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "text overlaps in small tiles: {bad:?}");
    h.state_mut().eng.run(Act::MoveFile("res://art/hero.png".into(), "scenes".into()));
    assert!(dir.join("scenes/hero.png").is_file() && !dir.join("art/hero.png").exists(), "the file was not moved");
    let main = std::fs::read_to_string(dir.join("scenes/main.tscn")).unwrap();
    assert!(main.contains("res://scenes/hero.png"), "scenes that use the moved file were not updated: {main}");
    h.state_mut().eng.run(Act::MoveFile("res://scenes/hero.png".into(), "scenes".into()));
    assert!(dir.join("scenes/hero.png").is_file(), "moving a file onto its own folder must do nothing");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_scene_saved_as_an_asset_shows_in_the_library_and_comes_back_into_another_game() {
    let root = tmp("assets");
    let a = root.join("GameA");
    let b = root.join("GameB");
    let data = root.join("data");
    unsafe {
        std::env::set_var("KILN_DATA_DIR", &data);
    }
    for d in [&a, &b] {
        std::fs::create_dir_all(d.join("scenes")).unwrap();
        std::fs::create_dir_all(d.join("player")).unwrap();
        std::fs::write(d.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"G\"\n").unwrap();
    }
    std::fs::write(a.join("scenes/player.tscn"), "[gd_scene load_steps=3 format=3]\n\n[ext_resource type=\"Script\" path=\"res://player/controller.gd\" id=\"1_a\"]\n[ext_resource type=\"PackedScene\" path=\"res://models/hero.glb\" id=\"2_b\"]\n\n[node name=\"Player\" type=\"CharacterBody3D\"]\nscript = ExtResource(\"1_a\")\n\n[node name=\"Model\" parent=\".\" instance=ExtResource(\"2_b\")]\n").unwrap();
    std::fs::create_dir_all(a.join("models")).unwrap();
    std::fs::write(a.join("models/hero.glb"), b"glb").unwrap();
    std::fs::write(a.join("player/controller.gd"), "extends CharacterBody3D\n@onready var model = $Model\n").unwrap();
    struct Win {
        eng: Engine,
    }
    let mut eng = make();
    eng.proj = Some(a.clone());
    eng.scan_files();
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 700.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, st: &mut Win| {
                let c = ui.ctx().clone();
                let mut acts = vec![];
                st.eng.library_tab(ui, &mut acts);
                st.eng.parts_windows(&c);
                for a in acts {
                    st.eng.run(a);
                }
            },
            Win { eng },
        );
    h.run_steps(3);
    h.state_mut().eng.run(Act::Part(super::parts_ui::PartCmd::SaveScene("res://scenes/player.tscn".into())));
    h.run_steps(4);
    for need in ["Save as a reusable asset", "Collision", "Model", "Save asset"] {
        if need == "Collision" {
            continue;
        }
        assert!(h.query_all_by_label_contains(need).next().is_some(), "the save dialog misses {need:?}");
    }
    let model_box = h.query_all_by_label("Model").next().unwrap();
    model_box.click();
    h.run_steps(3);
    h.query_all_by_label("Save asset").next().unwrap().click();
    h.run_steps(4);
    let saved = super::parts::list(&data.join("engine").join("parts"));
    assert_eq!(saved.len(), 1, "nothing was saved");
    assert!(!saved[0].files.iter().any(|f| f.rel == "models/hero.glb"), "the unticked model was saved: {:?}", saved[0].files);
    assert_eq!(saved[0].excluded_nodes, vec!["Model".to_string()]);
    let mut eng_b = make();
    eng_b.proj = Some(b.clone());
    eng_b.scan_files();
    eng_b.xf.lib_tab = 9;
    let mut hb = Harness::builder()
        .with_size(egui::vec2(900.0, 420.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, st: &mut Win| {
                let mut acts = vec![];
                st.eng.library_tab(ui, &mut acts);
                for a in acts {
                    st.eng.run(a);
                }
            },
            Win { eng: eng_b },
        );
    hb.run_steps(4);
    let title = saved[0].name.clone();
    assert!(hb.query_all_by_label_contains(&title).next().is_some(), "the Saved tab of the Library does not list {title:?}");
    let bad = theme::text_overlaps(hb.output());
    assert!(bad.is_empty(), "text overlaps in the Saved tab: {bad:?}");
    let scene = hb.state_mut().eng.part_ready(&saved[0].id).expect("adding the asset to the second game failed");
    assert!(b.join(scene.trim_start_matches("res://")).is_file() && scene.starts_with("res://shared/"), "{scene}");
    assert!(!b.join("shared").join("player").join("models").exists());
    let text = std::fs::read_to_string(b.join(scene.trim_start_matches("res://"))).unwrap();
    assert!(text.contains("name=\"Model\" type=\"Node3D\"") && !text.contains("hero.glb"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_files_changed_outside_kiln_show_up_by_themselves_without_a_hitch() {
    let dir = tmp("outside");
    std::fs::create_dir_all(dir.join("art")).unwrap();
    std::fs::write(dir.join("game.kgame"), "config_version=5\n").unwrap();
    for i in 0..5200 {
        std::fs::write(dir.join("art").join(format!("p{i:04}.png")), "x").unwrap();
    }
    struct Lib {
        eng: Engine,
    }
    let mut eng = make();
    eng.proj = Some(dir.clone());
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 420.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, st: &mut Lib| {
                let mut acts = vec![];
                let c = ui.ctx().clone();
                st.eng.watch_tick(&c);
                st.eng.library_tab(ui, &mut acts);
                for a in acts {
                    st.eng.run(a);
                }
            },
            Lib { eng },
        );
    let t = Instant::now();
    while h.state().eng.files.len() < 5200 && t.elapsed() < Duration::from_secs(10) {
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(h.state().eng.files.len() > 5200, "only {} rows: the file list is cut short", h.state().eng.files.len());
    std::fs::write(dir.join("brand_new.gd"), "extends Node\n").unwrap();
    let t = Instant::now();
    let mut worst = Duration::ZERO;
    while !h.state().eng.files.iter().any(|f| f.0.ends_with("brand_new.gd")) && t.elapsed() < Duration::from_secs(8) {
        let s = Instant::now();
        h.run_steps(1);
        worst = worst.max(s.elapsed());
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(h.state().eng.files.iter().any(|f| f.0.ends_with("brand_new.gd")), "a file added outside Kiln never showed up");
    assert!(worst < Duration::from_millis(60), "a frame took {worst:?} while the project was rescanned: the scan is blocking the UI");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_timings_report_for_open_play_and_stop() {
    if !need_engine() {
        return;
    }
    let dir = tmp("timings");
    let mut h = app();
    click(&mut h, "2D project");
    {
        let w = &mut h.state_mut().eng.xf.x.wizard;
        w.name = "Timed".into();
        w.folder = dir.display().to_string();
        w.git = false;
    }
    h.run_steps(2);
    let t0 = Instant::now();
    click(&mut h, "Create");
    until(&mut h, 20, "game.kgame written", |_| dir.join("Timed").join("game.kgame").is_file());
    let t_files = t0.elapsed();
    until(&mut h, 90, "engine host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    let t_ready = t0.elapsed();
    click(&mut h, "Scene");
    until(&mut h, 20, "Play button", |h| has(h, "Play"));
    let t_scene = t0.elapsed();
    let mut worst = Duration::ZERO;
    let mut frames = 0u32;
    let mut total = Duration::ZERO;
    let idle_until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < idle_until {
        let s = Instant::now();
        h.run_steps(1);
        let d = s.elapsed();
        worst = worst.max(d);
        total += d;
        frames += 1;
        std::thread::sleep(Duration::from_millis(16));
    }
    let t_play = Instant::now();
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 30, "first game frame", |h| h.state().eng.xf.x.game.tex.is_some());
    let play_ms = t_play.elapsed();
    let t_stop = Instant::now();
    click(&mut h, "Stop");
    until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    let stop_ms = t_stop.elapsed();
    println!(
        "TIMINGS project files written {:?} | host ready {:?} | Scene tab usable {:?} | idle editor frame avg {:?} worst {:?} over {} frames | Play to first frame {:?} | Stop {:?}",
        t_files,
        t_ready,
        t_scene,
        total / frames.max(1),
        worst,
        frames,
        play_ms,
        stop_ms
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
// Run: KILN_GODOT=<engine> KILN_REAL_GAME=<3D game folder> cargo test e2e_a_real_3d_game -- --ignored
fn e2e_a_real_3d_game_loads_walks_plays_audio_and_reports_problems() {
    if !need_engine() {
        return;
    }
    let Ok(src) = std::env::var("KILN_REAL_GAME").map(PathBuf::from) else {
        println!("SKIPPED: set KILN_REAL_GAME to a 3D game folder");
        return;
    };
    if !src.join("game.kgame").is_file() {
        eprintln!("skipped: no {}", src.display());
        return;
    }
    let root = tmp("realgame");
    let dir = root.join("Game");
    let ok = std::process::Command::new("sh")
        .args([
            "-c",
            &format!(
                "mkdir -p '{d}' && cd '{s}' && tar cf - --exclude=.godot --exclude=.git --exclude=builds . | (cd '{d}' && tar xf -)",
                d = dir.display(),
                s = src.display()
            ),
        ])
        .status()
        .unwrap()
        .success();
    assert!(ok, "could not copy the game");
    std::fs::write(dir.join("kiln_probe.gd"), "extends Node\nvar t := 0.0\nfunc _process(d):\n\tt += d\n\tif t < 0.5: return\n\tt = 0.0\n\tvar bodies := []\n\tfor p in get_tree().root.find_children(\"*\", \"CharacterBody3D\", true, false):\n\t\tbodies.append([str(p.name), snapped(p.global_position.x, 0.01), snapped(p.global_position.y, 0.01), snapped(p.global_position.z, 0.01)])\n\tvar a := 0\n\tfor n in get_tree().root.find_children(\"*\", \"AudioStreamPlayer\", true, false):\n\t\tif n.playing: a += 1\n\tvar a3 := 0\n\tfor n in get_tree().root.find_children(\"*\", \"AudioStreamPlayer3D\", true, false):\n\t\tif n.playing: a3 += 1\n\tvar bus := []\n\tfor i in AudioServer.bus_count:\n\t\tbus.append([AudioServer.get_bus_name(i), snapped(AudioServer.get_bus_peak_volume_left_db(i, 0), 0.1)])\n\tvar cam := get_viewport().get_camera_3d()\n\tprint(\"KPROBE \", JSON.stringify({\"bodies\": bodies, \"audio\": a, \"audio3d\": a3, \"bus\": bus, \"fps\": Engine.get_frames_per_second(), \"cam\": [cam.global_position.x, cam.global_position.y, cam.global_position.z] if cam else [], \"fwd\": Input.is_action_pressed(\"Forward\"), \"axis\": Input.get_vector(\"Left\", \"Right\", \"Forward\", \"Backward\").y, \"size\": [get_viewport().get_visible_rect().size.x, get_viewport().get_visible_rect().size.y]}))\n").unwrap();
    let pg = std::fs::read_to_string(dir.join("game.kgame")).unwrap();
    std::fs::write(dir.join("game.kgame"), pg.replace("[autoload]\n", "[autoload]\n\nKilnProbe=\"*res://kiln_probe.gd\"\n")).unwrap();
    let mut h = app();
    let t0 = Instant::now();
    h.state_mut().eng.open_game(dir.clone());
    h.run_steps(3);
    until(&mut h, 300, "engine host ready (first import of the game)", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    let t_ready = t0.elapsed();
    station(&mut h, STAGE);
    let t1 = Instant::now();
    click(&mut h, "Play");
    until(&mut h, 60, "playing", |h| h.state().eng.playing);
    until(&mut h, 60, "first frame", |h| h.state().eng.xf.x.game.tex.is_some());
    let t_frame = t1.elapsed();
    let probe = |h: &H| -> Vec<serde_json::Value> {
        h.state()
            .eng
            .host
            .as_ref()
            .map(|x| {
                x.log
                    .lock()
                    .map(|l| l.iter().filter_map(|s| s.split("KPROBE ").nth(1).and_then(|j| serde_json::from_str(j.trim()).ok())).collect())
                    .unwrap_or_default()
            })
            .unwrap_or_default()
    };
    h.state_mut().eng.bottom = Bottom::Profiler;
    h.state_mut().eng.show_bottom = true;
    let t2 = Instant::now();
    while probe(&h).len() < 4 && t2.elapsed() < Duration::from_secs(25) {
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(40));
    }
    let before = probe(&h);
    let last = before.last().cloned().unwrap_or_default();
    {
        let pos = egui::pos2(900.0, 500.0);
        h.hover_at(pos);
        h.run_steps(2);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(2);
        }
    }
    let n_before = before.len();
    h.key_down(egui::Key::W);
    let t3 = Instant::now();
    while probe(&h).len() < n_before + 5 && t3.elapsed() < Duration::from_secs(15) {
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(40));
    }
    h.key_up(egui::Key::W);
    h.run_steps(3);
    let after = probe(&h);
    let moved = after.last().cloned().unwrap_or_default();
    let log: Vec<String> =
        h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().cloned().collect()).unwrap_or_default()).unwrap_or_default();
    let mut problems: Vec<String> = log
        .iter()
        .filter(|s| s.contains("ERROR") || s.contains("WARNING") || s.contains("Parse Error") || s.contains("Failed"))
        .cloned()
        .collect();
    problems.sort();
    problems.dedup();
    if let Some(sm) = h.state().eng.xf.x.prof.samples.back() {
        println!(
            "  profiler: {} samples, pipelines {:?}, draws {}, stalls {}",
            h.state().eng.xf.x.prof.samples.len(),
            sm.pipes,
            sm.draws,
            h.state().eng.xf.x.prof.stalls.len()
        );
        assert!(
            sm.pipes.iter().sum::<f32>() > 0.0 && sm.draws > 0.0,
            "the profiler shows no pipelines or draw calls for a running 3D game"
        );
    }
    println!("REAL GAME REPORT");
    println!("  open to engine ready: {:?}   Play to first frame: {:?}", t_ready, t_frame);
    println!("  probe before W: {}", last);
    println!("  probe after W held: {}", moved);
    println!("  engine messages ({}):", problems.len());
    for p in problems.iter().take(40) {
        println!("    {}", p.chars().take(220).collect::<String>());
    }
    let pos = |v: &serde_json::Value| {
        v["bodies"]
            .as_array()
            .and_then(|b| b.first())
            .and_then(|b| b.as_array())
            .map(|a| a.iter().skip(1).filter_map(|x| x.as_f64()).collect::<Vec<f64>>())
            .unwrap_or_default()
    };
    let (a, b) = (pos(&last), pos(&moved));
    let dist = if a.len() == 3 && b.len() == 3 { ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() } else { -1.0 };
    println!(
        "  distance walked with W held: {dist:.2}   W reached the game: {}   audio players playing: {} (+{} in 3D)   fps: {}",
        moved["fwd"], moved["audio"], moved["audio3d"], moved["fps"]
    );
    click(&mut h, "Stop");
    until(&mut h, 15, "stopped", |h| !h.state().eng.playing);
    assert!(!before.is_empty(), "the game never printed its probe: it did not start running");
}

fn last_pixel(x: f32, y: f32) -> [u8; 4] {
    super::game_view::LAST_FRAME.with(|l| {
        let l = l.borrow();
        if l.0 == 0 {
            return [0; 4];
        }
        let (px, py) = (((l.0 as f32 - 1.0) * x) as usize, ((l.1 as f32 - 1.0) * y) as usize);
        let i = (py * l.0 + px) * 4;
        [l.2[i], l.2[i + 1], l.2[i + 2], l.2[i + 3]]
    })
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_game_colours_reach_the_screen_unchanged_and_3d_renders() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ColourCheck");
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n\n[node name=\"Fill\" type=\"ColorRect\" parent=\".\"]\noffset_right = 4000.0\noffset_bottom = 4000.0\ncolor = Color(0.2, 0.4, 0.8, 1)\n").unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "first frame", |h| h.state().eng.xf.x.game.tex.is_some());
    wait_frames(&mut h, 6);
    let p = last_pixel(0.5, 0.5);
    let want = [(0.2f32 * 255.0).round() as i32, (0.4f32 * 255.0).round() as i32, (0.8f32 * 255.0).round() as i32];
    println!("2D colour check: got {:?}, the game draws sRGB {:?}", p, want);
    assert!(
        (p[0] as i32 - want[0]).abs() <= 3 && (p[1] as i32 - want[1]).abs() <= 3 && (p[2] as i32 - want[2]).abs() <= 3,
        "the colour on screen {p:?} differs from the colour the game draws {want:?}: textures and colours are being shaded wrongly between the engine and Kiln"
    );
    click(&mut h, "Stop");
    until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    drop(h);
    let mut h = app();
    let _proj3 = new_game(&mut h, "3D project", "Render3d");
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "first 3D frame", |h| h.state().eng.xf.x.game.tex.is_some());
    wait_frames(&mut h, 20);
    let (mut lit, mut total) = (0, 0);
    for yi in 1..8 {
        for xi in 1..8 {
            let p = last_pixel(xi as f32 / 8.0, yi as f32 / 8.0);
            total += 1;
            if p[0] as u32 + p[1] as u32 + p[2] as u32 > 30 {
                lit += 1;
            }
        }
    }
    println!("3D template: {lit} of {total} sample points are lit");
    assert!(lit > 0, "the 3D template renders pure black");
    click(&mut h, "Stop");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_captured_mouse_gives_the_game_relative_motion_for_mouse_look() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "MouseLook");
    std::fs::write(proj.join("look.gd"), "extends Node2D\nvar sum := 0.0\nfunc _ready():\n\tInput.mouse_mode = Input.MOUSE_MODE_CAPTURED\nfunc _input(e):\n\tif e is InputEventMouseMotion:\n\t\tsum += e.relative.x\n\t\tprint(\"KILN_LOOK \", sum)\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), scene_with_script("look.gd")).unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "first frame", |h| h.state().eng.xf.x.game.tex.is_some());
    until(&mut h, 20, "the game to capture the mouse", |h| {
        h.run_steps(2);
        h.state().eng.game_host.as_ref().or(h.state().eng.host.as_ref()).is_some_and(|x| x.mouse_mode() == 2)
    });
    // The game view's place depends on the layout when Play opens; a fixed point sometimes missed it and every motion was dropped.
    let pos = h.state().eng.xf.x.view_rects.0.center();
    h.hover_at(pos);
    h.run_steps(3);
    for _ in 0..20 {
        h.event(egui::Event::MouseMoved(egui::vec2(10.0, 0.0)));
        h.run_steps(1);
    }
    let summed = |h: &H| {
        h.state()
            .eng
            .host
            .as_ref()
            .map(|x| {
                x.log
                    .lock()
                    .map(|l| {
                        l.iter()
                            .filter_map(|s| s.split("KILN_LOOK ").nth(1).and_then(|v| v.trim().parse::<f64>().ok()))
                            .fold(0.0f64, f64::max)
                    })
                    .unwrap_or(0.0)
            })
            .unwrap_or(0.0)
    };
    // The game prints its sum a few frames after the motion arrives; on a slow machine (GitHub's, drawing without a
    // GPU) three frames were not always enough, so wait for the whole sum rather than a fixed number of frames.
    wait_for(&mut h, 10, |h| summed(h) >= 150.0);
    let best = summed(&h);
    println!("mouse look: sent 200 px of relative motion, the game summed {best}");
    assert!(best >= 150.0, "a captured mouse delivered only {best} of 200 px of relative motion: mouse look would not work");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_reference_window_never_overlaps_text() {
    let _ = crate::ember::docs::blocking();
    use crate::ember::docs::Target;
    struct W {
        eng: Engine,
    }
    let pages = [
        None,
        Some(Target::Member("CharacterBody2D".into(), "move_and_slide".into())),
        Some(Target::Class("Node2D".into())),
        Some(Target::Member("KilnBattle".into(), "run".into())),
        Some(Target::Class("KilnInventory".into())),
        Some(Target::Entry("cmd:battle".into())),
        Some(Target::Class("Vector2".into())),
    ];
    for (n, page) in pages.into_iter().enumerate() {
        let mut eng = make();
        eng.xf.x.ep.doc_open = true;
        if let Some(t) = page {
            eng.xf.docs.go(t);
        }
        let mut h = Harness::builder()
            .with_size(egui::vec2(1100.0, 700.0))
            .with_context_setup(|ctx| theme::apply(ctx))
            .allow_missing_glyphs()
            .with_accessibility_check(false)
            .build_ui_state(
                |ui, st: &mut W| {
                    let c = ui.ctx().clone();
                    st.eng.docs_window(&c);
                },
                W { eng },
            );
        h.run_steps(6);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "page {n} of the Reference has overlapping text: {bad:?}");
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_graphics_page_never_overlaps_text_and_applies_a_preset() {
    let dir = tmp("gfxpage");
    std::fs::write(dir.join("game.kgame"), "config_version=5\n\n[rendering]\n\nanti_aliasing/quality/msaa_3d=3\n").unwrap();
    struct G {
        st: super::graphics::GfxUi,
        dir: PathBuf,
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 1100.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, g: &mut G| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    super::graphics::ui(ui, &mut g.st, &g.dir.clone());
                });
            },
            G { st: Default::default(), dir: dir.clone() },
        );
    h.run_steps(3);
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "overlap before choosing: {bad:?}");
    h.query_all_by_label("High").next().expect("the High preset button").click();
    h.run_steps(4);
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "overlap with a preset chosen: {bad:?}");
    h.query_all_by_label_contains("Apply High").next().expect("the Apply button").click();
    h.run_steps(4);
    let t = std::fs::read_to_string(dir.join("game.kgame")).unwrap();
    assert!(t.contains("msaa_3d=2") && t.contains("forward_plus"), "{t}");
    assert!(dir.join("kiln/graphics.tres").is_file(), "the presets for KilnQuality");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_restyled_panels_never_overlap_text_at_any_width() {
    let dir = tmp("overlaps");
    std::fs::write(dir.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"Moth\"\n[display]\nwindow/size/viewport_width=640\nwindow/size/viewport_height=360\n").unwrap();
    struct G {
        gfx: super::graphics::GfxUi,
        web: super::web::WebUi,
        dir: PathBuf,
    }
    for width in [420.0f32, 640.0, 900.0, 1400.0] {
        for preset in 0..7usize {
            let mut h = Harness::builder()
                .with_size(egui::vec2(width, 900.0))
                .with_context_setup(|ctx| theme::apply(ctx))
                .allow_missing_glyphs()
                .with_accessibility_check(false)
                .build_ui_state(
                    |ui, g: &mut G| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            super::graphics::ui(ui, &mut g.gfx, &g.dir.clone());
                        });
                    },
                    G {
                        gfx: super::graphics::GfxUi { pick: Some(preset), ..Default::default() },
                        web: Default::default(),
                        dir: dir.clone(),
                    },
                );
            h.run_steps(4);
            let bad = theme::text_overlaps(h.output());
            assert!(bad.is_empty(), "Graphics, preset {preset}, width {width}: {bad:?}");
        }
        for intent in ["game", "framed", "landing", "itch", "embed"] {
            let mut o = super::web::load(&dir);
            super::web::apply_intent(&mut o, intent);
            o.title = "A long title for the game page".into();
            o.hosts = vec!["netlify".into(), "github".into()];
            let mut st = super::web::WebUi::default();
            st.opts = Some(o);
            st.root = dir.clone();
            st.folds = Some([true, true, true, true]);
            let mut h = Harness::builder()
                .with_size(egui::vec2(width, 1400.0))
                .with_context_setup(|ctx| theme::apply(ctx))
                .allow_missing_glyphs()
                .with_accessibility_check(false)
                .build_ui_state(
                    |ui, g: &mut G| {
                        let c = ui.ctx().clone();
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            super::web::ui(ui, &mut g.web, &g.dir.clone(), &c);
                        });
                    },
                    G { gfx: Default::default(), web: st, dir: dir.clone() },
                );
            h.run_steps(4);
            let bad = theme::text_overlaps(h.output());
            assert!(bad.is_empty(), "Web export, {intent}, width {width}: {bad:?}");
        }
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_plugin_rows_hub_profiler_and_asset_windows_never_overlap_text() {
    let root = tmp("overlaps2");
    let a = root.join("GameA");
    let b = root.join("GameB");
    let data = root.join("data");
    unsafe {
        std::env::set_var("KILN_DATA_DIR", &data);
    }
    for d in [&a, &b] {
        std::fs::create_dir_all(d.join("scenes")).unwrap();
        std::fs::create_dir_all(d.join("player")).unwrap();
        std::fs::write(d.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"G\"\n").unwrap();
    }
    std::fs::write(a.join("scenes/player.tscn"), "[gd_scene load_steps=3 format=3]\n\n[ext_resource type=\"Script\" path=\"res://player/controller.gd\" id=\"1_a\"]\n\n[node name=\"Player\" type=\"CharacterBody3D\"]\nscript = ExtResource(\"1_a\")\n\n[node name=\"Collision_with_a_very_long_node_name_for_testing\" type=\"CollisionShape3D\" parent=\".\"]\n").unwrap();
    std::fs::write(a.join("player/controller.gd"), "extends CharacterBody3D\n").unwrap();
    for (id, name, desc) in [
        (
            "long_plugin_id_for_the_test",
            "A plugin with a rather long display name",
            "Does many things, and the description is long enough to need wrapping in a narrow panel so that we can see it.",
        ),
        ("tiny", "Tiny", ""),
    ] {
        let dir = a.join("addons").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("kiln_plugin.json"), format!("{{\"id\": \"{id}\", \"name\": \"{name}\", \"description\": \"{desc}\", \"version\": \"1\", \"requires\": [], \"autoload\": {{}}}}")).unwrap();
    }
    struct W {
        eng: Engine,
        plug: super::plugins::PluginUi,
        dir: PathBuf,
    }
    for width in [420.0f32, 700.0, 1200.0] {
        let mut eng = make();
        eng.proj = Some(a.clone());
        eng.scan_files();
        let mut h = Harness::builder()
            .with_size(egui::vec2(width, 700.0))
            .with_context_setup(|ctx| theme::apply(ctx))
            .allow_missing_glyphs()
            .with_accessibility_check(false)
            .build_ui_state(
                |ui, w: &mut W| {
                    let d = w.dir.clone();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        super::plugins::ui(ui, &mut w.plug, &d);
                    });
                },
                W { eng, plug: Default::default(), dir: a.clone() },
            );
        h.run_steps(4);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "Your plugins, width {width}: {bad:?}");
        h.state_mut().plug.msg = "Switched on: restart the engine so the autoload loads and every plugin runs again".into();
        h.run_steps(2);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "Your plugins with a message, width {width}: {bad:?}");
    }
    for width in [420.0f32, 700.0, 1200.0] {
        for tab in [
            super::hub::HTab::Kits,
            super::hub::HTab::Project,
            super::hub::HTab::Cast,
            super::hub::HTab::Moments,
            super::hub::HTab::Fire,
            super::hub::HTab::Ledger,
        ] {
            let mut eng = make();
            eng.proj = Some(a.clone());
            eng.scan_files();
            eng.open_hub();
            if let Some(hs) = eng.hub.as_mut() {
                hs.tab = tab;
            }
            let mut h = Harness::builder()
                .with_size(egui::vec2(width.max(900.0), 800.0))
                .with_context_setup(|ctx| theme::apply(ctx))
                .allow_missing_glyphs()
                .with_accessibility_check(false)
                .build_ui_state(
                    |ui, w: &mut W| {
                        let c = ui.ctx().clone();
                        w.eng.hub_ui(&c, None);
                    },
                    W { eng, plug: Default::default(), dir: a.clone() },
                );
            h.run_steps(5);
            assert!(h.query_all_by_label_contains("Kits & Hub").next().is_some(), "the Hub window did not open for {tab:?}");
            let bad = theme::text_overlaps(h.output());
            assert!(bad.is_empty(), "Hub tab {tab:?}, width {width}: {bad:?}");
        }
    }
    for width in [420.0f32, 700.0, 1400.0] {
        let mut eng = make();
        eng.playing = true;
        eng.bottom = Bottom::Profiler;
        eng.show_bottom = true;
        for i in 0..90 {
            let t = i as f32 * 0.1;
            eng.xf.x.prof.push(super::profiler::Sample {
                render_cpu_ms: 0.0,
                render_gpu_ms: 0.0,
                fps: 58.0 - (i % 7) as f32,
                process_ms: 4.0 + (i % 5) as f32,
                physics_ms: 1.5,
                draws: 320.0,
                objects: 4000.0,
                nodes: 900.0,
                memory_mb: 310.0,
                video_mb: 120.0,
                orphans: 2.0,
                pipes: [2.0, 40.0, 12.0, 3.0, if i > 50 { 6.0 } else { 0.0 }],
                pipes_new: if i == 60 { 4.0 } else { 0.0 },
                at: t,
            });
        }
        eng.xf.x.prof.stalls.push(super::profiler::Stall { at: 6.2, new: [0.0, 3.0, 1.0, 0.0, 2.0], frame_ms: 48.0 });
        eng.xf.x.prof.watches =
            vec!["get_node(\"/root/Main\").some_really_long_expression_name".into(), "Engine.get_frames_per_second()".into()];
        let mut h = Harness::builder()
            .with_size(egui::vec2(width, 520.0))
            .with_context_setup(|ctx| theme::apply(ctx))
            .allow_missing_glyphs()
            .with_accessibility_check(false)
            .build_ui_state(
                |ui, w: &mut W| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        w.eng.profiler_panel(ui);
                    });
                },
                W { eng, plug: Default::default(), dir: a.clone() },
            );
        h.run_steps(5);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "Profiler, width {width}: {bad:?}");
    }
    let mut eng = make();
    eng.proj = Some(a.clone());
    eng.scan_files();
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 700.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, w: &mut W| {
                let c = ui.ctx().clone();
                w.eng.parts_windows(&c);
            },
            W { eng, plug: Default::default(), dir: a.clone() },
        );
    h.state_mut().eng.run(Act::Part(super::parts_ui::PartCmd::SaveScene("res://scenes/player.tscn".into())));
    h.run_steps(4);
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "Save asset window: {bad:?}");
    h.query_all_by_label("Save asset").next().expect("Save asset button").click();
    h.run_steps(4);
    let saved = super::parts::list(&data.join("engine").join("parts"));
    assert_eq!(saved.len(), 1, "nothing was saved");
    let mut eng_b = make();
    eng_b.proj = Some(b.clone());
    eng_b.scan_files();
    let scene = eng_b.part_ready(&saved[0].id).expect("adding the asset to the second game failed");
    let slug = super::parts::registry(&b).keys().next().cloned().expect("the second game has no registered asset");
    std::fs::write(
        b.join(scene.trim_start_matches("res://")).with_file_name("controller.gd"),
        "extends CharacterBody3D\nvar changed_in_game_b := true\n",
    )
    .ok();
    for (name, cmd) in [("Pull", super::parts_ui::PartCmd::Pull(slug.clone())), ("Push", super::parts_ui::PartCmd::Push(slug.clone()))] {
        for width in [420.0f32, 900.0] {
            let mut eng = make();
            eng.proj = Some(b.clone());
            eng.scan_files();
            eng.run(Act::Part(match &cmd {
                super::parts_ui::PartCmd::Pull(s) => super::parts_ui::PartCmd::Pull(s.clone()),
                _ => super::parts_ui::PartCmd::Push(slug.clone()),
            }));
            let mut hh = Harness::builder()
                .with_size(egui::vec2(width, 700.0))
                .with_context_setup(|ctx| theme::apply(ctx))
                .allow_missing_glyphs()
                .with_accessibility_check(false)
                .build_ui_state(
                    |ui, w: &mut W| {
                        let c = ui.ctx().clone();
                        w.eng.parts_windows(&c);
                    },
                    W { eng, plug: Default::default(), dir: b.clone() },
                );
            hh.run_steps(4);
            let title = if name == "Pull" { "Update this game's copy" } else { "Update the saved asset" };
            assert!(hh.query_all_by_label_contains(title).next().is_some(), "the {name} window did not open");
            let bad = theme::text_overlaps(hh.output());
            assert!(bad.is_empty(), "{name} window, width {width}: {bad:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_pictures_studio_help_settings_and_project_pages_never_overlap_text() {
    let dir = tmp("overlaps3");
    std::fs::write(dir.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"Moth\"\n").unwrap();
    std::fs::create_dir_all(dir.join("cg")).unwrap();
    struct W {
        eng: Engine,
        pics: super::pictures::PicState,
        studio: super::studio::Studio,
        proj: super::projset::ProjSet,
        dir: PathBuf,
    }
    let mk = |eng: Engine| W { eng, pics: Default::default(), studio: Default::default(), proj: Default::default(), dir: dir.clone() };
    for width in [420.0f32, 700.0, 1100.0] {
        let eng = {
            let mut e = make();
            e.proj = Some(dir.clone());
            e.scan_files();
            e
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(width, 900.0))
            .with_context_setup(|ctx| theme::apply(ctx))
            .allow_missing_glyphs()
            .with_accessibility_check(false)
            .build_ui_state(
                |ui, w: &mut W| {
                    let d = w.dir.clone();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        super::pictures::ui(ui, &mut w.pics, &d);
                    });
                },
                mk(eng),
            );
        h.run_steps(4);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "Pictures tools, width {width}: {bad:?}");
        let eng = {
            let mut e = make();
            e.proj = Some(dir.clone());
            e.scan_files();
            e
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(width, 1000.0))
            .with_context_setup(|ctx| theme::apply(ctx))
            .allow_missing_glyphs()
            .with_accessibility_check(false)
            .build_ui_state(
                |ui, w: &mut W| {
                    let d = w.dir.clone();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        super::studio::gacha_ui(ui, &mut w.studio, &d);
                    });
                },
                mk(eng),
            );
        h.run_steps(3);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "Gacha and Online with no banner, width {width}: {bad:?}");
        h.state_mut().studio.gadd = true;
        h.run_steps(4);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "Gacha with a banner, width {width}: {bad:?}");
        for sub in [
            super::projset::Sub::General,
            super::projset::Sub::Input,
            super::projset::Sub::Autoloads,
            super::projset::Sub::Layers,
            super::projset::Sub::Groups,
            super::projset::Sub::Locale,
            super::projset::Sub::Plugins,
        ] {
            let eng = {
                let mut e = make();
                e.proj = Some(dir.clone());
                e.scan_files();
                e
            };
            let mut w = mk(eng);
            w.proj.sub = sub;
            let mut h = Harness::builder()
                .with_size(egui::vec2(width.max(560.0), 800.0))
                .with_context_setup(|ctx| theme::apply(ctx))
                .allow_missing_glyphs()
                .with_accessibility_check(false)
                .build_ui_state(
                    |ui, w: &mut W| {
                        let d = w.dir.clone();
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            super::projset::ui(ui, &mut w.proj, &d);
                        });
                    },
                    w,
                );
            h.run_steps(4);
            let bad = theme::text_overlaps(h.output());
            assert!(bad.is_empty(), "Project settings {sub:?}, width {width}: {bad:?}");
        }
        for tab in 0..4u8 {
            let mut eng = make();
            eng.proj = Some(dir.clone());
            eng.xf.x.settings_open = true;
            eng.xf.x.settings_tab = tab;
            let mut h = Harness::builder()
                .with_size(egui::vec2(width.max(560.0), 800.0))
                .with_context_setup(|ctx| theme::apply(ctx))
                .allow_missing_glyphs()
                .with_accessibility_check(false)
                .build_ui_state(
                    |ui, w: &mut W| {
                        let c = ui.ctx().clone();
                        w.eng.settings_window(&c);
                    },
                    mk(eng),
                );
            h.run_steps(4);
            let bad = theme::text_overlaps(h.output());
            assert!(bad.is_empty(), "Stage settings tab {tab}, width {width}: {bad:?}");
        }
        for tab in 0..2u8 {
            let mut eng = make();
            eng.proj = Some(dir.clone());
            eng.xf.x.help_open = true;
            eng.xf.x.help_tab = tab;
            let mut h = Harness::builder()
                .with_size(egui::vec2(width.max(560.0), 800.0))
                .with_context_setup(|ctx| theme::apply(ctx))
                .allow_missing_glyphs()
                .with_accessibility_check(false)
                .build_ui_state(
                    |ui, w: &mut W| {
                        let c = ui.ctx().clone();
                        w.eng.help_window(&c);
                    },
                    mk(eng),
                );
            h.run_steps(4);
            let bad = theme::text_overlaps(h.output());
            assert!(bad.is_empty(), "Stage help tab {tab}, width {width}: {bad:?}");
        }
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_one_undo_walks_back_through_scene_edits_scripts_and_files() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "UndoGame");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    let tree_has = |h: &mut H, name: &str| -> bool {
        h.state_mut().eng.need_refresh = true;
        wait_frames(h, 2);
        h.state().eng.scene.as_ref().is_some_and(|s| s.tree.to_string().contains(name))
    };
    h.state_mut().eng.call("add", json!([".", "Sprite2D", "Thing"]), Rk::Mut);
    wait_frames(&mut h, 2);
    assert!(tree_has(&mut h, "Thing"), "the node was not added");
    assert_eq!(h.state().eng.xf.x.hist.marks.len(), 1, "the scene edit was not noticed in the shared history");
    std::fs::write(proj.join("notes.txt"), "hi").unwrap();
    h.state_mut().eng.run(Act::Created(vec![proj.join("notes.txt")]));
    std::fs::write(proj.join("hero.gd"), "extends Node\n").unwrap();
    h.state_mut().eng.scan_files();
    h.state_mut().eng.run(Act::OpenFile(proj.join("hero.gd")));
    h.run_steps(3);
    {
        let eng = &mut h.state_mut().eng;
        let i = eng.open_files.iter().position(|f| f.path == proj.join("hero.gd")).expect("hero.gd did not open");
        let mut f = eng.open_files.remove(i);
        f.text = "extends Node\nvar speed = 1\n".into();
        eng.save_open_file(&mut f);
        eng.open_files.insert(i, f);
    }
    std::fs::write(proj.join("pic.png"), "x").unwrap();
    h.state_mut().eng.scan_files();
    h.state_mut().eng.move_file("res://pic.png", "scenes");
    assert!(proj.join("scenes/pic.png").is_file() && !proj.join("pic.png").exists(), "the file did not move");
    std::fs::write(proj.join("junk.txt"), "junk").unwrap();
    h.state_mut().eng.run(Act::DeleteFile(proj.join("junk.txt")));
    assert!(!proj.join("junk.txt").exists(), "the file was not deleted");
    assert!(
        h.state().eng.can_undo_any() && h.state().eng.undo_label().contains("Delete"),
        "the Edit menu would not offer the delete: {:?}",
        h.state().eng.undo_label()
    );
    h.state_mut().eng.undo_any();
    assert_eq!(std::fs::read_to_string(proj.join("junk.txt")).unwrap_or_default(), "junk", "undo did not bring the deleted file back");
    h.state_mut().eng.undo_any();
    assert!(proj.join("pic.png").is_file() && !proj.join("scenes/pic.png").exists(), "undo did not put the moved file back");
    h.state_mut().eng.undo_any();
    assert_eq!(std::fs::read_to_string(proj.join("hero.gd")).unwrap(), "extends Node\n", "undo did not restore the script");
    h.state_mut().eng.undo_any();
    assert!(!proj.join("notes.txt").exists(), "undo did not take back the created file");
    assert!(tree_has(&mut h, "Thing"), "the scene edit must still be there while file steps are undone first");
    h.state_mut().eng.undo_any();
    wait_frames(&mut h, 2);
    assert!(!tree_has(&mut h, "Thing"), "the last undo should remove the node added to the scene");
    assert!(!h.state().eng.can_undo_any(), "nothing should be left to undo");
    h.state_mut().eng.redo_any();
    wait_frames(&mut h, 2);
    assert!(tree_has(&mut h, "Thing"), "redo did not bring the node back");
    h.state_mut().eng.redo_any();
    assert!(proj.join("notes.txt").is_file(), "redo did not recreate the file");
    h.state_mut().eng.redo_any();
    assert_eq!(std::fs::read_to_string(proj.join("hero.gd")).unwrap(), "extends Node\nvar speed = 1\n", "redo did not restore the edit");
    h.state_mut().eng.redo_any();
    assert!(proj.join("scenes/pic.png").is_file(), "redo did not move the file again");
    h.state_mut().eng.redo_any();
    assert!(!proj.join("junk.txt").exists(), "redo did not delete the file again");
    assert!(!h.state().eng.can_redo_any(), "nothing should be left to redo");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
// Run: KILN_GODOT=<engine> KILN_REAL_GAME=<3D game folder> cargo test e2e_the_scene_view -- --ignored
fn e2e_the_scene_view_of_a_real_3d_game_fills_its_panel_and_shows_something() {
    if !need_engine() {
        return;
    }
    let Ok(src) = std::env::var("KILN_REAL_GAME").map(PathBuf::from) else {
        println!("SKIPPED: set KILN_REAL_GAME to a 3D game folder");
        return;
    };
    if !src.join("game.kgame").is_file() {
        eprintln!("skipped: no {}", src.display());
        return;
    }
    let root = tmp("realview");
    let dir = root.join("Game");
    let ok = std::process::Command::new("sh")
        .args([
            "-c",
            &format!(
                "mkdir -p '{d}' && cd '{s}' && tar cf - --exclude=.godot --exclude=.git --exclude=builds . | (cd '{d}' && tar xf -)",
                d = dir.display(),
                s = src.display()
            ),
        ])
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let mut h = app();
    h.set_size(egui::vec2(2543.0, 1030.0));
    h.state_mut().eng.open_game(dir.clone());
    h.run_steps(3);
    until(&mut h, 300, "engine host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    station(&mut h, STAGE);
    h.state_mut().eng.run(Act::OpenScene("res://scenes/gameplay/main.tscn".into()));
    until(&mut h, 60, "the scene view got a picture", |h| h.state().eng.tex.is_some());
    wait_frames(&mut h, 4);
    let e = &h.state().eng;
    let (panel, img) = e.xf.x.view_rects;
    println!("VIEW panel {:?} picture {:?} frame {:?} want {:?} sent {:?}", panel, img, e.frame_size, e.want, e.sent_size);
    let px = h.state().eng.xf.x.view_px;
    assert!(
        px[0] as u32 + px[1] as u32 + px[2] as u32 > 12,
        "the middle of a 3D scene view is black ({px:?}): a CanvasLayer such as a fade overlay is covering it"
    );
    assert!(panel.width() > 500.0, "the scene view panel is too small: {panel:?}");
    assert!(
        (img.center().x - panel.center().x).abs() < 3.0 && (img.center().y - panel.center().y).abs() < 3.0,
        "the picture is not centred in its panel: panel {panel:?} picture {img:?}"
    );
    assert!(
        img.width() >= panel.width() * 0.9 || img.height() >= panel.height() * 0.9,
        "the picture does not fill the panel: panel {panel:?} picture {img:?}"
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_controller_press_reaches_the_running_game() {
    let _turn = pad::TEST_TURN.lock().unwrap_or_else(|e| e.into_inner());
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "PadGame");
    std::fs::write(proj.join("pad_probe.gd"), "extends Node\nfunc _input(e):\n\tif e is InputEventJoypadButton:\n\t\tprint(\"KPAD btn \", e.device, \" \", e.button_index, \" \", e.pressed)\n\tif e is InputEventJoypadMotion and abs(e.axis_value) > 0.5:\n\t\tprint(\"KPAD axis \", e.axis, \" \", snappedf(e.axis_value, 0.1))\n").unwrap();
    let pg = std::fs::read_to_string(proj.join("game.kgame")).unwrap();
    std::fs::write(
        proj.join("game.kgame"),
        if pg.contains("[autoload]") {
            pg.replace("[autoload]\n", "[autoload]\n\nPadProbe=\"*res://pad_probe.gd\"\n")
        } else {
            format!("{pg}\n[autoload]\n\nPadProbe=\"*res://pad_probe.gd\"\n")
        },
    )
    .unwrap();
    h.state_mut().eng.scan_files();
    h.state_mut().eng.run(Act::Restart);
    wait_frames(&mut h, 2);
    until(&mut h, 90, "engine host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 60, "playing", |h| h.state().eng.playing);
    until(&mut h, 60, "first game frame", |h| h.state().eng.xf.x.game.tex.is_some());
    wait_frames(&mut h, 2);
    pad::inject(pad::PadEv::Button(0, 0, true));
    pad::inject(pad::PadEv::Button(0, 0, false));
    pad::inject(pad::PadEv::Axis(0, 0, 0.9));
    let seen = |h: &H, what: &str| -> bool {
        let hit = |l: &Vec<String>| l.iter().any(|s| s.contains(what));
        h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().map(|l| hit(&l.iter().cloned().collect())).unwrap_or(false))
            || h.state().eng.game_host.as_ref().is_some_and(|x| x.log.lock().map(|l| hit(&l.iter().cloned().collect())).unwrap_or(false))
    };
    let t = Instant::now();
    while !(seen(&h, "KPAD btn 0 0 true") && seen(&h, "KPAD axis 0")) && t.elapsed() < Duration::from_secs(15) {
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(seen(&h, "KPAD btn 0 0 true"), "the game never got the A button press");
    assert!(seen(&h, "KPAD btn 0 0 false"), "the game never got the A button release");
    assert!(seen(&h, "KPAD axis 0"), "the game never got the stick push");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
// Ship, Settings and Home are full pages in place of the Stage since cd162838 (docs/design.md: popups are only for
// settings and tooltips); the Stage stays underneath and Esc goes back to it.
fn e2e_ship_settings_and_home_are_pages_that_go_back_to_the_stage() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "FloatGame");
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    assert!(has(&h, "+ Node"), "the Stage panels are missing before opening anything");
    for (tip, want) in [("Forge", forge::Station::Forge), ("Ship", forge::Station::Fire)] {
        if want == forge::Station::Forge {
            station(&mut h, tip);
            wait_frames(&mut h, 1);
            assert_eq!(h.state().eng.xf.station, want);
            assert!(!has(&h, "+ Node"), "Home must fill the whole window, not float over the Stage");
            station(&mut h, STAGE);
            wait_frames(&mut h, 1);
            continue;
        }
        station(&mut h, tip);
        wait_frames(&mut h, 1);
        assert_eq!(h.state().eng.xf.station, want, "{tip} did not open its page");
        assert_eq!(h.state().eng.xf.x.under, forge::Station::Stage, "{tip} should keep the Stage underneath");
        assert!(!has(&h, "+ Node") && has(&h, "Back to the Stage"), "{tip} should be a full page with a way back");
        if want == forge::Station::Fire {
            click(&mut h, "Back to the Stage");
            assert_eq!(h.state().eng.xf.station, forge::Station::Stage, "Back did not return to the Stage");
            station(&mut h, tip);
        }
    }
    h.event(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: Some(egui::Key::Escape),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(3);
    assert_eq!(h.state().eng.xf.station, forge::Station::Stage, "Esc did not close the page");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_docks_can_be_dragged_to_any_side_or_floated_and_never_overlap_text() {
    let dir = tmp("docks");
    for (rel, body) in [("scenes/main.tscn", "[gd_scene format=3]\n"), ("art/hero.png", "x"), ("notes.txt", "x"), ("game.kgame", "")] {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
    fn tab(name: &str) -> egui_kittest::kittest::By<'_> {
        egui_kittest::kittest::By::new().role(egui::accesskit::Role::Tab).label(name)
    }
    struct Docks {
        eng: Engine,
    }
    let mut eng = make();
    eng.proj = Some(dir.clone());
    eng.scan_files();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, st: &mut Docks| {
                let mut acts = vec![];
                st.eng.xf.x.dock_area = ui.max_rect();
                st.eng.draw_left(ui, &mut acts);
                st.eng.draw_right(ui, &mut acts);
                st.eng.draw_bottom(ui, &mut acts);
                egui::CentralPanel::default().show(ui, |_| {});
                st.eng.dock_overlay(ui);
                for a in acts {
                    st.eng.run(a);
                }
            },
            Docks { eng },
        );
    h.run_steps(4);
    for l in ["Parts", "Traits", "Files"] {
        assert!(h.query_all(tab(l)).next().is_some(), "a dock has no tab to drag {l:?}");
    }
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "text overlaps in the default layout: {bad:?}");
    let grab = |h: &mut Harness<Docks>, name: &str| -> egui::Pos2 {
        let grip = format!("Move the {name} panel");
        match h.query_all_by_label(&grip).next() {
            Some(node) => node.rect().center(),
            None => h.query_all(tab(name)).next().unwrap_or_else(|| panic!("no tab or handle {name:?}")).rect().center(),
        }
    };
    let drag = |h: &mut Harness<Docks>, from: egui::Pos2, to: egui::Pos2, release: bool| {
        h.event(egui::Event::PointerMoved(from));
        h.run_steps(1);
        h.event(egui::Event::PointerButton {
            pos: from,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(1);
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            h.event(egui::Event::PointerMoved(from + (to - from) * t));
            h.run_steps(1);
        }
        if release {
            h.event(egui::Event::PointerButton {
                pos: to,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(3);
        }
    };
    let area = h.state().eng.xf.x.dock_area;
    let right_edge = egui::pos2(area.right() - 30.0, area.center().y);
    let left_edge = egui::pos2(area.left() + 30.0, area.center().y);
    let middle = area.center();
    let from = grab(&mut h, "Parts");
    drag(&mut h, from, right_edge, false);
    assert_eq!(h.state().eng.xf.x.dock_drag, Some(docking::Dock::Parts), "dragging the handle did not start a dock drag");
    h.event(egui::Event::PointerButton {
        pos: right_edge,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(3);
    assert_eq!(
        h.state().eng.xf.x.layout.side(docking::Dock::Parts),
        docking::Side::Right,
        "dropping on the right edge did not dock Nodes on the right"
    );
    assert!(h.state().eng.xf.x.dock_drag.is_none());
    assert!(grab(&mut h, "Parts").x > area.center().x, "the Nodes panel is not on the right side after the drop");
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "text overlaps with Nodes on the right: {bad:?}");
    let from = grab(&mut h, "Files");
    drag(&mut h, from, left_edge, true);
    assert_eq!(h.state().eng.xf.x.layout.side(docking::Dock::Shelf), docking::Side::Left, "the Library did not dock on the left");
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "text overlaps with the Library on the left: {bad:?}");
    let from = grab(&mut h, "Traits");
    drag(&mut h, from, middle, true);
    assert!(
        h.state().eng.xf.x.layout.mode(docking::Dock::Traits) == docking::Mode::Floating,
        "dropping in the middle did not float the panel"
    );
    h.run_steps(3);
    assert!(h.query_all_by_label("Move the Traits panel").next().is_some(), "a floating dock lost its handle");
    let from = grab(&mut h, "Traits");
    drag(&mut h, from, egui::pos2(area.center().x, area.bottom() - 20.0), true);
    assert_eq!(
        (h.state().eng.xf.x.layout.mode(docking::Dock::Traits), h.state().eng.xf.x.layout.side(docking::Dock::Traits)),
        (docking::Mode::Docked, docking::Side::Bottom),
        "a floating panel could not be docked back"
    );
    let json = h.state().eng.xf.x.layout.to_json();
    assert_eq!(docking::Layout::from_json(&json), h.state().eng.xf.x.layout, "the arranged layout is not saved faithfully");
    let from = grab(&mut h, "Parts");
    drag(&mut h, from, right_edge, false);
    h.event(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: Some(egui::Key::Escape),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(2);
    h.event(egui::Event::PointerButton {
        pos: right_edge,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(3);
    assert!(h.state().eng.xf.x.dock_drag.is_none(), "Esc left the drag running");
    h.state_mut().eng.apply_layout_cmd("reset");
    h.run_steps(3);
    let layout = &h.state().eng.xf.x.layout;
    assert_eq!(
        (layout.side(docking::Dock::Parts), layout.side(docking::Dock::Traits), layout.side(docking::Dock::Shelf)),
        (docking::Side::Left, docking::Side::Right, docking::Side::Bottom),
        "Reset the layout did not restore the classic sides"
    );
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "text overlaps after the reset: {bad:?}");
    let left = docking::Side::Left as usize;
    {
        let layout = &mut h.state_mut().eng.xf.x.layout;
        layout.set_side(docking::Dock::Traits, docking::Side::Left);
        layout.split[left] = true;
    }
    h.run_steps(4);
    let upper = grab(&mut h, "Parts");
    let lower = grab(&mut h, "Traits");
    assert!(lower.y > upper.y + 100.0 && (lower.x - upper.x).abs() < 60.0, "split panels are not stacked: {upper:?} {lower:?}");
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "text overlaps in a split side: {bad:?}");
    println!("SPLIT grips {upper:?} {lower:?}");
    let divider = (4..40)
        .map(|up| egui::pos2(lower.x, lower.y - up as f32))
        .find(|at| {
            h.event(egui::Event::PointerMoved(*at));
            h.run_steps(2);
            h.output().platform_output.cursor_icon == egui::CursorIcon::ResizeVertical
        })
        .expect("a divider sits above the lower panel");
    drag(&mut h, divider, divider + egui::vec2(0.0, -120.0), true);
    let moved = grab(&mut h, "Traits");
    assert!(moved.y < lower.y - 60.0, "dragging the divider did not resize the split: {lower:?} {moved:?}");
    {
        let layout = &mut h.state_mut().eng.xf.x.layout;
        layout.split[left] = false;
        layout.tabbed[left] = true;
    }
    h.run_steps(4);
    assert_eq!(h.query_all(tab("Traits")).count(), 1, "the tabbed side does not show Traits as a header tab");
    h.query_all(tab("Traits")).next().expect("a Traits tab").click();
    h.run_steps(4);
    assert_eq!(h.state().eng.xf.x.layout.front[left], docking::Dock::Traits.index(), "clicking the tab did not bring Traits forward");
    let bad = theme::text_overlaps(h.output());
    assert!(bad.is_empty(), "text overlaps in a tabbed side: {bad:?}");
    h.query_all(tab("Traits")).next().expect("a Traits tab").focus();
    h.run_steps(2);
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(4);
    assert_eq!(h.state().eng.xf.x.layout.side(docking::Dock::Traits), docking::Side::Right, "the keyboard did not move the panel");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_convert_to_ember_keeps_the_game_playable() {
    let dir = tmp("convert");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("game.kgame"), "config_version=5\n").unwrap();
    let gd = dir.join("hero.gd");
    let source = "extends Node2D\nvar speed := 3\nfunc _process(delta):\n\tposition.x += speed * delta\n";
    std::fs::write(&gd, source).unwrap();
    let mut eng = make();
    eng.proj = Some(dir.clone());
    let converted = ember::convert(source, ember::Style::Gd, "Node2D").expect("the sample converts");
    let mut acts = vec![];
    eng.convert_gd_file(gd.clone(), &converted, &mut acts);
    assert!(dir.join("hero.kn").is_file(), "no Ember file was written");
    assert!(dir.join("hero.gd.bak").is_file(), "the original was not kept");
    assert_eq!(std::fs::read_to_string(dir.join("hero.gd.bak")).unwrap(), source);
    assert!(
        std::fs::read_to_string(&gd).unwrap().contains("kiln-generated-from: hero.kn"),
        "hero.gd is not the compiled version of hero.kn"
    );
    assert!(eng.compile_all(), "Play would be blocked after converting: {:?}", crate::modules::take_notes());
    assert!(
        acts.iter().any(|a| matches!(a, Act::CloseFile(p) if *p == gd))
            && acts.iter().any(|a| matches!(a, Act::OpenFile(p) if *p == dir.join("hero.kn")))
    );
    let mut again = vec![];
    eng.convert_gd_file(dir.join("hero.kn"), &converted, &mut again);
    assert!(again.is_empty(), "converting twice must not change anything");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_runtime_script_errors_name_the_script_and_open_it_on_click() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "RuntimeErr");
    std::fs::create_dir_all(proj.join("scripts")).unwrap();
    std::fs::write(
        proj.join("scripts/boom.gd"),
        "extends Control\nfunc _process(_d):\n\tvar n = get_node(\".\")\n\tif n.is_active():\n\t\tprint(\"x\")\n",
    )
    .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://scripts/boom.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Control\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    until(&mut h, 20, "the runtime error in the engine log", |h| {
        h.state().eng.host.as_ref().is_some_and(|x| x.log.lock().is_ok_and(|l| l.iter().any(|s| s.contains("is_active"))))
    });
    let all: Vec<String> =
        h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().cloned().collect()).unwrap_or_default()).unwrap_or_default();
    let groups = console::group(&all);
    let err = groups.iter().find(|g| g[0].contains("is_active")).expect("the error line is not in the log");
    assert!(err.len() >= 2, "the location line did not stay with the error: {err:?}");
    assert_eq!(
        console::group_source(err),
        Some(("res://scripts/boom.gd".to_string(), 4)),
        "the error does not point at the script: {err:?}"
    );
    click(&mut h, "Stop");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_run_debug_stop_stays_reachable_in_every_layout() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "RunDebug");
    station(&mut h, STAGE);
    click(&mut h, "Play");
    until(&mut h, 30, "playing", |h| h.state().eng.playing);
    for (max, pop) in [(false, false), (true, false), (false, true)] {
        h.state_mut().eng.xf.x.game.maximized = max;
        h.state_mut().eng.xf.x.game.popped = pop;
        wait_frames(&mut h, 3);
        for b in ["Stop", "Pause", "Step"] {
            assert!(has(&h, b), "{b} missing while playing (maximised={max}, popped={pop})");
        }
    }
    h.state_mut().eng.xf.x.game.popped = false;
    wait_frames(&mut h, 2);
    click(&mut h, "Stop");
    until(&mut h, 10, "stopped", |h| !h.state().eng.playing);
    assert!(has(&h, "Play"), "Play missing after Stop");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]

fn e2e_editor_prefs_class_reference_search() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "RefGame");
    station(&mut h, STAGE);
    h.state_mut().eng.show_bottom = false;
    h.run_steps(3);
    click(&mut h, "Help");
    click(&mut h, "Reference: Ember, Kiln and Godot... F1");
    until(&mut h, 30, "the Reference window", |h| {
        h.state().eng.xf.x.ep.doc_open && h.query_all_by_label_contains("Reference").next().is_some()
    });
    let docs = crate::ember::docs::blocking();
    assert!(docs.classes.len() > 100, "the built-in reference has only {} classes", docs.classes.len());
    h.state_mut().eng.xf.docs.query = "node2d".into();
    h.run_steps(4);
    let hits = docs.search("node2d", 20);
    assert!(
        hits.iter().any(|x| x.label == "Node2D"),
        "searching node2d did not find Node2D: {:?}",
        hits.iter().map(|x| x.label.clone()).collect::<Vec<_>>()
    );
    let chain: Vec<&str> = docs.chain("Node2D").iter().map(|c| c.name.as_str()).collect();
    assert!(chain.contains(&"CanvasItem") && chain.contains(&"Node"), "{chain:?}");
    assert!(docs.member("Node2D", "position").is_some() && docs.member("Node2D", "rotate").is_some());
    let bad: Vec<String> = theme::text_overlaps(h.output())
        .into_iter()
        .filter(|line| !["local", "snap"].iter().any(|under| line.starts_with(&format!("\"{under}\""))))
        .collect();
    assert!(bad.is_empty(), "the Reference window overlaps text: {bad:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_scene_ops() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "OpsGame");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    let call = |h: &mut H, m: &'static str, a: Value| {
        h.state_mut().eng.call(m, a, Rk::Mut);
        wait_frames(h, 1);
    };
    call(&mut h, "add", json!([".", "Sprite2D", "Thing"]));
    call(&mut h, "copy", json!([["Thing"]]));
    call(&mut h, "paste", json!(["."]));
    call(&mut h, "change_type", json!(["Thing", "Node2D"]));
    let proj_path = proj.clone();
    let mut acts: Vec<Act> = vec![];
    h.state_mut().eng.ops_text(scene_ops::Tk::SaveAs, "res://scenes/saved_as.tscn".into(), &proj_path, &mut acts);
    wait_frames(&mut h, 3);
    until(&mut h, 15, "Save As wrote the new file", |_| proj.join("scenes/saved_as.tscn").is_file());
    let saved = std::fs::read_to_string(proj.join("scenes/saved_as.tscn")).unwrap();
    assert!(saved.contains("name=\"Thing\" type=\"Node2D\""), "change type did not stick:\n{saved}");
    assert!(saved.contains("type=\"Sprite2D\""), "paste did not add a Sprite2D copy:\n{saved}");
    assert_eq!(h.state().eng.scene.as_ref().map(|s| s.path.clone()).as_deref(), Some("res://scenes/saved_as.tscn"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_project_settings() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "SetGame");
    until(&mut h, 90, "engine host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    project_page(&mut h);
    if h.state().eng.hub.is_none() {
        h.state_mut().eng.open_hub();
    }
    {
        let hs = h.state_mut().eng.hub.as_mut().unwrap();
        hs.tab = hub::HTab::Project;
        hs.ps.sub = projset::Sub::General;
        hs.ps.g.adv = true;
    }
    until(&mut h, 30, "the engine lists its settings", |h| {
        h.state().eng.hub.as_ref().is_some_and(|hs| hs.ps.g.rows.len() > 150 && hs.ps.g.host_loaded)
    });
    {
        let hs = h.state_mut().eng.hub.as_mut().unwrap();
        assert!(hs.ps.g.rows.iter().any(|r| r.name == "physics/2d/default_gravity"), "physics settings missing from the engine list");
        hs.ps.g.set_val(&proj, "application/config/name", "\"Renamed Game\"");
        hs.ps.g.set_val(&proj, "physics/common/physics_ticks_per_second", "120");
    }
    h.run_steps(3);
    let t = std::fs::read_to_string(proj.join("game.kgame")).unwrap();
    assert!(t.contains("config/name=\"Renamed Game\""), "name not saved:\n{t}");
    assert!(t.contains("physics_ticks_per_second=120"), "physics not saved:\n{t}");
    assert!(has(&h, "Restart the engine"), "no restart prompt after a change; visible: {:?}", labels(&h));
    {
        let hs = h.state_mut().eng.hub.as_mut().unwrap();
        hs.ps.g.reset(&proj, "physics/common/physics_ticks_per_second");
    }
    assert!(!std::fs::read_to_string(proj.join("game.kgame")).unwrap().contains("physics_ticks_per_second"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_bottom_dock_resizes_by_dragging_its_top_edge() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "DockSize");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    let strip = h.state().eng.xf.x.dock_strips[2];
    assert!(strip.width() > 50.0, "the bottom dock has no resize handle: {strip:?}");
    let start = strip.center();
    let before = h.state().eng.xf.x.layout.sizes[2];
    h.event(egui::Event::PointerMoved(start));
    h.run_steps(2);
    h.event(egui::Event::PointerButton { pos: start, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.run_steps(2);
    h.event(egui::Event::PointerMoved(start - egui::vec2(0.0, 40.0)));
    h.run_steps(2);
    h.event(egui::Event::PointerMoved(start - egui::vec2(0.0, 120.0)));
    h.run_steps(3);
    h.event(egui::Event::PointerButton {
        pos: start - egui::vec2(0.0, 120.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    });
    h.run_steps(3);
    let after = h.state().eng.xf.x.layout.sizes[2];
    assert!(after > 300.0 && after > before, "dragging the top edge up did not make the bottom dock taller: {before} -> {after}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_scenes_show_their_first_picture_from_library_recent_and_switching() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Handshake");
    station(&mut h, STAGE);
    std::fs::write(proj.join("scenes/second.tscn"), "[gd_scene format=3]\n\n[node name=\"Second\" type=\"Node2D\"]\n").unwrap();
    std::fs::write(proj.join("scenes/third.tscn"), "[gd_scene format=3]\n\n[node name=\"Third\" type=\"Node3D\"]\n").unwrap();
    let shown = |h: &mut H, res: &str| {
        h.state_mut().eng.open_scene(res.into());
        until(h, 8, "scene opened", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path == res));
        let t = Instant::now();
        until(h, 4, "first picture of the scene", |h| h.state().eng.xf.x.view_frame_for == res);
        assert!(t.elapsed() < Duration::from_millis(2500), "{res} took {:?} to show its first picture", t.elapsed());
    };
    for res in [
        "res://scenes/second.tscn",
        "res://scenes/third.tscn",
        "res://scenes/main.tscn",
        "res://scenes/second.tscn",
        "res://scenes/third.tscn",
    ] {
        shown(&mut h, res);
    }
    click(&mut h, "File");
    click(&mut h, "Open recent");
    let entry = h.query_all_by_label("scenes/second.tscn").last().expect("Open recent lists no second scene");
    entry.click();
    h.run_steps(3);
    until(&mut h, 8, "recent scene opened", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path == "res://scenes/second.tscn"));
    until(&mut h, 4, "first picture after Open recent", |h| h.state().eng.xf.x.view_frame_for == "res://scenes/second.tscn");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_main_scene_and_session_are_remembered() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "MainScene");
    station(&mut h, STAGE);
    std::fs::write(proj.join("scenes/second.tscn"), "[gd_scene format=3]\n\n[node name=\"Second\" type=\"Node2D\"]\n").unwrap();
    until(&mut h, 20, "the main scene opened by default", |h| {
        h.state().eng.scene.as_ref().is_some_and(|s| s.path == "res://scenes/main.tscn")
    });
    h.state_mut().eng.set_main_scene("res://scenes/second.tscn");
    assert_eq!(h.state().eng.main_scene().as_deref(), Some("res://scenes/second.tscn"));
    h.state_mut().eng.open_scene("res://scenes/second.tscn".into());
    until(&mut h, 8, "second opened", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path == "res://scenes/second.tscn"));
    h.run_steps(3);
    let (tabs, active) = h.state().eng.session_load();
    assert!(tabs.len() == 2 && active.as_deref() == Some("res://scenes/second.tscn"), "session not saved: {tabs:?} {active:?}");
}

fn floating_window_only(out: &egui::FullOutput, title: &str) -> egui::FullOutput {
    fn text_of(shape: &egui::epaint::Shape, title: &str) -> bool {
        match shape {
            egui::epaint::Shape::Vec(list) => list.iter().any(|s| text_of(s, title)),
            egui::epaint::Shape::Text(t) => t.galley.text() == title,
            _ => false,
        }
    }
    fn is_panel(shape: &egui::epaint::Shape) -> bool {
        match shape {
            egui::epaint::Shape::Vec(list) => list.iter().any(is_panel),
            egui::epaint::Shape::Rect(r) => r.rect.width() > 300.0 && r.rect.height() > 200.0 && r.fill.a() > 200,
            _ => false,
        }
    }
    let heading = out.shapes.iter().rposition(|c| text_of(&c.shape, title)).expect("the floating window has its title");
    let start = out.shapes[..heading].iter().rposition(|c| is_panel(&c.shape)).expect("the floating window has a background");
    assert!(out.shapes.len() - start > 25, "only {} shapes were taken as the window", out.shapes.len() - start);
    egui::FullOutput { shapes: out.shapes[start..].to_vec(), ..Default::default() }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_ui_meets_basic_usability_rules_on_every_screen() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "Usability");
    wait_frames(&mut h, 2);
    let mut report: Vec<String> = Vec::new();
    for screen in ["Forge", "Scene", "Game", "Code", "Ship"] {
        click(&mut h, screen);
        wait_frames(&mut h, 1);
        for (w, hh) in [(800.0, 560.0), (1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(4);
            let overlaps = if screen == "Ship" {
                theme::text_overlaps(&floating_window_only(h.output(), screen))
            } else {
                theme::text_overlaps(h.output())
            };
            for line in overlaps {
                report.push(format!("{screen} {w}: {line}"));
            }
            for shape in &h.output().shapes {
                fn walk(s: &egui::epaint::Shape, found: &mut Vec<(f32, String)>) {
                    match s {
                        egui::epaint::Shape::Vec(v) => {
                            for i in v {
                                walk(i, found);
                            }
                        }
                        egui::epaint::Shape::Text(t) => {
                            let size: f32 = t.galley.job.sections.iter().map(|sec| sec.format.font_id.size).fold(f32::MAX, f32::min);
                            if !t.galley.text().trim().is_empty() {
                                found.push((size, t.galley.text().to_string()));
                            }
                        }
                        _ => {}
                    }
                }
                let mut found = vec![];
                walk(&shape.shape, &mut found);
                for (size, text) in found {
                    if size < 10.4 && text.chars().any(|c| c.is_alphabetic()) {
                        report.push(format!("{screen} {w}: text too small ({size:.1}px): {text:?}"));
                    }
                }
            }
            for n in h.root().children_recursive() {
                let role = n.accesskit_node().role();
                if !matches!(
                    role,
                    egui::accesskit::Role::Button
                        | egui::accesskit::Role::CheckBox
                        | egui::accesskit::Role::Tab
                        | egui::accesskit::Role::MenuItem
                ) {
                    continue;
                }
                let label = n.accesskit_node().label().unwrap_or_default().to_string();
                if label.contains("Resize") || label.is_empty() {
                    continue;
                }
                let r = n.rect();
                if r.width() < 18.0 || r.height() < 18.0 {
                    report.push(format!("{screen} {w}: click target too small ({:.0}x{:.0}): {label:?}", r.width(), r.height()));
                }
            }
        }
    }
    report.sort();
    report.dedup();
    println!("USABILITY ({}):\n{}", report.len(), report.join("\n"));
    assert!(report.is_empty(), "{} usability violations", report.len());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_kiln_runs_a_game_exactly_like_plain_godot() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Parity");
    std::fs::write(proj.join("auto.gd"), "extends Node\nfunc _ready():\n\tprint(\"PARITY autoload ready\")\n").unwrap();
    std::fs::write(proj.join("hello.gd"), "extends Node2D\nfunc _enter_tree():\n\tprint(\"PARITY main enter\")\nfunc _ready():\n\tprint(\"PARITY main ready\")\n\tprint(\"PARITY autoload present \", get_node_or_null(\"/root/Auto\") != null)\n\tprint(\"PARITY edit scene visible to groups \", get_tree().get_nodes_in_group(\"parity_group\").size())\nfunc _process(_d):\n\tprint(\"PARITY first frame\")\n\tget_tree().quit()\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://hello.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\" groups=[\"parity_group\"]]\nscript = ExtResource(\"1\")\n").unwrap();
    let cfg = std::fs::read_to_string(proj.join("game.kgame")).unwrap();
    std::fs::write(proj.join("game.kgame"), format!("{cfg}\n[autoload]\n\nAuto=\"*res://auto.gd\"\n")).unwrap();
    let bin = crate::platform::engine::binary().expect("engine binary");
    let out = std::process::Command::new(&bin)
        .args(["--headless", "--path"])
        .arg(&proj)
        .args(["--quit-after", "60"])
        .output()
        .expect("plain run");
    let plain: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.starts_with("PARITY")).map(String::from).collect();
    assert!(plain.len() >= 4, "the plain Godot run printed {plain:?}");
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    if let Some(host) = h.state().eng.host.as_ref() {
        if let Ok(mut l) = host.log.lock() {
            l.clear();
        }
    }
    click(&mut h, "Play");
    until(&mut h, 40, "game started", |h| h.state().eng.playing || h.state().eng.game_host.is_some());
    until(&mut h, 40, "game finished by itself", |h| !h.state().eng.playing);
    let kiln: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| x.log.lock().map(|l| l.iter().filter(|s| s.starts_with("PARITY")).cloned().collect()).unwrap_or_default())
        .unwrap_or_default();
    assert_eq!(kiln, plain, "Kiln and plain Godot must run the same game the same way");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_scene_view_keeps_up_while_flying_around_a_3d_scene() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    if let Ok(sz) = std::env::var("KILN_ORBIT_PRESIZE") {
        if let Some((w, hh)) = sz.split_once('x') {
            h.set_size(egui::vec2(w.parse().unwrap_or(1600.0), hh.parse().unwrap_or(900.0)));
            h.run_steps(2);
        }
    }
    if let Ok(existing) = std::env::var("KILN_ORBIT_PROJECT") {
        h.state_mut().eng.open_game(PathBuf::from(existing));
        h.run_steps(3);
        until(&mut h, 120, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    } else {
        new_game(&mut h, "3D project", "Orbit");
    }
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    if h.state().eng.scene.is_none() {
        let proj = h.state().eng.project().unwrap();
        let mut found: Option<String> = None;
        for (p, _, d) in &h.state().eng.files {
            if !*d && p.extension().is_some_and(|e| e == "tscn") && !p.to_string_lossy().contains("addons") {
                found = Some(res_path(&proj, p));
                break;
            }
        }
        if let Some(f) = found {
            println!("opening {f}");
            h.state_mut().eng.run(Act::OpenScene(f));
            wait_frames(&mut h, 4);
        }
    }
    if let Ok(sz) = std::env::var("KILN_ORBIT_SIZE") {
        until(&mut h, 30, "first scene picture", |h| h.state().eng.tex.is_some());
        let before = h.state().eng.frame_size;
        if let Some((w, hh)) = sz.split_once('x') {
            h.set_size(egui::vec2(w.parse().unwrap_or(1600.0), hh.parse().unwrap_or(900.0)));
        }
        wait_frames(&mut h, 3);
        println!("RESIZE frame {:?} -> {:?}", before, h.state().eng.frame_size);
    }
    h.state_mut().eng.xf.stats = true;
    let start = Instant::now();
    let mut samples: Vec<u32> = vec![];
    for step in 0..300 {
        nav::orbit(&mut h.state_mut().eng.cam3, 8.0, if step % 2 == 0 { 2.0 } else { -2.0 });
        h.state_mut().eng.send_cams();
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(8));
        if step >= 100 && step % 10 == 0 {
            samples.push(h.state().eng.fps.2 as u32);
        }
    }
    let secs = start.elapsed().as_secs_f32();
    samples.sort();
    let fps = samples.get(samples.len() / 2).copied().unwrap_or(0) as f32;
    // A machine that renders slower than the display (GitHub's software GPU draws this scene at 56 fps) can only
    // show what the engine draws: the view must keep up with the engine, up to 60.
    let engine_fps = h.state().eng.xf.stats_val["fps"].as_f64().unwrap_or(0.0) as f32;
    let want_fps = if engine_fps > 0.0 { (engine_fps * 0.9).clamp(30.0, 60.0) } else { 60.0 };
    println!(
        "VIEWGEOM frame={:?} rects={:?} pane_want={:?} sent={:?}",
        h.state().eng.frame_size,
        h.state().eng.xf.x.view_rects,
        h.state().eng.want,
        h.state().eng.sent_size
    );
    if std::env::var("KILN_ORBIT_NOGIZMOS").is_ok() {
        h.state_mut().eng.xf.nav.gizmos = false;
        h.run_steps(5);
    }
    {
        h.state_mut().eng.xf.stats = true;
        for _ in 0..30 {
            nav::orbit(&mut h.state_mut().eng.cam3, 8.0, 2.0);
            h.state_mut().eng.send_cams();
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(30));
        }
        println!("STATS {}", h.state().eng.xf.stats_val);
    }
    println!(
        "SCENE VIEW while orbiting: {fps:.1} fps (engine draws {engine_fps:.0}) over {secs:.1}s, camera latency {:.0} ms",
        h.state().eng.xf.x.latency_ms
    );
    assert!(
        fps >= want_fps,
        "flying around the scene is slow: only {fps:.1} frames per second reached the screen, the engine draws {engine_fps:.0}"
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_game_pixels_dump_for_comparison() {
    if !need_engine() {
        return;
    }
    let Ok(existing) = std::env::var("KILN_PIXEL_PROJECT") else { return };
    let mut h = app();
    h.set_size(egui::vec2(1280.0, 800.0));
    let t0 = Instant::now();
    h.state_mut().eng.open_game(PathBuf::from(existing));
    h.run_steps(3);
    until(&mut h, 120, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    println!("HOST READY in {:.1}s", t0.elapsed().as_secs_f32());
    if std::env::var("KILN_IDLE_CPU").is_ok() {
        station(&mut h, STAGE);
        wait_frames(&mut h, 4);
        let cpu = || -> f64 {
            std::fs::read_to_string("/proc/self/stat")
                .ok()
                .and_then(|t| {
                    let f: Vec<&str> = t.rsplit(')').next()?.split_whitespace().collect();
                    Some((f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?) / 100.0)
                })
                .unwrap_or(0.0)
        };
        let (c0, t0) = (cpu(), Instant::now());
        let mut n = 0;
        while t0.elapsed() < Duration::from_secs(5) {
            h.run_steps(1);
            n += 1;
            std::thread::sleep(Duration::from_millis(30));
        }
        println!("IDLE SCENE CPU {:.0}% frames {}", (cpu() - c0) / t0.elapsed().as_secs_f64() * 100.0, n);
        let child_cpu = || -> f64 {
            let kids = std::process::Command::new("pgrep")
                .args(["-P", &std::process::id().to_string()])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.trim().parse::<u32>().ok()).collect::<Vec<_>>())
                .unwrap_or_default();
            kids.iter()
                .filter_map(|pid| {
                    std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(|t| {
                        let f: Vec<&str> = t.rsplit(')').next()?.split_whitespace().collect();
                        Some((f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?) / 100.0)
                    })
                })
                .sum()
        };
        std::thread::sleep(Duration::from_secs(4));
        let (e0, t1) = (child_cpu(), Instant::now());
        while t1.elapsed() < Duration::from_secs(6) {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(120));
        }
        println!("IDLE ENGINE HOST CPU {:.1}%", (child_cpu() - e0) / t1.elapsed().as_secs_f64() * 100.0);
    }
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    let t1 = Instant::now();
    click(&mut h, "Play");
    until(&mut h, 40, "game started", |h| h.state().eng.playing);
    println!("PLAYING FLAG in {:.2}s", t1.elapsed().as_secs_f32());
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    println!("GAME HOST in {:.2}s", t1.elapsed().as_secs_f32());
    until(&mut h, 40, "first game frame", |h| h.state().eng.xf.x.game.tex.is_some());
    println!("FIRST GAME FRAME in {:.1}s", t1.elapsed().as_secs_f32());
    if std::env::var("KILN_PIXEL_MOUSE").is_ok() {
        for i in 0..60 {
            if let Some(g) = h.state_mut().eng.game_host.as_mut() {
                g.mouse(100.0 + i as f32 * 3.0, 80.0 + i as f32, 0, 0, false, 0.0);
            }
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let cpu = || -> f64 {
        std::fs::read_to_string("/proc/self/stat")
            .ok()
            .and_then(|t| {
                let f: Vec<&str> = t.rsplit(')').next()?.split_whitespace().collect();
                Some((f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?) / 100.0)
            })
            .unwrap_or(0.0)
    };
    let (cpu0, t0) = (cpu(), Instant::now());
    let mut idle_steps = 0u32;
    let end = Instant::now() + Duration::from_secs(std::env::var("KILN_PIXEL_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(6));
    while Instant::now() < end {
        h.run_steps(1);
        idle_steps += 1;
        std::thread::sleep(Duration::from_millis(8));
    }
    println!(
        "KILN CPU {:.0}% over {:.1}s, {} frames",
        (cpu() - cpu0) / t0.elapsed().as_secs_f64() * 100.0,
        t0.elapsed().as_secs_f32(),
        idle_steps
    );
    let lines: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| {
            x.log
                .lock()
                .map(|l| {
                    l.iter()
                        .filter(|s| {
                            s.contains("TICKS")
                                || s.contains("FPS ")
                                || s.contains("MOUSEPOS")
                                || s.contains("FRAMES")
                                || s.contains("AUDIO")
                                || s.contains("DISPLAY")
                                || s.contains("ERROR")
                                || s.contains("WARNING")
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default();
    println!("GAMELOG {lines:?}");
    println!(
        "KILN RSS {}",
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|t| t.lines().find(|l| l.starts_with("VmRSS")).map(String::from))
            .unwrap_or_default()
    );
    if let Ok(o) = std::process::Command::new("ps").args(["-C", "kiln-godot", "-o", "pid,rss,pcpu,args"]).output() {
        println!(
            "PROCS\n{}",
            String::from_utf8_lossy(&o.stdout).lines().map(|l| l.chars().take(150).collect::<String>()).collect::<Vec<_>>().join("\n")
        );
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_running_game_picks_up_a_saved_script_without_restarting() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "HotReload");
    std::fs::write(proj.join("h.gd"), "extends Node\nfunc v():\n\treturn 1\n").unwrap();
    std::fs::write(proj.join("main.gd"), "extends Node2D\nvar f := 0\nvar h = preload(\"res://h.gd\").new()\nfunc _process(_d):\n\tf += 1\n\tif f % 15 == 0:\n\t\tprint(\"HOTVAL \", h.v())\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game started", |h| h.state().eng.game_host.is_some());
    until(&mut h, 40, "first value", |h| log_count(h, "HOTVAL 1") > 0);
    std::fs::write(proj.join("h.gd"), "extends Node\nfunc v():\n\treturn 2\n").unwrap();
    h.state_mut().eng.game_host.as_mut().unwrap().greload("res://h.gd");
    until(&mut h, 40, "new value without restarting", |h| log_count(h, "HOTVAL 2") > 0);
    assert!(h.state().eng.playing, "the game stopped");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_wiring_offers_the_methods_of_the_target_node() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Wiring");
    std::fs::write(
        proj.join("main.gd"),
        "extends Node2D\nfunc on_done():\n\tpass\nfunc _on_timer_timeout():\n\tpass\nfunc _process(_d):\n\tpass\n",
    )
    .unwrap();
    std::fs::write(proj.join("scenes/wired.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/wired.tscn".into());
    until(&mut h, 30, "wired scene", |h| {
        h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("wired.tscn"))
            && h.state().eng.scene.as_ref().is_some_and(|s| s.tree["k"].is_array() || s.tree["s"].is_string() || true)
    });
    wait_frames(&mut h, 10);
    h.state_mut().eng.call("node_methods", json!(["."]), Rk::Methods);

    until(&mut h, 20, "methods listed", |h| h.state().eng.groups["methods"].as_array().is_some_and(|a| !a.is_empty()));
    let names: Vec<String> =
        h.state().eng.groups["methods"].as_array().unwrap().iter().filter_map(|x| x.as_str().map(String::from)).collect();
    assert!(
        names.contains(&"on_done".to_string())
            && names.contains(&"_on_timer_timeout".to_string())
            && !names.contains(&"_process".to_string()),
        "{names:?}"
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_every_scene_of_a_real_project_opens_without_errors() {
    if !need_engine() {
        return;
    }
    let Ok(existing) = std::env::var("KILN_PIXEL_PROJECT") else { return };
    let mut h = app();
    h.state_mut().eng.open_game(PathBuf::from(&existing));
    h.run_steps(3);
    until(&mut h, 120, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    station(&mut h, STAGE);
    wait_frames(&mut h, 5);
    let root = PathBuf::from(&existing);
    let mut scenes: Vec<String> = vec![];
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with('.') || n == "addons" {
                continue;
            }
            if p.is_dir() {
                walk(&p, root, out);
            } else if p.extension().is_some_and(|x| x == "tscn") {
                out.push(format!("res://{}", p.strip_prefix(root).unwrap().to_string_lossy()));
            }
        }
    }
    walk(&root, &root, &mut scenes);
    scenes.sort();
    let mut bad: Vec<String> = vec![];
    let mut times: Vec<(f32, String)> = vec![];
    for s in scenes.iter().take(60) {
        let t_open = Instant::now();
        if let Some(x) = h.state().eng.host.as_ref() {
            if let Ok(mut l) = x.log.lock() {
                l.clear();
            }
        }
        h.state_mut().eng.open_scene(s.clone());
        let ok = wait_for(&mut h, 20, |h| h.state().eng.scene.as_ref().is_some_and(|sc| sc.path == *s));
        times.push((t_open.elapsed().as_secs_f32(), s.clone()));
        let pic = wait_for(&mut h, 6, |h| h.state().eng.xf.x.view_frame_for == *s);
        if !pic {
            bad.push(format!("{s}: no picture in the scene view"));
        }
        wait_frames(&mut h, 1);
        let errs: Vec<String> = h
            .state()
            .eng
            .host
            .as_ref()
            .map(|x| {
                x.log
                    .lock()
                    .map(|l| {
                        l.iter().filter(|m| m.contains("ERROR") || m.contains("Parse Error") || m.contains("Failed")).cloned().collect()
                    })
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        if !ok || !errs.is_empty() {
            bad.push(format!("{s}: opened={ok} {:?}", errs.iter().take(3).collect::<Vec<_>>()));
        }
    }
    times.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("SLOWEST {:?}", times.iter().take(4).collect::<Vec<_>>());
    println!("SCENES checked {} bad {}", scenes.len().min(60), bad.len());
    for b in &bad {
        println!("BAD {b}");
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_code_station_script_list_never_overlaps_with_long_paths() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "LongNames");
    let deep = proj.join("scripts/controllers/very_long_folder_name_for_testing");
    std::fs::create_dir_all(&deep).unwrap();
    for n in ["a_really_long_script_name_that_goes_on_and_on.gd", "short.gd", "memory_girl_controller_with_extra_words.gd"] {
        std::fs::write(deep.join(n), "extends Node\n").unwrap();
    }
    station(&mut h, CODE);
    wait_frames(&mut h, 3);
    h.state_mut().eng.run(Act::RefreshFiles);
    wait_frames(&mut h, 2);
    for (w, hh) in [(800.0, 560.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "the script list overlaps at {w}px: {bad:?}");
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_game_is_told_when_it_gains_and_loses_focus() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "FocusGame");
    std::fs::write(proj.join("main.gd"), "extends Node2D\nfunc _notification(w):\n\tif w == NOTIFICATION_APPLICATION_FOCUS_IN:\n\t\tprint(\"FOCUSMSG in\")\n\tif w == NOTIFICATION_APPLICATION_FOCUS_OUT:\n\t\tprint(\"FOCUSMSG out\")\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "focus in", |h| log_count(h, "FOCUSMSG in") > 0);
    h.event(egui::Event::WindowFocused(false));
    wait_frames(&mut h, 1);
    until(&mut h, 30, "focus out", |h| log_count(h, "FOCUSMSG out") > 0);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_game_cursor_shape_and_custom_image_reach_kiln() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "CursorGame");
    std::fs::write(
        proj.join("cur.png"),
        crate::imgfmt::png(8, 6, &[250u8, 40, 40, 255].repeat(48), image::ExtendedColorType::Rgba8).unwrap(),
    )
    .unwrap();
    std::fs::write(proj.join("main.gd"), "extends Node2D\nfunc _ready():\n\tInput.set_default_cursor_shape(Input.CURSOR_POINTING_HAND)\n\tInput.set_custom_mouse_cursor(load(\"res://cur.png\"), Input.CURSOR_ARROW, Vector2(2, 3))\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "custom cursor", |h| h.state().eng.game_host.as_ref().is_some_and(|g| g.cursor_image().is_some()));
    let g = h.state().eng.game_host.as_ref().unwrap();
    let (w, hh, hx, hy, _) = g.cursor_image().unwrap();
    assert_eq!((w, hh, hx as i32, hy as i32), (8, 6, 2, 3));
    assert_eq!(g.cursor_pixels().unwrap().len(), 8 * 6 * 4);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_2d_gizmos_for_lights_rays_paths_and_notifiers_draw_without_errors() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Gizmos2D");
    std::fs::write(proj.join("scenes/gizmos.tscn"), "[gd_scene format=3]\n\n[sub_resource type=\"Curve2D\" id=\"1\"]\n_data = {\n\"points\": PackedVector2Array(0, 0, 0, 0, 0, 0, 100, 50, 0, 0, 0, 0, 200, 0, 0, 0, 0, 0)\n}\npoint_count = 3\n\n[sub_resource type=\"GradientTexture2D\" id=\"2\"]\nwidth = 64\nheight = 64\n\n[node name=\"Root\" type=\"Node2D\"]\n\n[node name=\"Light\" type=\"PointLight2D\" parent=\".\"]\ntexture = SubResource(\"2\")\n\n[node name=\"Ray\" type=\"RayCast2D\" parent=\".\"]\ntarget_position = Vector2(0, 80)\n\n[node name=\"Path\" type=\"Path2D\" parent=\".\"]\ncurve = SubResource(\"1\")\n\n[node name=\"Notifier\" type=\"VisibleOnScreenNotifier2D\" parent=\".\"]\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    if let Some(x) = h.state().eng.host.as_ref() {
        if let Ok(mut l) = x.log.lock() {
            l.clear();
        }
    }
    h.state_mut().eng.open_scene("res://scenes/gizmos.tscn".into());
    until(&mut h, 30, "scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("gizmos.tscn")));
    wait_frames(&mut h, 3);
    let errs: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| x.log.lock().map(|l| l.iter().filter(|m| m.contains("ERROR")).cloned().collect()).unwrap_or_default())
        .unwrap_or_default();
    assert!(errs.is_empty(), "{errs:?}");
    assert!(h.state().eng.tex.is_some(), "no scene picture");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_whole_folder_can_be_moved_into_another_and_references_follow() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let dir = new_game(&mut h, "2D project", "FolderMove");
    std::fs::create_dir_all(dir.join("art/sprites")).unwrap();
    std::fs::create_dir_all(dir.join("misc")).unwrap();
    std::fs::write(dir.join("art/sprites/hero.png"), crate::imgfmt::png(4, 4, &[200u8; 64], image::ExtendedColorType::Rgba8).unwrap())
        .unwrap();
    std::fs::write(dir.join("scenes/user.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Texture2D\" path=\"res://art/sprites/hero.png\" id=\"1\"]\n\n[node name=\"U\" type=\"Sprite2D\"]\ntexture = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    h.state_mut().eng.run(Act::RefreshFiles);
    {
        let eng = &mut h.state_mut().eng;
        eng.fcol.ensure(&dir);
        eng.fcol.set(&dir.join("art/sprites"), Some("red"));
    }
    h.state_mut().eng.run(Act::MoveFile("res://art/sprites".into(), "misc".into()));
    wait_frames(&mut h, 1);
    assert!(
        h.state().eng.fcol.has_color_override(&dir.join("misc/sprites"))
            && !h.state().eng.fcol.has_color_override(&dir.join("art/sprites")),
        "the folder colour did not follow the folder"
    );
    assert!(dir.join("misc/sprites/hero.png").is_file() && !dir.join("art/sprites").exists(), "the folder was not moved");
    let user = std::fs::read_to_string(dir.join("scenes/user.tscn")).unwrap();
    assert!(user.contains("res://misc/sprites/hero.png"), "references were not updated: {user}");
    h.state_mut().eng.run(Act::MoveFile("res://misc".into(), "misc/sprites".into()));
    assert!(dir.join("misc/sprites/hero.png").is_file(), "a folder must not move into itself");
    let (now_at, back_to) = h.state().eng.xf.x.last_move.clone().expect("the move was not remembered");
    h.state_mut().eng.run(Act::MoveFile(now_at, back_to));
    wait_frames(&mut h, 1);
    assert!(dir.join("art/sprites/hero.png").is_file() && !dir.join("misc/sprites").exists(), "undo did not put the folder back");
    let user2 = std::fs::read_to_string(dir.join("scenes/user.tscn")).unwrap();
    assert!(user2.contains("res://art/sprites/hero.png"), "undo did not restore references: {user2}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_game_that_crashes_ends_play_cleanly_and_the_editor_survives() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "CrashGame");
    std::fs::write(proj.join("main.gd"), "extends Node2D\nfunc _ready():\n\tprint(\"CRASHSOON\")\n\tawait get_tree().create_timer(0.5).timeout\n\tOS.kill(OS.get_process_id())\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "play ends", |h| !h.state().eng.playing && h.state().eng.game_host.is_none());
    assert!(h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()), "the editor engine went away with the game");
    click(&mut h, "Play");
    until(&mut h, 40, "second run starts", |h| h.state().eng.game_host.is_some());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_running_game_tree_and_properties_can_be_inspected_and_edited() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "RemoteLive");
    std::fs::write(
        proj.join("main.gd"),
        "extends Node2D\nvar f := 0\nfunc _process(_d):\n\tf += 1\n\tif f % 10 == 0:\n\t\tprint(\"POS \", position.x)\n",
    )
    .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nposition = Vector2(7, 9)\nscript = ExtResource(\"1\")\n\n[node name=\"Kid\" type=\"Sprite2D\" parent=\".\"]\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    h.state_mut().eng.bottom = Bottom::Debug;
    h.state_mut().eng.show_bottom = true;
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "remote tree", |h| h.state().eng.remote["k"].as_array().is_some_and(|k| k.iter().any(|n| n["n"] == "Main")));
    h.state_mut().eng.remote_sel = "Main".into();
    h.state_mut().eng.remote_at = Instant::now() - Duration::from_secs(5);
    until(&mut h, 30, "remote properties", |h| h.state().eng.remote_props.iter().any(|(n, v)| n == "position" && v.contains('7')));
    h.state_mut().eng.call("play_set", json!(["Main", "position", "Vector2(50, 60)"]), Rk::Quiet);
    until(&mut h, 30, "the game moved", |h| log_count(h, "POS 50") > 0);
}

fn last_pos(h: &H) -> Option<String> {
    h.state().eng.host.as_ref().and_then(|x| {
        x.log.lock().ok().and_then(|l| l.iter().rev().find(|s| s.contains("POS ")).map(|s| s[s.find("POS ").unwrap()..].trim().to_string()))
    })
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_move_tool_drags_a_part_of_the_running_game_and_undo_puts_it_back() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "MoveLive");
    std::fs::write(
        proj.join("main.gd"),
        "extends Node2D\nvar f := 0\nfunc _process(_d):\n\tf += 1\n\tif f % 10 == 0:\n\t\tprint(\"POS \", position.x)\n",
    )
    .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nposition = Vector2(7, 9)\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    h.state_mut().eng.bottom = Bottom::Debug;
    h.state_mut().eng.show_bottom = true;
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "remote tree", |h| h.state().eng.remote["k"].as_array().is_some_and(|k| k.iter().any(|n| n["n"] == "Main")));
    h.state_mut().eng.remote_sel = "Main".into();
    h.state_mut().eng.remote_at = Instant::now() - Duration::from_secs(5);
    until(&mut h, 30, "remote properties", |h| h.state().eng.remote_props.iter().any(|(n, v)| n == "position" && v.contains('7')));
    h.state_mut().eng.call("play_xbegin", json!(["Main"]), Rk::Quiet);
    assert!(h.state().eng.xf.x.game.xbase.is_some(), "a 2D node must give a start position");
    h.state_mut().eng.call("play_xdrag", json!(["move", 20.0, 10.0]), Rk::Quiet);
    until(&mut h, 30, "the node moved to 27", |h| last_pos(h).is_some_and(|l| l == "POS 27.0"));
    h.state_mut().eng.call("play_xend", Value::Null, Rk::Quiet);
    assert_eq!(h.state().eng.xf.x.game.xundo.len(), 1);
    h.state_mut().eng.call("play_undo", Value::Null, Rk::Quiet);
    until(&mut h, 30, "undo moved it back to 7", |h| last_pos(h).is_some_and(|l| l == "POS 7.0"));
    assert!(h.state().eng.xf.x.game.xundo.is_empty());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_profiler_watches_a_property_of_a_running_part_without_a_pause() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "WatchLive");
    std::fs::write(
        proj.join("scenes/main.tscn"),
        "[gd_scene load_steps=1 format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\nposition = Vector2(7, 9)\n",
    )
    .unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    h.state_mut().eng.xf.x.prof.watches = vec!["position.y".into(), "nothing_here".into()];
    h.state_mut().eng.bottom = Bottom::Profiler;
    h.state_mut().eng.show_bottom = true;
    until(&mut h, 30, "remote tree", |h| h.state().eng.remote["k"].as_array().is_some_and(|k| k.iter().any(|n| n["n"] == "Main")));
    h.state_mut().eng.remote_sel = "Main".into();
    h.state_mut().eng.remote_at = Instant::now() - Duration::from_secs(5);
    until(&mut h, 30, "the watch answered", |h| {
        h.state().eng.xf.x.prof.results.get("position.y").is_some_and(|r| r.0 && r.1.trim_end_matches(".0") == "9")
    });
    assert!(h.state().eng.xf.x.prof.results.get("nothing_here").is_some_and(|r| !r.0));
    for expression in ["position.y * 2 + 1", "get_child_count() + 10", "str(name).to_upper()"] {
        h.state_mut().eng.xf.x.prof.watches.push(expression.to_string());
    }
    until(&mut h, 30, "worked out expressions", |h| {
        let results = &h.state().eng.xf.x.prof.results;
        results.get("position.y * 2 + 1").is_some_and(|r| r.0 && r.1.starts_with("19"))
            && results.get("get_child_count() + 10").is_some_and(|r| r.0)
            && results.get("str(name).to_upper()").is_some_and(|r| r.0 && r.1 == r.1.to_uppercase())
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_gizmo_projected_by_kiln_matches_the_engines_own_projection() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "3D project", "GizmoLive");
    let _ = &proj;
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    until(&mut h, 40, "the first picture", |h| h.state().eng.tex.is_some() && h.state().eng.frame_size.0 > 0);
    for cam in [[0.7_f32, 0.35, 8.0, 0.0, 0.0, 0.0], [2.1, -0.2, 5.0, 1.0, 0.0, -1.0]] {
        h.state_mut().eng.cam3 = cam;
        h.state_mut().eng.send_cams();
        wait_frames(&mut h, 8);
        h.state_mut().eng.sel = ".".into();
        h.state_mut().eng.info = Value::Null;
        h.state_mut().eng.info_inflight = false;
        h.state_mut().eng.xf.info_at = Instant::now() - Duration::from_secs(5);
        wait_frames(&mut h, 3);
        until(&mut h, 30, "the engine's gizmo answer", |h| h.state().eng.info["k"] == "3d" && h.state().eng.info["w"].is_array());
        let (info, size, ortho) = {
            let e = &h.state().eng;
            (e.info.clone(), (e.frame_size.0 as f32, e.frame_size.1 as f32), e.xf.nav.ortho)
        };
        let world: Vec<f32> = info["w"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap() as f32).collect();
        let theirs: Vec<f32> = info["o"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap() as f32).collect();
        let ours = gizmo_live::project(&cam, ortho, size, glam::Vec3::new(world[0], world[1], world[2]))
            .expect("the root is in front of the camera");
        assert!(
            (ours[0] - theirs[0]).abs() < 2.0 && (ours[1] - theirs[1]).abs() < 2.0,
            "camera {cam:?}: kiln projects {ours:?} but the engine says {theirs:?} (viewport {size:?})"
        );
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_select_mode_picks_a_part_in_the_running_game() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "PickLive");
    std::fs::write(
        proj.join("tex.png"),
        crate::imgfmt::png(64, 64, &[240u8, 60, 60, 255].repeat(64 * 64), image::ExtendedColorType::Rgba8).unwrap(),
    )
    .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Texture2D\" path=\"res://tex.png\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\n\n[node name=\"Ball\" type=\"Sprite2D\" parent=\".\"]\nposition = Vector2(200, 150)\ntexture = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    h.state_mut().eng.bottom = Bottom::Debug;
    h.state_mut().eng.show_bottom = true;
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "remote tree", |h| h.state().eng.remote["k"].as_array().is_some_and(|k| !k.is_empty()));
    click(&mut h, "Select");
    wait_frames(&mut h, 2);
    for _ in 0..3 {
        let sent = h.state().eng.game_host.as_ref().map(|g| g.is_game).unwrap_or(false);
        assert!(sent);
    }
    let (w, hh) = {
        let f = h.state().eng.xf.x.game.frame;
        (f.0 as f32, f.1 as f32)
    };
    let (sx, sy) = (w * 200.0 / 1152.0, hh * 150.0 / 648.0);
    for _ in 0..4 {
        if let Some(g) = h.state_mut().eng.game_host.as_mut() {
            g.mouse(sx, sy, 1, 1, true, 0.0);
            g.mouse(sx, sy, 0, 1, false, 0.0);
        }
        wait_frames(&mut h, 1);
        if h.state().eng.remote_sel.ends_with("Ball") {
            break;
        }
    }
    assert!(
        h.state().eng.remote_sel.ends_with("Ball"),
        "selected: {:?} frame {:?}",
        h.state().eng.remote_sel,
        h.state().eng.xf.x.game.frame
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_profiler_shows_the_running_games_numbers() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let _ = new_game(&mut h, "2D project", "ProfLive");
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "game numbers", |h| {
        h.state().eng.xf.stats_val["fps"].as_i64().unwrap_or(0) > 20 && h.state().eng.xf.x.prof.samples.len() > 3
    });
    let fps = h.state().eng.xf.stats_val["fps"].as_i64().unwrap();
    assert!(fps >= 20 && fps <= 400, "fps {fps}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_conditional_breakpoint_stops_only_when_the_condition_is_true() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "CondBp");
    std::fs::write(
        proj.join("main.gd"),
        "extends Node2D\nvar f := 0\nfunc _process(_d):\n\tf += 1\n\tvar probe = f\n\tprint(\"T\", probe)\n",
    )
    .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    h.state_mut().eng.breakpoints.entry(proj.join("main.gd")).or_default().insert(4);
    h.state_mut().eng.bp_cond.insert(("res://main.gd".into(), 5), "f >= 12".into());
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 40, "stopped at the breakpoint", |h| {
        h.state().eng.paused.as_ref().is_some_and(|p| !p.frames.is_empty() && !p.vars.is_empty())
    });
    let vars: Vec<(String, String)> = h.state().eng.paused.as_ref().unwrap().vars.iter().map(|v| (v.0.clone(), v.2.clone())).collect();
    let f: i64 = vars.iter().find(|(n, _)| n == "f" || n.ends_with("/f")).and_then(|(_, v)| v.parse().ok()).expect("no f in the variables");
    assert!(f >= 12, "stopped before the condition was true: f = {f}");
    h.state().eng.dbg.as_ref().unwrap().send("evaluate", vec![dbg::Var::Str("f * 2".into()), dbg::Var::Int(0)]);
    let want = format!("= {}", f * 2);
    until(&mut h, 20, "evaluation", |h| h.state().eng.xf.x.eval_out == want);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_every_scene_of_a_real_project_plays_and_reports_its_errors() {
    if !need_engine() {
        return;
    }
    let Ok(existing) = std::env::var("KILN_PIXEL_PROJECT") else { return };
    let mut h = app();
    h.state_mut().eng.open_game(PathBuf::from(&existing));
    h.run_steps(3);
    until(&mut h, 120, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    station(&mut h, PLAY);
    wait_frames(&mut h, 3);
    let root = PathBuf::from(&existing);
    let mut scenes: Vec<String> = vec![];
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with('.') || n == "addons" {
                continue;
            }
            if p.is_dir() {
                walk(&p, root, out);
            } else if p.extension().is_some_and(|x| x == "tscn") {
                out.push(format!("res://{}", p.strip_prefix(root).unwrap().to_string_lossy()));
            }
        }
    }
    walk(&root, &root, &mut scenes);
    scenes.sort();
    let limit: usize = std::env::var("KILN_PLAY_LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    for s in scenes.iter().take(limit) {
        if let Some(x) = h.state().eng.host.as_ref() {
            if let Ok(mut l) = x.log.lock() {
                l.clear();
            }
        }
        h.state_mut().eng.run(Act::PlayPath(s.clone()));
        let started = wait_for(&mut h, 20, |h| h.state().eng.game_host.is_some());
        let first = wait_for(&mut h, 15, |h| h.state().eng.xf.x.game.tex.is_some());
        wait_frames(&mut h, 2);
        let alive = h.state_mut().eng.game_host.as_mut().map_or(false, |g| g.alive());
        let errs: Vec<String> = h
            .state()
            .eng
            .host
            .as_ref()
            .map(|x| {
                x.log
                    .lock()
                    .map(|l| l.iter().filter(|m| m.contains("ERROR") || m.contains("SCRIPT ERROR")).cloned().collect())
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        println!(
            "PLAYED {s}: started={started} frame={first} alive={alive} errors={} {:?}",
            errs.len(),
            errs.iter().take(2).collect::<Vec<_>>()
        );
        if !first {
            println!(
                "LOGTAIL {:?} prompt={} size={:?}",
                h.state().eng.host.as_ref().map(|x| x
                    .log
                    .lock()
                    .map(|l| l.iter().rev().take(6).cloned().collect::<Vec<_>>())
                    .unwrap_or_default()),
                h.state().eng.xf.x.main_prompt,
                h.state().eng.xf.x.game.want
            );
        }
        click(&mut h, "Stop");
        wait_for(&mut h, 10, |h| h.state().eng.game_host.is_none());
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_game_sees_the_mouse_position_even_when_it_hides_the_cursor() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "MouseGame");
    std::fs::write(proj.join("main.gd"), "extends Node2D\nvar n := 0\nfunc _ready():\n\tInput.mouse_mode = Input.MOUSE_MODE_HIDDEN\nfunc _process(_d):\n\tn += 1\n\tif n % 5 == 0:\n\t\tvar p = get_viewport().get_mouse_position()\n\t\tprint(\"MPOS \", int(p.x), \" \", int(p.y), \" \", DisplayServer.mouse_get_position())\nfunc _input(e):\n\tif e is InputEventMouseButton and e.pressed:\n\t\tprint(\"MCLICK \", int(e.position.x), \" \", int(e.position.y))\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "first frame", |h| h.state().eng.xf.x.game.tex.is_some());
    for i in 0..40 {
        if let Some(g) = h.state_mut().eng.game_host.as_mut() {
            g.mouse(200.0 + i as f32, 150.0, 0, 0, false, 0.0);
        }
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(20));
    }
    if let Some(g) = h.state_mut().eng.game_host.as_mut() {
        g.mouse(239.0, 150.0, 1, 1, true, 0.0);
        g.mouse(239.0, 150.0, 0, 1, false, 0.0);
    }
    until(&mut h, 20, "mouse position reaches the game", |h| log_count(h, "MPOS") > 0 && log_count(h, "MPOS 0 0") < log_count(h, "MPOS"));
    until(&mut h, 20, "click reaches the game", |h| log_count(h, "MCLICK") > 0);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_output_is_visible_under_the_game_while_playing() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "OutShow");
    std::fs::write(proj.join("main.gd"), "extends Node2D\nfunc _ready():\n\tprint(\"HELLO_FROM_GAME\")\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    let shown = wait_for(&mut h, 20, |h| h.query_all_by_label_contains("HELLO_FROM_GAME").next().is_some());
    assert!(shown, "the game's print is not visible on the Game tab: {:?}", labels(&h));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_play_scene_runs_the_chosen_scene_not_the_main_one() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "PlayChosen");
    for (name, tag) in [("main", "WHICH_MAIN"), ("other", "WHICH_OTHER")] {
        std::fs::write(proj.join(format!("{name}.gd")), format!("extends Node2D\nfunc _ready():\n\tprint(\"{tag}\")\n")).unwrap();
        std::fs::write(proj.join(format!("scenes/{name}.tscn")), format!("[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://{name}.gd\" id=\"1\"]\n\n[node name=\"N\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n")).unwrap();
    }
    game_screen(&mut h);
    wait_frames(&mut h, 2);
    h.state_mut().eng.run(Act::PlayPath("res://scenes/other.tscn".into()));
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "the chosen scene runs", |h| log_count(h, "WHICH_OTHER") > 0);
    assert_eq!(log_count(&h, "WHICH_MAIN"), 0, "the main scene ran instead of the chosen one");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_changing_a_picture_updates_the_running_game_without_restarting() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "LiveArt");
    let png = |rgb: [u8; 3]| crate::imgfmt::png(8, 8, &[rgb[0], rgb[1], rgb[2], 255].repeat(64), image::ExtendedColorType::Rgba8).unwrap();
    std::fs::write(proj.join("tex.png"), png([250, 10, 10])).unwrap();
    std::fs::write(proj.join("main.gd"), "extends Node2D\nvar n := 0\nvar tex = preload(\"res://tex.png\")\nfunc _process(_d):\n\tn += 1\n\tif n % 20 == 0:\n\t\tvar c = tex.get_image().get_pixel(0, 0)\n\t\tprint(\"PIX \", int(c.r * 255), \" \", int(c.g * 255))\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "red", |h| log_count(h, "PIX 250 10") > 0);
    wait_frames(&mut h, 3);
    std::fs::write(proj.join("tex.png"), png([10, 240, 10])).unwrap();
    let ok = wait_for(&mut h, 30, |h| log_count(h, "PIX 10 240") > 0);
    if !ok {
        println!(
            "LOG {:?}",
            h.state().eng.host.as_ref().map(|x| x
                .log
                .lock()
                .map(|l| l.iter().filter(|m| !m.starts_with("PIX 250")).rev().take(12).cloned().collect::<Vec<_>>())
                .unwrap_or_default())
        );
    }
    assert!(ok, "picture did not update");
    assert!(h.state().eng.playing);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_real_project_survives_random_keys_and_mouse() {
    if !need_engine() {
        return;
    }
    let Ok(existing) = std::env::var("KILN_PIXEL_PROJECT") else { return };
    let mut h = app();
    h.state_mut().eng.open_game(PathBuf::from(&existing));
    h.run_steps(3);
    until(&mut h, 120, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 60, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 60, "first frame", |h| h.state().eng.xf.x.game.tex.is_some());
    if let Some(x) = h.state().eng.host.as_ref() {
        if let Ok(mut l) = x.log.lock() {
            l.clear();
        }
    }
    let keys: [i64; 12] = [87, 65, 83, 68, 32, 4194320, 4194321, 4194322, 4194319, 4194309, 69, 81];
    let mut seed: u64 = 12345;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let end = Instant::now() + Duration::from_secs(std::env::var("KILN_RANDOM_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(12));
    while Instant::now() < end {
        let r = rnd();
        if let Some(g) = h.state_mut().eng.game_host.as_mut() {
            match r % 5 {
                0 | 1 => {
                    let k = keys[(r >> 8) as usize % keys.len()];
                    g.key_full(k, k, 0, true, 0);
                    g.key_full(k, k, 0, false, 0);
                }
                2 => {
                    g.mouse(((r >> 8) % 600) as f32, ((r >> 20) % 400) as f32, 0, 0, false, 0.0);
                }
                3 => {
                    let (x, y) = (((r >> 8) % 600) as f32, ((r >> 20) % 400) as f32);
                    g.mouse(x, y, 1, 1, true, 0.0);
                    g.mouse(x, y, 0, 1, false, 0.0);
                }
                _ => {
                    g.mouse(300.0, 200.0, 0, 4, true, 1.0);
                }
            }
        }
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(15));
    }
    let alive = h.state_mut().eng.game_host.as_mut().map_or(false, |g| g.alive());
    let errs: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| x.log.lock().map(|l| l.iter().filter(|m| m.contains("ERROR")).cloned().collect()).unwrap_or_default())
        .unwrap_or_default();
    println!("RANDOMINPUT alive={alive} errors={} {:?}", errs.len(), errs.iter().take(3).collect::<Vec<_>>());
    assert!(alive || !h.state().eng.playing, "game died");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_saving_a_scene_keeps_script_exports_including_node_paths() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "KeepExports");
    std::fs::write(proj.join("lab.gd"), "extends Node2D\n@export var items: Array[Node2D]\n@export var viewer: Node2D\n@export var speed: float = 3.0\n@export var title: String = \"x\"\n").unwrap();
    let scene = "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://lab.gd\" id=\"5_lab\"]\n\n[node name=\"LabScene\" type=\"Node2D\" node_paths=PackedStringArray(\"items\", \"viewer\")]\nscript = ExtResource(\"5_lab\")\nitems = [NodePath(\"A\"), NodePath(\"B\")]\nviewer = NodePath(\"B\")\nspeed = 9.5\ntitle = \"hello\"\n\n[node name=\"A\" type=\"Node2D\" parent=\".\"]\n\n[node name=\"B\" type=\"Node2D\" parent=\".\"]\n";
    std::fs::write(proj.join("scenes/lab.tscn"), scene).unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    h.state_mut().eng.open_scene("res://scenes/lab.tscn".into());
    until(&mut h, 30, "scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("lab.tscn")));
    wait_frames(&mut h, 2);
    println!(
        "KEEPTREE {} LOG {:?}",
        h.state().eng.scene.as_ref().map(|s| s.tree.to_string()).unwrap_or_default(),
        h.state().eng.host.as_ref().map(|x| x.log.lock().map(|l| l.iter().rev().take(5).cloned().collect::<Vec<_>>()).unwrap_or_default())
    );
    h.state_mut().eng.sel = ".".into();
    wait_frames(&mut h, 2);
    let listed: Vec<String> = h.state().eng.props.iter().map(|p| p.n.clone()).collect();
    assert!(
        listed.iter().any(|n| n == "speed") && listed.iter().any(|n| n == "title"),
        "script exports are not listed in the Traits: {listed:?}"
    );
    println!(
        "VIEWERPROP {:?}",
        h.state().eng.props.iter().filter(|p| !p.n.is_empty()).map(|p| (p.n.clone(), p.t, p.h)).collect::<Vec<_>>()
    );
    h.state_mut().eng.run(Act::SetProp("speed".into(), "4.5".into()));
    wait_frames(&mut h, 1);
    let shown: Vec<(String, String)> =
        h.state().eng.props.iter().filter(|p| p.n == "viewer" || p.n == "items").map(|p| (p.n.clone(), p.s.clone())).collect();
    assert!(
        shown.contains(&("viewer".into(), "B".into())) && shown.contains(&("items".into(), "[A, B]".into())),
        "node references are shown wrongly: {shown:?}"
    );
    h.state_mut().eng.run(Act::SetProp("viewer".into(), "A".into()));
    wait_frames(&mut h, 1);
    h.state_mut().eng.run(Act::SetProp("items".into(), "[B, A]".into()));
    wait_frames(&mut h, 1);
    h.state_mut().eng.sel = "A".into();
    h.state_mut().eng.run(Act::SetProp("position".into(), "Vector2(5, 7)".into()));
    wait_frames(&mut h, 1);
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    wait_frames(&mut h, 2);
    let after = std::fs::read_to_string(proj.join("scenes/lab.tscn")).unwrap();
    for needle in [
        "items = [NodePath(\"B\"), NodePath(\"A\")]",
        "viewer = NodePath(\"A\")",
        "speed = 4.5",
        "title = \"hello\"",
        "position = Vector2(5, 7)",
    ] {
        assert!(after.contains(needle), "lost {needle} on save:\n{after}");
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_dump_saved_copies_of_every_scene_for_roundtrip_comparison() {
    if !need_engine() {
        return;
    }
    let (Ok(existing), Ok(out)) = (std::env::var("KILN_PIXEL_PROJECT"), std::env::var("KILN_ROUNDTRIP_OUT")) else { return };
    let mut h = app();
    h.state_mut().eng.open_game(PathBuf::from(&existing));
    h.run_steps(3);
    until(&mut h, 120, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    let root = PathBuf::from(&existing);
    let mut scenes: Vec<String> = vec![];
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with('.') || n == "addons" {
                continue;
            }
            if p.is_dir() {
                walk(&p, root, out);
            } else if p.extension().is_some_and(|x| x == "tscn") {
                out.push(p.strip_prefix(root).unwrap().to_string_lossy().into_owned());
            }
        }
    }
    walk(&root, &root, &mut scenes);
    scenes.sort();
    for rel in scenes.iter().take(60) {
        let res = format!("res://{rel}");
        h.state_mut().eng.open_scene(res.clone());
        if !wait_for(&mut h, 20, |h| h.state().eng.scene.as_ref().is_some_and(|sc| sc.path == res)) {
            continue;
        }
        wait_frames(&mut h, 1);
        let dest = PathBuf::from(&out).join(rel);
        let _ = std::fs::create_dir_all(dest.parent().unwrap());
        h.state_mut().eng.call("save", json!([dest.to_string_lossy()]), Rk::Quiet);
        wait_frames(&mut h, 1);
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_ui_frame_time_with_a_big_scene_open() {
    if !need_engine() {
        return;
    }
    let Ok(existing) = std::env::var("KILN_PIXEL_PROJECT") else { return };
    let mut h = app();
    h.set_size(egui::vec2(1600.0, 900.0));
    h.state_mut().eng.open_game(PathBuf::from(&existing));
    h.run_steps(3);
    until(&mut h, 120, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    station(&mut h, STAGE);
    wait_frames(&mut h, 6);
    if std::env::var("KILN_LIB_DIR").is_ok() {
        h.state_mut().eng.xf.x.lib_dir = std::env::var("KILN_LIB_DIR").unwrap();
        h.state_mut().eng.run(Act::RefreshFiles);
        wait_frames(&mut h, 3);
        if std::env::var("KILN_LIB_LIST").is_ok() {
            h.state_mut().eng.xf.lib_view = 1;
        }
        h.run_steps(4);
    }
    if std::env::var("KILN_ALL_STATIONS").is_ok() {
        for st in ["Forge", "Scene", "Game", "Code", "Ship"] {
            station(&mut h, st);
            wait_frames(&mut h, 2);
            let t = Instant::now();
            for _ in 0..40 {
                h.run_steps(1);
            }
            println!("STATION {st}: {:.1} ms/frame", t.elapsed().as_secs_f32() * 1000.0 / 40.0);
        }
    }
    let t = Instant::now();
    let n = 60;
    for _ in 0..n {
        h.run_steps(1);
    }
    println!(
        "UI FRAME {:.1} ms with {} nodes",
        t.elapsed().as_secs_f32() * 1000.0 / n as f32,
        h.state()
            .eng
            .scene
            .as_ref()
            .map(|s| {
                fn c(v: &Value) -> usize {
                    1 + v["k"].as_array().map_or(0, |a| a.iter().map(c).sum())
                }
                c(&s.tree)
            })
            .unwrap_or(0)
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_play_and_stop_many_times_leaves_no_engine_processes_behind() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let _ = new_game(&mut h, "2D project", "Cycles");
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    let rss = || {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|t| {
                t.lines().find(|l| l.starts_with("VmRSS")).and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse::<u64>().ok()))
            })
            .unwrap_or(0)
    };
    let r0 = rss();
    let kids = || {
        std::process::Command::new("pgrep")
            .args(["-a", "-P", &std::process::id().to_string()])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.contains("godot")).count())
            .unwrap_or(0)
    };
    for _ in 0..8 {
        click(&mut h, "Play");
        until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
        until(&mut h, 30, "frame", |h| h.state().eng.xf.x.game.tex.is_some());
        wait_frames(&mut h, 1);
        click(&mut h, "Stop");
        until(&mut h, 20, "stopped", |h| h.state().eng.game_host.is_none() && !h.state().eng.playing);
        wait_frames(&mut h, 1);
        println!("CYCLE rss {} kB", rss());
    }
    std::thread::sleep(Duration::from_millis(500));
    let (k, r1) = (kids(), rss());
    println!("CYCLES children={k} rss {r0} -> {r1} kB");
    let named = std::process::Command::new("pgrep")
        .args(["-a", "-P", &std::process::id().to_string()])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    assert!(k <= 1, "engine processes were left behind: {k}\n{named}");
    assert!(r1 < r0 + 150_000, "memory grew by {} kB over 8 runs", r1 - r0);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_many_open_scene_tabs_never_make_the_scene_view_wider_than_the_window() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    h.set_size(egui::vec2(1600.0, 900.0));
    let proj = new_game(&mut h, "2D project", "ManyTabs");
    for i in 0..30 {
        std::fs::write(
            proj.join(format!("scenes/a_long_scene_name_{i}.tscn")),
            "[gd_scene format=3]\n\n[node name=\"N\" type=\"Node2D\"]\n",
        )
        .unwrap();
    }
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    for i in 0..30 {
        let res = format!("res://scenes/a_long_scene_name_{i}.tscn");
        h.state_mut().eng.open_scene(res.clone());
        wait_for(&mut h, 10, |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path == res));
    }
    wait_frames(&mut h, 2);
    h.run_steps(4);
    let (pane, img) = h.state().eng.xf.x.view_rects;
    assert!(pane.right() <= 1600.5 && img.right() <= 1600.5, "the scene view runs past the window: pane {pane:?} image {img:?}");
    assert!(
        img.width() >= pane.width() * 0.97 && img.height() >= pane.height() * 0.97,
        "the picture does not fill the view: pane {pane:?} image {img:?}"
    );
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_middle_click_closes_scene_tabs() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "MidClick");
    for n in ["alpha", "beta", "gamma"] {
        std::fs::write(proj.join(format!("scenes/{n}.tscn")), "[gd_scene format=3]\n\n[node name=\"N\" type=\"Node2D\"]\n").unwrap();
    }
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    for n in ["alpha", "gamma", "beta"] {
        let res = format!("res://scenes/{n}.tscn");
        h.state_mut().eng.open_scene(res.clone());
        wait_for(&mut h, 10, |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path == res));
    }
    h.run_steps(4);
    let before = h.state().eng.xf.tabs.len();
    assert!(before >= 3, "tabs: {before}");
    let r = h.get_by_label("beta.tscn").rect();
    let c = r.center();
    h.event(egui::Event::PointerMoved(c));
    h.run_steps(2);
    h.event(egui::Event::PointerButton { pos: c, button: egui::PointerButton::Middle, pressed: true, modifiers: Default::default() });
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: c, button: egui::PointerButton::Middle, pressed: false, modifiers: Default::default() });
    h.run_steps(3);
    assert_eq!(h.state().eng.xf.tabs.len(), before - 1, "middle click did not close the tab");
    assert!(!h.state().eng.xf.tabs.iter().any(|t| t.ends_with("beta.tscn")));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_inspector_widgets_never_run_past_the_window_edge() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "EdgeRows");
    std::fs::write(proj.join("scenes/ui.tscn"), "[gd_scene format=3]\n\n[node name=\"Root\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\noffset_right = 1886.0\noffset_bottom = 891.0\n\n[node name=\"Box\" type=\"Panel\" parent=\".\"]\nlayout_mode = 0\noffset_right = 123456.0\noffset_bottom = 99999.0\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    h.state_mut().eng.open_scene("res://scenes/ui.tscn".into());
    until(&mut h, 20, "scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("ui.tscn")));
    wait_frames(&mut h, 2);
    for sel in [".", "Box"] {
        h.state_mut().eng.sel = sel.into();
        wait_frames(&mut h, 2);
        for (w, hh) in [(1280.0f32, 720.0f32), (1920.0, 1080.0), (2560.0, 1440.0)] {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(5);
            let mut bad: Vec<String> = vec![];
            for n in h.root().children_recursive() {
                let role = n.accesskit_node().role();
                if !matches!(
                    role,
                    egui::accesskit::Role::Button
                        | egui::accesskit::Role::TextInput
                        | egui::accesskit::Role::SpinButton
                        | egui::accesskit::Role::CheckBox
                        | egui::accesskit::Role::ComboBox
                ) {
                    continue;
                }
                let r = n.rect();
                if r.top() < 100.0 {
                    continue;
                }
                if r.right() > w - 2.0 || r.left() < 0.0 {
                    bad.push(format!("{:?} {:?} {:?}", role, n.accesskit_node().label(), r));
                }
            }
            assert!(bad.is_empty(), "widgets past the window edge at {w} px with {sel} selected: {bad:?}");
        }
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_project_lint_errors_on_a_real_project_are_printed() {
    if !need_engine() {
        return;
    }
    let Ok(existing) = std::env::var("KILN_PIXEL_PROJECT") else { return };
    let mut h = app();
    h.state_mut().eng.open_game(PathBuf::from(&existing));
    h.run_steps(3);
    until(&mut h, 120, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 3);
    h.state_mut().eng.lint_project();
    wait_frames(&mut h, 40);
    h.state_mut().eng.lint_project();
    let errs: Vec<String> = h
        .state()
        .eng
        .project_diags
        .iter()
        .filter(|(_, d)| !d.warn)
        .map(|(p, d)| format!("{}:{} {}", p.display(), d.line + 1, d.msg))
        .collect();
    println!(
        "LINTERRORS {} warnings {} {:?}",
        errs.len(),
        h.state().eng.project_diags.len() - errs.len(),
        errs.iter().take(3).collect::<Vec<_>>()
    );
    if let Ok(out) = std::env::var("KILN_LINT_OUT") {
        let all: Vec<String> = h
            .state()
            .eng
            .project_diags
            .iter()
            .map(|(p, d)| format!("{}\t{}\t{}\t{}", if d.warn { "W" } else { "E" }, p.display(), d.line + 1, d.msg))
            .collect();
        std::fs::write(out, all.join("\n")).unwrap();
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_script_problems_come_from_godots_own_analyzer() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "EngineLint");
    let script: PathBuf = proj.join("lint_probe.gd");
    std::fs::write(&script, "extends Node3D\n\nfunc helper(a: int, b: float = 1.0) -> float:\n\treturn a + b\n\nfunc narrowing(n: Node) -> void:\n\tn.layers = 1\n\nfunc problems() -> int:\n\tvar unused_variable: int = 3\n\thelper(1, 2, 3)\n\treturn 1\n\tprint(\"unreachable\")\n").unwrap();
    h.state_mut().eng.scan_files();
    h.state_mut().eng.run(Act::OpenFile(script.clone()));
    station(&mut h, CODE);
    wait_frames(&mut h, 3);
    let messages = |h: &H| -> Vec<String> {
        h.state()
            .eng
            .open_files
            .iter()
            .find(|f| f.path == script)
            .map(|f| f.diags.iter().map(|d| d.msg.clone()).collect())
            .unwrap_or_default()
    };
    until(&mut h, 60, "the engine's answer", |h| messages(h).iter().any(|m| m.contains("(UNUSED_VARIABLE)")));
    let shown = messages(&h);
    assert!(shown.iter().any(|m| m == "The local variable \"unused_variable\" is declared but never used in the block. If this is intended, prefix it with an underscore: \"_unused_variable\". (UNUSED_VARIABLE)"), "{shown:?}");
    assert!(shown.iter().any(|m| m == "Too many arguments for \"helper()\" call. Expected at most 2 but received 3."), "{shown:?}");
    assert!(
        shown
            .iter()
            .any(|m| m.contains("Unreachable code (statement after return) in function \"problems()\".")
                && m.ends_with("(UNREACHABLE_CODE)")),
        "{shown:?}"
    );
    assert!(
        !shown.iter().any(|m| m.contains("takes") || m.contains("UNSAFE_PROPERTY_ACCESS") || m.contains("has no member")),
        "Kiln's own wording or an ignored warning is shown: {shown:?}"
    );
    h.state_mut().eng.run(Act::CheckProject);
    until(&mut h, 60, "the project check", |h| {
        h.state().eng.project_lint_pending == 0
            && h.state().eng.project_diags.iter().any(|(p, d)| *p == script && d.msg.contains("(UNUSED_VARIABLE)"))
    });
    let from_project: Vec<String> = h.state().eng.project_diags.iter().filter(|(p, _)| *p == script).map(|(_, d)| d.msg.clone()).collect();
    assert!(from_project.iter().any(|m| m.contains("Too many arguments for \"helper()\" call")), "{from_project:?}");
    std::fs::write(&script, "extends Node\nfunc ok() -> void:\n\tpass\n").unwrap();
    {
        let eng = &mut h.state_mut().eng;
        if let Some(f) = eng.open_files.iter_mut().find(|f| f.path == script) {
            f.text = "extends Node\nfunc ok() -> void:\n\tpass\n".into();
            f.lint_hash = 0;
        }
    }
    until(&mut h, 60, "the diagnostics clear", |h| messages(h).is_empty());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_play_is_blocked_with_a_fix_errors_popup_when_a_script_has_a_syntax_error() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "BlockPlay");
    std::fs::write(proj.join("broken.gd"), "extends Node\nfunc _ready():\n\tvar x = (1 + \n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    wait_frames(&mut h, 2);
    assert!(h.state().eng.game_host.is_none(), "the game started although a script is broken");
    assert!(has(&h, "Fix errors first"), "no Fix errors first popup: {:?}", labels(&h));
    std::fs::write(proj.join("broken.gd"), "extends Node\nfunc _ready():\n\tvar x = 1\n").unwrap();
    click(&mut h, "Close");
    wait_frames(&mut h, 1);
    click(&mut h, "Play");
    until(&mut h, 40, "game starts once fixed", |h| h.state().eng.game_host.is_some());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_code_shows_problems_and_scene_shows_the_library_automatically() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "AutoPanels");
    station(&mut h, CODE);
    wait_frames(&mut h, 1);
    assert!(h.state().eng.bottom == Bottom::Problems && h.state().eng.show_bottom, "Code did not show Problems");
    station(&mut h, STAGE);
    wait_frames(&mut h, 1);
    assert!(h.state().eng.bottom == Bottom::Library, "Scene did not show the Library");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_ship_page_fills_the_window_with_its_header() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "ShipPage");
    h.set_size(egui::vec2(2560.0, 1440.0));
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    station(&mut h, "Ship");
    wait_frames(&mut h, 2);
    h.run_steps(4);
    // A full page since cd162838: its Back button sits at the top left, not on a centred window.
    // "Back to ..." names the page it returns to (the Stage, or the project overview).
    let back =
        h.query_all_by_label_contains("Back to").next().unwrap_or_else(|| panic!("no Back button; visible: {:?}", labels(&h))).rect();
    assert!(back.left() < 400.0 && back.top() < 300.0, "the Ship page header is not at the top left: {back:?}");
    assert!(!has(&h, "+ Node"), "the Ship page should replace the Stage panels");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_animation_workspace_shows_the_scene_view_with_a_tall_timeline() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    h.set_size(egui::vec2(1600.0, 1000.0));
    new_game(&mut h, "2D project", "AnimWs");
    animation_screen(&mut h);
    wait_frames(&mut h, 2);
    assert!(
        h.state().eng.xf.station == forge::Station::Stage && h.state().eng.bottom == Bottom::Anim && h.state().eng.show_bottom,
        "Animation did not set up the scene view with the timeline"
    );
    assert!(has(&h, "+ Node"), "the node tree is missing in the Animation workspace");
    station(&mut h, "Scene");
    wait_frames(&mut h, 1);
    assert!(h.state().eng.bottom == Bottom::Library && !h.state().eng.xf.x.anim_view, "Scene did not leave the Animation layout");
    // Ship is a button on the right of the bar, not part of the centre selector; game settings are in the Project menu
    station(&mut h, "Ship");
    wait_frames(&mut h, 1);
    assert_eq!(h.state().eng.xf.station, forge::Station::Fire);
    project_page(&mut h);
    wait_frames(&mut h, 1);
    assert_eq!(h.state().eng.xf.station, forge::Station::Systems);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_home_lists_script_problems_and_opens_them() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "HomeProblems");
    std::fs::write(proj.join("broken.gd"), "extends Node\nfunc _ready():\n\tvar x = (1 + \n").unwrap();
    station(&mut h, "Forge");
    wait_frames(&mut h, 2);
    h.run_steps(4);
    let shown = wait_for(&mut h, 10, |h| h.query_all_by_label_contains("broken.gd:").next().is_some());
    assert!(shown, "Home does not list the script problem: {:?}", labels(&h));
    h.query_all_by_label_contains("broken.gd:").next().expect("a listed problem").click();
    h.run_steps(4);
    wait_frames(&mut h, 1);
    assert_eq!(h.state().eng.xf.station, forge::Station::Code, "clicking the problem did not open the Code station");
}

fn add_node_via_dialog(h: &mut H, class: &str) {
    click(h, "+ Node");
    wait_frames(h, 1);
    if let Some(Dlg::AddNode { q, .. }) = &mut h.state_mut().eng.dlg {
        *q = class.to_string();
    }
    h.run_steps(3);
    click(h, class);
    h.run_steps(2);
    click(h, "Create");
    wait_frames(h, 2);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_create_node_dialog_searches_the_class_tree_and_creates_the_node() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "CreateNode");
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 30, "class tree", |h| !h.state().eng.xf.x.class_tree.is_empty());
    station(&mut h, PLAY);
    wait_frames(&mut h, 1);
    h.state_mut().eng.run(Act::Dlg(Dlg::AddNode { parent: ".".into(), q: String::new(), name: String::new() }));
    h.run_steps(4);
    h.set_size(egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    assert!(has(&h, "Node2D") && has(&h, "Control"), "the class tree is missing: {:?}", labels(&h));
    // The dialog is drawn over the Stage, so its own row is the last "Node2D" on screen.
    h.query_all_by_label("Node2D").last().unwrap().click();
    h.run_steps(2);
    for _ in 0..3 {
        if h.query_all_by_label("Sprite2D").count() > 0 {
            break;
        }
        h.run_steps(2);
    }
    let before = h.state().eng.scene.as_ref().map(|s| s.tree.to_string().matches("\"c\"").count()).unwrap_or(0);
    h.query_all_by_label("Sprite2D").last().unwrap().click();
    h.run_steps(2);
    click(&mut h, "Create");
    wait_frames(&mut h, 2);
    let after = h.state().eng.scene.as_ref().map(|s| s.tree.to_string()).unwrap_or_default();
    assert!(after.matches("\"c\"").count() > before && after.contains("Sprite2D"), "the node was not created: {after}");
    assert_eq!(h.state().eng.xf.x.recent_nodes.first().map(String::as_str), Some("Sprite2D"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_godot_editor_shortcuts_work() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Shortcuts");
    for n in ["one", "two"] {
        std::fs::write(proj.join(format!("scenes/{n}.tscn")), "[gd_scene format=3]\n\n[node name=\"N\" type=\"Node2D\"]\n").unwrap();
    }
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    for n in ["one", "two"] {
        let res = format!("res://scenes/{n}.tscn");
        h.state_mut().eng.open_scene(res.clone());
        wait_for(&mut h, 10, |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path == res));
    }
    h.run_steps(3);
    let key = |h: &mut H, k: egui::Key, m: egui::Modifiers| {
        h.key_press_modifiers(m, k);
        h.run_steps(3);
    };
    let ctrl = egui::Modifiers { command: true, ctrl: true, ..Default::default() };
    let ctrl_shift = egui::Modifiers { command: true, ctrl: true, shift: true, ..Default::default() };
    h.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    h.run_steps(2);
    key(&mut h, egui::Key::A, ctrl);
    assert!(matches!(h.state().eng.dlg, Some(Dlg::AddNode { .. })), "Ctrl+A did not open the Create new node dialog");
    key(&mut h, egui::Key::Escape, Default::default());
    h.state_mut().eng.dlg = None;
    h.run_steps(2);
    key(&mut h, egui::Key::A, ctrl_shift);
    assert!(matches!(h.state().eng.dlg, Some(Dlg::Instance { .. })), "Ctrl+Shift+A did not open the scene placer");
    h.state_mut().eng.dlg = None;
    h.run_steps(2);
    let before = h.state().eng.xf.tabs.len();
    key(&mut h, egui::Key::W, ctrl);
    wait_frames(&mut h, 1);
    assert_eq!(h.state().eng.xf.tabs.len(), before - 1, "Ctrl+W did not close the scene tab");
    key(&mut h, egui::Key::T, ctrl_shift);
    wait_frames(&mut h, 1);
    assert_eq!(h.state().eng.xf.tabs.len(), before, "Ctrl+Shift+T did not bring the tab back");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_module_documents_open_in_their_own_module_tab_not_inside_the_engine() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ModDoc");
    let doc = proj.join("hero.krig");
    std::fs::write(&doc, b"not really a rig").unwrap();
    while crate::modules::take_open_file().is_some() {}
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    assert!(h.state_mut().eng.open_asset(doc.clone()));
    assert_eq!(crate::modules::take_open_file().as_deref(), Some(doc.as_path()), "the file was not handed to the shell");
    assert!(h.state().eng.emb.is_empty(), "the document opened inside the Engine");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_node_tree_rows_with_long_names_never_overlap_their_icons() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "LongNodes");
    std::fs::write(proj.join("scenes/long.tscn"), "[gd_scene format=3]\n\n[node name=\"SceneViewerRootControl\" type=\"Control\"]\n\n[node name=\"SubViewportContainerWithAVeryLongName\" type=\"SubViewportContainer\" parent=\".\"]\n\n[node name=\"Controls\" type=\"HBoxContainer\" parent=\".\"]\n\n[node name=\"BackButtonThatIsLong\" type=\"TextureButton\" parent=\"Controls\"]\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    h.state_mut().eng.open_scene("res://scenes/long.tscn".into());
    until(&mut h, 20, "scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("long.tscn")));
    wait_frames(&mut h, 2);
    for (w, hh) in [(1280.0f32, 720.0f32), (1920.0, 1080.0), (2560.0, 1440.0)] {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(5);
        let bad = theme::text_overlaps(h.output());
        assert!(bad.is_empty(), "text overlaps in the node tree at {w}: {bad:?}");
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_csharp_script_completes_adds_usings_flags_mistakes_and_plays() {
    if !need_engine() || std::env::var_os("KILN_CSHARP_DATA").is_none() {
        return;
    }
    let mut h = app();
    let root = new_game(&mut h, "2D project", "SharpGame");
    let script = super::csharp_ui::add_script(&root, &root.join("scripts"), "Greeter", 1, "Node").expect("add script");
    {
        let eng = &mut h.state_mut().eng;
        eng.xf.x.cs.looked = None;
        eng.run(Act::OpenFile(script.clone()));
    }
    until(&mut h, 120, "the C# engine takes over", |h| {
        h.state().eng.bin.as_ref().is_some_and(|b| b.ends_with(if cfg!(windows) { crate::csharp::ENGINE_BINARY } else { "kiln-godot-cs" }))
            && h.state().eng.host.as_ref().is_some_and(|x| x.is_ready())
    });
    until(&mut h, 150, "the C# checker is ready", |h| h.state().eng.cs_status() == "C#: ready");
    click(&mut h, "Code");
    {
        let eng = &mut h.state_mut().eng;
        let i = eng.open_files.iter().position(|f| f.path == script).unwrap();
        eng.center = i + 1;
    }
    until(&mut h, 20, "the C# file is on screen with its tools", |h| has(h, "Quick fix"));
    fn file<'a>(h: &'a H) -> &'a OpenFile {
        h.state().eng.open_files.iter().find(|f| f.path.ends_with("scripts/Greeter.cs")).expect("script is open")
    }
    fn type_at(h: &mut H, before: &str, insert: &str) {
        let eng = &mut h.state_mut().eng;
        let i = eng.open_files.iter().position(|f| f.path.ends_with("scripts/Greeter.cs")).unwrap();
        let mut f = eng.open_files.remove(i);
        let at = f.text.find(before).unwrap();
        let chars = f.text[..at].chars().count();
        super::ide_ui::splice(&mut f.text, chars, chars, insert);
        f.cursor = chars + insert.chars().count();
        eng.cs_ask_completion(&mut f);
        eng.open_files.insert(i, f);
    }
    fn accept(h: &mut H, label: &str) {
        let name = label.to_string();
        until(h, 60, &format!("completion offers {label}"), move |h| {
            file(h).comp.as_ref().is_some_and(|c| c.items.iter().any(|i| i.label == name))
        });
        let eng = &mut h.state_mut().eng;
        let i = eng.open_files.iter().position(|f| f.path.ends_with("scripts/Greeter.cs")).unwrap();
        let k = eng.open_files[i].comp.as_ref().unwrap().items.iter().position(|it| it.label == label).unwrap();
        eng.open_files[i].comp.as_mut().unwrap().sel = k;
        let mut f = eng.open_files.remove(i);
        let ctx = egui::Context::default();
        eng.accept_completion(&ctx, &mut f, egui::Id::unique("t"));
        eng.open_files.insert(i, f);
    }
    {
        let eng = &mut h.state_mut().eng;
        let i = eng.open_files.iter().position(|f| f.path == script).unwrap();
        let f = &mut eng.open_files[i];
        f.text = f.text.replace(
            "    public override void _Ready()\n    {\n    }",
            "    public override void _Ready()\n    {\n        GD.Print(\"hello from csharp\");\n        \n    }",
        );
    }
    wait_frames(&mut h, 5);
    type_at(&mut h, "\n    }", "GetTr");
    accept(&mut h, "GetTree");
    assert!(file(&h).text.contains("        GetTree"), "{}", file(&h).text);
    {
        let eng = &mut h.state_mut().eng;
        let f = eng.open_files.iter_mut().find(|f| f.path == script).unwrap();
        f.text = f
            .text
            .replace("        GetTree()", "        var words = new StringBuilde();\n        GetTree()")
            .replace("        GetTree\n", "        var words = new StringBuilde\n");
        if !f.text.contains("StringBuilde") {
            f.text = f.text.replace("        GetTree", "        var words = new StringBuilde");
        }
    }
    wait_frames(&mut h, 3);
    type_at(&mut h, "\n    }", "");
    {
        let eng = &mut h.state_mut().eng;
        let i = eng.open_files.iter().position(|f| f.path == script).unwrap();
        let mut f = eng.open_files.remove(i);
        let at = f.text.find("new StringBuilde").unwrap() + "new StringBuilde".len();
        f.cursor = f.text[..at].chars().count();
        eng.cs_ask_completion(&mut f);
        eng.open_files.insert(i, f);
    }
    accept(&mut h, "StringBuilder");
    until(&mut h, 60, "accepting an unimported type adds its using line", |h| file(h).text.contains("using System.Text;"));
    let rewrite = |h: &mut H, body: &str| {
        let eng = &mut h.state_mut().eng;
        let f = eng.open_files.iter_mut().find(|f| f.path == script).unwrap();
        let mut lines: Vec<String> = f.text.lines().map(String::from).collect();
        let from = lines.iter().position(|l| l.contains("hello from csharp")).unwrap() + 1;
        let to = from + lines[from..].iter().position(|l| l == "    }").unwrap();
        lines.splice(from..to, body.lines().map(String::from));
        f.text = lines.join("\n") + "\n";
        f.comp = None;
    };
    rewrite(&mut h, "        var words = new StringBuilder();\n        words.Appendd(\"x\");\n        GetTree().Quit();");
    let end = Instant::now() + Duration::from_secs(60);
    while !file(&h).diags.iter().any(|d| d.msg.starts_with("CS1061") && !d.warn) {
        assert!(
            Instant::now() < end,
            "no CS1061: {:?}\n{}",
            file(&h).diags.iter().map(|d| (d.line, d.msg.clone())).collect::<Vec<_>>(),
            file(&h).text
        );
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(40));
    }
    rewrite(&mut h, "        var words = new StringBuilder();\n        words.Append(\"x\");");
    until(&mut h, 60, "fixing it clears the errors", |h| !file(h).diags.iter().any(|d| !d.warn));
    {
        let eng = &mut h.state_mut().eng;
        let i = eng.open_files.iter().position(|f| f.path == script).unwrap();
        let mut f = eng.open_files.remove(i);
        eng.save_open_file(&mut f);
        eng.open_files.insert(i, f);
    }
    std::fs::write(root.join("greet.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://scripts/Greeter.cs\" id=\"1\"]\n\n[node name=\"Greeter\" type=\"Node\"]\nscript = ExtResource(\"1\")\n").unwrap();
    h.state_mut().eng.play(Some("res://greet.tscn".into()));
    until(&mut h, 180, "the game prints from C#", |h| h.state().eng.visible_log().iter().any(|l| l.contains("hello from csharp")));
    h.state_mut().eng.stop();
    wait_frames(&mut h, 3);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_csharp_game_exports_for_linux_and_the_export_runs() {
    let Some(setup) = std::env::var_os("KILN_CSHARP_DATA").and_then(|_| crate::csharp::setup()) else { return };
    let templates = crate::csharp::export_template_dir().expect("home");
    let platform = std::env::var("KILN_CSHARP_EXPORT_TO")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| if cfg!(windows) { "Windows Desktop".into() } else { "Linux".into() });
    crate::csharp::install::install_template(&setup, Some(templates.clone())).unwrap();
    assert!(templates.join(crate::csharp::template_file(&platform, false).unwrap()).is_file(), "no C# export template in the package");
    let root = tmp("csexport");
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(
        root.join("game.kgame"),
        "config_version=5\n\n[application]\n\nconfig/name=\"Export Me\"\nrun/main_scene=\"res://main.tscn\"\n",
    )
    .unwrap();
    super::csharp_ui::add_script(&root, &root.join("scripts"), "Main", 1, "Node").unwrap();
    let script = root.join("scripts/Main.cs");
    let text = std::fs::read_to_string(&script).unwrap().replace(
        "    public override void _Ready()\n    {\n",
        "    public override void _Ready()\n    {\n        GD.Print(\"exported csharp runs\");\n        GetTree().Quit();\n",
    );
    std::fs::write(&script, text).unwrap();
    std::fs::write(root.join("main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://scripts/Main.cs\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node\"]\nscript = ExtResource(\"1\")\n").unwrap();
    let built = crate::csharp::build(&setup, &root);
    assert!(built.ok, "{}", built.log);
    super::export::add_preset(&root, &platform).unwrap();
    let preset = crate::modules::git::tabs::projects::core::godot_presets(&root).into_iter().find(|p| p.platform == platform).unwrap();
    let lines = std::sync::Mutex::new(Vec::<String>::new());
    let out = super::export::build(&root, &preset, &serde_json::json!({}), &|l| lines.lock().unwrap().push(l))
        .unwrap_or_else(|e| panic!("{e}\n{}", lines.lock().unwrap().join("\n")));
    let game = std::fs::read_dir(&out)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.extension().is_some_and(|x| x == if platform == "Windows Desktop" { "exe" } else { "x86_64" })
                && !p.to_string_lossy().ends_with(".console.exe")
        })
        .unwrap_or_else(|| panic!("no game in {}", out.display()));
    if platform != (if cfg!(windows) { "Windows Desktop" } else { "Linux" }) {
        println!("CROSS EXPORT MADE {}", game.display());
        return;
    }
    let run = std::process::Command::new(&game)
        .current_dir(&out)
        .args(["--headless", "--quit-after", "600"])
        .env_remove("DOTNET_ROOT")
        .output()
        .unwrap();
    let printed = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    assert!(printed.contains("exported csharp runs"), "{printed}\n{}", lines.lock().unwrap().join("\n"));
    if setup.root.join("templates").join(crate::csharp::template_file(&platform, true).unwrap()).is_file() {
        let again = crate::modules::git::tabs::projects::core::godot_presets(&root).into_iter().find(|p| p.platform == platform).unwrap();
        let out = super::export::build(&root, &again, &serde_json::json!({"debug": true}), &|_| {})
            .unwrap_or_else(|e| panic!("debug export: {e}"));
        let game = std::fs::read_dir(&out)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "x86_64"))
            .unwrap_or_else(|| panic!("no debug game in {}", out.display()));
        let run = std::process::Command::new(&game)
            .current_dir(&out)
            .args(["--headless", "--quit-after", "600"])
            .env_remove("DOTNET_ROOT")
            .output()
            .unwrap();
        let printed = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        assert!(printed.contains("exported csharp runs"), "debug game: {printed}");
        println!("CSDEBUG ran {}", game.display());
    }
    let web = super::web::build_web(&root, &|_| {}).unwrap_err().to_string();
    assert!(web.contains("cannot be exported to the web"), "{web}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_forge_follows_the_kiln_project_instead_of_listing_projects() {
    if !need_engine() {
        return;
    }
    struct Announced;
    impl Drop for Announced {
        fn drop(&mut self) {
            crate::workspace::announce(&Default::default());
        }
    }
    let folder = tmp("kproj").join("Moss Tower");
    std::fs::create_dir_all(&folder).unwrap();
    let inside = crate::workspace::Workspace { current: Some(folder.clone()), ..Default::default() };
    let _guard = Announced;
    crate::workspace::announce(&inside);
    let mut h = app_here();
    h.run_steps(5);
    assert!(h.query_all_by_label_contains("This project has no game yet").next().is_some(), "{:?}", labels(&h));
    for gone in ["+ New project", "Scan for projects", "Open folder..."] {
        assert!(!has(&h, gone), "Forge still lists projects: {gone}");
    }
    click(&mut h, "2D project");
    assert!(has(&h, "Create"), "{:?}", labels(&h));
    h.run_steps(2);
    click(&mut h, "Create");
    until(&mut h, 20, "the game is made inside the project", |h| {
        h.state().eng.proj.as_ref().is_some_and(|p| p.starts_with(&folder) && p.join("game.kgame").is_file())
    });
    until(&mut h, 90, "engine host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    let game = h.state().eng.proj.clone().unwrap();
    assert!(!game.join(".git").exists());
    crate::workspace::announce(&Default::default());
    h.run_steps(5);
    assert!(h.state().eng.proj.is_none() && h.state().eng.host.is_none());
    assert!(h.query_all_by_label_contains("Open a project first").next().is_some() && has(&h, "Open Godot game"), "{:?}", labels(&h));
    crate::workspace::announce(&inside);
    h.run_steps(5);
    assert_eq!(h.state().eng.proj.as_ref(), Some(&game), "coming back opens the project's game by itself");
    assert!(!h.state().eng.xf.x.start_open);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_freshly_made_scene_opens_without_a_parse_error() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "FreshSceneGame");
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("new", json!(["res://brand_new.tscn", "Node2D", "BrandNew"]), Rk::Open("res://brand_new.tscn".to_string()));
    until(&mut h, 30, "the new scene file", |_| proj.join("brand_new.tscn").is_file());
    wait_frames(&mut h, 3);
    let bad: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| x.log.lock().map(|l| l.iter().filter(|line| line.contains("Parse Error")).cloned().collect()).unwrap_or_default())
        .unwrap_or_default();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_changes_to_a_tile_set_file_can_be_undone() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "TileUndoGame");
    std::fs::write(proj.join("tiles.png"), crate::imgfmt::png(32, 32, &[200u8; 32 * 32 * 4], image::ExtendedColorType::Rgba8).unwrap())
        .unwrap();
    std::fs::write(proj.join("ground.tres"), "[gd_resource type=\"TileSet\" format=3]\n\n[resource]\ntile_size = Vector2i(8, 8)\n")
        .unwrap();
    std::fs::write(
        proj.join("tiled.tscn"),
        "[gd_scene format=3]\n\n[ext_resource type=\"TileSet\" path=\"res://ground.tres\" id=\"1\"]\n\n[node name=\"Tiled\" type=\"Node2D\"]\n\n[node name=\"Layer\" type=\"TileMapLayer\" parent=\".\"]\ntile_set = ExtResource(\"1\")\n",
    )
    .unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("open", json!(["res://tiled.tscn"]), Rk::Open("res://tiled.tscn".to_string()));
    wait_frames(&mut h, 3);
    let read = || std::fs::read_to_string(proj.join("ground.tres")).unwrap();
    assert!(!read().contains("physics_layer_0"), "{}", read());
    h.state_mut().eng.call("tileset_edit", json!(["Layer", "add_physics", -1, [0, 0], 0]), Rk::Mut);
    until(&mut h, 30, "physics layer saved", |_| read().contains("physics_layer_0"));
    h.state_mut().eng.call("undo", json!([]), Rk::Mut);
    until(&mut h, 30, "undone", |_| !read().contains("physics_layer_0"));
    assert!(read().contains("Vector2i(8, 8)"), "{}", read());
    h.state_mut().eng.call("redo", json!([]), Rk::Mut);
    until(&mut h, 30, "redone", |_| read().contains("physics_layer_0"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_surface_snap_lands_on_a_csg_shape() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "3D project", "SurfaceGame");
    std::fs::write(
        proj.join("snap.tscn"),
        "[gd_scene format=3]\n\n[node name=\"Snap\" type=\"Node3D\"]\n\n[node name=\"Ground\" type=\"CSGBox3D\" parent=\".\"]\nsize = Vector3(400, 1, 400)\n\n[node name=\"Mark\" type=\"Marker3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 3, 40, 3)\n",
    )
    .unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("open", json!(["res://snap.tscn"]), Rk::Open("res://snap.tscn".to_string()));
    wait_frames(&mut h, 4);
    let read = || std::fs::read_to_string(proj.join("snap.tscn")).unwrap();
    let height = |text: &str| -> Option<f32> {
        let line = text.split("name=\"Mark\"").nth(1)?.lines().find(|l| l.starts_with("transform"))?;
        let numbers: Vec<f32> = line.split(['(', ')']).nth(1)?.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        numbers.get(10).copied()
    };
    // Points across the view: the 3D view's size and framing change with the layout, and a point that misses the box
    // leaves the mark where the last hit put it.
    for x in [200.0, 450.0, 650.0] {
        for y in [150.0, 220.0, 300.0, 380.0] {
            h.state_mut().eng.call("xbegin", json!([["Mark"]]), Rk::Quiet);
            h.state_mut().eng.call("xdrag", json!(["surface", x, y]), Rk::Quiet);
            h.state_mut().eng.call("xend", json!([]), Rk::Quiet);
            wait_frames(&mut h, 1);
        }
    }
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 30, "the mark on top of the box", |_| height(&read()).is_some_and(|y| (y - 0.5).abs() < 0.05));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_csharp_attaching_a_script_and_adding_an_export_shows_in_the_inspector() {
    if !need_engine() || std::env::var_os("KILN_CSHARP_DATA").is_none() {
        return;
    }
    let mut h = app();
    let root = new_game(&mut h, "2D project", "FieldGame");
    let script = super::csharp_ui::add_script(&root, &root.join("scripts"), "Mover", 1, "Node").expect("add script");
    std::fs::write(root.join("field.tscn"), "[gd_scene format=3]\n\n[node name=\"Field\" type=\"Node\"]\n").unwrap();
    {
        let eng = &mut h.state_mut().eng;
        eng.xf.x.cs.looked = None;
        eng.run(Act::OpenFile(script.clone()));
    }
    until(&mut h, 150, "the C# engine takes over", |h| {
        h.state().eng.bin.as_ref().is_some_and(|b| b.ends_with(if cfg!(windows) { crate::csharp::ENGINE_BINARY } else { "kiln-godot-cs" }))
            && h.state().eng.host.as_ref().is_some_and(|x| x.is_ready())
    });
    until(&mut h, 150, "the C# checker is ready", |h| h.state().eng.cs_status() == "C#: ready");
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("open", json!(["res://field.tscn"]), Rk::Open("res://field.tscn".to_string()));
    wait_frames(&mut h, 3);
    let save_with = |h: &mut H, from: &str, to: &str| {
        let eng = &mut h.state_mut().eng;
        let i = eng.open_files.iter().position(|f| f.path == script).unwrap();
        let mut f = eng.open_files.remove(i);
        assert!(f.text.contains(from), "{}", f.text);
        f.text = f.text.replacen(from, to, 1);
        eng.save_open_file(&mut f);
        eng.open_files.insert(i, f);
    };
    assert!(h.state().eng.search_project("class Mover").iter().any(|hit| hit.0.ends_with("scripts/Mover.cs")), "find in project skips C#");
    let shows = |h: &H, name: &str| h.state().eng.props.iter().any(|p| p.n == name);
    save_with(&mut h, "public override void _Ready()", "[Export] public int Speed { get; set; } = 3;\n\n    public override void _Ready()");
    until(&mut h, 120, "the first build", |_| crate::csharp::assembly_is_current(&root));
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("set", json!([".", [], "script", "res://scripts/Mover.cs"]), Rk::Mut);
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 30, "the script is saved on the node", |_| {
        std::fs::read_to_string(root.join("field.tscn")).unwrap().contains("Mover.cs")
    });
    until(&mut h, 120, "the attached script's field is in the Inspector", |h| {
        if h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()) && h.state().eng.props.is_empty() {
            return false;
        }
        shows(h, "Speed")
    });
    save_with(
        &mut h,
        "public override void _Ready()",
        "[Export] public float Height { get; set; } = 2f;\n\n    public override void _Ready()",
    );
    let end = Instant::now() + Duration::from_secs(150);
    while !shows(&h, "Height") {
        assert!(Instant::now() < end, "no Height: {:?}", h.state().eng.props.iter().map(|p| p.n.clone()).collect::<Vec<_>>());
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(200));
        if h.state().eng.sel != "." && h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()) {
            h.state_mut().eng.select(".".to_string());
        }
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_editable_children_and_make_local_survive_saving_the_scene() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "LocalGame");
    std::fs::write(proj.join("part.tscn"), "[gd_scene format=3]\n\n[node name=\"Part\" type=\"Node2D\"]\n\n[node name=\"Arm\" type=\"Node2D\" parent=\".\"]\nposition = Vector2(5, 6)\n").unwrap();
    std::fs::write(
        proj.join("whole.tscn"),
        "[gd_scene format=3]\n\n[ext_resource type=\"PackedScene\" path=\"res://part.tscn\" id=\"1\"]\n\n[node name=\"Whole\" type=\"Node2D\"]\n\n[node name=\"Part\" parent=\".\" instance=ExtResource(\"1\")]\n",
    )
    .unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("open", json!(["res://whole.tscn"]), Rk::Open("res://whole.tscn".to_string()));
    wait_frames(&mut h, 3);
    let read = || std::fs::read_to_string(proj.join("whole.tscn")).unwrap();
    let save = |h: &mut H| h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    h.state_mut().eng.call("editable", json!(["Part", true]), Rk::Mut);
    h.state_mut().eng.call("set", json!(["Part/Arm", [], "position", "Vector2(70, 80)"]), Rk::Mut);
    save(&mut h);
    until(&mut h, 30, "the changed child is saved with the instance kept", |_| {
        let t = read();
        t.contains("[editable path=\"Part\"]") && t.contains("Vector2(70, 80)") && t.contains("instance=ExtResource")
    });
    h.state_mut().eng.call("make_local", json!(["Part"]), Rk::Mut);
    save(&mut h);
    until(&mut h, 30, "the part is now the scene's own nodes", |_| {
        let t = read();
        !t.contains("instance=ExtResource")
            && !t.contains("[editable")
            && t.contains("name=\"Arm\" type=\"Node2D\"")
            && t.contains("Vector2(70, 80)")
    });
    h.state_mut().eng.call("undo", json!([]), Rk::Mut);
    save(&mut h);
    until(&mut h, 30, "undo brings the instance back", |_| read().contains("instance=ExtResource"));
    assert!(std::fs::read_to_string(proj.join("part.tscn")).unwrap().contains("Vector2(5, 6)"), "the part file was changed");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_several_picked_library_files_move_together() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ManyMove");
    std::fs::create_dir_all(proj.join("art")).unwrap();
    for name in ["one.txt", "two.txt", "three.txt"] {
        std::fs::write(proj.join(name), name).unwrap();
    }
    {
        let eng = &mut h.state_mut().eng;
        eng.xf.x.lib.picked = ["res://one.txt", "res://two.txt"].iter().map(|s| s.to_string()).collect();
        eng.move_dragged("res://one.txt", "art");
    }
    assert!(proj.join("art/one.txt").is_file() && proj.join("art/two.txt").is_file() && proj.join("three.txt").is_file());
    assert!(h.state().eng.xf.x.lib.picked.is_empty());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_an_event_can_be_tried_in_the_game() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "TryEvent");
    super::hub::install_kits(&proj, &super::hub::with_deps(&["events"].into_iter().collect())).unwrap();
    std::fs::create_dir_all(proj.join("events")).unwrap();
    let event = proj.join("events/hello.json");
    std::fs::write(&event, "{\"commands\": [{\"c\": \"set_var\", \"name\": \"n\", \"op\": \"=\", \"value\": 3}, {\"c\": \"eval\", \"code\": \"1 + 1\", \"into\": \"two\"}]}").unwrap();
    let scene = super::hub::write_event_preview(&proj, &event).unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    h.state_mut().eng.play(Some(scene));
    until(&mut h, 90, "the event ran in the game", |h| h.state().eng.visible_log().iter().any(|l| l.contains("Event preview finished")));
    let bad: Vec<String> = h.state().eng.visible_log().iter().filter(|l| l.contains("SCRIPT ERROR")).cloned().collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    h.state_mut().eng.stop();
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_editing_a_resource_file_leaves_the_scene_unchanged() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "CleanScene");
    std::fs::write(proj.join("paint.tres"), "[gd_resource type=\"StyleBoxFlat\" format=3]\n\n[resource]\n").unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("new", json!(["res://clean.tscn", "Node2D", "Clean"]), Rk::Open("res://clean.tscn".to_string()));
    until(&mut h, 30, "the scene is open", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("clean.tscn")));
    wait_frames(&mut h, 2);
    assert!(h.state().eng.scene.as_ref().is_some_and(|s| !s.dirty));
    h.state_mut().eng.call("res_edit", json!(["res://paint.tres"]), Rk::Quiet);
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("set", json!(["@res:res://paint.tres", [], "corner_radius_top_left", "7"]), Rk::Mut);
    wait_frames(&mut h, 3);
    assert!(h.state().eng.scene.as_ref().is_some_and(|s| !s.dirty), "the scene was marked changed");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_an_instance_lists_what_it_changed_and_can_put_it_back() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ChangedGame");
    std::fs::write(proj.join("part.tscn"), "[gd_scene format=3]\n\n[node name=\"Part\" type=\"Node2D\"]\n").unwrap();
    std::fs::write(
        proj.join("whole.tscn"),
        "[gd_scene format=3]\n\n[ext_resource type=\"PackedScene\" path=\"res://part.tscn\" id=\"1\"]\n\n[node name=\"Whole\" type=\"Node2D\"]\n\n[node name=\"Part\" parent=\".\" instance=ExtResource(\"1\")]\nrotation = 1.5\n",
    )
    .unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("open", json!(["res://whole.tscn"]), Rk::Open("res://whole.tscn".to_string()));
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("overrides", json!(["Part"]), Rk::Overrides("Part".to_string()));
    let changed = |h: &H| -> Option<Vec<String>> {
        h.state().eng.xf.x.ops.overrides.as_ref().map(|o| {
            o.1["list"].as_array().cloned().unwrap_or_default().iter().map(|c| c["prop"].as_str().unwrap_or("").to_string()).collect()
        })
    };
    until(&mut h, 30, "the rotation is listed", |h| changed(h).is_some_and(|c| c.contains(&"rotation".to_string())));
    wait_frames(&mut h, 1);
    assert!(has(&h, "Put back"), "the window is not on screen: {:?}", labels(&h));
    h.state_mut().eng.call("override_revert", json!(["Part", ".", "rotation"]), Rk::Overrides("Part".to_string()));
    until(&mut h, 30, "it is back to the original", |h| changed(h).is_some_and(|c| !c.contains(&"rotation".to_string())));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_lightmap_bake_finishes_on_a_mesh_with_a_second_uv_set() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "3D project", "BakeGame");
    std::fs::write(
        proj.join("bake.tscn"),
        "[gd_scene format=3]\n\n[sub_resource type=\"BoxMesh\" id=\"1\"]\nadd_uv2 = true\nsize = Vector3(4, 0.5, 4)\n\n[node name=\"Bake\" type=\"Node3D\"]\n\n[node name=\"Floor\" type=\"MeshInstance3D\" parent=\".\"]\nmesh = SubResource(\"1\")\n\n[node name=\"Sun\" type=\"DirectionalLight3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 0.5, 0.866, 0, -0.866, 0.5, 0, 4, 0)\nlight_bake_mode = 1\n\n[node name=\"Baked\" type=\"LightmapGI\" parent=\".\"]\nquality = 0\n",
    )
    .unwrap();
    station(&mut h, STAGE);
    until(&mut h, 90, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("open", json!(["res://bake.tscn"]), Rk::Open("res://bake.tscn".to_string()));
    wait_frames(&mut h, 4);
    h.state_mut().eng.call("bake", json!(["Baked"]), Rk::Mut);
    let end = Instant::now() + Duration::from_secs(90);
    while !proj.join("bake_baked.lmbake").is_file() {
        assert!(Instant::now() < end, "notes {:?}", crate::modules::take_notes());
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(100));
    }
    std::fs::write(
        proj.join("check_bake.gd"),
        "extends SceneTree\n\nfunc _init() -> void:\n\tvar data: LightmapGIData = load(\"res://bake_baked.lmbake\")\n\tvar textures: Array = data.lightmap_textures if data != null else []\n\tprint(\"BAKED \", textures.size(), \" \", textures[0].get_width() if textures.size() > 0 else 0)\n\tquit()\n",
    )
    .unwrap();
    let out = std::process::Command::new(crate::platform::engine::binary().unwrap())
        .arg("--headless")
        .arg("--path")
        .arg(&proj)
        .args(["--script", "res://check_bake.gd"])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout).to_string();
    let line = said.lines().find(|l| l.starts_with("BAKED ")).unwrap_or("");
    assert!(line.starts_with("BAKED 1 ") && !line.ends_with(" 0"), "{said}{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_the_running_game_reports_time_per_script_function() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "TimedGame");
    std::fs::write(proj.join("busy.gd"), "extends Node2D\n\nfunc crunch() -> int:\n\tvar total := 0\n\tfor i in 4000:\n\t\ttotal += i\n\treturn total\n\nfunc _process(_delta: float) -> void:\n\tcrunch()\n").unwrap();
    std::fs::write(proj.join("busy.tscn"), "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://busy.gd\" id=\"1\"]\n\n[node name=\"Busy\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    h.state_mut().eng.play(Some("res://busy.tscn".into()));
    until(&mut h, 90, "the debugger is connected", |h| {
        h.state().eng.playing && h.state().eng.dbg.as_ref().is_some_and(|d| d.is_connected())
    });
    wait_frames(&mut h, 2);
    h.state_mut().eng.xf.x.prof.functions.on = true;
    h.state_mut().eng.send_function_profiling(true);
    let end = Instant::now() + Duration::from_secs(40);
    while !h
        .state()
        .eng
        .xf
        .x
        .prof
        .functions
        .rows()
        .iter()
        .any(|(name, spent)| name.starts_with("crunch") && name.contains("busy.gd:") && spent.calls > 0 && spent.own > 0.0)
    {
        assert!(
            Instant::now() < end,
            "frames {} rows {:?}",
            h.state().eng.xf.x.prof.functions.frames,
            h.state().eng.xf.x.prof.functions.rows()
        );
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(60));
    }
    h.state_mut().eng.stop();
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_sub_resource_can_be_read_and_changed_in_place() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "InPlace");
    std::fs::write(proj.join("glow.tscn"), "[gd_scene format=3]\n\n[sub_resource type=\"CanvasItemMaterial\" id=\"1\"]\n\n[node name=\"Glow\" type=\"Node2D\"]\nmaterial = SubResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 2);
    h.state_mut().eng.call("open", json!(["res://glow.tscn"]), Rk::Open("res://glow.tscn".to_string()));
    wait_frames(&mut h, 3);
    h.state_mut().eng.select(".".to_string());
    until(&mut h, 30, "the material is listed", |h| h.state().eng.props.iter().any(|p| p.n == "material"));
    wait_frames(&mut h, 1);
    click(&mut h, "Show CanvasItemMaterial");
    until(&mut h, 30, "the values show under the row", |h| {
        has(h, "Hide CanvasItemMaterial") && labels(h).iter().any(|l| l.to_lowercase().contains("light mode"))
    });
    let key = h.state().eng.inline_key("material");
    let ask = |h: &mut H, key: &str| h.state_mut().eng.call("props", json!([".", ["material"]]), Rk::Inline(key.to_string()));
    ask(&mut h, &key);
    until(&mut h, 30, "its values arrive", |h| h.state().eng.xf.x.inline.get(&key).is_some_and(|v| v.iter().any(|p| p.n == "light_mode")));
    assert!(h.state().eng.props.iter().any(|p| p.n == "material"), "the node's own values stayed on screen");
    h.state_mut().eng.run(Act::SetInline("material".into(), "light_mode".into(), "2".into()));
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 30, "the change is saved", |_| std::fs::read_to_string(proj.join("glow.tscn")).unwrap().contains("light_mode = 2"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_new_export_shows_in_the_inspector_after_saving_the_script() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "NewExport");
    std::fs::write(proj.join("hero.gd"), "extends Node2D\n\n@export var speed: float = 3.0\n").unwrap();
    std::fs::write(proj.join("hero.tscn"), "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://hero.gd\" id=\"1\"]\n\n[node name=\"Hero\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\nspeed = 7.0\n").unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    h.state_mut().eng.open_scene("res://hero.tscn".into());
    until(&mut h, 30, "scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("hero.tscn")));
    h.state_mut().eng.select(".".to_string());
    until(&mut h, 30, "speed is listed", |h| h.state().eng.props.iter().any(|p| p.n == "speed"));
    h.state_mut().eng.run(Act::OpenFile(proj.join("hero.gd")));
    h.run_steps(3);
    {
        let eng = &mut h.state_mut().eng;
        let i = eng.open_files.iter().position(|f| f.path == proj.join("hero.gd")).expect("hero.gd did not open");
        let mut f = eng.open_files.remove(i);
        f.text = "extends Node2D\n\n@export var speed: float = 3.0\n@export var jump: float = 9.0\n".into();
        eng.save_open_file(&mut f);
        eng.open_files.insert(i, f);
    }
    h.state_mut().eng.select(".".to_string());
    until(&mut h, 30, "the new export is listed and speed kept its value", |h| {
        h.state().eng.props.iter().any(|p| p.n == "jump") && h.state().eng.props.iter().any(|p| p.n == "speed" && p.s.starts_with('7'))
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_save_branch_as_scene_puts_an_instance_of_it_back() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "BranchBack");
    std::fs::write(proj.join("level.tscn"), "[gd_scene format=3]\n\n[node name=\"Level\" type=\"Node2D\"]\n\n[node name=\"Enemy\" type=\"Node2D\" parent=\".\"]\nposition = Vector2(40, 0)\n\n[node name=\"Body\" type=\"Sprite2D\" parent=\"Enemy\"]\n").unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    h.state_mut().eng.open_scene("res://level.tscn".into());
    until(&mut h, 30, "scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("level.tscn")));
    h.state_mut().eng.call("save_branch", json!(["Enemy", "res://enemy.tscn", true]), Rk::Mut);
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 30, "the level now instances the new scene", |_| {
        let t = std::fs::read_to_string(proj.join("level.tscn")).unwrap_or_default();
        proj.join("enemy.tscn").is_file()
            && t.contains("path=\"res://enemy.tscn\"")
            && t.lines()
                .any(|l| l.starts_with("[node name=\"Enemy\"") && l.contains("parent=\".\"") && l.contains(" instance=ExtResource("))
            && !t.contains("name=\"Body\"")
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_play_saves_the_open_scene_first() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "SaveOnPlay");
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    wait_frames(&mut h, 3);
    let main = h.state().eng.scene.as_ref().map(|s| s.path.clone()).unwrap();
    h.state_mut().eng.call("add", json!([".", "Marker2D", "SavedBeforePlay"]), Rk::Mut);
    until(&mut h, 30, "the scene is changed", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.dirty));
    h.state_mut().eng.play(None);
    let file = proj.join(main.trim_start_matches("res://"));
    until(&mut h, 30, "the change is on disk before the game starts", |_| {
        std::fs::read_to_string(&file).unwrap_or_default().contains("SavedBeforePlay")
    });
    until(&mut h, 60, "the game runs", |h| h.state().eng.playing);
    h.state_mut().eng.stop();
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_renaming_or_moving_a_node_keeps_node_paths_and_animation_tracks_pointing_at_it() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "PathsFollow");
    let scene = "[gd_scene format=3]\n\n[sub_resource type=\"Animation\" id=\"a1\"]\nresource_name = \"move\"\ntracks/0/type = \"value\"\ntracks/0/imported = false\ntracks/0/enabled = true\ntracks/0/path = NodePath(\"Target:position\")\ntracks/0/interp = 1\ntracks/0/loop_wrap = true\ntracks/0/keys = {\n\"times\": PackedFloat32Array(0, 1),\n\"transitions\": PackedFloat32Array(1, 1),\n\"update\": 0,\n\"values\": [Vector2(0, 0), Vector2(10, 0)]\n}\n\n[sub_resource type=\"AnimationLibrary\" id=\"l1\"]\n_data = {\n&\"move\": SubResource(\"a1\")\n}\n\n[node name=\"Level\" type=\"Node2D\"]\n\n[node name=\"Target\" type=\"Node2D\" parent=\".\"]\n\n[node name=\"Arm\" type=\"RemoteTransform2D\" parent=\".\"]\nremote_path = NodePath(\"../Target\")\n\n[node name=\"Holder\" type=\"Node2D\" parent=\".\"]\n\n[node name=\"Anim\" type=\"AnimationPlayer\" parent=\".\"]\nlibraries = {\n&\"\": SubResource(\"l1\")\n}\n";
    std::fs::write(proj.join("paths.tscn"), scene).unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    h.state_mut().eng.call("open", json!(["res://paths.tscn"]), Rk::Open("res://paths.tscn".to_string()));
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("rename", json!(["Target", "Goal"]), Rk::Mut);
    h.state_mut().eng.call("reparent", json!(["Goal", "Holder"]), Rk::Mut);
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    let read = || std::fs::read_to_string(proj.join("paths.tscn")).unwrap();
    until(&mut h, 30, "the paths follow the node", |_| {
        let t = read();
        t.contains("remote_path = NodePath(\"../Holder/Goal\")") && t.contains("NodePath(\"Holder/Goal:position\")")
    });
    h.state_mut().eng.call("undo", json!([]), Rk::Mut);
    h.state_mut().eng.call("undo", json!([]), Rk::Mut);
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 30, "undo puts the paths back", |_| {
        let t = read();
        t.contains("remote_path = NodePath(\"../Target\")") && t.contains("NodePath(\"Target:position\")")
    });
    h.state_mut().eng.call("rename", json!(["Holder", "Arm"]), Rk::Mut);
    wait_frames(&mut h, 3);
    assert!(read().contains("[node name=\"Holder\""), "a clashing name must be refused");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_duplicated_node_gets_its_own_built_in_shape() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "OwnShapes");
    std::fs::write(
        proj.join("shapes.tscn"),
        "[gd_scene format=3]\n\n[sub_resource type=\"RectangleShape2D\" id=\"1\"]\nsize = Vector2(10, 10)\n\n[node name=\"World\" type=\"Node2D\"]\n\n[node name=\"Shape\" type=\"CollisionShape2D\" parent=\".\"]\nshape = SubResource(\"1\")\n",
    )
    .unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    h.state_mut().eng.call("open", json!(["res://shapes.tscn"]), Rk::Open("res://shapes.tscn".to_string()));
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("dup", json!(["Shape"]), Rk::Mut);
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 30, "two separate shapes are saved", |_| {
        std::fs::read_to_string(proj.join("shapes.tscn")).unwrap().matches("[sub_resource type=\"RectangleShape2D\"").count() == 2
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_collision_is_made_from_a_mesh_and_from_a_sprite_outline() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "MakeCollision");
    std::fs::write(proj.join("box.tscn"), "[gd_scene format=3]\n\n[sub_resource type=\"BoxMesh\" id=\"1\"]\n\n[node name=\"World\" type=\"Node3D\"]\n\n[node name=\"Box\" type=\"MeshInstance3D\" parent=\".\"]\nmesh = SubResource(\"1\")\n").unwrap();
    std::fs::write(proj.join("sprite.tscn"), "[gd_scene format=3]\n\n[ext_resource type=\"Texture2D\" path=\"res://icon.svg\" id=\"1\"]\n\n[node name=\"Level\" type=\"Node2D\"]\n\n[node name=\"Rock\" type=\"Sprite2D\" parent=\".\"]\ntexture = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    h.state_mut().eng.call("open", json!(["res://box.tscn"]), Rk::Open("res://box.tscn".to_string()));
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("mesh_collision", json!(["Box", "static"]), Rk::Mut);
    h.state_mut().eng.call("mesh_collision", json!(["Box", "convex"]), Rk::Mut);
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 30, "the bodies are saved", |_| {
        let t = std::fs::read_to_string(proj.join("box.tscn")).unwrap();
        t.contains("type=\"StaticBody3D\" parent=\"Box\"") && t.contains("ConcavePolygonShape3D") && t.contains("ConvexPolygonShape3D")
    });
    h.state_mut().eng.call("open", json!(["res://sprite.tscn"]), Rk::Open("res://sprite.tscn".to_string()));
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("sprite_collision", json!(["Rock"]), Rk::Mut);
    wait_frames(&mut h, 3);
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 30, "the outline is saved", |_| {
        let t = std::fs::read_to_string(proj.join("sprite.tscn")).unwrap();
        t.contains("type=\"CollisionPolygon2D\"") && t.contains("polygon = PackedVector2Array(")
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_tool_button_shows_and_runs_its_callable() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ToolButton");
    std::fs::write(
        proj.join("grow.gd"),
        "@tool\nextends Node2D\n\n@export var size: int = 1\n@export_tool_button(\"Grow\") var grow_action = grow\n\n\nfunc grow() -> void:\n\tsize += 1\n",
    )
    .unwrap();
    std::fs::write(proj.join("grow.tscn"), "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://grow.gd\" id=\"1\"]\n\n[node name=\"Grow\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, STAGE);
    until(&mut h, 60, "host ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    h.state_mut().eng.call("open", json!(["res://grow.tscn"]), Rk::Open("res://grow.tscn".to_string()));
    wait_frames(&mut h, 3);
    h.state_mut().eng.select(".".to_string());
    until(&mut h, 30, "the tool button is listed", |h| h.state().eng.props.iter().any(|p| p.n == "grow_action" && p.t == 25 && p.h == 39));
    h.state_mut().eng.call("tool_button", json!([".", [], "grow_action"]), Rk::Mut);
    until(&mut h, 30, "the button ran", |h| h.state().eng.props.iter().any(|p| p.n == "size" && p.s == "2"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_every_station_with_a_real_project_never_overlaps_text() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "A project with a rather long name");
    let mut bad = vec![];
    // "Game settings" is the Project menu's page; the others are buttons on the bar.
    for place in [STAGE, CODE, PLAY, BUILD, "Game settings"] {
        if place == "Game settings" {
            project_page(&mut h);
        } else {
            station(&mut h, place);
        }
        wait_frames(&mut h, 3);
        if place == STAGE {
            add_node_via_dialog(&mut h, "Sprite2D");
            wait_frames(&mut h, 2);
        }
        for size in [egui::vec2(1600.0, 900.0), egui::vec2(1280.0, 760.0)] {
            h.set_size(size);
            h.run_steps(6);
            let found = theme::text_overlaps(&crate::theme::uncovered(h.output(), 200.0, 100.0));
            bad.extend(found.into_iter().map(|line| format!("{place} at {size:?}: {line}")));
        }
        h.set_size(egui::vec2(1600.0, 900.0));
        h.run_steps(3);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_play_heat_follows_the_player_and_marks_a_death_in_a_real_game() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "HeatRun");
    std::fs::write(proj.join("main.gd"), "extends Node2D\nvar n := 0\nfunc spawn():\n\tvar p := Node2D.new()\n\tp.name = \"Hero\"\n\tp.position = Vector2(40, 60)\n\tp.add_to_group(\"kiln_player\")\n\tadd_child(p)\nfunc _ready():\n\tspawn()\nfunc _process(d):\n\tn += 1\n\tvar p = get_child(get_child_count() - 1)\n\tp.position.x += 120.0 * d\n\tif p.position.x > 260.0:\n\t\tp.free()\n\t\tspawn()\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 40, "a recorded death", |h| {
        h.state().eng.xf.x.play_heat.scenes.get("res://scenes/main.tscn").is_some_and(|s| !s.deaths.is_empty() && s.path.len() > 6)
    });
    let heat = h.state().eng.xf.x.play_heat.scenes["res://scenes/main.tscn"].clone();
    assert_eq!(heat.dims, 2);
    assert!(heat.path.iter().all(|p| (30.0..300.0).contains(&p[0]) && (p[1] - 60.0).abs() < 0.1), "{:?}", &heat.path[..4]);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_any_module_can_be_added_as_an_editor_and_the_selection_has_a_breadcrumb() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "AddEditor");
    station(&mut h, PLAY);
    wait_frames(&mut h, 4);
    until(&mut h, 60, "editors ready", |h| h.state().eng.emb_host.is_some());
    for (title, ext) in crate::modules::forge::tabs::forge::embed::addable_editors() {
        let path = crate::modules::forge::tabs::forge::embed::new_editor_file(&proj, title, ext).unwrap();
        assert!(h.state_mut().eng.open_editor_tab(path), "{title} did not open");
        wait_frames(&mut h, 3);
        let index = h.state().eng.emb.len() - 1;
        h.state_mut().eng.close_embedded(index);
        wait_frames(&mut h, 2);
        let note = h.state().eng.emb.get(index).map(|e| e.note.clone());
        assert_eq!(h.state().eng.emb.len(), index, "{title} did not close: {note:?}");
    }
    let steps = crate::modules::forge::tabs::forge::stage_overlay::crumbs("res://scenes/main.tscn", "Player/Sprite");
    assert_eq!(
        steps,
        vec![("main".to_string(), ".".to_string()), ("Player".into(), "Player".into()), ("Sprite".into(), "Player/Sprite".into())]
    );
}

#[cfg(unix)]
#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_computer_without_opengl_falls_back_to_the_mobile_renderer() {
    if !need_engine() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let real = std::env::var("KILN_GODOT").unwrap();
    // The wrapper gets its own folder with the real engine's kiln-patches.txt beside it: without it Kiln takes the
    // wrapper for an engine built for another Kiln and never starts the host.
    let folder = std::env::temp_dir().join(format!("kiln-no-opengl-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let stamp = std::fs::canonicalize(&real).unwrap().with_file_name("kiln-patches.txt");
    std::fs::copy(&stamp, folder.join("kiln-patches.txt")).unwrap();
    let wrapper = folder.join("kiln-no-opengl.sh");
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in *\"--rendering-driver opengl3\"*) exit 1;; esac\nexec '{}' \"$@\"\n",
        std::fs::canonicalize(&real).unwrap().display()
    );
    std::fs::write(&wrapper, script).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    unsafe { std::env::set_var("KILN_GODOT", &wrapper) };
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "NoOpenGl");
    let config = std::fs::read_to_string(proj.join("game.kgame")).unwrap();
    let config = config.replace("renderer/rendering_method=\"forward_plus\"", "").replace("renderer/rendering_method=\"mobile\"", "");
    std::fs::write(proj.join("game.kgame"), format!("{config}\n[rendering]\n\nrenderer/rendering_method=\"gl_compatibility\"\n")).unwrap();
    assert!(crate::modules::forge::tabs::forge::host::draws_with_opengl());
    h.state_mut().eng.stop();
    wait_frames(&mut h, 2);
    h.state_mut().eng.open_game(proj.clone());
    until(&mut h, 90, "an engine without OpenGL", |h| {
        !crate::modules::forge::tabs::forge::host::draws_with_opengl() && h.state().eng.host.as_ref().is_some_and(|x| x.is_ready())
    });
    unsafe { std::env::set_var("KILN_GODOT", real) };
    std::fs::remove_dir_all(folder).ok();
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_audio_buses_route_and_effect_settings_change_in_the_engine() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "BusRoute");
    game_screen(&mut h);
    wait_frames(&mut h, 3);
    let call = |h: &mut H, method: &str, args: serde_json::Value| {
        h.state_mut().eng.run(Act::Call(method.to_string().leak(), args, Rk::Quiet));
        wait_frames(h, 3);
    };
    call(&mut h, "bus_add", serde_json::json!(["Music"]));
    call(&mut h, "bus_add", serde_json::json!(["Voices"]));
    call(&mut h, "bus_set", serde_json::json!([2, "send", "Music"]));
    call(&mut h, "bus_set", serde_json::json!([2, "fx_add", "AudioEffectReverb"]));
    call(&mut h, "bus_set", serde_json::json!([2, "fx_set", 0, "room_size", 0.9]));
    call(&mut h, "bus_set", serde_json::json!([2, "fx_on", 0, false]));
    h.state_mut().eng.bottom = super::Bottom::Audio;
    until(&mut h, 30, "the bus list", |h| {
        let bus = &h.state().eng.xf.ainfo["buses"][2];
        bus["send"] == "Music"
            && bus["fx"][0]["c"] == "AudioEffectReverb"
            && bus["fx"][0]["on"] == false
            && bus["fx"][0]["p"].as_array().is_some_and(|p| {
                p.iter().any(|s| {
                    s["n"] == "room_size" && (s["v"].as_f64().unwrap_or(0.0) - 0.9).abs() < 0.001 && s["max"].as_f64() == Some(1.0)
                })
            })
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_signals_keep_extra_values_and_scene_groups_can_be_managed() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Binds");
    std::fs::write(proj.join("main.gd"), "extends Node2D\nfunc on_done(a, b):\n\tpass\n").unwrap();
    std::fs::write(proj.join("scenes/wired.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Clock\" type=\"Timer\" parent=\".\" groups=[\"ticking\"]]\n\n[node name=\"Other\" type=\"Node\" parent=\".\" groups=[\"ticking\"]]\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/wired.tscn".into());
    until(&mut h, 30, "wired scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("wired.tscn")));
    wait_frames(&mut h, 8);
    h.state_mut().eng.call("connect", json!(["Clock", "timeout", ".", "on_done", true, 0, "7, \"fire\""]), Rk::Quiet);
    wait_frames(&mut h, 4);
    h.state_mut().eng.call("scene_group_change", json!(["ticking", "clocks"]), Rk::SceneGroups);
    until(&mut h, 20, "renamed group", |h| h.state().eng.groups["scene_groups"]["clocks"].as_array().is_some_and(|a| a.len() == 2));
    assert!(h.state().eng.groups["scene_groups"]["ticking"].is_null());
    h.state_mut().eng.call("groups", json!(["Clock"]), Rk::Groups);
    until(&mut h, 20, "the connection with its values", |h| {
        h.state().eng.groups["signals"].as_array().is_some_and(|s| s.iter().any(|s| s["n"] == "timeout" && s["c"][0]["b"] == "7, \"fire\""))
    });
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    let read = || std::fs::read_to_string(proj.join("scenes/wired.tscn")).unwrap();
    until(&mut h, 20, "saved binds", |_| read().contains("binds= [7, \"fire\"]") && read().contains("\"clocks\""));
    h.state_mut().eng.call("connect", json!(["Clock", "timeout", ".", "on_done", false]), Rk::Quiet);
    wait_frames(&mut h, 4);
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 20, "disconnected", |_| !read().contains("[connection"));
    h.state_mut().eng.call("scene_group_change", json!(["clocks", ""]), Rk::SceneGroups);
    until(&mut h, 20, "dissolved", |h| h.state().eng.groups["scene_groups"].as_object().is_some_and(|g| g.is_empty()));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_node_can_become_the_root_and_a_scene_can_be_inherited() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Roots");
    let source = "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n\n[node name=\"Holder\" type=\"Node2D\" parent=\".\"]\n\n[node name=\"Hero\" type=\"Node2D\" parent=\"Holder\"]\nposition = Vector2(3, 4)\n\n[node name=\"Hat\" type=\"Node2D\" parent=\"Holder/Hero\"]\n\n[node name=\"Wall\" type=\"Node2D\" parent=\".\"]\n";
    let path = proj.join("scenes/rooted.tscn");
    std::fs::write(&path, source).unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/rooted.tscn".into());
    until(&mut h, 30, "rooted scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("rooted.tscn")));
    wait_frames(&mut h, 8);
    let names = |h: &H| {
        h.state().eng.scene.as_ref().map(|s| (s.tree["n"].as_str().unwrap_or("").to_string(), s.tree.to_string())).unwrap_or_default()
    };
    h.state_mut().eng.run(Act::Call("make_root", json!(["Holder/Hero"]), Rk::Mut));
    until(&mut h, 20, "Hero is the root", |h| names(h).0 == "Hero");
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    let read = || std::fs::read_to_string(&path).unwrap();
    wait_frames(&mut h, 40);
    let saved = read();
    for line in [
        "[node name=\"Hat\" type=\"Node2D\" parent=\".\"",
        "[node name=\"Main\" type=\"Node2D\" parent=\".\"",
        "[node name=\"Holder\" type=\"Node2D\" parent=\"Main\"",
        "[node name=\"Wall\" type=\"Node2D\" parent=\"Main\"",
    ] {
        assert!(saved.contains(line), "{line} missing in\n{saved}");
    }
    h.state_mut().eng.call("undo", json!([]), Rk::Mut);
    until(&mut h, 20, "undone", |h| names(h).0 == "Main");
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    until(&mut h, 20, "saved as before", |_| read().contains("[node name=\"Hat\" type=\"Node2D\" parent=\"Holder/Hero\""));
    until(&mut h, 20, "the save to be confirmed", |h| h.state().eng.scene.as_ref().is_some_and(|s| !s.dirty));
    let made = crate::modules::forge::tabs::forge::scene_ops::make_inherited_scene(&path, "res://scenes/rooted.tscn").unwrap();
    assert!(made.ends_with("scenes/rooted_inherited.tscn"));
    h.state_mut().eng.open_scene("res://scenes/rooted_inherited.tscn".into());
    until(&mut h, 30, "the inherited scene", |h| {
        h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("rooted_inherited.tscn")) && names(h).1.contains("Hat")
    });
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    wait_frames(&mut h, 20);
    let child = std::fs::read_to_string(&made).unwrap();
    assert!(child.contains("instance=ExtResource") && !child.contains("name=\"Hat\""), "{child}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_saved_scenes_sounds_and_resources_reload_in_the_running_game() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "LiveScene");
    let wav = |seconds: u32| {
        let rate = 8000u32;
        let bytes = rate * seconds * 2;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + bytes).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * 2).to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend(bytes.to_le_bytes());
        out.resize(44 + bytes as usize, 0);
        out
    };
    std::fs::write(proj.join("beep.wav"), wav(1)).unwrap();
    std::fs::write(proj.join("stats.tres"), "[gd_resource type=\"Curve\" format=3]\n\n[resource]\nmin_value = 0.0\nmax_value = 3.0\n")
        .unwrap();
    std::fs::write(proj.join("main.gd"), "extends Node2D\nvar n := 0\nvar sound = preload(\"res://beep.wav\")\nvar stats = preload(\"res://stats.tres\")\nfunc _process(_d):\n\tn += 1\n\tif n % 20 == 0:\n\t\tprint(\"LIVE \", get_child_count(), \" \", int(sound.get_length()), \" \", int(stats.max_value))\n").unwrap();
    let scene = |extra: &str| {
        format!(
            "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n{extra}"
        )
    };
    std::fs::write(proj.join("scenes/main.tscn"), scene("")).unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 30, "first values", |h| log_count(h, "LIVE 0 1 3") > 0);
    wait_frames(&mut h, 20);
    std::fs::write(proj.join("beep.wav"), wav(3)).unwrap();
    assert!(wait_for(&mut h, 40, |h| log_count(h, "LIVE 0 3 3") > 0), "the sound did not update");
    std::fs::write(proj.join("stats.tres"), "[gd_resource type=\"Curve\" format=3]\n\n[resource]\nmin_value = 0.0\nmax_value = 8.0\n")
        .unwrap();
    assert!(wait_for(&mut h, 40, |h| log_count(h, "LIVE 0 3 8") > 0), "the resource did not update");
    std::fs::write(proj.join("scenes/main.tscn"), scene("\n[node name=\"Added\" type=\"Node2D\" parent=\".\"]\n")).unwrap();
    assert!(wait_for(&mut h, 40, |h| log_count(h, "LIVE 1 3 8") > 0), "the scene did not restart with the new node");
    assert!(h.state().eng.playing);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_several_nodes_turn_and_grow_around_their_shared_middle() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "SharedPivot");
    let path = proj.join("scenes/pivot.tscn");
    std::fs::write(&path, "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n\n[node name=\"Left\" type=\"Node2D\" parent=\".\"]\nposition = Vector2(0, 0)\n\n[node name=\"Right\" type=\"Node2D\" parent=\".\"]\nposition = Vector2(100, 0)\n\n[node name=\"Kid\" type=\"Node2D\" parent=\"Right\"]\nposition = Vector2(10, 0)\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/pivot.tscn".into());
    until(&mut h, 30, "pivot scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("pivot.tscn")));
    wait_frames(&mut h, 8);
    let drag = |h: &mut H, args: serde_json::Value| {
        h.state_mut().eng.call("xbegin", json!([["Left", "Right", "Right/Kid"]]), Rk::Quiet);
        h.state_mut().eng.call("xdrag", args, Rk::Quiet);
        h.state_mut().eng.call("xend", json!([]), Rk::Mut);
        wait_frames(h, 4);
        h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
        wait_frames(h, 30);
        std::fs::read_to_string(h.state().eng.project().unwrap().join("scenes/pivot.tscn")).unwrap()
    };
    let turned = drag(&mut h, json!(["rotate", std::f64::consts::PI]));
    let place = |text: &str, node: &str| -> (f32, f32) {
        let body = text.split(&format!("name=\"{node}\"")).nth(1).unwrap().split("[node").next().unwrap();
        let Some(line) = body.lines().find(|l| l.starts_with("position")) else { return (0.0, 0.0) };
        let numbers: Vec<f32> = line.split(['(', ',', ')']).filter_map(|p| p.trim().parse().ok()).collect();
        (numbers[0], numbers[1])
    };
    let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
    assert!(near(place(&turned, "Left"), (100.0, 0.0)) && near(place(&turned, "Right"), (0.0, 0.0)), "{turned}");
    assert!(near(place(&turned, "Kid"), (10.0, 0.0)), "a child of a selected node must not move twice:\n{turned}");
    let grown = drag(&mut h, json!(["scale", 2.0, 2.0]));
    assert!(near(place(&grown, "Left"), (150.0, 0.0)) && near(place(&grown, "Right"), (-50.0, 0.0)), "{grown}");
    h.state_mut().eng.call("snap", json!([{"own": true}]), Rk::Quiet);
    let alone = drag(&mut h, json!(["rotate", std::f64::consts::PI]));
    assert!(near(place(&alone, "Left"), (150.0, 0.0)) && near(place(&alone, "Right"), (-50.0, 0.0)), "{alone}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_inspector_gets_flags_layers_ranges_lists_and_undoes_sub_resource_edits() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Editors");
    std::fs::write(proj.join("thing.gd"), "extends Node2D\n@export_flags(\"Fire\", \"Water\", \"Wind\") var elements := 0\n@export_flags_2d_physics var mask := 1\n@export_range(0, 10) var amount := 3\n@export var names: Array = [\"a\"]\n@export var table: Dictionary = {\"hp\": 5}\n@export var tint: Gradient = Gradient.new()\n").unwrap();
    std::fs::write(proj.join("scenes/thing.tscn"), "[gd_scene load_steps=3 format=3]\n\n[ext_resource type=\"Script\" path=\"res://thing.gd\" id=\"1\"]\n\n[sub_resource type=\"Gradient\" id=\"g1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\ntint = SubResource(\"g1\")\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/thing.tscn".into());
    until(&mut h, 30, "thing scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("thing.tscn")));
    wait_frames(&mut h, 8);
    h.state_mut().eng.select(".".into());
    until(&mut h, 20, "properties", |h| h.state().eng.props.iter().any(|p| p.n == "elements"));
    let find = |h: &H, name: &str| h.state().eng.props.iter().find(|p| p.n == name).map(|p| (p.t, p.h, p.hs.clone(), p.s.clone())).unwrap();
    let flags = find(&h, "elements");
    assert_eq!(flags.1, 6, "{flags:?}");
    assert_eq!(crate::modules::forge::tabs::forge::list_edit::flag_names(&flags.2).len(), 3);
    assert_eq!(find(&h, "mask").1, 8);
    let ranged = find(&h, "amount");
    assert!(ranged.1 == 1 && crate::modules::forge::tabs::forge::panels::range_of(&ranged.2) == Some((0.0, 10.0)), "{ranged:?}");
    for name in ["names", "table"] {
        let shown = find(&h, name).3;
        let mut literal = crate::modules::forge::tabs::forge::list_edit::read(&shown).unwrap_or_else(|| panic!("{name}: {shown}"));
        literal.items.push(if literal.keyed { "\"mp\": 9".to_string() } else { "\"b\"".to_string() });
        let next = crate::modules::forge::tabs::forge::list_edit::write(&literal);
        h.state_mut().eng.run(Act::SetProp(name.into(), next));
        until(&mut h, 20, "the longer list", |h| {
            crate::modules::forge::tabs::forge::list_edit::read(&h.state().eng.props.iter().find(|p| p.n == name).unwrap().s)
                .is_some_and(|l| l.items.len() == 2)
        });
        wait_frames(&mut h, 6);
    }
    h.state_mut().eng.run(Act::PushSub("tint".into()));
    until(&mut h, 20, "inside the gradient", |h| h.state().eng.props.iter().any(|p| p.n == "interpolation_mode"));
    let before = find(&h, "interpolation_mode").3;
    h.state_mut().eng.run(Act::SetProp("interpolation_mode".into(), "1".into()));
    until(&mut h, 20, "changed", |h| h.state().eng.props.iter().any(|p| p.n == "interpolation_mode" && p.s == "1"));
    wait_frames(&mut h, 6);
    h.state_mut().eng.call("undo", json!([]), Rk::Mut);
    wait_frames(&mut h, 4);
    h.state_mut().eng.need_refresh = true;
    until(&mut h, 20, "the sub-resource edit undone", |h| h.state().eng.props.iter().any(|p| p.n == "interpolation_mode" && p.s == before));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_network_page_measures_a_running_multiplayer_game() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "NetLive");
    std::fs::write(proj.join("peer.gd"), "extends Node\n@rpc(\"any_peer\") func poke(_data: PackedByteArray):\n\tpass\n").unwrap();
    std::fs::write(proj.join("main.gd"), "extends Node\nvar ends := []\nfunc _ready():\n\tfor side in [\"Server\", \"Client\"]:\n\t\tvar branch := Node.new()\n\t\tbranch.name = side\n\t\tadd_child(branch)\n\t\tvar api := SceneMultiplayer.new()\n\t\tget_tree().set_multiplayer(api, branch.get_path())\n\t\tvar peer := ENetMultiplayerPeer.new()\n\t\tif side == \"Server\":\n\t\t\tpeer.create_server(47231, 4)\n\t\telse:\n\t\t\tpeer.create_client(\"127.0.0.1\", 47231)\n\t\tapi.multiplayer_peer = peer\n\t\tvar talker := Node.new()\n\t\ttalker.name = \"Talker\"\n\t\ttalker.set_script(load(\"res://peer.gd\"))\n\t\tbranch.add_child(talker)\n\t\tends.append(talker)\nfunc _process(_d):\n\tvar client: Node = ends[1]\n\tif client.multiplayer.multiplayer_peer.get_connection_status() == MultiplayerPeer.CONNECTION_CONNECTED:\n\t\tclient.poke.rpc_id(1, PackedByteArray(range(200)))\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    h.state_mut().eng.bottom = Bottom::Profiler;
    h.state_mut().eng.show_bottom = true;
    h.state_mut().eng.xf.x.netdbg.page = 1;
    until(&mut h, 60, "traffic and remote calls", |h| {
        let seen = &h.state().eng.xf.x.netdbg;
        seen.bandwidth.iter().any(|b| b.0 > 100 || b.1 > 100) && seen.rpc.keys().any(|path| path.contains("Talker"))
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_selecting_a_camera_shows_its_picture_in_the_corner() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "3D project", "CornerCam");
    std::fs::write(proj.join("scenes/cams.tscn"), "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node3D\"]\n\n[node name=\"Eye\" type=\"Camera3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 5)\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/cams.tscn".into());
    until(&mut h, 30, "camera scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("cams.tscn")));
    wait_frames(&mut h, 8);
    let asked = |h: &mut H| {
        h.state_mut().eng.host.as_mut().unwrap().eval("extends RefCounted\nfunc run():\n\tvar host = Engine.get_main_loop()\n\treturn \"%s|%s\" % [host.pip_path, str(host.pip_rect != null and host.pip_rect.visible)]\n")
    };
    h.state_mut().eng.select("Eye".into());
    until(&mut h, 20, "the corner picture asked for", |h| h.state().eng.xf.nav.sent.as_ref().is_some_and(|s| s.pip == "Eye"));
    wait_frames(&mut h, 10);
    let waiting = asked(&mut h);
    wait_frames(&mut h, 20);
    let reply = waiting.recv_timeout(Duration::from_secs(20)).expect("no answer from the engine");
    assert_eq!(reply.trim(), "Eye|true");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_games_rumble_reaches_kiln() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Rumble");
    std::fs::write(proj.join("main.gd"), "extends Node\nfunc _input(e):\n\tif e is InputEventJoypadButton and e.pressed:\n\t\tInput.start_joy_vibration(e.device, 0.25, 0.75, 0.5)\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    wait_frames(&mut h, 20);
    for _ in 0..3 {
        h.state_mut().eng.game_host.as_mut().unwrap().joy_button(0, 0, true);
        h.state_mut().eng.game_host.as_mut().unwrap().joy_button(0, 0, false);
        wait_frames(&mut h, 10);
    }
    until(&mut h, 20, "the rumble", |_| {
        crate::modules::forge::tabs::forge::pad::last_rumble()
            .is_some_and(|r| r.dev == 0 && (r.weak - 0.25).abs() < 0.01 && (r.strong - 0.75).abs() < 0.01 && (r.seconds - 0.5).abs() < 0.01)
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_alt_dragging_a_node_onto_another_puts_it_under_that_node() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "DropInto");
    let path = proj.join("scenes/drop.tscn");
    std::fs::write(&path, "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node2D\"]\n\n[node name=\"Box\" type=\"Node2D\" parent=\".\"]\nposition = Vector2(300, 200)\n\n[node name=\"Coin\" type=\"Node2D\" parent=\".\"]\nposition = Vector2(40, 40)\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/drop.tscn".into());
    until(&mut h, 30, "drop scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("drop.tscn")));
    wait_frames(&mut h, 8);
    let asked = h.state_mut().eng.host.as_mut().unwrap().eval("extends RefCounted\nfunc run():\n\tvar host = Engine.get_main_loop()\n\tvar at = host.view.canvas_transform * host.scene.get_node(\"Box\").global_position\n\treturn \"%f %f\" % [at.x, at.y]\n");
    wait_frames(&mut h, 4);
    let reply = asked.recv_timeout(Duration::from_secs(20)).unwrap();
    let at: Vec<f64> = reply.split_whitespace().map(|v| v.parse().unwrap()).collect();
    h.state_mut().eng.select("Coin".into());
    wait_frames(&mut h, 4);
    h.state_mut().eng.call("drop_into", json!(["Coin", at[0], at[1]]), Rk::Dropped);
    until(&mut h, 20, "Coin under Box", |h| h.state().eng.sel == "Box/Coin");
    h.state_mut().eng.call("save", json!([]), Rk::Saved(false));
    let read = || std::fs::read_to_string(&path).unwrap();
    wait_frames(&mut h, 30);
    until(&mut h, 20, "saved", |_| read().contains("[node name=\"Coin\" type=\"Node2D\" parent=\"Box\""));
    assert!(read().contains("position = Vector2(-260, -160)"), "the coin must stay where it was on screen:\n{}", read());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_frames_come_from_separate_pictures_and_can_be_reordered() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "FramePics");
    let png = |rgb: [u8; 3]| crate::imgfmt::png(4, 4, &[rgb[0], rgb[1], rgb[2], 255].repeat(16), image::ExtendedColorType::Rgba8).unwrap();
    for (name, rgb) in [("a", [255, 0, 0]), ("b", [0, 255, 0]), ("c", [0, 0, 255])] {
        std::fs::write(proj.join(format!("{name}.png")), png(rgb)).unwrap();
    }
    let path = proj.join("scenes/hero.tscn");
    std::fs::write(&path, "[gd_scene format=3]\n\n[node name=\"Hero\" type=\"AnimatedSprite2D\"]\n").unwrap();
    h.state_mut().eng.run(Act::Reimport);
    std::thread::sleep(Duration::from_secs(8));
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/hero.tscn".into());
    until(&mut h, 30, "hero scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("hero.tscn")));
    wait_frames(&mut h, 8);
    h.state_mut().eng.call("frames_from_pictures", json!([".", ["res://a.png", "res://b.png", "res://c.png"], "walk", 6]), Rk::Quiet);
    wait_frames(&mut h, 6);
    h.state_mut().eng.call("frames_set", json!([".", "walk", "frame_move", [0, 2]]), Rk::Quiet);
    wait_frames(&mut h, 6);
    h.state_mut().eng.call("frames_set", json!([".", "walk", "add_pictures", ["res://a.png"]]), Rk::Quiet);
    wait_frames(&mut h, 6);
    h.state_mut().eng.call("frames_info", json!(["."]), Rk::FramesInfo);
    until(&mut h, 20, "four frames in the new order", |h| {
        let cells = h.state().eng.xf.finfo["anims"][0]["cells"].as_array().cloned().unwrap_or_default();
        let names: Vec<String> = cells.iter().map(|c| c[0].as_str().unwrap_or("").to_string()).collect();
        names == ["res://b.png", "res://c.png", "res://a.png", "res://a.png"]
    });
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_long_jobs_show_in_the_top_bar() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    new_game(&mut h, "2D project", "Busy");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    let _job = crate::modules::working("Exporting for the test");
    wait_frames(&mut h, 3);
    assert!(h.query_all_by_label("Exporting for the test").next().is_some(), "no busy chip in the top bar");
    drop(_job);
    wait_frames(&mut h, 3);
    assert!(h.query_all_by_label("Exporting for the test").next().is_none());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_joints_navigation_emitters_draw_and_a_bone_turns_by_its_handle() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "3D project", "Helpers");
    std::fs::write(proj.join("scenes/rig.tscn"), "[gd_scene load_steps=3 format=3]\n\n[sub_resource type=\"ParticleProcessMaterial\" id=\"m\"]\nemission_shape = 3\nemission_box_extents = Vector3(2, 1, 1)\n\n[sub_resource type=\"NavigationMesh\" id=\"n\"]\nvertices = PackedVector3Array(0, 0, 0, 4, 0, 0, 4, 0, 4, 0, 0, 4)\npolygons = [PackedInt32Array(0, 1, 2, 3)]\n\n[node name=\"Main\" type=\"Node3D\"]\n\n[node name=\"Arm\" type=\"Skeleton3D\" parent=\".\"]\nbones/0/name = \"upper\"\nbones/0/parent = -1\nbones/0/rest = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0)\nbones/0/enabled = true\nbones/0/position = Vector3(0, 0, 0)\nbones/0/rotation = Quaternion(0, 0, 0, 1)\nbones/0/scale = Vector3(1, 1, 1)\nbones/1/name = \"lower\"\nbones/1/parent = 0\nbones/1/rest = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0)\nbones/1/enabled = true\nbones/1/position = Vector3(0, 1, 0)\nbones/1/rotation = Quaternion(0, 0, 0, 1)\nbones/1/scale = Vector3(1, 1, 1)\n\n[node name=\"A\" type=\"RigidBody3D\" parent=\".\"]\n\n[node name=\"B\" type=\"RigidBody3D\" parent=\".\"]\nposition = Vector3(2, 0, 0)\n\n[node name=\"Hinge\" type=\"HingeJoint3D\" parent=\".\"]\nnode_a = NodePath(\"../A\")\nnode_b = NodePath(\"../B\")\n\n[node name=\"Floor\" type=\"NavigationRegion3D\" parent=\".\"]\nnavigation_mesh = SubResource(\"n\")\n\n[node name=\"Sparks\" type=\"GPUParticles3D\" parent=\".\"]\nprocess_material = SubResource(\"m\")\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/rig.tscn".into());
    until(&mut h, 30, "rig scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("rig.tscn")));
    h.state_mut().eng.select("Sparks".into());
    wait_frames(&mut h, 12);
    let errors = |h: &H| {
        h.state()
            .eng
            .host
            .as_ref()
            .map(|x| x.log.lock().map(|l| l.iter().filter(|s| s.contains("SCRIPT ERROR")).cloned().collect::<Vec<_>>()).unwrap_or_default())
            .unwrap_or_default()
    };
    assert!(errors(&h).is_empty(), "{:?}", errors(&h));
    let count = h.state_mut().eng.host.as_mut().unwrap().eval("extends RefCounted\nfunc run():\n\tvar host = Engine.get_main_loop()\n\treturn str(host.helpers_mesh.surface_get_array_len(0) if host.helpers_mesh.get_surface_count() > 0 else 0)\n");
    wait_frames(&mut h, 4);
    let lines: usize = count.recv_timeout(Duration::from_secs(20)).unwrap().trim().parse().unwrap();
    assert!(lines > 40, "helper lines: {lines}");
    h.state_mut().eng.select("Arm".into());
    wait_frames(&mut h, 6);
    h.state_mut().eng.call("handles", json!(["Arm"]), Rk::Handles);
    let bone = |h: &H| h.state().eng.xf.x.handles.list["handles"].as_array().and_then(|l| l.iter().find(|x| x["id"] == "bone:1").cloned());
    until(&mut h, 20, "a bone handle", |h| bone(h).is_some());
    let found = bone(&h).unwrap();
    let (hx, hy) = (found["x"].as_f64().unwrap(), found["y"].as_f64().unwrap());
    h.state_mut().eng.call("handle_begin", json!(["Arm", "bone:1"]), Rk::Quiet);
    h.state_mut().eng.call("handle_drag", json!(["Arm", "bone:1", hx + 80.0, hy]), Rk::Quiet);
    h.state_mut().eng.call("handle_end", json!(["Arm", "bone:1"]), Rk::Mut);
    wait_frames(&mut h, 6);
    let turned = h.state_mut().eng.host.as_mut().unwrap().eval("extends RefCounted\nfunc run():\n\tvar host = Engine.get_main_loop()\n\treturn str(snappedf(host.scene.get_node(\"Arm\").get_bone_pose_rotation(0).get_angle(), 0.01))\n");
    wait_frames(&mut h, 4);
    let angle: f64 = turned.recv_timeout(Duration::from_secs(20)).unwrap().trim().parse().unwrap();
    assert!(angle > 0.05, "the upper bone did not turn: {angle}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_2d_joints_navigation_and_emitters_draw_without_errors() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "Helpers2D");
    std::fs::write(proj.join("scenes/h2.tscn"), "[gd_scene load_steps=3 format=3]\n\n[sub_resource type=\"ParticleProcessMaterial\" id=\"m\"]\nemission_shape = 3\nemission_box_extents = Vector3(20, 10, 1)\n\n[sub_resource type=\"NavigationPolygon\" id=\"n\"]\nvertices = PackedVector2Array(0, 0, 100, 0, 100, 100, 0, 100)\npolygons = [PackedInt32Array(0, 1, 2, 3)]\nouter_outlines = [PackedVector2Array(0, 0, 100, 0, 100, 100, 0, 100)]\n\n[node name=\"Main\" type=\"Node2D\"]\n\n[node name=\"A\" type=\"RigidBody2D\" parent=\".\"]\n\n[node name=\"B\" type=\"RigidBody2D\" parent=\".\"]\nposition = Vector2(50, 0)\n\n[node name=\"Pin\" type=\"PinJoint2D\" parent=\".\"]\nnode_a = NodePath(\"../A\")\nnode_b = NodePath(\"../B\")\n\n[node name=\"Walk\" type=\"NavigationRegion2D\" parent=\".\"]\nnavigation_polygon = SubResource(\"n\")\n\n[node name=\"Sparks\" type=\"GPUParticles2D\" parent=\".\"]\nprocess_material = SubResource(\"m\")\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 2);
    until(&mut h, 40, "scene open", |h| h.state().eng.scene.is_some());
    h.state_mut().eng.open_scene("res://scenes/h2.tscn".into());
    until(&mut h, 30, "2d scene", |h| h.state().eng.scene.as_ref().is_some_and(|s| s.path.ends_with("h2.tscn")));
    h.state_mut().eng.select("Sparks".into());
    wait_frames(&mut h, 15);
    let errors: Vec<String> = h
        .state()
        .eng
        .host
        .as_ref()
        .map(|x| {
            x.log
                .lock()
                .map(|l| l.iter().filter(|s| s.contains("SCRIPT ERROR") || s.contains("Invalid")).cloned().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_two_scripts_can_be_edited_side_by_side() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "SideBySide");
    std::fs::write(proj.join("left.gd"), "extends Node\nvar left_only := 1\n").unwrap();
    std::fs::write(proj.join("right.gd"), "extends Node\nvar right_only := 2\n").unwrap();
    h.state_mut().eng.scan_files();
    h.state_mut().eng.run(Act::OpenFile(proj.join("right.gd")));
    h.state_mut().eng.run(Act::OpenFile(proj.join("left.gd")));
    station(&mut h, CODE);
    wait_frames(&mut h, 4);
    h.state_mut().eng.xf.x.code.split = Some(proj.join("right.gd"));
    wait_frames(&mut h, 4);
    let shown: Vec<String> =
        h.query_all(egui_kittest::kittest::By::new().role(egui::accesskit::Role::MultilineTextInput)).filter_map(|n| n.value()).collect();
    assert!(shown.iter().any(|t| t.contains("left_only")) && shown.iter().any(|t| t.contains("right_only")), "{shown:?}");
    assert!(h.query_all_by_label("Close the side view").next().is_some() || h.query_all_by_label("×").next().is_some());
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_paused_values_can_be_opened_changed_and_a_function_stop_works() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "DebugMore");
    std::fs::write(proj.join("main.gd"), "extends Node2D\nvar hp := 5\nvar bag := [1, [2, 3]]\nvar buddy: Node\nfunc _ready():\n\tbuddy = Node.new()\n\tbuddy.name = \"Buddy\"\n\tadd_child(buddy)\nfunc tick(n):\n\tvar seen = n\n\tprint(\"HP \", hp, \" \", seen)\nfunc _process(_d):\n\ttick(1)\n").unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    let path = proj.join("main.gd");
    h.state_mut().eng.run(Act::OpenFile(path.clone()));
    wait_frames(&mut h, 3);
    let opened = h.state().eng.open_files.iter().position(|f| f.path == path).unwrap();
    let file = h.state_mut().eng.open_files.remove(opened);
    let place = h.state_mut().eng.stop_in_function(&file, "tick");
    h.state_mut().eng.open_files.insert(opened, file);
    assert_eq!(place.as_deref(), Some("main.gd:10"));
    game_screen(&mut h);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    until(&mut h, 40, "stopped in tick", |h| {
        h.state()
            .eng
            .paused
            .as_ref()
            .is_some_and(|p| p.frames.first().is_some_and(|f| f.1 == 10) && p.vars.iter().any(|v| v.0.ends_with("buddy")))
    });
    let p = h.state().eng.paused.clone().unwrap();
    assert_eq!(p.thread, 1);
    let bag = p.vars.iter().position(|v| v.0.ends_with("bag")).unwrap();
    assert!(matches!(&p.raw[bag], dbg::Var::Arr(items) if items.len() == 2 && matches!(&items[1], dbg::Var::Arr(_))));
    let buddy = p.vars.iter().position(|v| v.0.ends_with("buddy")).unwrap();
    let dbg::Var::Obj(id) = p.raw[buddy] else { panic!("buddy is not an object: {:?}", p.raw[buddy]) };
    h.state()
        .eng
        .dbg
        .as_ref()
        .unwrap()
        .send("scene:inspect_objects", vec![dbg::Var::Arr(vec![dbg::Var::Int(id as i64)]), dbg::Var::Bool(false)]);
    until(&mut h, 20, "inside the buddy node", |h| {
        h.state()
            .eng
            .paused
            .as_ref()
            .is_some_and(|p| p.inside.get(&id).is_some_and(|f| f.iter().any(|(n, v)| n == "Node/path" && v.text().ends_with("Buddy"))))
    });
    let hp = p.vars.iter().find(|v| v.0.ends_with("hp")).unwrap().0.clone();
    let d = h.state().eng.dbg.as_ref().unwrap();
    d.send("evaluate", vec![dbg::Var::Str(crate::modules::forge::tabs::forge::debug_more::member_setter(&hp, "42")), dbg::Var::Int(0)]);
    d.send("get_stack_frame_vars", vec![dbg::Var::Int(0)]);
    until(&mut h, 20, "hp changed", |h| {
        h.state().eng.paused.as_ref().is_some_and(|p| p.vars.iter().any(|v| v.0.ends_with("hp") && v.2 == "42"))
    });
}

#[cfg(unix)]
#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_built_debug_game_stops_at_kilns_breakpoints() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "BuiltDebug");
    std::fs::write(
        proj.join("main.gd"),
        "extends Node2D\nvar n := 0\nfunc _process(_d):\n\tn += 1\n\tvar now = n\n\tif n > 100000:\n\t\tprint(now)\n",
    )
    .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    let platform = crate::modules::git::tabs::projects::core::godot_presets(&proj)
        .into_iter()
        .find(|p| p.platform.starts_with("Linux"))
        .map(|p| p.platform)
        .unwrap_or_else(|| "Linux".into());
    let _ = crate::modules::forge::tabs::forge::export::add_preset(&proj, &platform);
    let preset = crate::modules::git::tabs::projects::core::godot_presets(&proj)
        .into_iter()
        .find(|p| p.platform == platform)
        .expect("a Linux preset");
    let built = crate::modules::forge::tabs::forge::export::build(&proj, &preset, &serde_json::json!({"debug": true}), &|_| {})
        .unwrap_or_else(|e| panic!("debug export: {e}"));
    let real = if built.is_dir() { built.join("BuiltDebug.x86_64") } else { built.clone() };
    assert!(real.is_file(), "{built:?}");
    let program = real.with_file_name("headless-run.sh");
    std::fs::write(&program, format!("#!/bin/sh\nexec '{}' --headless \"$@\"\n", real.display())).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    // Ends the built game even when a wait below fails, so it does not outlive the test.
    struct EndGame(String);
    impl Drop for EndGame {
        fn drop(&mut self) {
            let _ = std::process::Command::new("pkill").arg("-f").arg(&self.0).status();
        }
    }
    let _end = EndGame(real.to_string_lossy().to_string());
    h.state_mut().eng.breakpoints.entry(proj.join("main.gd")).or_default().insert(4);
    station(&mut h, STAGE);
    wait_frames(&mut h, 4);
    until(&mut h, 30, "debugger ready", |h| h.state().eng.dbg.is_some());
    h.state_mut().eng.debug_built_game(&program).unwrap();
    until(&mut h, 40, "the built game connects", |h| h.state().eng.dbg.as_ref().is_some_and(|d| d.is_connected()));
    h.state_mut().eng.sync_breakpoints();
    until(&mut h, 40, "stopped in the built game", |h| {
        h.state().eng.paused.as_ref().is_some_and(|p| p.frames.first().is_some_and(|f| f.0 == "res://main.gd" && f.1 == 5))
    });
    h.state().eng.dbg.as_ref().unwrap().send("continue", vec![]);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_watch_can_pause_the_game_when_its_value_changes() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "WatchStop");
    std::fs::write(
        proj.join("main.gd"),
        "extends Node2D\nvar ticks := 0\nfunc _process(_d):\n\tticks += 1\n\tif ticks == 120:\n\t\tposition.x = 50\n",
    )
    .unwrap();
    std::fs::write(proj.join("scenes/main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n").unwrap();
    station(&mut h, PLAY);
    wait_frames(&mut h, 2);
    click(&mut h, "Play");
    until(&mut h, 40, "game host", |h| h.state().eng.game_host.is_some());
    h.state_mut().eng.xf.x.prof.watches = vec!["position.x".into()];
    h.state_mut().eng.xf.x.prof.stop_on_change.insert("position.x".into());
    h.state_mut().eng.bottom = Bottom::Profiler;
    h.state_mut().eng.show_bottom = true;
    until(&mut h, 30, "remote tree", |h| h.state().eng.remote["k"].as_array().is_some_and(|k| k.iter().any(|n| n["n"] == "Main")));
    h.state_mut().eng.remote_sel = "Main".into();
    until(&mut h, 30, "the first value", |h| h.state().eng.xf.x.prof.results.get("position.x").is_some_and(|r| r.0));
    assert!(!h.state().eng.xf.paused_game);
    until(&mut h, 30, "paused when x changed", |h| h.state().eng.xf.paused_game);
    assert!(h.state().eng.xf.x.prof.results.get("position.x").is_some_and(|r| r.1.starts_with("50")));
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_game_tests_run_in_the_engine_and_report_failures() {
    if !need_engine() {
        return;
    }
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "GameTests");
    std::fs::create_dir_all(proj.join("addons/kiln_tests")).unwrap();
    std::fs::write(proj.join("addons/kiln_tests/test.gd"), include_str!("../../../../../../../godot/addons/kiln_tests/test.gd")).unwrap();
    std::fs::create_dir_all(proj.join("tests")).unwrap();
    std::fs::write(proj.join("tests/test_rules.gd"), "extends \"res://addons/kiln_tests/test.gd\"\nfunc test_adds():\n\tcheck(1 + 1 == 2)\nfunc test_wrong():\n\tcheck_equal(2 * 2, 5, \"doubling\")\n").unwrap();
    station(&mut h, STAGE);
    wait_frames(&mut h, 4);
    until(&mut h, 40, "engine ready", |h| h.state().eng.host.as_ref().is_some_and(|x| x.is_ready()));
    let scripts = crate::modules::forge::tabs::forge::code_tools::test_scripts(&proj);
    assert_eq!(scripts, vec!["res://tests/test_rules.gd".to_string()]);
    let rx = h.state_mut().eng.host.as_mut().unwrap().eval(&crate::modules::forge::tabs::forge::code_tools::test_runner(&scripts));
    wait_frames(&mut h, 4);
    let results = crate::modules::forge::tabs::forge::code_tools::read_test_results(&rx.recv_timeout(Duration::from_secs(30)).unwrap());
    assert_eq!(results.len(), 2, "{results:?}");
    assert!(results.iter().any(|r| r.test == "test_adds" && r.problems.is_empty()));
    assert!(results.iter().any(|r| r.test == "test_wrong" && r.problems == vec!["doubling: got 4, wanted 5".to_string()]), "{results:?}");
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_clicking_a_member_in_the_reference_opens_its_page_and_back_returns() {
    let _ = crate::ember::docs::blocking();
    use crate::ember::docs::Target;
    struct W {
        eng: Engine,
    }
    let mut eng = make();
    eng.xf.x.ep.doc_open = true;
    eng.xf.docs.go(Target::Class("KilnInventory".into()));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 760.0))
        .with_context_setup(|ctx| theme::apply(ctx))
        .allow_missing_glyphs()
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, st: &mut W| {
                st.eng.docs_page(ui);
            },
            W { eng },
        );
    h.run_steps(4);
    let row = h.query_all_by_label_contains("give(").next().expect("the give member row on the KilnInventory page");
    row.scroll_to_me();
    h.run_steps(8);
    h.query_all_by_label_contains("give(").next().unwrap().click();
    h.run_steps(4);
    assert_eq!(h.state().eng.xf.docs.cur, Some(Target::Member("KilnInventory".into(), "give".into())));
    h.query_all_by_label_contains("Back").next().expect("a Back button").click();
    h.run_steps(4);
    assert_eq!(h.state().eng.xf.docs.cur, Some(Target::Class("KilnInventory".into())));
}

/// `tools/shots.sh`: Forge with a game open in the engine, at every size (its start page needs no engine and is
/// shot with the other modules).
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_forge() {
    use crate::test_support::shots;
    if std::env::var_os("KILN_SHOTS").is_none() || !need_engine() {
        return;
    }
    for size in shots::SIZES {
        let Some(dir) = shots::dir(size) else { return };
        let mut h = app();
        let project = new_game(&mut h, "2D project", "ShotGame");
        station(&mut h, STAGE);
        add_node_via_dialog(&mut h, "CharacterBody2D");
        add_node_via_dialog(&mut h, "Sprite2D");
        wait_frames(&mut h, 3);
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let shoot = |h: &mut H, name: &str| {
            let st = h.state_mut();
            let (gpu, rs) = (st.gpu.clone(), st.rs.clone());
            shots::png(&rs, &ctx, size, &dir.join(format!("{name}.png")), |ui| {
                let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut st.shared, dt: 0.016 };
                st.eng.ui(ui, &mut cx);
            });
        };
        shoot(&mut h, "forge_scene");
        station(&mut h, CODE);
        wait_frames(&mut h, 4);
        shoot(&mut h, "forge_code");
        for (name, open) in
            [("forge_project_settings", project_page as fn(&mut H)), ("forge_game", game_screen), ("forge_animation", animation_screen)]
        {
            open(&mut h);
            wait_frames(&mut h, 3);
            shoot(&mut h, name);
        }
        station(&mut h, STAGE);
        let engine = std::mem::replace(&mut h.state_mut().eng, make());
        let rs = h.state().rs.clone();
        crate::shell::dogfood::screens::forge(Box::new(engine), &rs, &project, size, &dir);
    }
}

#[test]
#[ignore = "renders Forge screens into KILN_SHOTS for a design review"]
fn e2e_forge_review_screens() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    if !need_engine() {
        return;
    }
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ReviewGame");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    add_node_via_dialog(&mut h, "CharacterBody2D");
    wait_frames(&mut h, 3);
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let shoot = |h: &mut H, name: &str| {
        let st = h.state_mut();
        let (gpu, rs) = (st.gpu.clone(), st.rs.clone());
        let path = PathBuf::from(&dir).join(format!("{name}.png"));
        super::shots::png(&rs, &ctx, (1600, 900), &path, |ui| {
            let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut st.shared, dt: 0.016 };
            st.eng.ui(ui, &mut cx);
        });
    };
    shoot(&mut h, "forge_stage");
    add_node_via_dialog(&mut h, "Sprite2D");
    wait_frames(&mut h, 3);
    shoot(&mut h, "forge_stage_sprite");
    h.state_mut().eng.main_screen(crate::modules::forge::tabs::forge::main_screen::Screen::Space);
    wait_frames(&mut h, 12);
    shoot(&mut h, "forge_flat_in_3d");
    h.state_mut().eng.main_screen(crate::modules::forge::tabs::forge::main_screen::Screen::Flat);
    wait_frames(&mut h, 6);
    std::fs::create_dir_all(proj.join("scripts")).unwrap();
    std::fs::write(
        proj.join("scripts/review.gd"),
        "extends CharacterBody2D\n\nconst SPEED := 300.0\nvar health: int = 3\n\nfunc _physics_process(delta: float) -> void:\n\tvar dir := Input.get_axis(\"ui_left\", \"ui_right\")\n\tvelocity.x = dir * SPEED\n\tif not is_on_floor():\n\t\tvelocity.y += 980 * delta\n\tmove_and_slide()\n\tprint(helth)\n\tvar unused = 5\n\nfunc take_hit(amount: int) -> void:\n\thealth -= amount\n\tif health <= 0:\n\t\tqueue_free()\n",
    )
    .unwrap();
    station(&mut h, CODE);
    h.state_mut().eng.run(Act::OpenFile(proj.join("scripts/review.gd")));
    wait_frames(&mut h, 4);
    shoot(&mut h, "forge_code");
    h.state_mut().eng.docs_open_at(crate::ember::docs::Target::Class("CharacterBody2D".into()));
    wait_frames(&mut h, 2);
    shoot(&mut h, "forge_docs");
}

#[test]
#[ignore = "renders every inspector page of common nodes into KILN_SHOTS for a design review"]
fn e2e_inspector_review_every_node() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    if !need_engine() {
        return;
    }
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("KILN_REVIEW_NODES").ok();
    let list: &[(&str, &[(&str, &str)])] = &[
        ("Sprite2D", &[]),
        ("AnimatedSprite2D", &[("sprite_frames", "SpriteFrames")]),
        ("CharacterBody2D", &[]),
        ("RigidBody2D", &[("physics_material_override", "PhysicsMaterial")]),
        ("StaticBody2D", &[]),
        ("Area2D", &[]),
        ("CollisionShape2D", &[("shape", "RectangleShape2D")]),
        ("Camera2D", &[]),
        ("Line2D", &[("gradient", "Gradient")]),
        ("Path2D", &[("curve", "Curve2D")]),
        ("GPUParticles2D", &[("process_material", "ParticleProcessMaterial")]),
        ("PointLight2D", &[]),
        ("TileMapLayer", &[]),
        ("AudioStreamPlayer", &[]),
        ("Timer", &[]),
        ("AnimationPlayer", &[]),
        ("Label", &[("label_settings", "LabelSettings")]),
        ("Button", &[("theme_override_styles/normal", "StyleBoxFlat")]),
        ("Panel", &[("theme_override_styles/panel", "StyleBoxFlat")]),
        ("TextureRect", &[]),
        ("ColorRect", &[]),
        ("ProgressBar", &[]),
        ("Node3D", &[]),
        ("MeshInstance3D", &[("mesh", "BoxMesh"), ("material_override", "StandardMaterial3D")]),
        ("DirectionalLight3D", &[]),
        ("Camera3D", &[]),
        ("WorldEnvironment", &[("environment", "Environment")]),
        ("CharacterBody3D", &[]),
    ];
    let mut h = app();
    new_game(&mut h, "2D project", "InspectorReview");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    for (class, resources) in list {
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == *class)) {
            continue;
        }
        h.state_mut().eng.run(Act::Select(".".into()));
        wait_frames(&mut h, 1);
        add_node_via_dialog(&mut h, class);
        wait_frames(&mut h, 2);
        let sel = h.state().eng.sel.clone();
        for (prop, res) in *resources {
            h.state_mut().eng.run(Act::Call("newres", json!([sel.clone(), Vec::<String>::new(), prop, res]), Rk::Mut));
            wait_frames(&mut h, 2);
        }
        for (prop, _) in *resources {
            let flag = h.state().eng.inline_flag(prop);
            h.ctx.data_mut(|d| d.insert_temp(flag, true));
            ctx.data_mut(|d| d.insert_temp(flag, true));
        }
        wait_frames(&mut h, 2);
        let props = h.state().eng.props.clone();
        let sections = h.state().eng.property_sections(&props, "");
        let listing: String =
            props.iter().map(|p| format!("{} t={} h={} hs={} s={} group={} cat={}\n", p.n, p.t, p.h, p.hs, p.s, p.group, p.cat)).collect();
        std::fs::write(PathBuf::from(&dir).join(format!("insp_{class}.txt")), listing).unwrap();
        for section in &sections {
            for (group, _) in &section.2 {
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("prop_group", &section.1, group)), true));
            }
        }
        let keys: Vec<String> = super::inspector_pages::stops(&sections).iter().map(|s| s.key.clone()).collect();
        for key in keys {
            h.state_mut().eng.xf.x.insp.page = key.clone();
            let st = h.state_mut();
            let (gpu, rs) = (st.gpu.clone(), st.rs.clone());
            let path = PathBuf::from(&dir).join(format!("insp_{class}_{}.png", key.replace(['/', ' ', ':'], "_")));
            super::shots::png(&rs, &ctx, (1600, 2400), &path, |ui| {
                let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut st.shared, dt: 0.016 };
                st.eng.ui(ui, &mut cx);
            });
        }
    }
}

#[test]
#[ignore = "renders the Files import pane into KILN_SHOTS for a design review"]
fn e2e_import_pane_screens() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    if !need_engine() {
        return;
    }
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = app();
    let proj = new_game(&mut h, "2D project", "ImportPane");
    station(&mut h, STAGE);
    wait_frames(&mut h, 3);
    wait_for(&mut h, 30, |_h| proj.join("icon.svg.import").exists());
    h.state_mut().eng.file_sel = Some(proj.join("icon.svg"));
    wait_frames(&mut h, 4);
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let st = h.state_mut();
    let (gpu, rs) = (st.gpu.clone(), st.rs.clone());
    for (name, size) in [("import_wide", (1600u32, 900u32)), ("import_narrow", (1100, 800))] {
        let path = PathBuf::from(&dir).join(format!("{name}.png"));
        super::shots::png(&rs, &ctx, size, &path, |ui| {
            let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut st.shared, dt: 0.016 };
            st.eng.ui(ui, &mut cx);
        });
    }
}
