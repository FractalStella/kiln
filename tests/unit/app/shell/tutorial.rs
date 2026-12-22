use super::*;
use eframe::{App, wgpu};
use serde_json::{Value, json};
struct W {
    label: String,
    rect: egui::Rect,
    sel: bool,
}
#[test]
#[ignore = "needs KILN_AUDIO and KILN_TUT and KILN_TUT_OUT"]
fn tutorial_shots() {
    let Ok(script) = crate::dev_env("KILN_TUT") else { return };
    let dir = crate::dev_env("KILN_TUT_OUT").unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    unsafe {
        std::env::set_var("KILN_AUDIO", "off");
    }
    let sc: Value = serde_json::from_str(&std::fs::read_to_string(&script).unwrap()).unwrap();
    let (w, h): (u32, u32) = (sc["size"][0].as_u64().unwrap_or(1440) as u32, sc["size"][1].as_u64().unwrap_or(900) as u32);
    let (_, rs) = crate::test_support::gpu::headless();
    let device = rs.device.clone();
    let queue = rs.queue.clone();
    let format = rs.target_format;
    let ctx = egui::Context::default();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    let mut app = Shell::new(&cc, None, None, None, None, None);
    let mut frame = eframe::Frame::_new_kittest();
    ctx.enable_accesskit();
    let seen: std::cell::RefCell<Vec<W>> = Default::default();
    let mut t = 0.0f64;
    let mut pos = egui::pos2(w as f32 / 2.0, h as f32 / 2.0);
    let rec: std::cell::RefCell<Option<(String, Vec<Value>, egui::Pos2, bool)>> = Default::default();
    let mut step = |app: &mut Shell, ev: Vec<egui::Event>, mods: egui::Modifiers, shot: Option<String>| {
        let shot = {
            let mut g = rec.borrow_mut();
            match g.as_mut() {
                Some((name, fr, p, down)) => {
                    let mut click = false;
                    let mut keys = vec![];
                    for e in &ev {
                        match e {
                            egui::Event::PointerMoved(q) => *p = *q,
                            egui::Event::PointerButton { pressed, pos, .. } => {
                                *p = *pos;
                                if *pressed {
                                    click = true;
                                }
                                *down = *pressed;
                            }
                            egui::Event::Key { key, pressed: true, .. } => keys.push(key.name().to_string()),
                            egui::Event::PointerGone => *p = egui::pos2(-100.0, -100.0),
                            _ => {}
                        }
                    }
                    let m = [mods.ctrl.then_some("Ctrl"), mods.shift.then_some("Shift"), mods.alt.then_some("Alt")]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>();
                    fr.push(json!({"p": [p.x, p.y], "down": *down, "click": click, "keys": keys, "mods": m}));
                    Some(format!("{dir}/{name}/{:04}.png", fr.len() - 1))
                }
                None => shot,
            }
        };
        t += 1.0 / 30.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))),
            time: Some(t),
            events: {
                let mut e = vec![egui::Event::ModifiersChanged(mods)];
                e.extend(ev);
                e
            },
            ..Default::default()
        };
        let mut o = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
        if let Some(u) = o.platform_output.accesskit_update.take() {
            *seen.borrow_mut() = u
                .nodes
                .iter()
                .filter_map(|(_, n)| {
                    let label = n.label().map(|x| x.to_string()).or_else(|| n.value().map(|x| x.to_string()))?;
                    let b = n.bounds()?;
                    let rect = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
                    (!label.trim().is_empty()
                        && rect.area() > 4.0
                        && rect.max.x > 0.0
                        && rect.max.y > 0.0
                        && rect.min.x < w as f32
                        && rect.min.y < h as f32)
                        .then(|| W {
                            label: label.trim().to_string(),
                            rect,
                            sel: n.is_selected() == Some(true) || n.toggled() == Some(egui::accesskit::Toggled::True),
                        })
                })
                .collect();
        }
        let mut r = rs.renderer.write();
        for (tid, ds) in &o.textures_delta.set {
            for d in ds.iter() {
                r.update_texture(&device, &queue, *tid, d);
            }
        }
        o.textures_delta.clear();
        if let Some(path) = shot {
            drop(r);
            crate::test_support::shots::write_png(&rs, &ctx, o.shapes, (w, h), std::path::Path::new(&path));
        }
    };
    let widgets =
        |_ctx: &egui::Context| -> Vec<W> { seen.borrow().iter().map(|x| W { label: x.label.clone(), rect: x.rect, sel: x.sel }).collect() };
    let find = |ctx: &egui::Context, q: &Value| -> Option<egui::Rect> {
        if let Some(a) = q.get("rect").and_then(|r| r.as_array()) {
            let f: Vec<f32> = a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect();
            return Some(egui::Rect::from_min_size(egui::pos2(f[0], f[1]), egui::vec2(f[2], f[3])));
        }
        let name = q.as_str().or_else(|| q.get("label").and_then(|x| x.as_str()))?.to_lowercase();
        let ws = widgets(ctx);
        let mut hits: Vec<&W> = ws.iter().filter(|x| x.label.to_lowercase() == name).collect();
        if hits.is_empty() {
            hits = ws.iter().filter(|x| x.label.to_lowercase().starts_with(&name)).collect();
        }
        if hits.is_empty() {
            hits = ws.iter().filter(|x| x.label.to_lowercase().contains(&name)).collect();
        }
        if let Some(n) = q.get("near").and_then(|x| x.as_array()) {
            let p = egui::pos2(n[0].as_f64().unwrap() as f32, n[1].as_f64().unwrap() as f32);
            hits.sort_by(|a, b| a.rect.center().distance(p).total_cmp(&b.rect.center().distance(p)));
        }
        let n = q.get("nth").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        hits.get(n).map(|x| x.rect)
    };
    let mods_of = |v: &Value| -> egui::Modifiers {
        let s = v.get("mods").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
        egui::Modifiers {
            shift: s.contains("shift"),
            ctrl: s.contains("ctrl"),
            command: s.contains("ctrl"),
            alt: s.contains("alt"),
            mac_cmd: false,
        }
    };
    let p_of = |v: &Value| egui::pos2(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32);
    let mut marks = serde_json::Map::new();
    let glide = |from: egui::Pos2,
                 to: egui::Pos2,
                 app: &mut Shell,
                 step: &mut dyn FnMut(&mut Shell, Vec<egui::Event>, egui::Modifiers, Option<String>),
                 on: bool| {
        if !on || from.distance(to) < 2.0 {
            return;
        }
        let n = (from.distance(to) / 40.0).clamp(8.0, 22.0) as usize;
        for i in 1..=n {
            let k = i as f32 / n as f32;
            let e = k * k * (3.0 - 2.0 * k);
            step(app, vec![egui::Event::PointerMoved(from + (to - from) * e)], Default::default(), None);
        }
    };
    for _ in 0..10 {
        step(&mut app, vec![], Default::default(), None);
    }
    for (k, s) in sc["steps"].as_array().unwrap().iter().enumerate() {
        let m = mods_of(s);
        let idle = |n: usize, app: &mut Shell, step: &mut dyn FnMut(&mut Shell, Vec<egui::Event>, egui::Modifiers, Option<String>)| {
            for _ in 0..n {
                step(app, vec![], Default::default(), None);
            }
        };
        if let Some(id) = s.get("open").and_then(|x| x.as_str()) {
            if let Some(md) = suite::MODULES.iter().find(|md| md.tabs.contains(&id)) {
                app.switch_to(Some(md));
            }
            app.cur = app.tabs.iter().position(|x| x.id() == id).unwrap();
            idle(20, &mut app, &mut step);
        }
        let target = s.get("click").or(s.get("rclick")).or(s.get("dclick")).or(s.get("hover"));
        if let Some(q) = target {
            let p = match q {
                Value::Array(_) => p_of(q),
                _ => match find(&ctx, q) {
                    Some(r) => r.center(),
                    None => {
                        let names: Vec<String> = widgets(&ctx).into_iter().map(|x| x.label).collect();
                        panic!("step {k}: no widget {q} among {names:?}")
                    }
                },
            };
            let on = rec.borrow().is_some();
            glide(pos, p, &mut app, &mut step, on);
            if on {
                idle(4, &mut app, &mut step);
            }
            pos = p;
            let button = if s.get("rclick").is_some() { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
            step(&mut app, vec![egui::Event::PointerMoved(p)], m, None);
            step(&mut app, vec![egui::Event::PointerMoved(p)], m, None);
            if s.get("hover").is_none() {
                for _ in 0..if s.get("dclick").is_some() { 2 } else { 1 } {
                    step(&mut app, vec![egui::Event::PointerButton { pos: p, button, pressed: true, modifiers: m }], m, None);
                    step(&mut app, vec![egui::Event::PointerButton { pos: p, button, pressed: false, modifiers: m }], m, None);
                }
            }
            idle(4, &mut app, &mut step);
        }
        if let Some(d) = s.get("drag") {
            let (a, b) = (p_of(&d[0]), p_of(&d[1]));
            let button = if s.get("button").and_then(|x| x.as_str()) == Some("middle") {
                egui::PointerButton::Middle
            } else if s.get("button").and_then(|x| x.as_str()) == Some("right") {
                egui::PointerButton::Secondary
            } else {
                egui::PointerButton::Primary
            };
            let on = rec.borrow().is_some();
            glide(pos, a, &mut app, &mut step, on);
            if on {
                idle(4, &mut app, &mut step);
            }
            let ns = s.get("steps").and_then(|x| x.as_u64()).unwrap_or(14) as usize;
            step(&mut app, vec![egui::Event::PointerMoved(a)], m, None);
            step(&mut app, vec![egui::Event::PointerButton { pos: a, button, pressed: true, modifiers: m }], m, None);
            for i in 1..=ns {
                let q = a + (b - a) * (i as f32 / ns as f32);
                step(&mut app, vec![egui::Event::PointerMoved(q)], m, None);
            }
            step(&mut app, vec![egui::Event::PointerButton { pos: b, button, pressed: false, modifiers: m }], m, None);
            pos = b;
            idle(4, &mut app, &mut step);
        }
        if let Some(mv) = s.get("move") {
            let on = rec.borrow().is_some();
            glide(pos, p_of(mv), &mut app, &mut step, on);
            pos = p_of(mv);
            step(&mut app, vec![egui::Event::PointerMoved(pos)], m, None);
            idle(3, &mut app, &mut step);
        }
        if let Some(sc) = s.get("scroll") {
            step(
                &mut app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        source: egui::MouseWheelSource::Unknown,
                        delta: egui::vec2(0.0, sc.as_f64().unwrap() as f32),
                        phase: egui::TouchPhase::Move,
                        modifiers: m,
                    },
                ],
                m,
                None,
            );
            idle(3, &mut app, &mut step);
        }
        if let Some(keys) = s.get("key") {
            for kn in keys.as_str().unwrap().split(' ') {
                let key = egui::Key::from_name(kn).unwrap_or_else(|| panic!("key {kn}"));
                step(&mut app, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m }], m, None);
                step(&mut app, vec![egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: m }], m, None);
            }
            idle(4, &mut app, &mut step);
        }
        if let Some(tx) = s.get("text").and_then(|x| x.as_str()) {
            step(&mut app, vec![egui::Event::Text(tx.into())], m, None);
            idle(2, &mut app, &mut step);
        }
        if let Some(nm) = s.get("rec").and_then(|x| x.as_str()) {
            std::fs::create_dir_all(format!("{dir}/{nm}")).unwrap();
            *rec.borrow_mut() = Some((nm.to_string(), vec![], pos, false));
        }
        if s.get("stop").is_some() {
            if let Some((nm, fr, _, _)) = rec.borrow_mut().take() {
                std::fs::write(format!("{dir}/{nm}/frames.json"), serde_json::to_string(&fr).unwrap()).unwrap();
                println!("REC {nm} {}", fr.len());
            }
        }
        if let Some(n) = s.get("wait").and_then(|x| x.as_u64()) {
            idle(n as usize, &mut app, &mut step);
        }
        if let Some(name) = s.get("shot").and_then(|x| x.as_str()) {
            if s.get("away").is_some() {
                step(&mut app, vec![egui::Event::PointerGone], Default::default(), None);
            }
            idle(6, &mut app, &mut step);
            step(&mut app, vec![], Default::default(), Some(format!("{dir}/{name}.png")));
            let mut list = vec![];
            for q in s.get("mark").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
                match find(&ctx, &q) {
                    Some(r) => list.push(json!({"q": q, "r": [r.min.x, r.min.y, r.width(), r.height()]})),
                    None => panic!("shot {name}: mark {q} not found"),
                }
            }
            let all: Vec<Value> = widgets(&ctx)
                .into_iter()
                .map(|x| {
                    json!([x.label, x.rect.min.x.round(), x.rect.min.y.round(), x.rect.width().round(), x.rect.height().round(), x.sel])
                })
                .collect();
            marks.insert(name.into(), json!({"marks": list, "all": all}));
            println!("SHOT {name}");
            std::fs::write(format!("{dir}/marks.json"), serde_json::to_string(&Value::Object(marks.clone())).unwrap()).unwrap();
        }
    }
    std::fs::write(format!("{dir}/marks.json"), serde_json::to_string(&Value::Object(marks)).unwrap()).unwrap();
}
