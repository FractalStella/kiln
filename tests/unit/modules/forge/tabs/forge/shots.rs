use super::*;
use crate::modules::Shared;
use std::sync::Arc;

pub(crate) use crate::test_support::shots::png;

fn sample_project(root: &Path, name: &str, three_d: bool) -> PathBuf {
    let dir: PathBuf = root.join(name);
    std::fs::create_dir_all(dir.join("scenes")).unwrap();
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    let class: &str = if three_d { "Node3D" } else { "Node2D" };
    std::fs::write(dir.join("game.kgame"), format!("config_version=5\n[application]\nconfig/name=\"{name}\"\nrun/main_scene=\"res://scenes/smithy.tscn\"\n[display]\nwindow/size/viewport_width=1280\nwindow/size/viewport_height=720\n")).unwrap();
    for scene in ["smithy", "village", "title_screen"] {
        std::fs::write(dir.join(format!("scenes/{scene}.tscn")), format!("[gd_scene format=3]\n\n[node name=\"Main\" type=\"{class}\"]\n"))
            .unwrap();
    }
    std::fs::write(dir.join("scripts/keeper.kn"), "x").unwrap();
    std::fs::write(dir.join("scripts/ember.gd"), "extends Node\n").unwrap();
    dir
}

fn engine_in(projects: Vec<PathBuf>, current: Option<PathBuf>, start: bool) -> Engine {
    let mut engine: Engine = make();
    engine.projects = projects;
    engine.proj = current;
    engine.xf.x.gate.seen = Some(crate::workspace::current_folder());
    engine.xf.x.start_open = start;
    engine.xf.station = forge::Station::Forge;
    engine.scan_files();
    engine
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn game_switcher_screenshots() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let out: PathBuf = PathBuf::from(&dir);
    let root: PathBuf = std::env::temp_dir().join(format!("kiln-switch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a: PathBuf = sample_project(&root, "Platformer", false);
    let b: PathBuf = sample_project(&root, "Menu test", false);
    let c: PathBuf = sample_project(&root, "Boss rush", true);
    for g in [&c, &b, &a] {
        std::fs::create_dir_all(g.join(".kiln")).unwrap();
        super::gate::mark_opened(g);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    crate::workspace::announce(&crate::workspace::Workspace { current: Some(root.clone()), ..Default::default() });
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    // No engine runs in a test: a stand-in path lets the game's home page draw (it does not need the engine).
    let on_home = |open_list: bool, new_game: bool| {
        let mut e = engine_in(vec![a.clone(), b.clone(), c.clone()], Some(a.clone()), false);
        e.bin = Some(PathBuf::from("/nonexistent/kiln-engine"));
        e.xf.x.wizard.open = new_game;
        e.xf.x.wizard.chosen = new_game;
        e.xf.x.wizard.template = 1;
        e.xf.x.wizard.name = "Racer".into();
        (e, open_list)
    };
    for (name, (mut engine, open_list)) in
        [("switcher_closed", on_home(false, false)), ("switcher_open", on_home(true, false)), ("switcher_new_game", on_home(false, true))]
    {
        // A fresh context per picture: an open list would otherwise stay open in the next one.
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        png(&rs, &ctx, (1400, 900), &out.join(format!("{name}.png")), |ui| {
            if open_list {
                egui::Popup::open_id(ui.ctx(), super::gate::switcher_id());
            }
            let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
            engine.ui(ui, &mut cx);
        });
    }
    crate::workspace::announce(&Default::default());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn start_and_home_screenshots() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let out: PathBuf = PathBuf::from(&dir);
    let root: PathBuf = std::env::temp_dir().join(format!("kiln-shots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a: PathBuf = sample_project(&root, "KilnKeeper", false);
    let b: PathBuf = sample_project(&root, "OOTDream", true);
    let c: PathBuf = sample_project(&root, "EmberRun", false);
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut shared = Shared::default();
    let _ = Arc::new(0);
    for (name, size, mut engine) in [
        ("start_projects", (1400u32, 800u32), engine_in(vec![a.clone(), b.clone(), c.clone()], None, true)),
        ("start_first_run", (1400, 800), engine_in(vec![], None, true)),
        ("new_project_dialog", (1400, 800), {
            let mut e = engine_in(vec![a.clone(), b.clone(), c.clone()], None, true);
            e.xf.x.wizard.open = true;
            e.xf.x.wizard.name = "Moth Garden".into();
            e
        }),
        ("home", (1400, 900), engine_in(vec![a.clone(), b.clone(), c.clone()], Some(a.clone()), false)),
        ("home_narrow", (700, 1100), engine_in(vec![a.clone(), b.clone(), c.clone()], Some(a.clone()), false)),
    ] {
        png(&rs, &ctx, size, &out.join(format!("{name}.png")), |ui| {
            let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
            engine.ui(ui, &mut cx);
        });
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn web_panel_screenshot() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let root: PathBuf = std::env::temp_dir().join(format!("kiln-shots-web-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a: PathBuf = sample_project(&root, "MothGarden", false);
    let (_gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    for (name, intent) in [("web_panel_game", "game"), ("web_panel_landing", "landing")] {
        let mut st = super::web::WebUi::default();
        let mut o = super::web::load(&a);
        super::web::apply_intent(&mut o, intent);
        st.opts = Some(o);
        st.root = a.clone();
        let c2 = ctx.clone();
        png(&rs, &ctx, (900, 1700), &Path::new(&dir).join(format!("{name}.png")), |ui| {
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::FIELD).inner_margin(egui::Margin::same(16))).show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    super::web::ui(ui, &mut st, &a, &c2);
                });
            });
        });
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn parts_dialog_screenshot() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let root: PathBuf = std::env::temp_dir().join(format!("kiln-shots-parts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let game: PathBuf = root.join("Game");
    for d in ["scenes", "player", "models", "art"] {
        std::fs::create_dir_all(game.join(d)).unwrap();
    }
    std::fs::write(game.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"Game\"\n").unwrap();
    std::fs::write(game.join("scenes/player.tscn"), "[gd_scene load_steps=4 format=3]\n\n[ext_resource type=\"Script\" path=\"res://player/controller.gd\" id=\"1_a\"]\n[ext_resource type=\"PackedScene\" path=\"res://models/hero.glb\" id=\"2_b\"]\n\n[node name=\"Player\" type=\"CharacterBody3D\"]\nscript = ExtResource(\"1_a\")\n\n[node name=\"Collision\" type=\"CollisionShape3D\" parent=\".\"]\n\n[node name=\"Model\" parent=\".\" instance=ExtResource(\"2_b\")]\n\n[node name=\"Camera\" type=\"Camera3D\" parent=\".\"]\n").unwrap();
    std::fs::write(game.join("player/controller.gd"), "extends CharacterBody3D\n@onready var model = $Model\n").unwrap();
    std::fs::write(game.join("models/hero.glb"), b"glb").unwrap();
    let store = root.join("data");
    unsafe {
        std::env::set_var("KILN_DATA_DIR", &store);
    }
    let (_gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut engine = engine_in(vec![game.clone()], Some(game.clone()), false);
    engine.part_cmd(super::parts_ui::PartCmd::SaveScene("res://scenes/player.tscn".into()));
    png(&rs, &ctx, (760, 760), &Path::new(&dir).join("part_save_dialog.png"), |ui| {
        let c = ui.ctx().clone();
        engine.parts_windows(&c);
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn reference_window_screenshot() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let _ = crate::ember::docs::blocking();
    let (_gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    use crate::ember::docs::Target;
    for (name, target) in [
        ("ref_home", None),
        ("ref_member", Some(Target::Member("CharacterBody2D".into(), "move_and_slide".into()))),
        ("ref_kiln", Some(Target::Member("KilnBattle".into(), "run".into()))),
        ("ref_entry", Some(Target::Entry("cmd:battle".into()))),
    ] {
        let mut reference = crate::ui::code::reference::Reference::default();
        if let Some(t) = target {
            reference.open_at(t);
        }
        png(&rs, &ctx, (1100, 700), &Path::new(&dir).join(format!("{name}.png")), |ui| {
            reference.page(ui);
        });
    }
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn graphics_page_screenshot() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let root: PathBuf = std::env::temp_dir().join(format!("kiln-shots-gfx-{}", std::process::id()));
    let a: PathBuf = sample_project(&root, "Moth", true);
    let (_gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut st = super::graphics::GfxUi::default();
    st.pick = Some(2);
    png(&rs, &ctx, (900, 760), &Path::new(&dir).join("graphics_page.png"), |ui| {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::FIELD).inner_margin(egui::Margin::same(16))).show(ui, |ui| {
            super::graphics::ui(ui, &mut st, &a);
        });
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn other_panels_screenshots() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let out: PathBuf = PathBuf::from(&dir);
    let root: PathBuf = std::env::temp_dir().join(format!("kiln-shots-other-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a: PathBuf = sample_project(&root, "MothGarden", false);
    let (_gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    for (name, sub) in [
        ("proj_general", super::projset::Sub::General),
        ("proj_input", super::projset::Sub::Input),
        ("proj_autoloads", super::projset::Sub::Autoloads),
        ("proj_layers", super::projset::Sub::Layers),
        ("proj_plugins", super::projset::Sub::Plugins),
    ] {
        let mut st = super::projset::ProjSet::default();
        st.sub = sub;
        let aa = a.clone();
        png(&rs, &ctx, (1000, 760), &out.join(format!("{name}.png")), |ui| {
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::FIELD).inner_margin(egui::Margin::same(16))).show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    super::projset::ui(ui, &mut st, &aa);
                });
            });
        });
    }
    for (name, tab) in [("hub_plugins", super::hub::HTab::Kits), ("hub_cast", super::hub::HTab::Cast), ("hub_fire", super::hub::HTab::Fire)]
    {
        let mut engine = engine_in(vec![a.clone()], Some(a.clone()), false);
        engine.open_hub();
        if let Some(hs) = engine.hub.as_mut() {
            hs.tab = tab;
        }
        png(&rs, &ctx, (1100, 760), &out.join(format!("{name}.png")), |ui| {
            let c = ui.ctx().clone();
            engine.hub_ui(&c, None);
        });
    }
    let mut engine = engine_in(vec![a.clone()], Some(a.clone()), false);
    engine.playing = true;
    engine.open_tool(Bottom::Profiler);
    for i in 0..90 {
        let t = i as f32 * 0.1;
        engine.xf.x.prof.push(super::profiler::Sample {
            render_cpu_ms: 0.0,
            render_gpu_ms: 0.0,
            fps: 58.0 - (i % 7) as f32,
            process_ms: 4.0 + (i % 5) as f32,
            physics_ms: 1.5,
            draws: 320.0 + i as f32,
            objects: 4000.0,
            nodes: 900.0,
            memory_mb: 310.0 + i as f32 * 0.4,
            video_mb: 120.0,
            orphans: 2.0,
            pipes: [2.0, 40.0, 12.0, 3.0, if i > 50 { 6.0 } else { 0.0 }],
            pipes_new: if i == 60 { 4.0 } else { 0.0 },
            at: t,
        });
    }
    engine.xf.x.prof.stalls.push(super::profiler::Stall { at: 6.2, new: [0.0, 3.0, 1.0, 0.0, 2.0], frame_ms: 48.0 });
    engine.xf.x.prof.watches = vec!["position.x".into(), "velocity.length()".into()];
    png(&rs, &ctx, (1100, 560), &out.join("profiler.png"), |ui| {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::FIELD).inner_margin(egui::Margin::same(10))).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                engine.profiler_panel(ui);
                ui.separator();
                let mut acts = vec![];
                engine.watches_panel(ui, &mut acts);
            });
        });
    });
    for (name, tab) in [("settings", 0u8), ("settings_features", 1u8)] {
        let mut engine = engine_in(vec![a.clone()], Some(a.clone()), false);
        engine.xf.x.settings_open = true;
        engine.xf.x.settings_tab = tab;
        png(&rs, &ctx, (700, 700), &out.join(format!("{name}.png")), |ui| {
            let c = ui.ctx().clone();
            engine.settings_window(&c);
        });
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn more_panels_screenshots() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let out: PathBuf = PathBuf::from(&dir);
    let root: PathBuf = std::env::temp_dir().join(format!("kiln-shots-more-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a: PathBuf = sample_project(&root, "MothGarden", false);
    let (_gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let frame = |ui: &mut egui::Ui, f: &mut dyn FnMut(&mut egui::Ui)| {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::FIELD).inner_margin(egui::Margin::same(12))).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| f(ui));
        });
    };
    let mut engine = engine_in(vec![a.clone()], Some(a.clone()), false);
    png(&rs, &ctx, (900, 420), &out.join("console.png"), |ui| {
        frame(ui, &mut |ui| {
            let mut acts = vec![];
            engine.output_view(ui, &mut acts);
        });
    });
    png(&rs, &ctx, (900, 520), &out.join("states.png"), |ui| {
        frame(ui, &mut |ui| {
            let mut acts = vec![];
            engine.states_panel(ui, &mut acts);
        });
    });
    let mut st = super::studio::Studio::default();
    png(&rs, &ctx, (900, 640), &out.join("gacha.png"), |ui| {
        frame(ui, &mut |ui| {
            super::studio::gacha_ui(ui, &mut st, &a);
        });
    });
    let mut pics = super::pictures::PicState::default();
    png(&rs, &ctx, (900, 520), &out.join("pictures.png"), |ui| {
        frame(ui, &mut |ui| {
            super::pictures::ui(ui, &mut pics, &a);
        });
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn stage_station_screenshots() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let out: PathBuf = PathBuf::from(&dir);
    let root: PathBuf = std::env::temp_dir().join(format!("kiln-shots-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let a: PathBuf = sample_project(&root, "MothGarden", false);
    std::fs::write(a.join("scripts/hero.gd"), "extends CharacterBody2D\n\nfunc _physics_process(delta):\n\tmove_and_slide()\n").unwrap();
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut shared = Shared::default();
    for (name, station, bottom) in [
        ("stage_library", forge::Station::Stage, Bottom::Library),
        ("stage_states", forge::Station::Stage, Bottom::States),
        ("stage_output", forge::Station::Stage, Bottom::Output),
        ("stage_problems", forge::Station::Stage, Bottom::Problems),
        ("stage_anim", forge::Station::Stage, Bottom::Anim),
        ("stage_tiles", forge::Station::Stage, Bottom::Tiles),
        ("stage_audio", forge::Station::Stage, Bottom::Audio),
        ("stage_debug", forge::Station::Stage, Bottom::Debug),
        ("stage_git", forge::Station::Stage, Bottom::Git),
    ] {
        let mut engine = engine_in(vec![a.clone()], Some(a.clone()), false);
        engine.xf.station = station;
        engine.open_tool(bottom);
        let _ = (&gpu, &mut shared);
        png(&rs, &ctx, (1400, 860), &out.join(format!("{name}.png")), |ui| {
            let mut acts = vec![];
            engine.docks_ui(ui, false, &mut acts);
            egui::CentralPanel::default().show(ui, |_| {});
        });
    }
    // The whole of Forge with a scene open; without an engine the view itself has no picture.
    let tree = json!({"n": "Hangar", "c": "Node3D", "k": [
        {"n": "Sun", "c": "DirectionalLight3D", "p": "Sun", "k": []},
        {"n": "Mesh", "c": "MeshInstance3D", "p": "Mesh", "k": []},
        {"n": "Title", "c": "Label", "p": "Title", "k": []},
    ]});
    for (name, size, is3d, sel, station, playing) in [
        ("forge_3d", (1600, 868), true, "Mesh", forge::Station::Stage, false),
        ("forge_3d_narrow", (1024, 668), true, "Mesh", forge::Station::Stage, false),
        ("forge_2d", (1600, 868), false, "Title", forge::Station::Stage, false),
        ("forge_2d_narrow", (1024, 668), false, "Title", forge::Station::Stage, false),
        ("forge_playing", (1600, 868), false, "Title", forge::Station::Anvil, true),
        ("forge_export", (1600, 868), true, "Mesh", forge::Station::Fire, false),
    ] {
        let mut engine = engine_in(vec![a.clone()], Some(a.clone()), false);
        let path = "res://scenes/smithy.tscn".to_string();
        engine.xf.tabs = vec![path.clone(), "res://scenes/village.tscn".into()];
        engine.scene = Some(Scene { path, tree: tree.clone(), dirty: true, can_undo: false, can_redo: false, is3d });
        engine.sel = sel.into();
        (engine.xf.station, engine.playing, engine.xf.stats) = (station, playing, true);
        whole_forge(&rs, &mut engine, size, &out.join(format!("{name}.png")));
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// The whole of Forge as one picture. A context of its own: the rows measure themselves over a few frames, which `png` draws.
fn whole_forge(rs: &eframe::egui_wgpu::RenderState, engine: &mut Engine, size: (u32, u32), to: &Path) {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    png(rs, &ctx, size, to, |ui| {
        let ctx = ui.ctx().clone();
        let mut acts = vec![];
        engine.status_row(ui);
        if engine.xf.station != forge::Station::Fire {
            engine.docks_ui(ui, false, &mut acts);
        }
        engine.draw_center(ui, &ctx, &mut acts);
    });
}

/// The animation, audio and tiles panels with something in them, wide and narrow.
#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn tool_panels_screenshots() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let out: PathBuf = PathBuf::from(&dir);
    let root: PathBuf = std::env::temp_dir().join(format!("kiln-shots-tools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let project: PathBuf = sample_project(&root, "MothGarden", false);
    let tile = |x: u32, y: u32| image::Rgba([90 + (x / 16 * 16) as u8, 120 + (y / 16 * 24) as u8, 80, 255]);
    image::RgbaImage::from_fn(128, 64, tile).save(project.join("ground.png")).unwrap();
    let (_gpu, rs) = crate::shell::dogfood::headless_rs();
    let tree = json!({"n": "Hero", "c": "Node2D", "p": ".", "k": [
        {"n": "Moves", "c": "AnimationPlayer", "p": "Moves", "k": []},
        {"n": "Body", "c": "Sprite2D", "p": "Body", "k": []},
        {"n": "Steps", "c": "AudioStreamPlayer", "p": "Steps", "k": []},
        {"n": "Ground", "c": "TileMapLayer", "p": "Ground", "k": []},
    ]});
    let anims = json!([{"n": "walk", "len": 1.2, "step": 0.1, "loop_mode": 1, "tracks": [
        {"p": "Body:position", "t": 0, "k": [0.0, 0.4, 0.8, 1.2], "kt": [1.0, 2.0, 1.0, 1.0],
         "s": ["Vector2(0, 0)", "Vector2(10, 4)", "Vector2(20, 0)", "Vector2(30, 4)"]},
        {"p": "Body:rotation", "t": 0, "k": [0.0, 0.6], "s": ["0.0", "1.5"], "kt": [1.0, 1.0]},
        {"p": "Steps", "t": 7, "k": [0.2, 0.8], "s": ["res://sfx/step.ogg", "res://sfx/step.ogg"], "kt": [1.0, 1.0]},
    ]}, {"n": "idle", "len": 2.0, "step": 0.1, "loop_mode": 0, "tracks": []}]);
    let buses = json!({"buses": [
        {"n": "Master", "db": 0.0, "mute": false, "solo": false, "send": "", "fx": []},
        {"n": "Music", "db": -6.0, "mute": false, "solo": true, "send": "Master", "fx": [{"c": "AudioEffectReverb", "on": true, "p": []}]},
        {"n": "Footsteps", "db": -12.0, "mute": true, "solo": false, "send": "Music", "fx": []},
    ]});
    let tiles = json!({"kind": "tilemap", "has_set": true, "source": 0, "tile": [16, 16], "cells": 42, "physics": 1, "patterns": 2,
        "sources": [{"id": 0, "kind": "atlas", "name": "ground.png"}], "texture": "res://ground.png", "grid": [8, 4],
        "terrain_sets": [{"mode": 0, "terrains": [{"name": "Grass", "color": [0.3, 0.6, 0.3]}]}]});
    for (name, tool, sel) in [
        ("tools_keys", Bottom::Anim, "Body"),
        ("tools_curves", Bottom::Anim, "Body"),
        ("tools_no_animation", Bottom::Anim, "Body"),
        ("tools_audio", Bottom::Audio, "Body"),
        ("tools_tiles", Bottom::Tiles, "Ground"),
        ("tools_tile_set", Bottom::Tiles, "Ground"),
    ] {
        for (width, size) in [("", (1600, 868)), ("_narrow", (1024, 668))] {
            let mut engine = engine_in(vec![project.clone()], Some(project.clone()), false);
            let path = "res://scenes/smithy.tscn".to_string();
            engine.xf.tabs = vec![path.clone()];
            engine.scene = Some(Scene { path, tree: tree.clone(), dirty: false, can_undo: false, can_redo: false, is3d: false });
            engine.xf.station = forge::Station::Stage;
            engine.sel = sel.into();
            if name != "tools_no_animation" {
                (engine.anims, engine.anim_for, engine.anim_cur) = (anims.clone(), "Moves".into(), "walk".into());
            }
            engine.xf.x.dope.curves = name == "tools_curves";
            engine.xf.x.dope.track = Some((0, sel.into()));
            engine.xf.ainfo = buses.clone();
            (engine.xf.tinfo, engine.xf.paint) = (tiles.clone(), tool == Bottom::Tiles);
            engine.xf.x.tiles.setup = name == "tools_tile_set";
            engine.open_tool(tool);
            whole_forge(&rs, &mut engine, size, &out.join(format!("{name}{width}.png")));
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn site_screenshots() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let out: PathBuf = PathBuf::from(&dir);
    let root: PathBuf = std::env::temp_dir().join("Games");
    let _ = std::fs::remove_dir_all(&root);
    let a: PathBuf = sample_project(&root, "Moth Garden", false);
    let b: PathBuf = sample_project(&root, "Lantern Court", true);
    let c: PathBuf = sample_project(&root, "Salt Harbor", false);
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut shared = Shared::default();
    let mut engine = engine_in(vec![a.clone(), b.clone(), c.clone()], None, true);
    png(&rs, &ctx, (1040, 620), &out.join("engine_start.png"), |ui| {
        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
        engine.ui(ui, &mut cx);
    });
    let frame = |ui: &mut egui::Ui, f: &mut dyn FnMut(&mut egui::Ui)| {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::FIELD).inner_margin(egui::Margin::same(24))).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| f(ui));
        });
    };
    let mut gfx = super::graphics::GfxUi { pick: Some(3), ..Default::default() };
    let aa = a.clone();
    png(&rs, &ctx, (1100, 760), &out.join("engine_graphics.png"), |ui| {
        frame(ui, &mut |ui| {
            super::graphics::ui(ui, &mut gfx, &aa);
        });
    });
    let mut web = super::web::WebUi::default();
    let mut o = super::web::load(&a);
    super::web::apply_intent(&mut o, "game");
    web.opts = Some(o);
    web.root = a.clone();
    let c2 = ctx.clone();
    let aw = a.clone();
    png(&rs, &ctx, (1100, 760), &out.join("engine_web.png"), |ui| {
        frame(ui, &mut |ui| {
            super::web::ui(ui, &mut web, &aw, &c2);
        });
    });
    let mut sel: HashSet<&'static str> = HashSet::new();
    for k in ["save", "narration", "events"] {
        sel.insert(k);
    }
    let _ = super::hub::install_kits(&a, &super::hub::with_deps(&sel));
    let mut eng3 = engine_in(vec![a.clone()], Some(a.clone()), false);
    eng3.open_hub();
    png(&rs, &ctx, (1100, 760), &out.join("engine_plugins.png"), |ui| {
        let c = ui.ctx().clone();
        eng3.hub_ui(&c, None);
    });
    let mut eng4 = engine_in(vec![a.clone()], Some(a.clone()), false);
    eng4.playing = true;
    eng4.open_tool(Bottom::Profiler);
    for i in 0..120 {
        let t = i as f32 * 0.1;
        eng4.xf.x.prof.push(super::profiler::Sample {
            render_cpu_ms: 0.0,
            render_gpu_ms: 0.0,
            fps: 59.0 - (i % 5) as f32 * 0.6,
            process_ms: 3.0 + ((i * 7) % 11) as f32 * 0.35,
            physics_ms: 1.2,
            draws: 300.0 + (i as f32 * 1.7),
            objects: 3800.0 + (i % 9) as f32 * 30.0,
            nodes: 820.0 + i as f32 * 2.0,
            memory_mb: 280.0 + i as f32 * 0.35,
            video_mb: 118.0,
            orphans: 0.0,
            pipes: [2.0, 40.0, 12.0, 3.0, if i > 70 { 5.0 } else { 0.0 }],
            pipes_new: if i == 80 { 3.0 } else { 0.0 },
            at: t,
        });
    }
    eng4.xf.x.prof.stalls.push(super::profiler::Stall { at: 8.0, new: [0.0, 2.0, 1.0, 0.0, 2.0], frame_ms: 41.0 });
    png(&rs, &ctx, (1100, 600), &out.join("engine_profiler.png"), |ui| {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::FIELD).inner_margin(egui::Margin::same(14))).show(ui, |ui| {
            eng4.profiler_panel(ui);
        });
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn engine_missing_screenshot() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let root: PathBuf = std::env::temp_dir().join("Games");
    let a: PathBuf = sample_project(&root, "Moth Garden", false);
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut shared = Shared::default();
    for (name, st) in [
        ("engine_missing_found", super::engine_dl::Dl::Found { ver: "0.22.0".into(), size: 52_000_000 }),
        ("engine_missing_failed", super::engine_dl::Dl::Failed("Could not reach the download page.".into())),
    ] {
        super::engine_dl::set(st);
        let mut engine = engine_in(vec![a.clone()], Some(a.clone()), false);
        engine.bin = None;
        png(&rs, &ctx, (1000, 600), &Path::new(&dir).join(format!("{name}.png")), |ui| {
            let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
            engine.ui(ui, &mut cx);
        });
    }
}
