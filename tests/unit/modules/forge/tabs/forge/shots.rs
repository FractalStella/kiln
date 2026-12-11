use super::*;
use crate::modules::Shared;
use egui_wgpu::wgpu;
use std::sync::Arc;

pub(crate) fn png(rs: &egui_wgpu::RenderState, ctx: &egui::Context, size: (u32, u32), path: &Path, mut draw: impl FnMut(&mut egui::Ui)) {
    let (width, height): (u32, u32) = size;
    let mut output: Option<egui::FullOutput> = None;
    for frame in 0..8 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width as f32, height as f32))),
            time: Some(frame as f64 * 0.033),
            ..Default::default()
        };
        let mut result: egui::FullOutput = ctx.run_ui(input, |ui| draw(ui));
        if frame < 7 {
            let mut renderer = rs.renderer.write();
            for (id, deltas) in &result.textures_delta.set {
                for delta in deltas.iter() {
                    renderer.update_texture(&rs.device, &rs.queue, *id, delta);
                }
            }
            result.textures_delta.clear();
        }
        output = Some(result);
    }
    let mut output: egui::FullOutput = output.unwrap();
    {
        let mut renderer = rs.renderer.write();
        for (id, deltas) in &output.textures_delta.set {
            for delta in deltas.iter() {
                renderer.update_texture(&rs.device, &rs.queue, *id, delta);
            }
        }
    }
    output.textures_delta.clear();
    let primitives = ctx.tessellate(output.shapes, 1.0);
    let descriptor = egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point: 1.0 };
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let texture = rs.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = rs.device.create_command_encoder(&Default::default());
    {
        let mut renderer = rs.renderer.write();
        renderer.update_buffers(&rs.device, &rs.queue, &mut encoder, &primitives, &descriptor);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        renderer.render(&mut pass.forget_lifetime(), &primitives, &descriptor);
    }
    let stride: u32 = (width * 4 + 255) & !255;
    let buffer = rs.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (stride * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    rs.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = rs.device.poll(wgpu::PollType::wait_indefinitely());
    let data = slice.get_mapped_range().unwrap();
    let mut pixels: Vec<u8> = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let row = &data[(y * stride) as usize..(y * stride + width * 4) as usize];
        for chunk in row.chunks(4) {
            pixels.extend_from_slice(&[chunk[2], chunk[1], chunk[0], 255]);
        }
    }
    image::save_buffer(path, &pixels, width, height, image::ExtendedColorType::Rgba8).unwrap();
}

fn sample_project(root: &Path, name: &str, three_d: bool) -> PathBuf {
    let dir: PathBuf = root.join(name);
    std::fs::create_dir_all(dir.join("scenes")).unwrap();
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    let class: &str = if three_d { "Node3D" } else { "Node2D" };
    std::fs::write(dir.join("project.godot"), format!("config_version=5\n[application]\nconfig/name=\"{name}\"\nrun/main_scene=\"res://scenes/smithy.tscn\"\n[display]\nwindow/size/viewport_width=1280\nwindow/size/viewport_height=720\n")).unwrap();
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
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::same(16))).show(
                ui,
                |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        super::web::ui(ui, &mut st, &a, &c2);
                    });
                },
            );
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
    std::fs::write(game.join("project.godot"), "config_version=5\n[application]\nconfig/name=\"Game\"\n").unwrap();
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
        let mut engine = engine_in(vec![], None, false);
        engine.xf.x.ep.doc_open = true;
        if let Some(t) = target {
            engine.xf.docs.go(t);
        }
        png(&rs, &ctx, (1100, 700), &Path::new(&dir).join(format!("{name}.png")), |ui| {
            let c = ui.ctx().clone();
            engine.docs_window(&c);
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
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::same(16))).show(
            ui,
            |ui| {
                super::graphics::ui(ui, &mut st, &a);
            },
        );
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
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::same(16))).show(
                ui,
                |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        super::projset::ui(ui, &mut st, &aa);
                    });
                },
            );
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
    engine.bottom = Bottom::Profiler;
    engine.show_bottom = true;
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
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::same(10))).show(
            ui,
            |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    engine.profiler_panel(ui);
                    ui.separator();
                    let mut acts = vec![];
                    engine.watches_panel(ui, &mut acts);
                });
            },
        );
    });
    for (name, tab) in [("settings", 0u8), ("settings_features", 2u8), ("settings_keys", 1u8)] {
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
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::same(12))).show(
            ui,
            |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| f(ui));
            },
        );
    };
    let mut engine = engine_in(vec![a.clone()], Some(a.clone()), false);
    png(&rs, &ctx, (900, 420), &out.join("console.png"), |ui| {
        frame(ui, &mut |ui| {
            let mut acts = vec![];
            engine.output_panel(ui, &mut acts);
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
    engine.xf.x.help_open = true;
    png(&rs, &ctx, (900, 700), &out.join("help.png"), |ui| {
        let c = ui.ctx().clone();
        engine.help_window(&c);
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
        ("code", forge::Station::Code, Bottom::Library),
    ] {
        let mut engine = engine_in(vec![a.clone()], Some(a.clone()), false);
        engine.xf.station = station;
        engine.bottom = bottom;
        engine.show_bottom = true;
        let _ = (&gpu, &mut shared);
        png(&rs, &ctx, (1400, 860), &out.join(format!("{name}.png")), |ui| {
            let mut acts = vec![];
            engine.xf.x.dock_area = ui.max_rect();
            engine.draw_left(ui, &mut acts);
            engine.draw_right(ui, &mut acts);
            engine.draw_bottom(ui, &mut acts);
            egui::CentralPanel::default().show(ui, |_| {});
        });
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
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::same(24))).show(
            ui,
            |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| f(ui));
            },
        );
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
    let _ = crate::ember::docs::blocking();
    let mut eng2 = engine_in(vec![], None, false);
    eng2.xf.x.ep.doc_open = true;
    eng2.xf.docs.go(crate::ember::docs::Target::Member("CharacterBody2D".into(), "move_and_slide".into()));
    png(&rs, &ctx, (1100, 700), &out.join("engine_reference.png"), |ui| {
        let c = ui.ctx().clone();
        eng2.docs_window(&c);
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
    eng4.bottom = Bottom::Profiler;
    eng4.show_bottom = true;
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
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::same(14))).show(
            ui,
            |ui| {
                eng4.profiler_panel(ui);
            },
        );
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
