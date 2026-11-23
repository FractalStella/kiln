use super::*;
use eframe::egui::{pos2, vec2, Pos2, Rect, Stroke};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Drag { Pan, Orbit, PanScene, Move2d, Move3d(usize) }

fn godot_key(k: egui::Key) -> Option<i64> {
    use egui::Key::*;
    let s = |n: i64| 4194304 + n;
    Some(match k { Escape => s(1), Tab => s(2), Backspace => s(4), Enter => s(5), Insert => s(7), Delete => s(8), Home => s(13), End => s(14), ArrowLeft => s(15), ArrowUp => s(16), ArrowRight => s(17), ArrowDown => s(18), PageUp => s(19), PageDown => s(20), Space => 32,
        F1 => s(28), F2 => s(29), F3 => s(30), F4 => s(31), F5 => s(32), F6 => s(33), F7 => s(34), F8 => s(35), F9 => s(36), F10 => s(37), F11 => s(38), F12 => s(39),
        Num0 => 48, Num1 => 49, Num2 => 50, Num3 => 51, Num4 => 52, Num5 => 53, Num6 => 54, Num7 => 55, Num8 => 56, Num9 => 57,
        A => 65, B => 66, C => 67, D => 68, E => 69, F => 70, G => 71, H => 72, I => 73, J => 74, K => 75, L => 76, M => 77, N => 78, O => 79, P => 80, Q => 81, R => 82, S => 83, T => 84, U => 85, V => 86, W => 87, X => 88, Y => 89, Z => 90, _ => return None })
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 { let ab = b - a; let t = if ab.length_sq() < 1e-6 { 0.0 } else { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) }; (p - (a + ab * t)).length() }

impl Engine {
    pub(super) fn draw_center(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let mut close: Option<usize> = None; let center = self.center;
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| { ui.horizontal(|ui| {
            let dirty = self.scene.as_ref().is_some_and(|s| s.dirty);
            if ui.selectable_label(center == 0, format!("{}{}", if self.scene.as_ref().is_some_and(|s| s.is3d) { "3D" } else { "2D" }, if dirty { " •" } else { "" })).on_hover_text("The scene view").clicked() { self.center = 0; }
            for (i, f) in self.open_files.iter().enumerate() { let n = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); if ui.selectable_label(center == i + 1, format!("{}{}", n, if f.text != f.saved { " •" } else { "" })).clicked() { self.center = i + 1; } if ui.small_button("x").on_hover_text("Close").clicked() { close = Some(i); } }
        }); });
        if let Some(i) = close { self.open_files.remove(i); self.center = 0; }
        if self.center == 0 { self.draw_view(ui, acts); } else { self.draw_file(ui, acts); }
    }

    fn draw_file(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(proj) = self.project() else { return }; let i = self.center - 1; let sel = self.sel.clone();
        let Some(f) = self.open_files.get_mut(i) else { self.center = 0; return };
        let res = res_path(&proj, &f.path); let is_gd = f.path.extension().is_some_and(|e| e == "gd");
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&res).color(theme::BONE3));
                if theme::quiet_button(ui, "Save", "Ctrl+S").clicked() && std::fs::write(&f.path, &f.text).is_ok() { f.saved = f.text.clone(); notify(Level::Success, "Saved"); }
                if is_gd && !sel.is_empty() && theme::quiet_button(ui, "Attach to selected node", "Set the selected node's script").clicked() { if std::fs::write(&f.path, &f.text).is_ok() { f.saved = f.text.clone(); } acts.push(Act::SetProp("script".into(), res.clone())); }
            });
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| { ui.add(egui::TextEdit::multiline(&mut f.text).code_editor().desired_width(f32::INFINITY).desired_rows(40).lock_focus(true)); });
        });
    }

    fn draw_view(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone(); let ppp = ctx.pixels_per_point(); let is3d = self.scene.as_ref().is_some_and(|s| s.is3d);
        let avail = ui.available_rect_before_wrap();
        let want = (((avail.width() * ppp) as u32).clamp(320, 2560), ((avail.height() * ppp) as u32).clamp(240, 1600));
        if want != self.want { self.want = want; self.want_since = Instant::now(); }
        if want != self.sent_size && self.want_since.elapsed().as_millis() > 250 { self.sent_size = want; self.call("size", json!([want.0, want.1]), Rk::Quiet); }
        if let Some(h) = &mut self.host { if let Some(f) = h.frame() { self.frame_size = (f.w, f.h); self.fps.1 += 1; let img = egui::ColorImage::from_rgba_unmultiplied([f.w, f.h], &f.rgba); match &mut self.tex { Some(t) => t.set(img, egui::TextureOptions::LINEAR), None => self.tex = Some(ctx.load_texture("engine_view", img, egui::TextureOptions::LINEAR)) } } }
        if self.fps.0.elapsed().as_secs_f32() >= 1.0 { self.fps = (Instant::now(), 0, self.fps.1); }
        ctx.request_repaint_after(Duration::from_millis(16));
        let (resp, painter) = ui.allocate_painter(avail.size(), egui::Sense::click_and_drag());
        painter.rect_filled(resp.rect, 0.0, Color32::from_rgb(20, 18, 17));
        let Some(t) = self.tex.clone() else { painter.text(resp.rect.center(), egui::Align2::CENTER_CENTER, "Waiting for the first picture…", egui::FontId::proportional(14.0), theme::BONE3); return };
        let (fw, fh) = (self.frame_size.0 as f32 / ppp, self.frame_size.1 as f32 / ppp); let sc = (resp.rect.width() / fw).min(resp.rect.height() / fh).min(1.0).max(0.01); let img = Rect::from_center_size(resp.rect.center(), vec2(fw * sc, fh * sc)); let k = sc / ppp;
        painter.image(t.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        painter.text(resp.rect.right_top() + vec2(-8.0, 6.0), egui::Align2::RIGHT_TOP, format!("{} fps", self.fps.2), egui::FontId::monospace(11.0), theme::BONE3);
        if resp.clicked() || resp.drag_started() { resp.request_focus(); }
        let to_view = |p: Pos2| ((p.x - img.left()) / k, (p.y - img.top()) / k);
        let to_screen = |x: f32, y: f32| pos2(img.left() + x * k, img.top() + y * k);

        if self.playing {
            let Some(h) = &mut self.host else { return };
            if let Some(p) = resp.hover_pos().or(resp.interact_pointer_pos()) {
                let (x, y) = to_view(p); let moved = self.last_pos.is_none_or(|l| (l.0 - x).abs() + (l.1 - y).abs() > 0.5); let evs = ui.input(|i| i.events.clone()); let mut sent = false;
                for e in &evs { match e {
                    egui::Event::PointerButton { button, pressed, .. } => { let b = match button { egui::PointerButton::Primary => 1, egui::PointerButton::Secondary => 2, egui::PointerButton::Middle => 3, _ => 0 }; if b > 0 && (resp.hovered() || resp.dragged() || !*pressed) { let bit = 1 << (b - 1); if *pressed { self.buttons |= bit; } else { self.buttons &= !bit; } h.mouse(x, y, self.buttons, b, *pressed, 0.0); sent = true; } }
                    egui::Event::MouseWheel { delta, .. } if resp.hovered() => { let b = if delta.y > 0.0 { 4 } else if delta.y < 0.0 { 5 } else if delta.x > 0.0 { 6 } else { 7 }; h.mouse(x, y, self.buttons, b, true, 1.0); h.mouse(x, y, self.buttons, b, false, 0.0); }
                    _ => {} } }
                if moved && !sent { h.mouse(x, y, self.buttons, 0, false, 0.0); } self.last_pos = Some((x, y));
            }
            if resp.has_focus() { let evs = ui.input(|i| i.events.clone()); let mods = |m: &egui::Modifiers| (m.shift as i32) | ((m.ctrl as i32) << 1) | ((m.alt as i32) << 2); for e in &evs { match e { egui::Event::Key { key, pressed, modifiers, repeat, .. } if (!*repeat || *pressed) && *key != egui::Key::Escape => { if let Some(kc) = godot_key(*key) { h.key(kc, 0, *pressed, mods(modifiers)); } } egui::Event::Text(t) => { for c in t.chars() { h.key(c as i64, c as u32, true, 0); h.key(c as i64, c as u32, false, 0); } } _ => {} } } }
            painter.text(resp.rect.left_top() + vec2(8.0, 6.0), egui::Align2::LEFT_TOP, "Playing: click the view to give it the keyboard, Esc stops", egui::FontId::proportional(11.5), theme::BONE3);
            return;
        }

        let k_info = self.info["k"].as_str().unwrap_or("").to_string(); let f32s = |v: &Value| v.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect::<Vec<f32>>()).unwrap_or_default();
        let (gt, rr) = (f32s(&self.info["gt"]), f32s(&self.info["r"])); let o3 = f32s(&self.info["o"]); let units = f32s(&self.info["u"]);
        let ax3: Vec<Vec<f32>> = self.info["ax"].as_array().map(|a| a.iter().map(f32s).collect()).unwrap_or_default();
        let ember = Stroke::new(1.5, theme::EMBER);
        if k_info == "2d" && gt.len() == 6 && rr.len() == 4 {
            let map = |px: f32, py: f32| to_screen(gt[0] * px + gt[2] * py + gt[4], gt[1] * px + gt[3] * py + gt[5]);
            if rr[2] > 0.0 || rr[3] > 0.0 { let c = [map(rr[0], rr[1]), map(rr[0] + rr[2], rr[1]), map(rr[0] + rr[2], rr[1] + rr[3]), map(rr[0], rr[1] + rr[3])]; for i in 0..4 { painter.line_segment([c[i], c[(i + 1) % 4]], ember); } }
            let o = to_screen(gt[4], gt[5]); painter.arrow(o, vec2(46.0, 0.0), Stroke::new(2.0, Color32::from_rgb(230, 80, 80))); painter.arrow(o, vec2(0.0, 46.0), Stroke::new(2.0, Color32::from_rgb(90, 200, 90))); painter.circle_filled(o, 4.0, theme::EMBER);
        } else if k_info == "3d" && o3.len() == 2 && ax3.len() == 3 && units.len() == 3 {
            let o = to_screen(o3[0], o3[1]); let cols = [Color32::from_rgb(230, 80, 80), Color32::from_rgb(90, 200, 90), Color32::from_rgb(90, 140, 240)];
            for i in 0..3 { if ax3[i].len() == 2 { let d = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]); if d.length() > 0.5 { let e = o + d.normalized() * 60.0; painter.arrow(o, e - o, Stroke::new(2.5, cols[i])); } } } painter.circle_filled(o, 4.0, theme::EMBER);
        }

        let hov = resp.hovered(); let (alt, shift_k) = ctx.input(|i| (i.modifiers.alt, i.modifiers.shift));
        let scroll = if hov { ctx.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        if scroll != 0.0 { if is3d { self.cam3[2] = (self.cam3[2] * (1.0 - scroll * 0.002)).clamp(0.2, 2000.0); } else if let Some(p) = resp.hover_pos() { let (mx, my) = to_view(p); let z0 = self.cam2[0]; let z1 = (z0 * (1.0 + scroll * 0.002)).clamp(0.02, 64.0); self.cam2[1] = mx - (mx - self.cam2[1]) * z1 / z0; self.cam2[2] = my - (my - self.cam2[2]) * z1 / z0; self.cam2[0] = z1; } self.send_cams(); }
        if resp.drag_started() {
            let Some(p) = resp.interact_pointer_pos() else { return }; let (vx, vy) = to_view(p);
            let (prim, sec, mid) = ctx.input(|i| (i.pointer.button_down(egui::PointerButton::Primary), i.pointer.button_down(egui::PointerButton::Secondary), i.pointer.button_down(egui::PointerButton::Middle)));
            self.view_drag = if sec { Some(if is3d { Drag::Orbit } else { Drag::Pan }) } else if mid || (prim && alt) { Some(if is3d { Drag::PanScene } else { Drag::Pan }) } else if prim {
                if k_info == "2d" && gt.len() == 6 && rr.len() == 4 {
                    let (det, ox, oy) = (gt[0] * gt[3] - gt[1] * gt[2], vx - gt[4], vy - gt[5]);
                    let inside = if det.abs() > 1e-6 { let lx = (gt[3] * ox - gt[2] * oy) / det; let ly = (-gt[1] * ox + gt[0] * oy) / det; Rect::from_min_size(pos2(rr[0], rr[1]), vec2(rr[2], rr[3])).contains(pos2(lx, ly)) } else { false };
                    if inside || (ox * ox + oy * oy).sqrt() < 14.0 / k.max(0.01) * 0.5 { Some(Drag::Move2d) } else { None }
                } else if k_info == "3d" && o3.len() == 2 && ax3.len() == 3 {
                    let o = pos2(o3[0], o3[1]); let mut hit = None;
                    for i in 0..3 { if ax3[i].len() == 2 { let d = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]); if d.length() > 0.5 { let e = o + d.normalized() * (60.0 / k); if seg_dist(pos2(vx, vy), o, e) < 9.0 / k { hit = Some(Drag::Move3d(i)); } } } }
                    hit
                } else { None }
            } else { None };
            if matches!(self.view_drag, Some(Drag::Move2d) | Some(Drag::Move3d(_))) { let s = self.sel.clone(); self.call("xbegin", json!([s]), Rk::Quiet); }
        }
        if resp.dragged() { if let Some(d) = self.view_drag { let dp = resp.drag_delta(); let (dx, dy) = (dp.x / k, dp.y / k); match d {
            Drag::Pan => { self.cam2[1] += dx; self.cam2[2] += dy; self.send_cams(); }
            Drag::Orbit => { self.cam3[0] -= dp.x * 0.008; self.cam3[1] = (self.cam3[1] + dp.y * 0.008).clamp(-1.5, 1.5); self.send_cams(); }
            Drag::PanScene => { let (yaw, dist) = (self.cam3[0], self.cam3[2]); let (rx, rz) = (yaw.cos(), -yaw.sin()); let f = dist * 0.0015 * if k > 0.0 { 1.0 / k.max(0.2) } else { 1.0 }; self.cam3[3] += -rx * dx * f; self.cam3[5] += -rz * dx * f; self.cam3[4] += dy * f; self.send_cams(); }
            Drag::Move2d => { let s = self.sel.clone(); self.call("move2d", json!([s, dx, dy]), Rk::Quiet); }
            Drag::Move3d(i) => { if units.len() == 3 && ax3.len() == 3 && ax3[i].len() == 2 { let dir = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]); if dir.length() > 0.5 { let amount = vec2(dx, dy).dot(dir.normalized()); let u = units[i].max(0.001); let s = self.sel.clone(); self.call("move3d", json!([s, i, amount / u]), Rk::Quiet); } } }
        } } }
        if resp.drag_stopped() { if matches!(self.view_drag, Some(Drag::Move2d) | Some(Drag::Move3d(_))) { self.call("xend", Value::Null, Rk::Quiet); self.need_refresh = true; } self.view_drag = None; }
        if resp.clicked_by(egui::PointerButton::Primary) { if let Some(p) = resp.interact_pointer_pos() { let (vx, vy) = to_view(p); self.call("pick", json!([vx, vy]), Rk::Picked); } }
        if hov && !shift_k && ctx.memory(|m| m.focused().is_none() || m.has_focus(resp.id)) && ctx.input(|i| i.key_pressed(egui::Key::F)) && !self.sel.is_empty() { let s = self.sel.clone(); self.call("focus", json!([s]), Rk::Focus); }
        let hint = if is3d { "Left: select and drag arrows · Right drag: orbit · Middle drag: pan · Wheel: zoom · F: focus" } else { "Left: select and drag · Middle/Right drag: pan · Wheel: zoom · F: focus" };
        painter.text(resp.rect.left_top() + vec2(8.0, 6.0), egui::Align2::LEFT_TOP, hint, egui::FontId::proportional(11.5), theme::BONE3.gamma_multiply(0.8));
        let _ = acts;
    }
}
