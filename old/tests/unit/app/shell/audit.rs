use super::*;
use eframe::App;
fn setup() -> (egui::Context, egui_wgpu::RenderState, Shell, eframe::Frame) {
    unsafe {
        std::env::set_var("KILN_AUDIO", "off");
    }
    let (_, rs) = crate::test_support::gpu::headless();
    let ctx = egui::Context::default();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    crate::shell::audit_hook();
    let app = Shell::new(&cc, None, None, None, None, None);
    (ctx, rs, app, eframe::Frame::_new_kittest())
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn undo_gives_back_exactly_what_it_took() {
    let (_ctx, rs, mut app, _frame) = setup();
    let mut bad = vec![];
    let mut covered = vec![];
    for id in suite::ALL_TABS {
        let Some(i) = app.tabs.iter().position(|t| t.id() == *id) else { continue };
        if app.tabs[i].placeholder() {
            let g = app.gpu.clone();
            app.tabs[i] = make_tab(i, &g, &rs);
        }
        if !app.tabs[i].shell_undo() {
            continue;
        }
        let g = app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
        let tab = &mut app.tabs[i];
        tab.example(&mut cx);
        // Then the old test content too, as before the example methods were merged.
        tab.test_scenario(&mut cx);
        let first = tab.undo_entries(&mut cx);
        if first.is_empty() {
            continue;
        }
        covered.push(*id);
        tab.undo_restore(&first.iter().cloned().collect(), &mut cx);
        let second = tab.undo_entries(&mut cx);
        if canon_fingerprint(&first) != canon_fingerprint(&second) {
            for (n, b) in &first {
                match second.iter().find(|s| &s.0 == n) {
                    None => println!("UNDO lost {n}"),
                    Some(s) if &s.1 != b => println!(
                        "UNDO changed {n} {} -> {} {}",
                        b.len(),
                        s.1.len(),
                        String::from_utf8_lossy(&s.1).chars().take(300).collect::<String>()
                    ),
                    _ => {}
                }
            }
            println!("UNDO had {:?}", first.iter().map(|e| &e.0).collect::<Vec<_>>());
            bad.push(*id);
        }
    }
    println!("UNDO covered {covered:?}");
    println!("UNDO not exact in {bad:?}");
    assert!(bad.is_empty(), "restore changes the work in {bad:?}");
    assert!(covered.len() >= 5, "{covered:?}");
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn the_top_bar_undo_works_in_each_module() {
    let (ctx, _rs, mut app, mut frame) = setup();
    let mut when = 0.0;
    let mut bad = vec![];
    let mut frames = |app: &mut Shell, ctx: &egui::Context, n: usize| {
        for _ in 0..n {
            when += 0.5;
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
                time: Some(when),
                ..Default::default()
            };
            eframe::App::raw_input_hook(app, ctx, &mut input);
            let _ = crate::theme::run_headless(ctx, input, |ui| eframe::App::ui(app, ui, &mut frame));
        }
    };
    for (id, command) in [("tiles", "layer"), ("present", "new"), ("database", "row"), ("database", "col"), ("database", "sheet")] {
        let m = suite::module(id).unwrap();
        app.switch_to(Some(m));
        app.cur = app.tabs_of(m)[0];
        frames(&mut app, &ctx, 6);
        let work = |app: &mut Shell| {
            let g = app.gpu.clone();
            let i = app.cur;
            let rs = app.rs.clone();
            let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
            canon_fingerprint(&app.tabs[i].save_entries(&mut cx))
        };
        let before = work(&mut app);
        app.tabs[app.cur].run_command(command);
        frames(&mut app, &ctx, 6);
        let changed = work(&mut app);
        if changed == before {
            println!("UNDO-BAR {id} {command}: changed nothing");
            bad.push(format!("{id} {command} changed nothing"));
            continue;
        }
        app.undo_redo(&ctx, false);
        frames(&mut app, &ctx, 8);
        let undone = work(&mut app);
        app.undo_redo(&ctx, true);
        frames(&mut app, &ctx, 8);
        let redone = work(&mut app);
        println!("UNDO-BAR {id} {command}: undone {} redone {}", undone == before, redone == changed);
        if undone != before || redone != changed {
            bad.push(format!("{id} {command}"));
        }
    }
    if !bad.is_empty() {
        println!("UNDO-BAR failed: {bad:?}");
    }
    assert!(bad.is_empty(), "the shared Undo does not give the work back in {bad:?}");
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn every_module_with_undo_buttons_answers_them() {
    let (_ctx, _rs, mut app, _frame) = setup();
    let mut silent = vec![];
    let mut seen = 0;
    for m in suite::MODULES.iter().filter(|m| suite::built(m.id) && super::has_undo_buttons(m.id)) {
        app.switch_to(Some(m));
        for i in app.tabs_of(m) {
            seen += 1;
            if !(app.tabs[i].shell_undo() || app.tabs[i].undo_step(false)) {
                silent.push(app.tabs[i].id());
            }
        }
    }
    println!("UNDO-BAR {seen} module views checked, silent: {silent:?}");
    assert!(seen >= 10 && silent.is_empty(), "the Undo button does nothing in {silent:?}");
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn every_example_opens_with_its_work() {
    let (ctx, _rs, mut app, mut frame) = setup();
    let mut input = egui::RawInput::default();
    input.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0)));
    let mut bad = vec![];
    for id in app.example_ids() {
        let m = suite::module(id).unwrap();
        app.switch_to(Some(m));
        app.shared.reset();
        for _ in 0..2 {
            let _ = crate::theme::run_headless(&ctx, input.clone(), |ui| app.ui(ui, &mut frame));
        }
        app.open_example();
        for _ in 0..4 {
            let _ = crate::theme::run_headless(&ctx, input.clone(), |ui| app.ui(ui, &mut frame));
        }
        let (entries, _) = app.collect_entries();
        if !entries.iter().any(|(k, _)| k.contains('/') && !k.starts_with("shared/") && !k.starts_with("sounds/")) {
            bad.push(format!("{id}: came back empty"));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
struct Rng(u64);
impl Rng {
    fn n(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn r(&mut self, k: u64) -> u64 {
        self.n() % k.max(1)
    }
    fn f(&mut self, k: f32) -> f32 {
        (self.n() % 100000) as f32 / 100000.0 * k
    }
}
const KEYS: &[egui::Key] = {
    use egui::Key::*;
    &[
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z, Num0, Num1, Num2, Num3, Num4, Num7, Escape, Enter,
        Tab, Space, Delete, Backspace, ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Home, End, PageUp, PageDown, F1, F2, Slash, Equals,
        Minus, Plus,
    ]
};
/// A frame that asks to be drawn again costs twice the time, so a screen nobody touches must settle on one pass.
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn an_idle_screen_is_drawn_once() {
    let (ctx, rs, mut app, mut frame) = setup();
    let mut twice = std::collections::BTreeSet::new();
    let mut when = 0.0;
    for t in 0..app.tabs.len() {
        let id = app.tabs[t].id();
        let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)).filter(|m| suite::built(m.id) && !suite::hidden(m.id)) else {
            continue;
        };
        if id == "engine" {
            continue;
        }
        app.switch_to(Some(m));
        for filled in [false, true] {
            app.cur = t;
            if filled {
                let g = app.gpu.clone();
                let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
                let tab = &mut app.tabs[t];
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.example(&mut cx)));
            }
            for (width, height) in [(1024.0, 700.0), (1366.0, 768.0), (1600.0, 900.0), (1920.0, 1080.0)] {
                for n in 0..16 {
                    when += 0.1;
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
                        time: Some(when),
                        ..Default::default()
                    };
                    let out = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
                    // The first frames at a size measure what is new to them.
                    if n >= 10 && out.platform_output.num_completed_passes > 1 {
                        twice.insert(format!("{id} {width} (filled: {filled}): {:?}", out.platform_output.request_discard_reasons));
                    }
                }
            }
        }
    }
    assert!(twice.is_empty(), "drawn twice in every frame:\n{}", twice.into_iter().collect::<Vec<_>>().join("\n"));
}
#[test]
#[ignore = "needs KILN_MONKEY_FRAMES and KILN_MONKEY_SEED and KILN_MONKEY_STRICT and KILN_SHOT_TABS"]
fn monkey() {
    let frames: u64 = crate::dev_env("KILN_MONKEY_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
    let seed0: u64 = crate::dev_env("KILN_MONKEY_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let only = crate::dev_env("KILN_SHOT_TABS").ok();
    let (ctx, rs, mut app, mut frame) = setup();
    let mut seen = std::collections::HashSet::new();
    let mut total = 0;
    let sizes = [(1600.0f32, 900.0f32), (1280.0, 720.0), (800.0, 500.0), (320.0, 240.0)];
    let mut when = 100.0f64;
    for t in 0..app.tabs.len() {
        let id = app.tabs[t].id();
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == id)) {
            continue;
        }
        println!("MONKEY {id}");
        app.cur = t;
        {
            let g = app.gpu.clone();
            let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
            let tb = &mut app.tabs[t];
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tb.example(&mut cx)));
        }
        if id == "rig2d" {
            let dir = std::env::temp_dir().join(format!("kiln_monkey_{}", std::process::id()));
            let _ = std::fs::create_dir_all(&dir);
            let mut idle = |app: &mut Shell, n: usize| {
                for _ in 0..n {
                    when += 0.03;
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
                        time: Some(when),
                        ..Default::default()
                    };
                    let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            for n in 0..3u8 {
                let p = dir.join(format!("layer{n}.png"));
                let px: Vec<u8> = (0..128 * 128)
                    .flat_map(|i: u32| [(i % 251) as u8, n * 90, 120, if (i % 128) > 20 && (i / 128) > 20 { 255 } else { 0 }])
                    .collect();
                image::save_buffer(&p, &px, 128, 128, image::ExtendedColorType::Rgba8).unwrap();
                app.open_path(p);
                idle(&mut app, 80);
            }
            let _ = std::fs::remove_dir_all(&dir);
            println!("rig open: {}", app.tabs[t].loaded());
        }
        let mut trace = 0xcbf29ce484222325u64;
        let mut rng = Rng(seed0.wrapping_mul(0x9E3779B97F4A7C15) ^ (t as u64 + 1));
        let (mut pos, mut down) = (egui::pos2(800.0, 450.0), false);
        let mut queue: std::collections::VecDeque<Vec<egui::Event>> = Default::default();
        let mut last = String::new();
        for f in 0..frames {
            let size = sizes[((f / 400) % 4) as usize];
            let mut ev = vec![];
            let mods = egui::Modifiers { shift: rng.r(6) == 0, ctrl: rng.r(8) == 0, command: false, alt: rng.r(12) == 0, mac_cmd: false };
            if let Some(q) = queue.pop_front() {
                ev = q;
            } else {
                match rng.r(16) {
                    12..=15 => {
                        let mut rects: Vec<(egui::Rect, egui::Id)> = ctx.viewport(|v| {
                            v.prev_pass
                                .widgets
                                .layers()
                                .flat_map(|(_, w)| w.iter())
                                .filter(|w| w.sense.senses_click() || w.sense.senses_drag())
                                .map(|w| (w.interact_rect, w.id))
                                .collect()
                        });
                        rects.sort_by(|a, b| {
                            let key = |r: &egui::Rect| [r.min.y, r.min.x, r.max.y, r.max.x];
                            key(&a.0)
                                .iter()
                                .zip(key(&b.0).iter())
                                .map(|(x, y)| x.total_cmp(y))
                                .find(|o| o.is_ne())
                                .unwrap_or_else(|| a.1.value().cmp(&b.1.value()))
                        });
                        if !rects.is_empty() {
                            let (r, wid) = rects[rng.r(rects.len() as u64) as usize];
                            last = ctx.viewport(|v| v.prev_pass.widgets.info(wid).map(|i| format!("{:?}", i.label))).unwrap_or_default();
                            pos = r.center();
                            let button = if rng.r(9) == 0 { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                            ev.push(egui::Event::PointerMoved(pos));
                            ev.push(egui::Event::PointerButton { pos, button, pressed: true, modifiers: mods });
                            if rng.r(3) == 0 {
                                let to = pos + egui::vec2(rng.f(200.0) - 100.0, rng.f(200.0) - 100.0);
                                queue.push_back(vec![egui::Event::PointerMoved(pos + (to - pos) * 0.5)]);
                                queue.push_back(vec![egui::Event::PointerMoved(to)]);
                                queue.push_back(vec![egui::Event::PointerButton { pos: to, button, pressed: false, modifiers: mods }]);
                                pos = to;
                            } else {
                                queue.push_back(vec![egui::Event::PointerButton { pos, button, pressed: false, modifiers: mods }]);
                            }
                            down = false;
                        }
                    }
                    0..=3 => {
                        pos = egui::pos2(rng.f(size.0), rng.f(size.1));
                        ev.push(egui::Event::PointerMoved(pos));
                    }
                    4 | 5 => {
                        pos += egui::vec2(rng.f(80.0) - 40.0, rng.f(80.0) - 40.0);
                        ev.push(egui::Event::PointerMoved(pos));
                    }
                    6 | 7 => {
                        down = !down;
                        let button = match rng.r(10) {
                            0 => egui::PointerButton::Secondary,
                            1 => egui::PointerButton::Middle,
                            _ => egui::PointerButton::Primary,
                        };
                        ev.push(egui::Event::PointerButton { pos, button, pressed: down, modifiers: mods });
                    }
                    8 => ev.push(egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        source: egui::MouseWheelSource::Unknown,
                        delta: egui::vec2(0.0, rng.f(6.0) - 3.0),
                        phase: egui::TouchPhase::Move,
                        modifiers: mods,
                    }),
                    9 | 10 => {
                        let key = KEYS[rng.r(KEYS.len() as u64) as usize];
                        ev.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods });
                        ev.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods });
                    }
                    _ => ev.push(egui::Event::Text(
                        ["a", "0", "-1", "9999999", "é", "🔥", "\\", "\"", "1e9", "NaN"][rng.r(10) as usize].to_string(),
                    )),
                }
            }
            when += 0.033;
            app.cur = if rng.r(40) == 0 { app.cur } else { t };
            app.unsaved = None;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0, size.1))),
                time: Some(when),
                events: ev,
                ..Default::default()
            };
            let evs = format!("{:?}", input.events);
            for b in evs.bytes() {
                trace = (trace ^ b as u64).wrapping_mul(0x100000001b3);
            }
            let t0 = Instant::now();
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
            }));
            let ms = t0.elapsed().as_millis();
            if ms > 400 {
                println!("SLOW {id} frame {f}: {ms} ms after {last} / {evs}");
            }
            let msg = if run.is_err() {
                Some(("SHELL".to_string(), LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default()))
            } else {
                app.crashed.take().map(|c| (app.tabs[c.0].id().to_string(), c.1))
            };
            if let Some((who, m)) = msg {
                total += 1;
                let key = m.lines().take(7).collect::<Vec<_>>().join(" | ");
                if seen.insert(key.clone()) {
                    println!("CRASH {who} frame {f} after {last}: {key}");
                }
                let i = app.tabs.iter().position(|x| x.id() == who).unwrap_or(t);
                app.tabs[i] = make_tab(i, &app.gpu, &rs);
            }
            if crate::dev_env("KILN_MONKEY_STRICT").is_ok() && total > 0 {
                break;
            }
        }
        println!("MONKEY TRACE {id} {trace:016x}");
    }
    println!("MONKEY DONE crashes {total} unique {}", seen.len());
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn hostile_files() {
    let (ctx, rs, mut app, mut frame) = setup();
    let dir = std::env::temp_dir().join(format!("kiln_hostile_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for t in 0..app.tabs.len() {
        let g = app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
        let tb = &mut app.tabs[t];
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tb.example(&mut cx)));
    }
    let mut good = None;
    {
        let mut cx_entries = app.collect_entries();
        cx_entries.0.extend(encode_shared(cx_entries.1));
        let p = dir.join("good.kiln");
        project::save_doc(&p, &cx_entries.0).unwrap();
        good = std::fs::read(&p).ok().or(good);
    }
    let good = good.unwrap();
    let mut cases: Vec<(String, Vec<u8>)> = vec![
        ("empty.kiln".into(), vec![]),
        ("junk.kiln".into(), vec![0x55; 4096]),
        ("half.kiln".into(), good[..good.len() / 2].to_vec()),
        ("x.png".into(), vec![0x89, b'P', b'N', b'G', 0, 0, 0]),
        ("x.psd".into(), b"8BPS\0\0junk".to_vec()),
        ("x.clip".into(), b"CSFCHUNKjunk".to_vec()),
        ("x.glb".into(), b"glTF\x02\0\0\0junkjunk".to_vec()),
        ("x.gltf".into(), b"{not json".to_vec()),
        ("x.wav".into(), b"RIFFjunk".to_vec()),
        ("x.mp3".into(), vec![0xff; 100]),
        ("x.inkjson".into(), b"{}".to_vec()),
        ("x.mid".into(), b"MThd".to_vec()),
        ("x.gdshader".into(), vec![0xff, 0xfe, 0x00]),
        ("x.tres".into(), vec![0; 10]),
    ];
    {
        let entries = project::load_doc(&dir.join("good.kiln")).unwrap();
        let names: Vec<String> = entries.keys().cloned().collect();
        for n in names.iter().take(400) {
            for mode in 0..3 {
                let mut e: Vec<(String, Vec<u8>)> = entries.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                for x in e.iter_mut() {
                    if x.0 == *n {
                        x.1 = match mode {
                            0 => b"{\"nonsense\": [1, 2".to_vec(),
                            1 => x.1[..x.1.len() / 2].to_vec(),
                            _ => {
                                let mut v = x.1.clone();
                                let l = v.len();
                                for i in (0..l).step_by(l / 40 + 1) {
                                    v[i] ^= 0x5a;
                                }
                                v
                            }
                        };
                    }
                }
                let p = dir.join(format!("bad{mode}_{}.kiln", n.replace('/', "_")));
                project::save_doc(&p, &e).unwrap();
                cases.push((p.file_name().unwrap().to_string_lossy().to_string(), std::fs::read(&p).unwrap()));
            }
        }
    }
    println!("HOSTILE {} cases", cases.len());
    for (n, b) in cases {
        let p = dir.join(&n);
        std::fs::write(&p, &b).unwrap();
        app.project_path = None;
        app.reset_scope();
        app.shared.reset();
        *crate::sfx::bank() = Default::default();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if n.ends_with(".kiln") {
                app.open_project(&p, true);
            } else {
                app.open_path(p.clone());
            }
            for f in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                    time: Some(f as f64 * 0.03),
                    ..Default::default()
                };
                let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
            }
        }));
        if r.is_err() {
            println!(
                "HOSTILE CRASH {n}: {}",
                LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default().lines().next().unwrap_or("")
            );
        }
        if n.starts_with("bad") && !n.contains("kiln.json") && app.project_path.is_some() {
            println!("HOSTILE SILENT {n}");
        }
        if let Some(m) = LAST_PANIC.lock().ok().and_then(|mut g| g.take()) {
            println!("HOSTILE PANIC {}: {}", n.split('_').next().unwrap_or(""), m.lines().take(2).collect::<Vec<_>>().join(" | "));
        }
        if let Some(c) = app.crashed.take() {
            println!("HOSTILE TAB CRASH {n} in {}: {}", app.tabs[c.0].id(), c.1.lines().next().unwrap_or(""));
            app.tabs[c.0] = make_tab(c.0, &app.gpu, &app.rs);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("HOSTILE DONE");
}
#[test]
fn opening_a_second_file_keeps_its_own_pictures() {
    let (ctx, _rs, mut app, mut frame) = setup();
    let dir = std::env::temp_dir().join(format!("kiln_clash_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let m = suite::module("paint").unwrap();
    app.switch_to(Some(m));
    app.open.retain(|o| o.id == "paint");
    let input =
        egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() };
    let mut make = |app: &mut Shell, colour: u8, name: &str| -> std::path::PathBuf {
        app.reset_scope();
        app.shared.reset();
        let id = app.shared.add_texture(name, 4, 4, vec![colour; 64]);
        app.shared.request_focus(id);
        app.shared.sync_events();
        app.project_path = None;
        for _ in 0..3 {
            let _ = crate::theme::run_headless(&ctx, input.clone(), |ui| app.ui(ui, &mut frame));
        }
        let path = dir.join(format!("{name}.kpaint"));
        app.quiet_save = true;
        assert!(app.save_to(path.clone()));
        path
    };
    let first = make(&mut app, 40, "grass");
    let second = make(&mut app, 200, "stone");
    for (path, colour, name) in [(&first, 40u8, "grass"), (&second, 200, "stone"), (&first, 40, "grass")] {
        assert!(app.open_project(path, true), "{name} did not open");
        let held = app.shared.textures.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("{name} lost its picture"));
        assert!(held.rgba.iter().all(|v| *v == colour), "{name} shows another file's picture");
        assert_eq!(app.shared.textures.len(), 1, "{name} kept the previous file's canvases");
        assert_eq!(app.project_path.as_deref(), Some(path.as_path()));
    }
    // Saving what was opened second writes its own canvas only.
    assert!(app.open_project(&second, true));
    app.quiet_save = true;
    assert!(app.save_to(second.clone()));
    let saved = crate::project::pack::load(&second).expect("the saved file").entries;
    let list: serde_json::Value = serde_json::from_slice(&saved["shared.json"]).expect("its textures");
    assert_eq!(list["textures"].as_array().map(Vec::len), Some(1), "the save took another file's canvases");
    // Back to the first, for the other module to keep it beside the second.
    assert!(app.open_project(&first, true));
    let before = app.current_fp(true);
    let id = app.shared.add_texture("other", 4, 4, vec![8; 64]);
    assert_eq!(app.current_fp(true), before, "another module's picture is no work of this file");
    app.shared.remove_texture(id);
    let id = app.shared.add_texture("new", 4, 4, vec![9; 64]);
    app.shared.request_focus(id);
    let _ = crate::theme::run_headless(&ctx, input.clone(), |ui| app.ui(ui, &mut frame));
    assert_ne!(app.current_fp(true), before, "an added texture must count as unsaved work");
    app.open.push(suite::module("model").unwrap());
    assert!(app.open_project(&second, true), "the second file did not open beside another module");
    for (colour, name) in [(40u8, "grass"), (200, "stone")] {
        assert!(
            app.shared.textures.iter().any(|t| t.name == name && t.rgba.iter().all(|v| *v == colour)),
            "{name} is missing with two modules open"
        );
    }
    let mut numbers: Vec<u32> = app.shared.textures.iter().map(|t| t.id).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), app.shared.textures.len(), "two pictures share a number");
    // What stays for the other module is no canvas of this file.
    app.quiet_save = true;
    assert!(app.save_to(second.clone()));
    let saved = crate::project::pack::load(&second).expect("the saved file").entries;
    let list: serde_json::Value = serde_json::from_slice(&saved["shared.json"]).expect("its textures");
    assert_eq!(list["textures"].as_array().map(Vec::len), Some(1), "the save took the other file's canvas");
    assert_eq!(app.project_path.as_deref(), Some(second.as_path()));
    let _ = std::fs::remove_dir_all(dir);
}
#[test]
fn an_autosave_keeps_the_canvases_of_a_second_paint() {
    let (ctx, _rs, mut app, mut frame) = setup();
    let paint = suite::module("paint").unwrap();
    let input =
        egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() };
    app.switch_to(Some(paint));
    for (colour, name) in [(40u8, "grass"), (200, "stone")] {
        if name == "stone" {
            app.new_instance(paint);
        }
        let id = app.shared.add_texture(name, 4, 4, vec![colour; 64]);
        app.shared.request_focus(id);
        for _ in 0..3 {
            let _ = crate::theme::run_headless(&ctx, input.clone(), |ui| app.ui(ui, &mut frame));
        }
    }
    let (_, pictures, _) = app.autosave_entries();
    assert_eq!(pictures.len(), 2, "a canvas is missing from the autosave");
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn command_search_opens_in_any_window_size() {
    let (ctx, _rs, mut app, mut frame) = setup();
    let m = suite::module("paint").unwrap();
    app.switch_to(Some(m));
    let mut when = 1.0f64;
    let mut crashed: Vec<String> = vec![];
    for width in [160.0f32, 240.0, 320.0, 520.0, 1280.0] {
        for step in 0..60 {
            let height = 60.0 + step as f32 * 8.0;
            for round in 0..4 {
                when += 0.05;
                let events = if round == 0 {
                    vec![egui::Event::Key {
                        key: egui::Key::K,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::COMMAND,
                    }]
                } else {
                    vec![]
                };
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
                    time: Some(when),
                    events,
                    ..Default::default()
                };
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
                }));
                if ran.is_err() {
                    crashed.push(format!("{width}x{height}: {}", LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default()));
                    break;
                }
            }
            if crashed.is_empty() {
                assert!(app.palette.is_some(), "the search did not open at {width}x{height}");
                let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
                let edge = (width + (width - 40.0).clamp(160.0, 480.0).min(width)) * 0.5;
                'grab: for back in [2.0f32, 6.0, 10.0, 14.0, 20.0] {
                    for spot in 0..24 {
                        let from = egui::pos2(edge - back, height * spot as f32 / 24.0 + 2.0);
                        let to = from + egui::vec2(0.0, 25.0);
                        let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        };
                        let typed = vec![egui::Event::Text("zzzzqqqq".into()), egui::Event::PointerMoved(from + egui::vec2(0.0, 1.0))];
                        for events in [
                            vec![egui::Event::PointerMoved(from)],
                            vec![button(from, true)],
                            typed,
                            vec![egui::Event::PointerMoved(to)],
                            vec![],
                            vec![button(to, false)],
                            std::iter::repeat_n(
                                egui::Event::Key {
                                    key: egui::Key::Backspace,
                                    physical_key: None,
                                    pressed: true,
                                    repeat: false,
                                    modifiers: egui::Modifiers::NONE,
                                },
                                8,
                            )
                            .collect(),
                            vec![],
                        ] {
                            if app.palette.is_none() {
                                break 'grab;
                            }
                            when += 0.05;
                            let held = events.iter().any(|e| matches!(e, egui::Event::PointerMoved(at) if *at == to));
                            let screen = if held {
                                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, (from.y - 20.0).max(40.0)))
                            } else {
                                area
                            };
                            let input = egui::RawInput { screen_rect: Some(screen), time: Some(when), events, ..Default::default() };
                            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
                            }));
                            if ran.is_err() {
                                crashed.push(format!(
                                    "{width}x{height} dragging at {from:?}: {}",
                                    LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default()
                                ));
                                break 'grab;
                            }
                        }
                    }
                }
            }
            if !crashed.is_empty() {
                break;
            }
            app.palette = None;
        }
        if !crashed.is_empty() {
            break;
        }
    }
    assert!(crashed.is_empty(), "{}", crashed.join("\n"));
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn small_click_targets() {
    let (ctx, rs, mut app, mut frame) = setup();
    ctx.enable_accesskit();
    let mut report: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    for t in 0..app.tabs.len() {
        let id = app.tabs[t].id();
        if id == "engine" {
            continue;
        }
        if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)) {
            app.switch_to(Some(m));
        }
        app.cur = t;
        for stage in 0..2 {
            if stage == 1 {
                let g = app.gpu.clone();
                let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
                let tab = &mut app.tabs[t];
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.example(&mut cx)));
            }
            let mut last = None;
            for f in 0..5 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 850.0))),
                    time: Some((stage * 10 + f) as f64 * 0.05),
                    ..Default::default()
                };
                last = Some(crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)));
            }
            let Some(update) = last.and_then(|o| o.platform_output.accesskit_update) else { continue };
            for (_, node) in &update.nodes {
                if !matches!(
                    node.role(),
                    egui::accesskit::Role::Button
                        | egui::accesskit::Role::CheckBox
                        | egui::accesskit::Role::RadioButton
                        | egui::accesskit::Role::Tab
                ) {
                    continue;
                }
                let Some(b) = node.bounds() else { continue };
                let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
                if w <= 0.5 || h <= 0.5 || b.y0 < 80.0 || (w >= 15.5 && h >= 15.5) {
                    continue;
                }
                report.entry(id.to_string()).or_default().insert(format!("{w:.0}x{h:.0} {:?}", node.label().unwrap_or("(no name)")));
            }
        }
    }
    for (id, list) in &report {
        println!("SMALL {id} ({}): {}", list.len(), list.iter().take(8).cloned().collect::<Vec<_>>().join(", "));
    }
    println!("SMALL DONE");
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn project_round_trip() {
    let (ctx, rs, mut app, mut frame) = setup();
    let dir = std::env::temp_dir().join(format!("kiln_rt_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for t in 0..app.tabs.len() {
        let g = app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
        let tb = &mut app.tabs[t];
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tb.example(&mut cx)));
    }
    for f in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
            time: Some(f as f64 * 0.03),
            ..Default::default()
        };
        let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
    }
    let snapshot = |app: &mut Shell| -> Vec<(String, Vec<u8>)> {
        let (mut e, t) = app.collect_entries();
        e.extend(encode_shared(t));
        e.sort_by(|a, b| a.0.cmp(&b.0));
        e
    };
    let a = snapshot(&mut app);
    let p = dir.join("rt.kiln");
    project::save_doc(&p, &a).unwrap();
    assert!(app.open_project(&p, true));
    for f in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
            time: Some(f as f64 * 0.03),
            ..Default::default()
        };
        let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
    }
    let b = snapshot(&mut app);
    let (ma, mb): (HashMap<_, _>, HashMap<_, _>) = (a.iter().cloned().collect(), b.iter().cloned().collect());
    println!("ROUNDTRIP {} entries", a.len());
    for k in ma.keys() {
        match mb.get(k) {
            None => println!("LOST {k}"),
            Some(v)
                if *v != ma[k]
                    && serde_json::from_slice::<serde_json::Value>(v)
                        .ok()
                        .is_some_and(|x| serde_json::from_slice::<serde_json::Value>(&ma[k]).ok().is_some_and(|y| x == y)) => {}
            Some(v) if *v != ma[k] => {
                let i = v.iter().zip(ma[k].iter()).position(|(x, y)| x != y).unwrap_or(0);
                let w = |b: &[u8]| String::from_utf8_lossy(&b[i.saturating_sub(60)..(i + 60).min(b.len())]).to_string();
                println!("CHANGED {k} ({} -> {} bytes)\n  A {}\n  B {}", ma[k].len(), v.len(), w(&ma[k]), w(v));
            }
            _ => {}
        }
    }
    for k in mb.keys() {
        if !ma.contains_key(k) {
            println!("NEW {k}");
        }
    }
    println!("ROUNDTRIP DONE");
    let _ = std::fs::remove_dir_all(&dir);
}
/// Screens that still fill more than one button, and how many: the module's own task of the UI plan brings it to one.
/// A count may only go down.
const MORE_THAN_ONE_MAIN: &[(&str, usize)] = &[];

/// The filled orange buttons in `shape` that show inside `clip`.
fn main_buttons(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<egui::Rect>) {
    match shape {
        egui::Shape::Vec(all) => all.iter().for_each(|s| main_buttons(s, clip, out)),
        egui::Shape::Rect(r) if r.fill == crate::theme::ACCENT_FILL => {
            let seen = r.rect.intersect(clip);
            if seen.width() >= 20.0 && seen.height() >= 16.0 {
                out.push(r.rect);
            }
        }
        _ => {}
    }
}

#[test]
fn one_filled_button_per_screen() {
    let _turn = crate::test_support::whole_app_turn();
    let (ctx, rs, mut app, mut frame) = setup();
    let mut wrong = vec![];
    let mut when = 0.0;
    for m in suite::MODULES.iter().filter(|m| suite::built(m.id) && m.id != "engine") {
        app.switch_to(Some(m));
        for t in app.tabs_of(m) {
            let id = app.tabs[t].id();
            for stage in ["empty", "example"] {
                if stage == "example" {
                    let g = app.gpu.clone();
                    let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
                    let tab = &mut app.tabs[t];
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.example(&mut cx)));
                }
                let mut seen = vec![];
                for _ in 0..3 {
                    when += 0.4;
                    app.cur = t;
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
                        time: Some(when),
                        ..Default::default()
                    };
                    let out = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
                    seen.clear();
                    out.shapes.iter().for_each(|c| main_buttons(&c.shape, c.clip_rect, &mut seen));
                }
                let max = MORE_THAN_ONE_MAIN.iter().find(|x| x.0 == id).map_or(1, |x| x.1);
                if seen.len() > max {
                    wrong.push(format!("{id} ({stage}): {} filled buttons, at {seen:?}", seen.len()));
                }
            }
        }
    }
    // The app's own panic hook keeps the message out of the test output, so it is printed first.
    println!("{}", wrong.join("\n"));
    assert!(wrong.is_empty(), "one filled button per screen (docs/design.md):\n{}", wrong.join("\n"));
}

#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn top_bar_and_text_size_hold_on_every_screen() {
    let (ctx, rs, mut app, mut frame) = setup();
    let mut small = std::collections::BTreeSet::new();
    let mut clash = std::collections::BTreeSet::new();
    let mut when = 0.0;
    for t in 0..app.tabs.len() {
        let id = app.tabs[t].id();
        if id == "engine" {
            continue;
        }
        if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)) {
            app.switch_to(Some(m));
        }
        app.cur = t;
        for stage in 0..2 {
            if stage == 1 {
                let g = app.gpu.clone();
                let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
                let tab = &mut app.tabs[t];
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.example(&mut cx)));
            }
            for width in [900.0, 1100.0, 1366.0, 1920.0] {
                let mut out = None;
                for _ in 0..4 {
                    when += 0.4;
                    app.cur = t;
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0))),
                        time: Some(when),
                        ..Default::default()
                    };
                    out = Some(crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)));
                }
                let Some(out) = out else { continue };
                if !["mind", "present", "scenes"].contains(&id) {
                    for line in crate::theme::small_text(&out, 9.95) {
                        // Scribe's page numbers are print on its page, at the page's own zoom.
                        let number = line.split('"').nth(1).is_some_and(|t| t.chars().all(|c| c.is_ascii_digit()));
                        if id == "scribe" && number {
                            continue;
                        }
                        small.insert(format!("{id} {width}: {line}"));
                    }
                }
                let top = egui::FullOutput {
                    shapes: out.shapes.iter().filter(|c| c.shape.visual_bounding_rect().max.y < 78.0).cloned().collect(),
                    ..Default::default()
                };
                for line in crate::theme::text_overlaps(&top) {
                    clash.insert(format!("{id} {width}: {line}"));
                }
            }
        }
    }
    for line in small.iter().take(60) {
        println!("TINY {line}");
    }
    for line in clash.iter().take(60) {
        println!("CLASH {line}");
    }
    assert!(small.is_empty() && clash.is_empty(), "{} small texts, {} top bar overlaps", small.len(), clash.len());
}
/// UI plan 3.1: Search, Settings, Team and Help stand at the same place in every module with an Export, saved or not.
/// Without one (Code, Home) they stand at the end of the bar, which has no holes (owner, 2026-12-27).
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn the_top_bar_is_the_same_in_every_module() {
    let (ctx, _rs, mut app, mut frame) = setup();
    ctx.enable_accesskit();
    let mut when = 0.0;
    let mut first: Option<(String, Vec<(String, egui::Rect)>)> = None;
    for id in ["paint", "model", "level", "board", "notes"] {
        let Some(m) = suite::module(id).filter(|m| suite::built(m.id)) else { continue };
        for dirty in [false, true] {
            app.switch_to(Some(m));
            let mut out = None;
            for _ in 0..4 {
                when += 0.1;
                app.dirty_shown = dirty;
                app.dirty_at = Instant::now();
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
                    time: Some(when),
                    ..Default::default()
                };
                out = Some(crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame)));
            }
            let nodes = out.and_then(|o| o.platform_output.accesskit_update).map(|u| u.nodes).unwrap_or_default();
            let fixed = ["Search Kiln", "Settings:", "Team", "Shortcuts and tips"];
            let mut places = vec![];
            for (_, node) in &nodes {
                let (Some(label), Some(b)) = (node.label(), node.bounds()) else { continue };
                if b.y1 > f64::from(theme::size::TOP_BAR) {
                    continue;
                }
                if let Some(name) = fixed.iter().find(|f| label.starts_with(**f)) {
                    let min = egui::pos2(b.x0 as f32, b.y0 as f32);
                    places.push((name.to_string(), egui::Rect::from_min_max(min, egui::pos2(b.x1 as f32, b.y1 as f32))));
                }
            }
            places.sort_by(|a, b| a.0.cmp(&b.0));
            assert_eq!(places.len(), fixed.len(), "{id}: {places:?}");
            match &first {
                None => first = Some((id.to_string(), places)),
                Some((other, seen)) => assert_eq!(seen, &places, "{id} (unsaved: {dirty}) against {other}"),
            }
        }
    }
    assert!(first.is_some());
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn lists_that_shrink_to_nothing_never_crash() {
    let (ctx, rs, mut app, mut frame) = setup();
    ctx.enable_accesskit();
    let mut when = 0.0;
    let mut typed_into = 0usize;
    let mut crashes = vec![];
    for t in 0..app.tabs.len() {
        let id = app.tabs[t].id();
        if id == "engine" {
            continue;
        }
        if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)) {
            app.switch_to(Some(m));
        }
        {
            let g = app.gpu.clone();
            let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
            let tab = &mut app.tabs[t];
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.example(&mut cx)));
        }
        for size in [egui::vec2(520.0, 380.0), egui::vec2(900.0, 560.0)] {
            let mut step = |app: &mut Shell, events: Vec<egui::Event>| {
                when += 0.3;
                app.cur = t;
                app.unsaved = None;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    time: Some(when),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
                out.textures_delta.clear();
                out
            };
            let mut fields = vec![];
            for _ in 0..3 {
                let out = step(&mut app, vec![]);
                if let Some(update) = out.platform_output.accesskit_update {
                    fields = update
                        .nodes
                        .iter()
                        .filter(|(_, n)| matches!(n.role(), egui::accesskit::Role::TextInput))
                        .filter_map(|(_, n)| n.bounds())
                        .map(|b| egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))
                        .filter(|p| egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains(*p))
                        .collect();
                }
            }
            for at in fields.into_iter().take(12) {
                let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let press = |pressed| egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    };
                    step(&mut app, vec![egui::Event::PointerMoved(at), press(true)]);
                    step(&mut app, vec![press(false)]);
                    let key =
                        |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
                    for text in ["z", "zzzzzzzzqqq"] {
                        step(&mut app, vec![egui::Event::Text(text.into())]);
                        step(&mut app, vec![key(egui::Key::ArrowDown)]);
                        step(&mut app, vec![key(egui::Key::ArrowDown), key(egui::Key::ArrowUp)]);
                    }
                    for _ in 0..12 {
                        step(&mut app, vec![key(egui::Key::Backspace)]);
                    }
                    step(&mut app, vec![egui::Event::Text("a".into())]);
                    step(&mut app, vec![key(egui::Key::Escape)]);
                    step(&mut app, vec![]);
                }));
                typed_into += 1;
                if run.is_err() {
                    crashes.push(format!(
                        "{id} {size:?} at {at:?}: {}",
                        LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default()
                    ));
                }
                if let Some(c) = app.crashed.take() {
                    crashes.push(format!("{id} {size:?} at {at:?}: {}", c.1.lines().take(3).collect::<Vec<_>>().join(" | ")));
                    app.tabs[c.0] = make_tab(c.0, &app.gpu, &rs);
                }
            }
        }
    }
    println!("SHRINK typed into {typed_into} text fields");
    assert!(typed_into > 40, "only {typed_into} text fields were found");
    assert!(crashes.is_empty(), "{}", crashes.join("\n"));
}
#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_what_modules_export_on_save_loads_in_a_real_game() {
    let Ok(engine) = std::env::var("KILN_GODOT") else { return };
    let (_ctx, rs, mut app, _frame) = setup();
    let game = std::env::temp_dir().join(format!("kiln_export_load_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&game);
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"loads\"\n").unwrap();
    let mut open_here = crate::workspace::Workspace::default();
    open_here.current = Some(game.clone());
    crate::workspace::announce(&open_here);
    let mut empty = vec![];
    for id in ["particles", "tiles", "model", "level", "wavedit", "paint", "vector", "shaders", "font"] {
        let Some(i) = app.tabs.iter().position(|t| t.id() == id) else { continue };
        if app.tabs[i].placeholder() {
            app.tabs[i] = make_tab(i, &app.gpu, &rs);
        }
        // A module in suite::HIDDEN that needs its module built (Shaders) stays a placeholder: it exports nothing to check.
        if app.tabs[i].placeholder() {
            println!("SKIPPED {id}: its module is hidden, so the tab is not built");
            continue;
        }
        let gpu = app.gpu.clone();
        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut app.shared, dt: 0.016 };
        app.tabs[i].example(&mut cx);
        if app.tabs[i].forge_files("proof", &mut cx).is_empty() {
            app.tabs[i].test_scenario(&mut cx);
        }
        let files = app.tabs[i].forge_files("proof", &mut cx);
        let mut files = crate::auto_export::ForgeFile::expand(files).unwrap_or_else(|e| panic!("{id}: {e}"));
        let mut written = 0;
        for file in &mut files {
            file.make();
            if file.bytes.is_empty() {
                continue;
            }
            let res = crate::auto_export::res_dir(&game, &game, file.kind);
            let to = game.join(res.trim_start_matches("res:").trim_start_matches('/')).join(&file.name);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::write(to, &file.bytes).unwrap();
            written += 1;
        }
        if written == 0 {
            empty.push(id);
        }
    }
    std::fs::write(
        game.join("check.gd"),
        "extends SceneTree\n\nfunc _init() -> void:\n\tvar seen := _walk(\"res://assets\")\n\tprint(\"CHECKED \", seen)\n\tquit()\n\nfunc _walk(folder: String) -> int:\n\tvar count := 0\n\tfor name in DirAccess.get_files_at(folder):\n\t\tvar path := folder.path_join(name)\n\t\tif name.get_extension() in [\"png\", \"svg\", \"gltf\", \"glb\", \"tscn\", \"tres\", \"wav\", \"ogg\", \"gd\", \"gdshader\", \"ttf\", \"otf\", \"fnt\"]:\n\t\t\tcount += 1\n\t\t\tvar thing: Resource = load(path)\n\t\t\tif thing == null:\n\t\t\t\tprint(\"UNLOADABLE \", path)\n\t\t\telif thing is PackedScene:\n\t\t\t\tvar made: Node = thing.instantiate()\n\t\t\t\tif made == null:\n\t\t\t\t\tprint(\"UNLOADABLE \", path)\n\t\t\t\telse:\n\t\t\t\t\tmade.free()\n\tfor sub in DirAccess.get_directories_at(folder):\n\t\tcount += _walk(folder.path_join(sub))\n\treturn count\n",
    )
    .unwrap();
    let run = |args: &[&str]| {
        let out = std::process::Command::new(&engine).arg("--headless").arg("--path").arg(&game).args(args).output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
    };
    run(&["--import"]);
    let said = run(&["--script", "res://check.gd"]);
    println!("EXPORTED nothing from: {empty:?}\n{said}");
    assert!(empty.is_empty(), "these modules exported nothing: {empty:?}");
    let bad: Vec<&str> =
        said.lines().filter(|l| l.starts_with("UNLOADABLE") || l.contains("SCRIPT ERROR") || l.contains("Parse Error")).collect();
    assert!(said.contains("CHECKED ") && !said.contains("CHECKED 0"), "{said}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let _ = std::fs::remove_dir_all(&game);
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn dragging_around_in_cut_paint_model_and_rig_never_crashes() {
    let (ctx, rs, mut app, mut frame) = setup();
    let size = egui::vec2(1440.0, 850.0);
    let mut when = 0.0;
    let mut crashes = vec![];
    let mut paint_changed = false;
    for id in ["cut", "paint", "model", "rig2d"] {
        let t = app.tabs.iter().position(|t| t.id() == id).unwrap_or_else(|| panic!("no tab {id}"));
        if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)) {
            app.switch_to(Some(m));
        }
        app.cur = t;
        if app.tabs[t].placeholder() {
            app.tabs[t] = make_tab(t, &app.gpu, &rs);
        }
        {
            let gpu = app.gpu.clone();
            let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut app.shared, dt: 0.016 };
            app.tabs[t].example(&mut cx);
        }
        let mut step = |app: &mut Shell, events: Vec<egui::Event>| {
            when += 0.05;
            app.cur = t;
            app.unsaved = None;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(when),
                events,
                ..Default::default()
            };
            let _ = crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
        };
        for _ in 0..4 {
            step(&mut app, vec![]);
        }
        if id == "paint" {
            for key in [egui::Key::Escape, egui::Key::P] {
                step(
                    &mut app,
                    vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }],
                );
                step(&mut app, vec![]);
            }
        }
        let pictures = |app: &Shell| {
            app.shared
                .textures
                .iter()
                .map(|t| (t.id, t.rev, t.rgba.iter().fold(0u64, |h, v| h.wrapping_mul(31).wrapping_add(*v as u64))))
                .collect::<Vec<_>>()
        };
        let (before, painted_before) = (app.tabs[t].revision(), pictures(&app));
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut pick = |low: f32, high: f32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            low + (seed % 10_000) as f32 / 10_000.0 * (high - low)
        };
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for round in 0..60 {
                let wide = if round < 40 { (360.0, 1000.0, 180.0, 640.0) } else { (40.0, 1400.0, 90.0, 820.0) };
                let from = egui::pos2(pick(wide.0, wide.1), pick(wide.2, wide.3));
                let to = egui::pos2(pick(wide.0, wide.1), pick(wide.2, wide.3));
                let button = if round % 11 == 10 { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                let modifiers =
                    egui::Modifiers { shift: round % 7 == 3, ctrl: round % 13 == 5, command: round % 13 == 5, ..Default::default() };
                let press = |pos, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers };
                step(&mut app, vec![egui::Event::PointerMoved(from)]);
                step(&mut app, vec![press(from, true)]);
                for k in 1..=4 {
                    step(&mut app, vec![egui::Event::PointerMoved(from + (to - from) * (k as f32 / 4.0))]);
                }
                step(&mut app, vec![press(to, false)]);
                if round % 9 == 8 {
                    let escape = egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Default::default(),
                    };
                    step(&mut app, vec![escape]);
                }
                if app.crashed.is_some() {
                    break;
                }
            }
        }));
        if run.is_err() {
            crashes.push(format!("{id}: {}", LAST_PANIC.lock().ok().and_then(|mut g| g.take()).unwrap_or_default()));
        }
        if let Some(c) = app.crashed.take() {
            crashes.push(format!("{id}: {}", c.1.lines().take(3).collect::<Vec<_>>().join(" | ")));
        }
        if id == "paint" {
            println!(
                "DRAG paint revision {before:?} -> {:?}, textures {} -> {}",
                app.tabs[t].revision(),
                painted_before.len(),
                app.shared.textures.len()
            );
            paint_changed = app.tabs[t].revision() != before || pictures(&app) != painted_before;
        }
    }
    println!("DRAG crashes {crashes:?} painted {paint_changed}");
    assert!(crashes.is_empty(), "{}", crashes.join("\n"));
    assert!(paint_changed, "the simulated drags never painted anything");
}
fn shape_texts(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::epaint::Shape::Vec(v) => v.iter().for_each(|s| shape_texts(s, out)),
        egui::epaint::Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect())),
        _ => {}
    }
}
fn overlaps_in(area: egui::Rect, out: &egui::FullOutput) -> Option<Vec<String>> {
    let inside = area.expand(2.0);
    let start = out.shapes.iter().rposition(|c| {
        matches!(&c.shape, egui::epaint::Shape::Rect(r) if [0.0f32, 7.0].iter().any(|inset| { let want = area.shrink(*inset); (r.rect.min - want.min).length() < 3.0 && (r.rect.max - want.max).length() < 3.0 }))
    })?;
    let own: Vec<egui::epaint::ClippedShape> = out.shapes[start..]
        .iter()
        .filter(|c| {
            let mut texts = vec![];
            shape_texts(&c.shape, &mut texts);
            !texts.is_empty() && inside.contains_rect(c.clip_rect.intersect(texts[0].1)) && inside.contains(texts[0].1.min)
        })
        .cloned()
        .collect();
    (own.len() >= 2).then(|| crate::theme::text_overlaps(&egui::FullOutput { shapes: own, ..Default::default() }))
}
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn text_inside_open_menus_and_popups_never_overlaps() {
    let (ctx, rs, mut app, mut frame) = setup();
    ctx.enable_accesskit();
    let size = egui::vec2(1280.0, 760.0);
    let mut when = 0.0;
    let mut bad = std::collections::BTreeSet::new();
    let mut opened = 0usize;
    let (mut tips, mut deeper) = (0usize, 0usize);
    for t in 0..app.tabs.len() {
        let id = app.tabs[t].id();
        if id == "engine" {
            continue;
        }
        if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)) {
            app.switch_to(Some(m));
        }
        {
            let gpu = app.gpu.clone();
            let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut app.shared, dt: 0.016 };
            let tab = &mut app.tabs[t];
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.example(&mut cx)));
        }
        let mut step = |app: &mut Shell, events: Vec<egui::Event>| {
            when += 0.25;
            app.cur = t;
            app.unsaved = None;
            app.toasts.clear();
            let _ = crate::modules::take_notes();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(when),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
            out.textures_delta.clear();
            out
        };
        let escape =
            || egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        let menus = |ctx: &egui::Context| -> Vec<(egui::LayerId, egui::Rect)> {
            ctx.memory(|m| {
                m.areas()
                    .visible_layer_ids()
                    .into_iter()
                    .filter(|l| matches!(l.order, egui::Order::Foreground | egui::Order::Tooltip))
                    .filter_map(|l| m.area_rect(l.id).map(|r| (l, r)))
                    .collect()
            })
        };
        let mut tried = std::collections::BTreeSet::new();
        for _ in 0..24 {
            app.dlg = None;
            step(&mut app, vec![escape()]);
            step(&mut app, vec![]);
            let base = step(&mut app, vec![]);
            let before: Vec<egui::LayerId> = menus(&ctx).into_iter().map(|m| m.0).collect();
            let Some(update) = base.platform_output.accesskit_update else { break };
            let next = update.nodes.iter().find_map(|(_, node)| {
                let label = node.label()?.to_string();
                let b = node.bounds()?;
                let at = egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
                let opens = matches!(node.role(), egui::accesskit::Role::Button | egui::accesskit::Role::ComboBox);
                (opens && !label.is_empty() && at.y > 44.0 && at.y < 190.0 && !label.starts_with("Close") && !tried.contains(&label))
                    .then_some((label, at))
            });
            let Some((label, at)) = next else { break };
            tried.insert(label.clone());
            let rested = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                step(&mut app, vec![egui::Event::PointerMoved(at)]);
                for _ in 0..3 {
                    step(&mut app, vec![]);
                }
                step(&mut app, vec![])
            }));
            if let Ok(out) = rested {
                for (_, area) in menus(&ctx).into_iter().filter(|m| m.0.order == egui::Order::Tooltip && m.1.width() > 20.0) {
                    tips += 1;
                    if let Some(found) = overlaps_in(area, &out) {
                        bad.extend(found.into_iter().map(|line| format!("{id} tooltip of {label:?}: {line}")));
                    }
                }
            }
            let press = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                step(&mut app, vec![egui::Event::PointerMoved(at), press(true)]);
                step(&mut app, vec![press(false)]);
                step(&mut app, vec![]);
                step(&mut app, vec![egui::Event::PointerMoved(egui::pos2(1270.0, 750.0))]);
                step(&mut app, vec![])
            }));
            let Ok(after) = run else { continue };
            if app.crashed.take().is_some() {
                app.tabs[t] = make_tab(t, &app.gpu, &rs);
                continue;
            }
            let mut inner: Vec<egui::Pos2> = vec![];
            for (_, area) in menus(&ctx).into_iter().filter(|m| !before.contains(&m.0) && m.1.width() > 80.0 && m.1.height() > 40.0) {
                if let Some(found) = overlaps_in(area, &after) {
                    opened += 1;
                    bad.extend(found.into_iter().map(|line| format!("{id} after {label:?}: {line}")));
                }
                if let Some(update) = &after.platform_output.accesskit_update {
                    inner.extend(update.nodes.iter().filter_map(|(_, node)| {
                        let b = node.bounds()?;
                        let at = egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
                        (area.contains(at) && node.role() == egui::accesskit::Role::Button).then_some(at)
                    }));
                }
            }
            let shown: Vec<egui::LayerId> = menus(&ctx).into_iter().map(|m| m.0).collect();
            for at in inner.into_iter().take(14) {
                let hovered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    step(&mut app, vec![egui::Event::PointerMoved(at)]);
                    step(&mut app, vec![]);
                    step(&mut app, vec![]);
                    step(&mut app, vec![])
                }));
                let Ok(out) = hovered else { break };
                for (layer, area) in menus(&ctx).into_iter().filter(|m| !shown.contains(&m.0) && m.1.width() > 60.0 && m.1.height() > 16.0)
                {
                    if let Some(found) = overlaps_in(area, &out) {
                        if layer.order == egui::Order::Tooltip {
                            tips += 1;
                        } else {
                            deeper += 1;
                        }
                        bad.extend(found.into_iter().map(|line| format!("{id} inside {label:?}: {line}")));
                    }
                }
            }
        }
    }
    println!("POPUPS checked {opened}, tooltips {tips}, deeper menus {deeper}");
    for line in bad.iter().take(30) {
        println!("POPUP-OVERLAP {line}");
    }
    assert!(opened > 10, "only {opened} menus or popups opened");
    assert!(tips > 20, "only {tips} tooltips appeared");
    assert!(bad.is_empty(), "{} overlaps in popups", bad.len());
}

#[test]
fn a_page_of_settings_opens_from_home() {
    let _turn = crate::test_support::whole_app_turn();
    let (ctx, _rs, mut app, mut frame) = setup();
    app.switch_to(None);
    crate::modules::settings::open(crate::modules::settings::Page::Sound);
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
            ..Default::default()
        };
        crate::theme::run_headless(&ctx, input, |ui| app.ui(ui, &mut frame));
    }
    assert!(app.module.is_some_and(|m| m.id == "customize"), "Home leaves the request waiting");
}

#[test]
fn team_git_tracker_and_settings_open_as_tabs() {
    let (_ctx, _rs, mut app, _frame) = setup();
    for id in ["team", "projects", "customize"] {
        app.switch_to(suite::module(id));
        assert!(app.module.is_some_and(|m| m.id == id), "{id} opens as a tab");
    }
}
