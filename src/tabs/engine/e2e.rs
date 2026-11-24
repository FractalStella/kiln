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
fn until(h: &mut H, secs: u64, what: &str, cond: impl Fn(&mut H) -> bool) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) { h.run_steps(2); if cond(h) { return; } std::thread::sleep(Duration::from_millis(40)); }
    panic!("timed out after {secs}s waiting for: {what}\nvisible: {:?}", labels(h));
}
fn labels(h: &H) -> Vec<String> {
    let mut v: Vec<String> = h.root().children_recursive().filter_map(|n| n.accesskit_node().label().map(|l| l.to_string())).filter(|l| !l.is_empty()).collect(); v.dedup(); v
}
fn has(h: &H, label: &str) -> bool { h.query_all_by_label(label).next().is_some() }
fn click(h: &mut H, label: &str) { let n = h.query_all_by_label(label).next().unwrap_or_else(|| panic!("no widget labelled {label:?}; visible: {:?}", labels(h))); n.click(); h.run_steps(3); }
fn tmp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-e2e-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
fn need_engine() -> bool { if bin_path().is_none() { eprintln!("skipped: set KILN_GODOT to the engine binary"); false } else { true } }

#[test] #[ignore]
fn e2e_start_page_offers_2d_3d_empty() {
    let h = app();
    for l in ["2D project", "3D project", "Empty project"] { assert!(has(&h, l), "start page misses {l:?}; visible: {:?}", labels(&h)); }
}

#[test] #[ignore]
fn e2e_dump_labels() { let mut h = app(); h.run_steps(5); println!("{:#?}", labels(&h)); }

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
