use crate::{tabs::{fd, notify, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, vec2, Color32, Rect};
use std::{path::PathBuf, sync::mpsc, time::Instant};
mod host;
use host::Host;

const HOST_SCRIPT: &str = include_str!("../../assets/engine/kiln_host.gd");
const PLAY: &str = "extends RefCounted\nfunc run():\n\tvar vp = Engine.get_main_loop().root.get_node(\"KilnView\")\n\tfor c in vp.get_children():\n\t\tvp.remove_child(c)\n\t\tc.queue_free()\n\tvar path = str(ProjectSettings.get_setting(\"application/run/main_scene\", \"\"))\n\tif path == \"\":\n\t\treturn \"This project has no main scene yet\"\n\tvar ps = load(path)\n\tif ps == null:\n\t\treturn \"Could not load \" + path\n\tvp.add_child(ps.instantiate())\n\treturn \"ok\"\n";
const STOP: &str = "extends RefCounted\nfunc run():\n\tvar vp = Engine.get_main_loop().root.get_node(\"KilnView\")\n\tfor c in vp.get_children():\n\t\tvp.remove_child(c)\n\t\tc.queue_free()\n\treturn \"ok\"\n";

pub struct Engine { bin: Option<PathBuf>, projects: Vec<PathBuf>, sel: Option<PathBuf>, host: Option<Host>, starting: Option<mpsc::Receiver<Result<Host, String>>>, tex: Option<egui::TextureHandle>, frame_size: (usize, usize), want: (u32, u32), want_since: Instant, sent: (u32, u32), playing: bool, replies: Vec<(mpsc::Receiver<String>, &'static str)>, status: String, buttons: i32, last_pos: Option<(f32, f32)>, show_log: bool, fps: (Instant, u32, u32) }

fn bin_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KILN_GODOT").map(PathBuf::from).filter(|p| p.is_file()) { return Some(p); }
    crate::shell::data_dir(false).map(|d| d.join("engine").join(if cfg!(windows) { "kiln-godot.exe" } else { "kiln-godot" })).filter(|p| p.is_file())
}

pub fn new() -> Box<dyn Tab> {
    let mut e = Engine { bin: bin_path(), projects: super::projects::godot_projects(), sel: None, host: None, starting: None, tex: None, frame_size: (0, 0), want: (1280, 720), want_since: Instant::now(), sent: (0, 0), playing: false, replies: vec![], status: String::new(), buttons: 0, last_pos: None, show_log: false, fps: (Instant::now(), 0, 0) };
    e.sel = e.projects.first().cloned(); Box::new(e)
}

fn godot_key(k: egui::Key) -> Option<i64> {
    use egui::Key::*;
    let s = |n: i64| 4194304 + n;
    Some(match k { Escape => s(1), Tab => s(2), Backspace => s(4), Enter => s(5), Insert => s(7), Delete => s(8), Home => s(13), End => s(14), ArrowLeft => s(15), ArrowUp => s(16), ArrowRight => s(17), ArrowDown => s(18), PageUp => s(19), PageDown => s(20), Space => 32,
        F1 => s(28), F2 => s(29), F3 => s(30), F4 => s(31), F5 => s(32), F6 => s(33), F7 => s(34), F8 => s(35), F9 => s(36), F10 => s(37), F11 => s(38), F12 => s(39),
        Num0 => 48, Num1 => 49, Num2 => 50, Num3 => 51, Num4 => 52, Num5 => 53, Num6 => 54, Num7 => 55, Num8 => 56, Num9 => 57,
        A => 65, B => 66, C => 67, D => 68, E => 69, F => 70, G => 71, H => 72, I => 73, J => 74, K => 75, L => 76, M => 77, N => 78, O => 79, P => 80, Q => 81, R => 82, S => 83, T => 84, U => 85, V => 86, W => 87, X => 88, Y => 89, Z => 90, _ => return None })
}

impl Engine {
    fn start(&mut self, ctx: &egui::Context) {
        let (Some(bin), Some(p)) = (self.bin.clone(), self.sel.clone()) else { return };
        let Some(dir) = crate::shell::data_dir(false).map(|d| d.join("engine")) else { return };
        let _ = std::fs::create_dir_all(&dir); let script = dir.join("kiln_host.gd"); let _ = std::fs::write(&script, HOST_SCRIPT);
        let (tx, rx) = mpsc::channel(); let c = ctx.clone(); self.starting = Some(rx); self.status = "Importing the project and starting Godot…".into(); self.sent = (0, 0); self.playing = false;
        std::thread::spawn(move || { let r = host::import_project(&bin, &p).and_then(|_| Host::start(&bin, &p, &script, Some(c.clone()))); let _ = tx.send(r); c.request_repaint(); });
    }
    fn stop(&mut self) { self.host = None; self.starting = None; self.tex = None; self.playing = false; self.status.clear(); self.frame_size = (0, 0); }
    fn eval(&mut self, src: &str, what: &'static str) { if let Some(h) = &mut self.host { let rx = h.eval(src); self.replies.push((rx, what)); } }
}

impl Tab for Engine {
    fn id(&self) -> &'static str { "engine" }
    fn title(&self) -> &'static str { "Engine" }
    fn help(&self) -> &'static str { "Run a Godot project inside Kiln: pick a project, Start, then Play" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(rx) = &self.starting { if let Ok(r) = rx.try_recv() { self.starting = None; match r { Ok(h) => { self.host = Some(h); self.status = "Starting…".into(); } Err(e) => { self.status = e.clone(); notify(Level::Error, e); } } } else { ctx.request_repaint_after(std::time::Duration::from_millis(200)); } }
        if let Some(h) = &mut self.host { if !h.alive() { let tail = h.log.lock().map(|l| l.iter().rev().take(3).cloned().collect::<Vec<_>>().join(" | ")).unwrap_or_default(); self.host = None; self.tex = None; self.playing = false; self.status = format!("The engine stopped. {tail}"); } }
        let mut ready_now = false;
        if let Some(h) = &self.host { if h.is_ready() && self.sent == (0, 0) { ready_now = true; } }
        if ready_now { self.sent = (1, 1); self.status = "Running".into(); }
        let mut done = vec![]; for (i, (rx, what)) in self.replies.iter().enumerate() { if let Ok(r) = rx.try_recv() { done.push((i, *what, r)); } }
        for (i, what, r) in done.into_iter().rev() { self.replies.remove(i); if what == "play" { if r == "ok" { self.playing = true; } else { notify(Level::Warn, r); } } else if what == "stop" { self.playing = false; } }
        let (mut want_start, mut want_stop, mut want_play, mut want_stopplay, mut want_pick, mut want_refresh) = (false, false, false, false, false, false);
        let (has_sel, has_bin, starting) = (self.sel.is_some(), self.bin.is_some(), self.starting.is_some()); let playing = self.playing; let running = self.host.is_some(); let ready = self.host.as_ref().is_some_and(|h| h.is_ready());
        theme::top_bar(ui, "engine", |ui| {
            let cur = self.sel.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "No Godot project".into());
            ui.add_enabled_ui(!running && self.starting.is_none(), |ui| { egui::ComboBox::from_id_salt("engine_proj").selected_text(cur).width(220.0).show_ui(ui, |ui| { for p in self.projects.clone() { let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); if ui.selectable_label(self.sel.as_ref() == Some(&p), n).clicked() { self.sel = Some(p); } } }); if theme::quiet_button(ui, "Other…", "Pick a folder with a project.godot").clicked() { want_pick = true; } if theme::quiet_button(ui, "Refresh", "Look for Godot projects again").clicked() { want_refresh = true; } });
            if !self.status.is_empty() { ui.label(egui::RichText::new(&self.status).color(theme::BONE3)); }
        }, |ui| {
            if running { ui.add_enabled_ui(ready, |ui| { if playing { if theme::primary_button(ui, "", "Stop", "Stop the game and clear the view").clicked() { want_stopplay = true; } } else if theme::primary_button(ui, "", "Play", "Run the project's main scene inside Kiln").clicked() { want_play = true; } }); if theme::quiet_button(ui, "Shut down", "Close the engine").clicked() { want_stop = true; } }
            else { ui.add_enabled_ui(has_bin && has_sel && !starting, |ui| { if theme::primary_button(ui, "", "Start engine", "Open the project in Godot, drawn inside Kiln").clicked() { want_start = true; } }); }
            if ui.selectable_label(self.show_log, "Log").clicked() { self.show_log = !self.show_log; }
        });
        if want_pick { fd::pick_folder("engine_pick", || rfd::FileDialog::new()); }
        if let Some(mut v) = fd::take_many("engine_pick") { if let Some(p) = v.pop() { if p.join("project.godot").exists() { if !self.projects.contains(&p) { self.projects.push(p.clone()); } self.sel = Some(p); } else { notify(Level::Warn, "That folder has no project.godot"); } } }
        if want_refresh { self.projects = super::projects::godot_projects(); if self.sel.is_none() { self.sel = self.projects.first().cloned(); } }
        if want_start { self.start(&ctx); }
        if want_stop { self.stop(); }
        if want_play { self.eval(PLAY, "play"); }
        if want_stopplay { self.eval(STOP, "stop"); }
        if self.show_log { egui::Panel::bottom("engine_log").default_size(140.0).size_range(60.0..=400.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| { if let Some(h) = &self.host { if let Ok(l) = h.log.lock() { for t in l.iter() { ui.label(egui::RichText::new(t).monospace().size(11.5).color(theme::BONE2)); } } } }); })); }
        let avail = ui.available_rect_before_wrap();
        if self.bin.is_none() { ui.painter().text(avail.center(), egui::Align2::CENTER_CENTER, "The engine is not installed yet.\nRun ./install.sh in kiln-rs after building Kiln's Godot (see the vault: Modules/Engine).", egui::FontId::proportional(14.0), theme::BONE3); return; }
        if !running { ui.painter().text(avail.center(), egui::Align2::CENTER_CENTER, if self.starting.is_some() { "Starting Godot…" } else { "Pick a project and press Start engine." }, egui::FontId::proportional(14.0), theme::BONE3); return; }
        let ppp = ctx.pixels_per_point(); let want = (((avail.width() * ppp) as u32).clamp(320, 2560), ((avail.height() * ppp) as u32).clamp(240, 1600));
        if want != self.want { self.want = want; self.want_since = Instant::now(); }
        if ready && want != self.sent && self.want_since.elapsed().as_millis() > 250 { self.sent = want; self.eval(&format!("extends RefCounted\nfunc run():\n\tEngine.get_main_loop().root.get_node(\"KilnView\").size = Vector2i({}, {})\n\treturn \"ok\"\n", want.0, want.1), "size"); }
        if let Some(h) = &mut self.host { if let Some(f) = h.frame() { self.frame_size = (f.w, f.h); self.fps.1 += 1; let img = egui::ColorImage::from_rgba_unmultiplied([f.w, f.h], &f.rgba); match &mut self.tex { Some(t) => t.set(img, egui::TextureOptions::LINEAR), None => self.tex = Some(ctx.load_texture("engine_view", img, egui::TextureOptions::LINEAR)) } } }
        if self.fps.0.elapsed().as_secs_f32() >= 1.0 { self.fps = (Instant::now(), 0, self.fps.1); }
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
        let (resp, painter) = ui.allocate_painter(avail.size(), egui::Sense::click_and_drag());
        painter.rect_filled(resp.rect, 0.0, Color32::BLACK);
        let Some(t) = &self.tex else { painter.text(resp.rect.center(), egui::Align2::CENTER_CENTER, if ready { "Waiting for the first picture…" } else { "Godot is starting…" }, egui::FontId::proportional(14.0), theme::BONE3); return; };
        let (fw, fh) = (self.frame_size.0 as f32 / ppp, self.frame_size.1 as f32 / ppp); let sc = (resp.rect.width() / fw).min(resp.rect.height() / fh).min(1.0).max(0.01); let img_rect = Rect::from_center_size(resp.rect.center(), vec2(fw * sc, fh * sc));
        painter.image(t.id(), img_rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        painter.text(resp.rect.right_top() + vec2(-8.0, 6.0), egui::Align2::RIGHT_TOP, format!("{} fps", self.fps.2), egui::FontId::monospace(11.0), theme::BONE3);
        if resp.clicked() || resp.drag_started() { resp.request_focus(); }
        let to_view = |p: egui::Pos2| ((p.x - img_rect.left()) / sc * ppp / ppp * 1.0, (p.y - img_rect.top()) / sc * 1.0);
        let Some(h) = &mut self.host else { return };
        if let Some(p) = resp.hover_pos().or(resp.interact_pointer_pos()) {
            let (x, y) = to_view(p); let (x, y) = (x * ppp, y * ppp);
            let moved = self.last_pos.is_none_or(|l| (l.0 - x).abs() + (l.1 - y).abs() > 0.5);
            let evs = ui.input(|i| i.events.clone()); let mut sent_btn = false;
            for e in &evs { match e {
                egui::Event::PointerButton { button, pressed, .. } => { let b = match button { egui::PointerButton::Primary => 1, egui::PointerButton::Secondary => 2, egui::PointerButton::Middle => 3, _ => 0 }; if b > 0 && (resp.hovered() || resp.dragged() || !*pressed) { let bit = 1 << (b - 1); if *pressed { self.buttons |= bit; } else { self.buttons &= !bit; } h.mouse(x, y, self.buttons, b, *pressed, 0.0); sent_btn = true; } }
                egui::Event::MouseWheel { delta, .. } if resp.hovered() => { let b = if delta.y > 0.0 { 4 } else if delta.y < 0.0 { 5 } else if delta.x > 0.0 { 6 } else { 7 }; h.mouse(x, y, self.buttons, b, true, 1.0); h.mouse(x, y, self.buttons, b, false, 0.0); }
                _ => {} } }
            if moved && !sent_btn { h.mouse(x, y, self.buttons, 0, false, 0.0); } self.last_pos = Some((x, y));
        }
        if resp.has_focus() {
            let evs = ui.input(|i| i.events.clone()); let mods = |m: &egui::Modifiers| (m.shift as i32) | ((m.ctrl as i32) << 1) | ((m.alt as i32) << 2);
            for e in &evs { match e { egui::Event::Key { key, pressed, modifiers, repeat, .. } if !*repeat || *pressed => { if let Some(k) = godot_key(*key) { h.key(k, 0, *pressed, mods(modifiers)); } } egui::Event::Text(t) => { for c in t.chars() { h.key(c as i64, c as u32, true, 0); h.key(c as i64, c as u32, false, 0); } } _ => {} } }
        }
    }
}
