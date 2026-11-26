use super::*;
use egui::{pos2, vec2, Color32, Pos2, Rect, Sense, Stroke};

pub type Corner = (usize, usize);
pub struct UvState { pub open: bool, pub sel: HashSet<Corner>, zoom: f32, pan: egui::Vec2, pub canvas: Rect, drag: Option<(Pos2, Vec<(Corner, [f32; 2])>)>, boxing: Option<Pos2>, dragged: bool, pub pixel_snap: bool, tex: Option<(u32, u32, egui::TextureHandle)> }
impl Default for UvState { fn default() -> Self { UvState { open: cfg!(test) && crate::dev_env("KILN_SHOT_UV").is_ok(), sel: HashSet::new(), zoom: 1.0, pan: egui::Vec2::ZERO, canvas: Rect::NOTHING, drag: None, boxing: None, dragged: false, pixel_snap: true, tex: None } } }

fn shown(o: &Object, sel: &Sel) -> Vec<usize> { if sel.mode == Mode::Face && !sel.faces.is_empty() { let mut v: Vec<usize> = sel.faces.iter().copied().filter(|f| *f < o.mesh.faces.len()).collect(); v.sort_unstable(); v } else { (0..o.mesh.faces.len()).collect() } }
pub fn bake_auto(m: &mut emesh::EMesh, scl: [f32; 3], world: Option<&glam::Mat4>, faces: &[usize], size: (u32, u32), texel: f32) {
    for &i in faces { if m.faces[i].tx.auto { let f = m.faces[i].clone(); let uv = emesh::project_face_w(m, &f, scl, world, size.0, size.1, texel); let g = &mut m.faces[i]; g.uv = uv; g.tx = emesh::Tx { auto: false, ..Default::default() }; } }
}
fn bounds(uvs: impl Iterator<Item = [f32; 2]>) -> ([f32; 2], [f32; 2]) { uvs.fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), u| ([a[0].min(u[0]), a[1].min(u[1])], [b[0].max(u[0]), b[1].max(u[1])])) }
pub fn project_view(m: &mut emesh::EMesh, faces: &[usize], right: Vec3, up: Vec3) {
    let raw: Vec<Vec<[f32; 2]>> = faces.iter().map(|i| m.faces[*i].v.iter().map(|v| { let p = emesh::v3(m.verts[*v as usize]); [p.dot(right), -p.dot(up)] }).collect()).collect();
    let (a, b) = bounds(raw.iter().flatten().copied()); let s = 1.0 / (b[0] - a[0]).max(b[1] - a[1]).max(1e-6);
    for (i, uv) in faces.iter().zip(raw) { let f = &mut m.faces[*i]; f.uv = uv.iter().map(|u| [(u[0] - a[0]) * s, (u[1] - a[1]) * s]).collect(); f.tx.auto = false; }
}
pub fn unwrap_grid(m: &mut emesh::EMesh, faces: &[usize], padding: f32) {
    let n = faces.len().max(1); let cols = (n as f32).sqrt().ceil() as usize; let rows = n.div_ceil(cols); let (cw, ch) = (1.0 / cols as f32, 1.0 / rows as f32);
    for (k, &i) in faces.iter().enumerate() { let f = &m.faces[i]; let nrm = m.face_normal(f).normalize_or_zero(); let l = f.v.len(); if l < 3 || nrm == Vec3::ZERO { continue; }
        let p0 = emesh::v3(m.verts[f.v[0] as usize]); let u = (0..l).map(|e| emesh::v3(m.verts[f.v[(e + 1) % l] as usize]) - emesh::v3(m.verts[f.v[e] as usize])).max_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap().normalize_or_zero(); let w = nrm.cross(u);
        let raw: Vec<[f32; 2]> = f.v.iter().map(|v| { let d = emesh::v3(m.verts[*v as usize]) - p0; [d.dot(u), -d.dot(w)] }).collect(); let (a, b) = bounds(raw.iter().copied()); let s = ((cw - padding * 2.0) / (b[0] - a[0]).max(1e-6)).min((ch - padding * 2.0) / (b[1] - a[1]).max(1e-6));
        let (ox, oy) = ((k % cols) as f32 * cw + padding, (k / cols) as f32 * ch + padding); let g = &mut m.faces[i]; g.uv = raw.iter().map(|r| [ox + (r[0] - a[0]) * s, oy + (r[1] - a[1]) * s]).collect(); g.tx.auto = false; }
}
/// Cylinder (kind 0) or sphere (kind 1) projection round the Y axis for the given faces.
pub fn project_round(m: &mut emesh::EMesh, faces: &[usize], kind: u8) {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN); for &fi in faces { for v in &m.faces[fi].v { let y = m.verts[*v as usize][1]; lo = lo.min(y); hi = hi.max(y); } } let span = (hi - lo).max(1e-5);
    for &fi in faces { let vs = m.faces[fi].v.clone(); let mut uv: Vec<[f32; 2]> = vs.iter().map(|v| { let p = Vec3::from(m.verts[*v as usize]); let u = p.x.atan2(p.z) / std::f32::consts::TAU + 0.5;
        let vv = if kind == 0 { (p.y - lo) / span } else { 1.0 - (p.y / p.length().max(1e-6)).clamp(-1.0, 1.0).acos() / std::f32::consts::PI }; [u, vv] }).collect();
        if let Some(first) = uv.first().map(|u| u[0]) { for u in uv.iter_mut() { if u[0] - first > 0.5 { u[0] -= 1.0; } else if first - u[0] > 0.5 { u[0] += 1.0; } } }
        let f = &mut m.faces[fi]; f.uv = uv; f.tx.auto = false; }
}
pub fn share_mirrored(m: &mut emesh::EMesh, faces: &[usize]) -> usize {
    let mut n = 0;
    for &i in faces { if m.face_center(&m.faces[i]).x >= -1e-4 { continue; } let one: HashSet<usize> = [i].into(); let Some(&src) = meshtools::mirror_faces(m, &one).iter().next() else { continue }; let (a, b) = (m.faces[i].clone(), m.faces[src].clone());
        let uv: Option<Vec<[f32; 2]>> = a.v.iter().map(|v| { let p = emesh::v3(m.verts[*v as usize]); b.v.iter().position(|w| { let q = emesh::v3(m.verts[*w as usize]); (q - Vec3::new(-p.x, p.y, p.z)).length() < 0.002 }).map(|k| b.uv[k]) }).collect();
        if let Some(uv) = uv { let g = &mut m.faces[i]; g.uv = uv; g.tx.auto = false; n += 1; } }
    n
}
fn welded(m: &emesh::EMesh, faces: &[usize], c: Corner) -> Vec<Corner> {
    let (v, uv) = (m.faces[c.0].v[c.1], m.faces[c.0].uv[c.1]); let mut out = vec![];
    for &i in faces { let f = &m.faces[i]; for k in 0..f.v.len() { if f.v[k] == v && (f.uv[k][0] - uv[0]).abs() < 1e-5 && (f.uv[k][1] - uv[1]).abs() < 1e-5 { out.push((i, k)); } } } out
}
fn point_in(p: Pos2, poly: &[Pos2]) -> bool { let mut c = false; let n = poly.len(); for i in 0..n { let (a, b) = (poly[i], poly[(i + n - 1) % n]); if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { c = !c; } } c }
pub fn layout_png(m: &emesh::EMesh, faces: &[usize], w: u32, h: u32) -> Vec<u8> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    for &i in faces { let f = &m.faces[i]; let l = f.v.len(); for k in 0..l { let (a, b) = (f.uv[k], f.uv[(k + 1) % l]); let (x0, y0, x1, y1) = (a[0] * w as f32, a[1] * h as f32, b[0] * w as f32, b[1] * h as f32); let n = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0) as u32;
        for s in 0..=n { let t = s as f32 / n as f32; let (x, y) = ((x0 + (x1 - x0) * t) as i64, (y0 + (y1 - y0) * t) as i64); if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h { let p = ((y as u32 * w + x as u32) * 4) as usize; px[p..p + 4].copy_from_slice(&[255, 255, 255, 255]); } } } }
    crate::tabs::library::export::png_bytes(w, h, &px)
}

impl BuildTab {
    pub(super) fn uv_window(&mut self, ctx: &egui::Context, scene: &mut BuildScene, cx: &mut TabCtx) {
        if !self.uv.open { return; } let mut open = true;
        egui::Window::new("UV editor").open(&mut open).default_size(vec2(560.0, 620.0)).default_pos(pos2(300.0, 70.0)).show(ctx, |ui| self.uv_ui(ui, scene, cx));
        if !open { self.uv.open = false; }
    }
    fn uv_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.faces.is_empty())) else { crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Select a mesh to lay out its faces."); return };
        let (faces, scl) = { let o = scene.obj(id).unwrap(); (shown(o, &self.sel), o.scl) };
        let mat = scene.obj(id).unwrap().mesh.faces.get(faces[0]).and_then(|f| f.m); let tex = mat.and_then(|m| scene.mat(m)).and_then(|m| m.tex).and_then(|t| cx.shared.texture(t)).map(|t| (t.id, t.rev, t.w, t.h, t.rgba.clone()));
        let size = tex.as_ref().map_or((64, 64), |t| (t.2, t.3));
        let mut act: Option<u8> = None; let mut xf: Option<u8> = None;
        ui.horizontal_wrapped(|ui| { ui.label("Unwrap");
            if ui.button("Faces in a grid").on_hover_text("Every face flat in its own cell, nothing overlapping. Best for painting by hand").clicked() { act = Some(0); }
            if ui.button("From view").on_hover_text("Flatten as the camera sees it. Look straight at a part first").clicked() { act = Some(1); }
            if ui.button("Packed").on_hover_text("Group connected faces and pack them to fill the texture. Applies to the whole mesh").clicked() { act = Some(2); }
            if ui.button("Share mirrored sides").on_hover_text("The -X side reuses the +X side's layout, so painting one side paints both").clicked() { act = Some(3); }
            if ui.button("Cylinder").on_hover_text("Wrap the texture round the Y axis, like a label on a can").clicked() { act = Some(7); }
            if ui.button("Sphere").on_hover_text("Wrap it round like a globe").clicked() { act = Some(8); }
            if ui.button("Back to automatic").on_hover_text("Box-projected from the geometry, as new shapes start").clicked() { act = Some(4); } });
        ui.horizontal_wrapped(|ui| { ui.label("Selection"); for (k, l) in [(0u8, "Rotate 90"), (1, "Flip H"), (2, "Flip V"), (3, "Scale up"), (4, "Scale down"), (5, "Fit texture")] { if ui.add_enabled(!self.uv.sel.is_empty(), egui::Button::new(l)).on_disabled_hover_text("Select faces or points in the layout first").clicked() { xf = Some(k); } } crate::forge_ui::toggle(ui, &mut self.uv.pixel_snap, "Pixel snap", "Points land on texel corners, for crisp pixel art"); if ui.button("Save layout PNG…").clicked() { act = Some(5); } });
        let right = self.cam.forward().cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X); let up = right.cross(self.cam.forward()); let wmx = scene.world_of(id); let inv = wmx.inverse();
        if let Some(a) = act { self.uv.sel.clear(); let texel = scene.texel; let mut note = None;
            if a == 2 { let o = scene.obj_mut(id).unwrap(); let s = o.scl; let m = o.mesh_mut(); atlas::unwrap_atlas(&mut [(m, s)], size.0.max(16), 1.0); }
            else if a == 5 { let o = scene.obj(id).unwrap(); let mut m = (*o.mesh).clone(); bake_auto(&mut m, scl, Some(&wmx), &faces, size, texel); let png = layout_png(&m, &faces, size.0.max(256), size.1.max(256)); crate::tabs::fd::save_bytes(|| rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name("uv_layout.png"), png); }
            else { let o = scene.obj_mut(id).unwrap(); let m = o.mesh_mut(); match a { 0 => unwrap_grid(m, &faces, 1.0 / size.0.max(1) as f32), 1 => project_view(m, &faces, inv.transform_vector3(right).normalize_or_zero(), inv.transform_vector3(up).normalize_or_zero()), 7 | 8 => project_round(m, &faces, a - 7), 3 => { bake_auto(m, scl, Some(&wmx), &faces, size, texel); let n = share_mirrored(m, &faces); note = Some(format!("{n} faces now share their mirror's layout")); } _ => { for &i in &faces { m.faces[i].tx = emesh::Tx::default(); } } } }
            if a != 5 { scene.touch(); self.commit(scene, "unwrap"); self.picker.invalidate(); } if let Some(n) = note { self.toast(n); } }
        if let Some(k) = xf { let texel_now = scene.texel; let sel: Vec<Corner> = self.uv.sel.iter().copied().collect(); let o = scene.obj_mut(id).unwrap(); let m = o.mesh_mut(); bake_auto(m, scl, Some(&wmx), &faces, size, texel_now); let valid: Vec<Corner> = sel.into_iter().filter(|c| c.0 < m.faces.len() && c.1 < m.faces[c.0].uv.len()).collect();
            let (a, b) = bounds(valid.iter().map(|c| m.faces[c.0].uv[c.1])); let c = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]; let fit = 1.0 / (b[0] - a[0]).max(b[1] - a[1]).max(1e-6);
            for (fi, ci) in valid { let u = &mut m.faces[fi].uv[ci]; let d = [u[0] - c[0], u[1] - c[1]]; *u = match k { 0 => [c[0] - d[1], c[1] + d[0]], 1 => [c[0] - d[0], u[1]], 2 => [u[0], c[1] - d[1]], 3 => [c[0] + d[0] * 1.25, c[1] + d[1] * 1.25], 4 => [c[0] + d[0] * 0.8, c[1] + d[1] * 0.8], _ => [(u[0] - a[0]) * fit, (u[1] - a[1]) * fit] }; }
            scene.touch(); self.commit(scene, "uv transform"); }
        ui.small(format!("{} faces on {}x{}. Click a face or point, drag to move, drag empty space for a box. Scroll zooms, middle mouse pans.", faces.len(), size.0, size.1));
        let avail = ui.available_size().max(vec2(200.0, 200.0)); let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag()); self.uv.canvas = rect; let painter = ui.painter_at(rect); painter.rect_filled(rect, 0.0, crate::theme::INK0);
        if resp.hovered() { let sc = ui.input(|i| i.smooth_scroll_delta.y); if sc != 0.0 { self.uv.zoom = (self.uv.zoom * (sc * 0.002).exp()).clamp(0.2, 32.0); } }
        if resp.dragged_by(egui::PointerButton::Middle) { self.uv.pan += resp.drag_delta(); }
        let side = (rect.width().min(rect.height()) - 12.0).max(16.0) * self.uv.zoom; let aspect = size.1 as f32 / size.0.max(1) as f32; let area = Rect::from_center_size(rect.center() + self.uv.pan, vec2(side, side * aspect)); let to = |u: [f32; 2]| pos2(area.min.x + u[0] * area.width(), area.min.y + u[1] * area.height()); let from = |p: Pos2| [(p.x - area.min.x) / area.width(), (p.y - area.min.y) / area.height()];
        if let Some((tid, rev, w, h, px)) = &tex { if self.uv.tex.as_ref().is_none_or(|t| t.0 != *tid || t.1 != *rev) { let img = egui::ColorImage::from_rgba_unmultiplied([*w as usize, *h as usize], px); self.uv.tex = Some((*tid, *rev, ui.ctx().load_texture("uv_editor", img, egui::TextureOptions::NEAREST))); } if let Some(t) = &self.uv.tex { painter.image(t.2.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); } } else { painter.rect_filled(area, 0.0, crate::theme::INK2); }
        painter.rect_stroke(area, 0.0, Stroke::new(1.0, crate::theme::LINE), egui::StrokeKind::Outside);
        let m: emesh::EMesh = { let o = scene.obj(id).unwrap(); let mut c = (*o.mesh).clone(); bake_auto(&mut c, scl, Some(&wmx), &faces, size, scene.texel); c };
        let polys: Vec<Vec<Pos2>> = faces.iter().map(|i| m.faces[*i].uv.iter().map(|u| to(*u)).collect()).collect();
        let ptr = ui.input(|i| i.pointer.latest_pos()).filter(|p| rect.contains(*p)); let (pressed, down, released, shift) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(), i.modifiers.shift));
        let near = ptr.and_then(|p| faces.iter().enumerate().flat_map(|(n, i)| polys[n].iter().enumerate().map(move |(k, q)| ((*i, k), *q))).map(|(c, q)| (c, q.distance(p))).filter(|x| x.1 < 8.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0));
        let over = ptr.filter(|_| near.is_none()).and_then(|p| faces.iter().enumerate().rev().find(|(n, _)| point_in(p, &polys[*n])).map(|x| *x.1));
        if pressed && resp.hovered() { if let Some(p) = ptr {
            let hit: Vec<Corner> = match (near, over) { (Some(c), _) => welded(&m, &faces, c), (_, Some(f)) => (0..m.faces[f].v.len()).map(|k| (f, k)).collect(), _ => vec![] };
            if hit.is_empty() { self.uv.boxing = Some(p); if !shift { self.uv.sel.clear(); } }
            else { if !hit.iter().all(|c| self.uv.sel.contains(c)) { if !shift { self.uv.sel.clear(); } self.uv.sel.extend(hit); } let start = self.uv.sel.iter().filter(|c| c.0 < m.faces.len() && c.1 < m.faces[c.0].uv.len()).map(|c| (*c, m.faces[c.0].uv[c.1])).collect(); self.uv.drag = Some((p, start)); } } }
        if let (Some(p), true, Some((s, start))) = (ptr, down, &self.uv.drag) { let d = from(pos2(area.min.x + (p.x - s.x), area.min.y + (p.y - s.y))); if d[0] != 0.0 || d[1] != 0.0 { let snap = self.uv.pixel_snap; let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32); let texel_now = scene.texel; let o = scene.obj_mut(id).unwrap(); let mm = o.mesh_mut(); bake_auto(mm, scl, Some(&wmx), &faces, size, texel_now);
            for (c, u0) in start { let mut u = [u0[0] + d[0], u0[1] + d[1]]; if snap { u = [(u[0] * w).round() / w, (u[1] * h).round() / h]; } mm.faces[c.0].uv[c.1] = u; } self.uv.dragged = true; scene.touch(); self.painting = true; } }
        if released { if self.uv.drag.take().is_some() && self.uv.dragged { self.uv.dragged = false; self.painting = false; self.commit(scene, "move uv"); }
            if let (Some(s), Some(p)) = (self.uv.boxing.take(), ptr) { let r = Rect::from_two_pos(s, p); for (n, i) in faces.iter().enumerate() { for (k, q) in polys[n].iter().enumerate() { if r.contains(*q) { self.uv.sel.insert((*i, k)); } } } } }
        for (n, i) in faces.iter().enumerate() { let selected = (0..polys[n].len()).all(|k| self.uv.sel.contains(&(*i, k))); let p = &polys[n]; if over == Some(*i) || selected { painter.add(egui::Shape::convex_polygon(p.clone(), Color32::from_rgba_unmultiplied(255, 170, 70, if selected { 56 } else { 28 }), Stroke::NONE)); }
            for k in 0..p.len() { painter.line_segment([p[k], p[(k + 1) % p.len()]], Stroke::new(1.0, if selected { crate::theme::EMBER_HI } else { Color32::from_rgba_unmultiplied(232, 222, 196, 170) })); } }
        for c in &self.uv.sel { if let Some(q) = faces.iter().position(|f| *f == c.0).and_then(|n| polys[n].get(c.1)) { painter.circle_filled(*q, 3.0, crate::theme::EMBER_HI); } }
        if let Some(c) = near { if let Some(q) = faces.iter().position(|f| *f == c.0).and_then(|n| polys[n].get(c.1)) { painter.circle_stroke(*q, 5.0, Stroke::new(1.0, crate::theme::BONE)); } }
        if let (Some(s), Some(p)) = (self.uv.boxing, ptr) { painter.rect_stroke(Rect::from_two_pos(s, p), 0.0, Stroke::new(1.0, crate::theme::BONE2), egui::StrokeKind::Outside); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn grid_keeps_every_face_in_its_own_cell() { let mut m = emesh::make_box(2.0, 2.0, 2.0); let all: Vec<usize> = (0..6).collect(); unwrap_grid(&mut m, &all, 0.0); for f in &m.faces { assert!(!f.tx.auto); for u in &f.uv { assert!(u[0] >= -1e-4 && u[0] <= 1.0001 && u[1] >= -1e-4 && u[1] <= 1.0001, "{u:?}"); } } let cell = |f: &emesh::Face| { let c = bounds(f.uv.iter().copied()); (((c.0[0] + 0.01) * 3.0) as i32, ((c.0[1] + 0.01) * 2.0) as i32) }; let cells: HashSet<_> = m.faces.iter().map(cell).collect(); assert_eq!(cells.len(), 6); }
    #[test] fn view_projection_fills_the_square() { let mut m = emesh::make_box(2.0, 4.0, 2.0); let all: Vec<usize> = (0..6).collect(); project_view(&mut m, &all, Vec3::X, Vec3::Y); let (a, b) = bounds(m.faces.iter().flat_map(|f| f.uv.iter().copied())); assert!(a[0].abs() < 1e-4 && a[1].abs() < 1e-4); assert!((b[1] - 1.0).abs() < 1e-4); assert!((b[0] - 0.5).abs() < 1e-4, "keeps its proportions: {b:?}"); }
    #[test] fn mirrored_side_copies_the_layout() { let mut m = emesh::make_box(2.0, 2.0, 2.0); let all: Vec<usize> = (0..6).collect(); unwrap_grid(&mut m, &all, 0.0); assert_eq!(share_mirrored(&mut m, &all), 1); let (l, r) = (m.faces.iter().find(|f| m.face_center(f).x < -0.5).unwrap(), m.faces.iter().find(|f| m.face_center(f).x > 0.5).unwrap()); for (k, v) in l.v.iter().enumerate() { let p = emesh::v3(m.verts[*v as usize]); let o = r.v.iter().position(|w| (emesh::v3(m.verts[*w as usize]) - Vec3::new(-p.x, p.y, p.z)).length() < 0.01).unwrap(); assert_eq!(l.uv[k], r.uv[o]); } }
    #[test] fn welded_finds_shared_corners_only_at_the_same_spot() { let mut m = emesh::make_box(2.0, 2.0, 2.0); for f in &mut m.faces { f.uv = vec![[0.0, 0.0]; f.v.len()]; } let all: Vec<usize> = (0..6).collect(); assert_eq!(welded(&m, &all, (0, 0)).len(), 3); m.faces[1].uv = vec![[0.5, 0.5]; m.faces[1].v.len()]; assert!(welded(&m, &all, (0, 0)).len() <= 3); }
    #[test] fn round_projection_wraps() { let mut m = emesh::make_box(2.0, 2.0, 2.0); let all: Vec<usize> = (0..6).collect(); project_round(&mut m, &all, 0); assert!(m.faces.iter().all(|f| f.uv.len() == f.v.len() && f.uv.iter().all(|u| u[1] >= -0.001 && u[1] <= 1.001))); project_round(&mut m, &all, 1); assert!(m.faces.iter().all(|f| f.uv.iter().all(|u| u[1] >= -0.001 && u[1] <= 1.001))); }
    #[test] fn layout_png_decodes() { let mut m = emesh::make_box(2.0, 2.0, 2.0); let all: Vec<usize> = (0..6).collect(); unwrap_grid(&mut m, &all, 0.0); let b = layout_png(&m, &all, 64, 64); assert!(crate::project::decode_rgba(&b).is_some_and(|(_, _, p)| p.chunks(4).any(|c| c[3] == 255))); }
}
