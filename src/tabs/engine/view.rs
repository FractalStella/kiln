use super::*;
use eframe::egui::{pos2, vec2, Color32, Pos2, Rect, RichText, Stroke};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Drag { Paint, Box, Pan, Orbit, PanScene, Move2d, Rotate2d, Scale2d(u8), Move3d(usize), Rotate3d(usize, f32), Scale3d(usize) }

pub(super) fn godot_key_pub(k: egui::Key) -> Option<i64> { godot_key(k) }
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
            if center == 0 && self.xf.tabs.len() > 1 { let cur = self.scene.as_ref().map(|s| s.path.clone()).unwrap_or_default(); let mut close_tab: Option<usize> = None; let mut go: Option<String> = None; for (i, t) in self.xf.tabs.clone().iter().enumerate() { let n = t.rsplit('/').next().unwrap_or(t); if ui.selectable_label(*t == cur, n).on_hover_text(t).clicked() && *t != cur { go = Some(t.clone()); } if ui.small_button("×").on_hover_text("Close this scene").clicked() { close_tab = Some(i); } ui.add_space(4.0); } if let Some(i) = close_tab { let t = self.xf.tabs.remove(i); if t == cur { go = self.xf.tabs.last().cloned(); } } if let Some(t) = go { if self.scene.as_ref().is_some_and(|s| s.dirty) { self.call("save", json!([]), Rk::Saved(false)); } acts.push(Act::OpenScene(t)); } ui.separator(); }
            if ui.selectable_label(center == 0, format!("{}{}", if self.scene.as_ref().is_some_and(|s| s.is3d) { "3D" } else { "2D" }, if dirty { " •" } else { "" })).on_hover_text("The scene view").clicked() { self.center = 0; }
            for (i, f) in self.open_files.iter().enumerate() { let n = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); if ui.selectable_label(center == i + 1, format!("{}{}", n, if f.text != f.saved { " •" } else { "" })).clicked() { self.center = i + 1; } if ui.small_button("x").on_hover_text("Close").clicked() { close = Some(i); } }
        }); });
        if let Some(i) = close { self.open_files.remove(i); self.center = 0; }
        if self.center == 0 { self.draw_view(ui, acts); } else { self.draw_file(ui, acts); }
    }

    pub(super) fn draw_view(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let want_snap = (self.xf.snap, self.xf.local, (self.xf.step * 100.0) as i32); if want_snap != self.xf.sent { self.xf.sent = want_snap; let st = self.xf.step; let step3 = if st >= 1.0 { st / 8.0 } else { st }; self.call("snap", json!([{"on": self.xf.snap, "local": self.xf.local, "move": st, "rot": 15.0, "scale": (step3 / 8.0).max(0.01)}]), Rk::Quiet); }
        let ctx = ui.ctx().clone(); let ppp = ctx.pixels_per_point(); let scene3 = self.scene.as_ref().is_some_and(|s| s.is3d); let is3d = scene3 && !self.xf.mode2d;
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
            let o = to_screen(gt[4], gt[5]); let (red, green) = (Color32::from_rgb(230, 80, 80), Color32::from_rgb(90, 200, 90));
            match self.xf.tool { 1 => { painter.arrow(o, vec2(46.0, 0.0), Stroke::new(2.0, red)); painter.arrow(o, vec2(0.0, 46.0), Stroke::new(2.0, green)); }
                2 => { painter.circle_stroke(o, 46.0, Stroke::new(2.0, Color32::from_rgb(90, 140, 240))); }
                3 => { for (d, c) in [(vec2(46.0, 0.0), red), (vec2(0.0, 46.0), green)] { painter.line_segment([o, o + d], Stroke::new(2.0, c)); painter.rect_filled(Rect::from_center_size(o + d, vec2(9.0, 9.0)), 1.0, c); } painter.rect_filled(Rect::from_center_size(o + vec2(14.0, 14.0), vec2(9.0, 9.0)), 1.0, theme::EMBER_HI); }
                _ => {} }
            painter.circle_filled(o, 4.0, theme::EMBER);
        } else if k_info == "3d" && o3.len() == 2 && ax3.len() == 3 && units.len() == 3 {
            let o = to_screen(o3[0], o3[1]); let cols = [Color32::from_rgb(230, 80, 80), Color32::from_rgb(90, 200, 90), Color32::from_rgb(90, 140, 240)];
            let rings: Vec<Vec<Option<Pos2>>> = self.info["rg"].as_array().map(|a| a.iter().map(|r| r.as_array().map(|pts| pts.iter().map(|q| q.as_array().filter(|v| v.len() == 2).map(|v| to_screen(v[0].as_f64().unwrap_or(0.0) as f32, v[1].as_f64().unwrap_or(0.0) as f32))).collect()).unwrap_or_default()).collect()).unwrap_or_default();
            for i in 0..3 { match self.xf.tool {
                1 => if ax3[i].len() == 2 { let d = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]); if d.length() > 0.5 { let e = o + d.normalized() * 60.0; painter.arrow(o, e - o, Stroke::new(2.5, cols[i])); } },
                2 => if let Some(r) = rings.get(i) { for w in r.windows(2) { if let (Some(a), Some(b)) = (w[0], w[1]) { painter.line_segment([a, b], Stroke::new(2.0, cols[i])); } } },
                3 => if ax3[i].len() == 2 { let d = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]); if d.length() > 0.5 { let e = o + d.normalized() * 60.0; painter.line_segment([o, e], Stroke::new(2.5, cols[i])); painter.rect_filled(Rect::from_center_size(e, vec2(10.0, 10.0)), 1.0, cols[i]); } },
                _ => {} } }
            painter.circle_filled(o, 4.0, theme::EMBER);
        }

        let hov = resp.hovered(); let (alt, shift_k) = ctx.input(|i| (i.modifiers.alt, i.modifiers.shift));
        let scroll = if hov { ctx.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        if scroll != 0.0 { if is3d { self.cam3[2] = (self.cam3[2] * (1.0 - scroll * 0.002)).clamp(0.2, 2000.0); } else if let Some(p) = resp.hover_pos() { let (mx, my) = to_view(p); let z0 = self.cam2[0]; let z1 = (z0 * (1.0 + scroll * 0.002)).clamp(0.02, 64.0); self.cam2[1] = mx - (mx - self.cam2[1]) * z1 / z0; self.cam2[2] = my - (my - self.cam2[2]) * z1 / z0; self.cam2[0] = z1; } self.send_cams(); }
        let tool = self.xf.tool;
        if let (Some(a), Some(Drag::Box)) = (self.xf.box_a, self.view_drag) { let b = self.xf.box_b; let r = Rect::from_two_pos(to_screen(a.0, a.1), to_screen(b.0, b.1)); painter.rect_filled(r, 0.0, theme::EMBER.gamma_multiply(0.12)); painter.rect_stroke(r, 0.0, Stroke::new(1.0, theme::EMBER), egui::StrokeKind::Inside); }
        if resp.drag_started() {
            let Some(p) = resp.interact_pointer_pos() else { return }; let (vx, vy) = to_view(p);
            let (prim, sec, mid) = ctx.input(|i| (i.pointer.button_down(egui::PointerButton::Primary), i.pointer.button_down(egui::PointerButton::Secondary), i.pointer.button_down(egui::PointerButton::Middle)));
            self.xf.acc = (0.0, 0.0); self.xf.ang_acc = 0.0;
            let painting = self.xf.paint && prim && !alt && !is3d && self.sel_class() == "TileMapLayer" && self.bottom == Bottom::Tiles;
            self.view_drag = if painting { let s = self.sel.clone(); self.call("tile_begin", json!([s.clone()]), Rk::Quiet); let sh = ctx.input(|i| i.modifiers.shift); let t = self.xf.tsel; self.call("tile_paint", json!([s, vx, vy, t.0, t.1, sh]), Rk::Quiet); Some(Drag::Paint) } else if sec { Some(if is3d { Drag::Orbit } else { Drag::Pan }) } else if mid || (prim && alt) { Some(if is3d { Drag::PanScene } else { Drag::Pan }) } else if prim {
                if k_info == "2d" && gt.len() == 6 && rr.len() == 4 {
                    let (det, ox, oy) = (gt[0] * gt[3] - gt[1] * gt[2], vx - gt[4], vy - gt[5]); let dist = (ox * ox + oy * oy).sqrt();
                    let inside = if det.abs() > 1e-6 { let lx = (gt[3] * ox - gt[2] * oy) / det; let ly = (-gt[1] * ox + gt[0] * oy) / det; Rect::from_min_size(pos2(rr[0], rr[1]), vec2(rr[2], rr[3])).contains(pos2(lx, ly)) } else { false };
                    match tool {
                        2 => if (dist - 46.0 / k).abs() < 9.0 / k { self.xf.ang_last = oy.atan2(ox); Some(Drag::Rotate2d) } else { None },
                        3 => { let (px, py) = (pos2(vx, vy), pos2(gt[4], gt[5])); if (px - (py + vec2(46.0 / k, 0.0))).length() < 9.0 / k { Some(Drag::Scale2d(0)) } else if (px - (py + vec2(0.0, 46.0 / k))).length() < 9.0 / k { Some(Drag::Scale2d(1)) } else if (px - (py + vec2(14.0 / k, 14.0 / k))).length() < 8.0 / k { Some(Drag::Scale2d(2)) } else { None } }
                        _ => if inside || dist < 14.0 / k.max(0.01) * 0.5 { Some(Drag::Move2d) } else if tool == 0 { self.xf.box_a = Some((vx, vy)); self.xf.box_b = (vx, vy); Some(Drag::Box) } else { None } }
                } else if k_info == "3d" && o3.len() == 2 && ax3.len() == 3 && tool > 0 {
                    let o = pos2(o3[0], o3[1]); let mut hit = None; let pv = pos2(vx, vy);
                    if tool == 2 { for (i, r) in self.info["rg"].as_array().into_iter().flatten().enumerate() { let pts: Vec<Pos2> = r.as_array().into_iter().flatten().filter_map(|q| q.as_array().filter(|v| v.len() == 2).map(|v| pos2(v[0].as_f64().unwrap_or(0.0) as f32, v[1].as_f64().unwrap_or(0.0) as f32))).collect(); let near = pts.windows(2).any(|w| seg_dist(pv, w[0], w[1]) < 7.0 / k); if near { let area: f32 = pts.windows(2).map(|w| (w[0].x - o.x) * (w[1].y - o.y) - (w[1].x - o.x) * (w[0].y - o.y)).sum(); self.xf.ang_last = (vy - o.y).atan2(vx - o.x); hit = Some(Drag::Rotate3d(i, if area >= 0.0 { 1.0 } else { -1.0 })); break; } } }
                    else { for i in 0..3 { if ax3[i].len() == 2 { let d = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]); if d.length() > 0.5 { let e = o + d.normalized() * (60.0 / k); if tool == 1 && seg_dist(pv, o, e) < 9.0 / k { hit = Some(Drag::Move3d(i)); } if tool == 3 && (pv - e).length() < 10.0 / k { hit = Some(Drag::Scale3d(i)); } } } } }
                    hit
                } else if tool == 0 { self.xf.box_a = Some((vx, vy)); self.xf.box_b = (vx, vy); Some(Drag::Box) } else { None }
            } else { None };
            if matches!(self.view_drag, Some(Drag::Move2d | Drag::Rotate2d | Drag::Scale2d(_) | Drag::Move3d(_) | Drag::Rotate3d(..) | Drag::Scale3d(_))) { let s = if self.xf.multi.is_empty() { json!([self.sel.clone()]) } else { json!(self.xf.multi.clone()) }; self.call("xbegin", json!([s]), Rk::Quiet); }
        }
        if resp.dragged() { if let Some(d) = self.view_drag { let dp = resp.drag_delta(); let (dx, dy) = (dp.x / k, dp.y / k); self.xf.acc.0 += dx; self.xf.acc.1 += dy; let (ax, ay) = self.xf.acc; let cur = resp.interact_pointer_pos().map(to_view).unwrap_or((0.0, 0.0)); match d {
            Drag::Box => { self.xf.box_b = cur; }
            Drag::Paint => { let s = self.sel.clone(); let sh = ctx.input(|i| i.modifiers.shift); let t = self.xf.tsel; self.call("tile_paint", json!([s, cur.0, cur.1, t.0, t.1, sh]), Rk::Quiet); }
            Drag::Pan => { self.cam2[1] += dx; self.cam2[2] += dy; self.send_cams(); }
            Drag::Orbit => { self.cam3[0] -= dp.x * 0.008; self.cam3[1] = (self.cam3[1] + dp.y * 0.008).clamp(-1.5, 1.5); self.send_cams(); }
            Drag::PanScene => { let (yaw, dist) = (self.cam3[0], self.cam3[2]); let (rx, rz) = (yaw.cos(), -yaw.sin()); let f = dist * 0.0015 * if k > 0.0 { 1.0 / k.max(0.2) } else { 1.0 }; self.cam3[3] += -rx * dx * f; self.cam3[5] += -rz * dx * f; self.cam3[4] += dy * f; self.send_cams(); }
            Drag::Move2d => { self.call("xdrag", json!(["move", ax, ay]), Rk::Quiet); }
            Drag::Rotate2d => { if gt.len() == 6 { let a = (cur.1 - gt[5]).atan2(cur.0 - gt[4]); let mut dd = a - self.xf.ang_last; while dd > std::f32::consts::PI { dd -= std::f32::consts::TAU; } while dd < -std::f32::consts::PI { dd += std::f32::consts::TAU; } self.xf.ang_last = a; self.xf.ang_acc += dd; let t = self.xf.ang_acc; self.call("xdrag", json!(["rotate", t]), Rk::Quiet); } }
            Drag::Scale2d(m) => { let (fx, fy) = match m { 0 => (1.0 + ax * k / 80.0, 1.0), 1 => (1.0, 1.0 + ay * k / 80.0), _ => { let f = 1.0 + (ax - ay) * k / 120.0; (f, f) } }; self.call("xdrag", json!(["scale", fx.max(0.01), fy.max(0.01)]), Rk::Quiet); }
            Drag::Move3d(i) => { if units.len() == 3 && ax3.len() == 3 && ax3[i].len() == 2 { let dir = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]); if dir.length() > 0.5 { let u = units[i].max(0.001); let amount = vec2(ax, ay).dot(dir.normalized()) / u; self.call("xdrag", json!(["move", i, amount]), Rk::Quiet); } } }
            Drag::Rotate3d(i, sign) => { if o3.len() == 2 { let a = (cur.1 - o3[1]).atan2(cur.0 - o3[0]); let mut dd = a - self.xf.ang_last; while dd > std::f32::consts::PI { dd -= std::f32::consts::TAU; } while dd < -std::f32::consts::PI { dd += std::f32::consts::TAU; } self.xf.ang_last = a; self.xf.ang_acc += dd * sign; let t = self.xf.ang_acc; self.call("xdrag", json!(["rotate", i, t]), Rk::Quiet); } }
            Drag::Scale3d(i) => { if ax3.len() == 3 && ax3[i].len() == 2 { let dir = vec2(ax3[i][0] - o3[0], ax3[i][1] - o3[1]); if dir.length() > 0.5 { let amount = vec2(ax, ay).dot(dir.normalized()) * k; self.call("xdrag", json!(["scale", i, (1.0 + amount / 60.0).max(0.01)]), Rk::Quiet); } } }
        } } }
        if resp.drag_stopped() { if self.view_drag == Some(Drag::Paint) { let s = self.sel.clone(); self.call("tile_end", json!([s]), Rk::Quiet); self.need_refresh = true; }
            if self.view_drag == Some(Drag::Box) { if let Some(a) = self.xf.box_a.take() { let b = self.xf.box_b; if (a.0 - b.0).abs() + (a.1 - b.1).abs() > 4.0 { self.call("pick_rect", json!([a.0, a.1, b.0, b.1]), Rk::Boxed); } } } if matches!(self.view_drag, Some(Drag::Move2d | Drag::Rotate2d | Drag::Scale2d(_) | Drag::Move3d(_) | Drag::Rotate3d(..) | Drag::Scale3d(_))) { self.call("xend", Value::Null, Rk::Quiet); self.need_refresh = true; } self.view_drag = None; }
        if hov && ctx.memory(|m| m.focused().is_none() || m.has_focus(resp.id)) { for (key, t) in [(egui::Key::Num1, 0u8), (egui::Key::Num2, 1), (egui::Key::Num3, 2), (egui::Key::Num4, 3)] { if ctx.input(|i| i.key_pressed(key) && !i.modifiers.any()) { self.xf.tool = t; } } if ctx.input(|i| i.key_pressed(egui::Key::Y) && !i.modifiers.any()) { self.xf.snap = !self.xf.snap; } if ctx.input(|i| i.key_pressed(egui::Key::T) && !i.modifiers.any()) { self.xf.local = !self.xf.local; } }
        if resp.clicked_by(egui::PointerButton::Primary) { if let Some(p) = resp.interact_pointer_pos() { let (vx, vy) = to_view(p); self.call("pick", json!([vx, vy]), Rk::Picked); } }
        if hov && !shift_k && ctx.memory(|m| m.focused().is_none() || m.has_focus(resp.id)) && ctx.input(|i| i.key_pressed(egui::Key::F)) && !self.sel.is_empty() { let s = self.sel.clone(); self.call("focus", json!([s]), Rk::Focus); }
        self.fly(&ctx, &resp, is3d);
        self.view_overlay(ui, &ctx, &resp, scene3, is3d);
        let _ = acts;
    }
}


fn tool_glyph(p: &egui::Painter, c: Pos2, i: usize, col: Color32) {
    let st = Stroke::new(1.7, col);
    match i {
        0 => { p.add(egui::Shape::convex_polygon(vec![c + vec2(-5.0, -8.0), c + vec2(-5.0, 6.0), c + vec2(-1.5, 2.5), c + vec2(1.5, 8.0), c + vec2(3.5, 7.0), c + vec2(0.5, 1.5), c + vec2(5.5, 1.0)], col.gamma_multiply(0.3), st)); }
        1 => { for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] { let tip = c + d * 9.0; p.line_segment([c, tip], st); let n = vec2(-d.y, d.x); p.add(egui::Shape::line(vec![tip - d * 3.5 + n * 3.0, tip, tip - d * 3.5 - n * 3.0], st)); } }
        2 => { let r = 7.0; let pts: Vec<Pos2> = (0..=18).map(|k| { let a = -2.4 + k as f32 * 4.6 / 18.0; c + vec2(a.cos(), a.sin()) * r }).collect(); let end = *pts.last().unwrap(); p.add(egui::Shape::line(pts, st)); p.add(egui::Shape::line(vec![end + vec2(-4.0, -1.0), end, end + vec2(0.5, 4.5)], st)); }
        _ => { p.rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(9.0, 9.0)), 1.0, st, egui::StrokeKind::Middle); p.line_segment([c + vec2(2.0, -2.0), c + vec2(8.0, -8.0)], st); p.add(egui::Shape::line(vec![c + vec2(3.0, -8.0), c + vec2(8.0, -8.0), c + vec2(8.0, -3.0)], st)); }
    }
}

impl Engine {
    /// WASD flies the 3D camera (Q/E down/up, Shift faster); in 2D it pans.
    fn fly(&mut self, ctx: &egui::Context, resp: &egui::Response, is3d: bool) {
        if self.playing || !resp.hovered() && !resp.has_focus() { return; } if ctx.memory(|m| m.focused().is_some_and(|f| f != resp.id)) { return; }
        let (dt, fast, mods) = ctx.input(|i| (i.stable_dt.min(0.05), i.modifiers.shift, i.modifiers.command || i.modifiers.alt)); if mods { return; }
        let k = |key: egui::Key| ctx.input(|i| i.key_down(key)) as i32 as f32; let (fw, rt, up) = (k(egui::Key::W) - k(egui::Key::S), k(egui::Key::D) - k(egui::Key::A), k(egui::Key::E) - k(egui::Key::Q));
        if fw == 0.0 && rt == 0.0 && up == 0.0 { return; } ctx.request_repaint();
        if is3d { let (yaw, pitch, dist) = (self.cam3[0], self.cam3[1], self.cam3[2]); let dir = glam::Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()); let forward = -dir; let right = forward.cross(glam::Vec3::Y).normalize_or_zero(); let sp = (dist * 0.9).max(2.0) * dt * if fast { 3.5 } else { 1.0 };
            let mv = forward * fw * sp + right * rt * sp + glam::Vec3::Y * up * sp; self.cam3[3] += mv.x; self.cam3[4] += mv.y; self.cam3[5] += mv.z; self.send_cams(); }
        else { let sp = 520.0 * dt * if fast { 3.0 } else { 1.0 }; self.cam2[1] -= rt * sp; self.cam2[2] -= (-fw) * sp; self.send_cams(); }
    }

    fn view_overlay(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, resp: &egui::Response, scene3: bool, is3d: bool) {
        let r = resp.rect; let pa = ui.painter().clone(); let bg = theme::INK0.gamma_multiply(0.86);
        // tool palette
        let pal = Rect::from_min_size(r.left_top() + vec2(12.0, 12.0), vec2(42.0, 4.0 * 38.0 + 2.0 * 38.0 + 22.0)); pa.rect_filled(pal, 12.0, bg); pa.rect_stroke(pal, 12.0, Stroke::new(1.0, theme::INK3), egui::StrokeKind::Inside);
        let mut y = pal.top() + 6.0; let names = ["Select  1", "Move  2", "Rotate  3", "Scale  4"];
        for i in 0..4 { let b = Rect::from_min_size(pos2(pal.left() + 3.0, y), vec2(36.0, 34.0)); let rs = ui.interact(b, egui::Id::new(("tool", i)), egui::Sense::click()); let on = self.xf.tool == i as u8; if on { pa.rect_filled(b, 8.0, theme::EMBER_DIM); } else if rs.hovered() { pa.rect_filled(b, 8.0, theme::INK2); } tool_glyph(&pa, b.center(), i, if on { theme::BONE } else { theme::BONE2 }); if rs.on_hover_text(names[i]).clicked() { self.xf.tool = i as u8; } y += 38.0; }
        pa.line_segment([pos2(pal.left() + 8.0, y), pos2(pal.right() - 8.0, y)], Stroke::new(1.0, theme::INK3)); y += 8.0;
        for (i, (label, on, tip)) in [("snap", self.xf.snap, "Snap to the grid  Y"), ("local", self.xf.local, "Move along the part's own axes  T")].iter().enumerate() { let b = Rect::from_min_size(pos2(pal.left() + 3.0, y), vec2(36.0, 34.0)); let rs = ui.interact(b, egui::Id::new(("toolopt", i)), egui::Sense::click()); if *on { pa.rect_filled(b, 8.0, theme::EMBER_DIM); } else if rs.hovered() { pa.rect_filled(b, 8.0, theme::INK2); } pa.text(b.center(), egui::Align2::CENTER_CENTER, *label, egui::FontId::proportional(10.5), if *on { theme::BONE } else { theme::BONE2 }); if rs.on_hover_text(*tip).clicked() { if i == 0 { self.xf.snap = !self.xf.snap; } else { self.xf.local = !self.xf.local; } } y += 38.0; }
        // 2D / 3D pill
        if scene3 { let pill = Rect::from_center_size(pos2(r.center().x, r.top() + 24.0), vec2(120.0, 30.0)); pa.rect_filled(pill, 15.0, bg); pa.rect_stroke(pill, 15.0, Stroke::new(1.0, theme::INK3), egui::StrokeKind::Inside);
            for (i, (name, want2d)) in [("3D", false), ("2D", true)].iter().enumerate() { let b = Rect::from_min_size(pill.min + vec2(4.0 + i as f32 * 56.0, 3.0), vec2(54.0, 24.0)); let rs = ui.interact(b, egui::Id::new(("viewmode", i)), egui::Sense::click()); let on = self.xf.mode2d == *want2d; if on { pa.rect_filled(b, 12.0, theme::EMBER_DIM); } pa.text(b.center(), egui::Align2::CENTER_CENTER, *name, egui::FontId::proportional(12.5), if on { theme::BONE } else { theme::BONE2 }); if rs.on_hover_text(if *want2d { "The flat layer: UI and 2D parts of this scene" } else { "The 3D world" }).clicked() && !on { self.xf.mode2d = *want2d; self.call("view_mode", json!([if *want2d { "2d" } else { "3d" }]), Rk::Quiet); self.send_cams(); } } }
        // hints and fps
        let hint = if is3d { "WASD fly  ·  Q E down up  ·  Shift fast  ·  right-drag look  ·  wheel zoom  ·  F focus" } else { "WASD or middle-drag pan  ·  wheel zoom  ·  F focus" }; pa.text(r.left_bottom() + vec2(14.0, -12.0), egui::Align2::LEFT_BOTTOM, hint, egui::FontId::proportional(11.0), theme::BONE3.gamma_multiply(0.85));
        if self.xf.snap { let mut st = self.xf.step; let b = Rect::from_min_size(r.right_top() + vec2(-128.0, 12.0), vec2(116.0, 26.0)); let mut ui2 = ui.new_child(egui::UiBuilder::new().max_rect(b)); ui2.horizontal(|ui| { ui.label(RichText::new("grid").size(11.0).color(theme::BONE3)); if ui.add(egui::DragValue::new(&mut st).range(0.01..=1000.0).speed(0.5)).changed() { self.xf.step = st; } }); }
        let _ = ctx;
    }
}
