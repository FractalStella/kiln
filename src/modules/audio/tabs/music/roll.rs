use super::model::*;
use eframe::egui::{self, Align2, Color32, FontId, Key, PointerButton, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

const KEYW: f32 = 58.0;
const RULER: f32 = 24.0;
const KH: f32 = 14.0;
const LOW: i32 = 12;
const HIGH: i32 = 108;
const VEL_H: f32 = 74.0;
pub const TRACK_COLORS: [Color32; 8] = [
    Color32::from_rgb(232, 64, 12),
    Color32::from_rgb(47, 122, 217),
    Color32::from_rgb(47, 158, 106),
    Color32::from_rgb(200, 160, 32),
    Color32::from_rgb(162, 79, 200),
    Color32::from_rgb(217, 63, 124),
    Color32::from_rgb(22, 154, 168),
    Color32::from_rgb(122, 106, 74),
];
pub const SNAPS: [(f32, &str); 6] =
    [(1.0, "Beat (1/4)"), (0.5, "1/8"), (0.25, "1/16"), (0.125, "1/32"), (1.0 / 3.0, "Triplet 1/8"), (0.0, "Off")];
fn is_black(p: i32) -> bool {
    matches!(p.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Select,
    Erase,
}
enum Drag {
    Band { x0: f32, y0: f32, x1: f32, y1: f32, add: bool },
    Move { orig: Vec<(usize, f32, i32)>, b0: f32, p0: i32, anchor: usize },
    Resize { idx: usize, t0: f32, created: bool },
    Erase,
    Loop { b0: f32 },
    Key,
    Vel,
}
pub struct RollUi {
    pub tool: Tool,
    pub snap: f32,
    pub ppb: f32,
    pub sx: f32,
    pub sy: f32,
    pub sel: Vec<usize>,
    pub clip: Vec<Note>,
    pub start: f32,
    pub last_len: f32,
    pub track: usize,
    drag: Option<Drag>,
    inited: bool,
    fit: bool,
}
impl Default for RollUi {
    fn default() -> Self {
        Self {
            tool: Tool::Pen,
            snap: 0.25,
            ppb: 48.0,
            sx: 0.0,
            sy: 0.0,
            sel: vec![],
            clip: vec![],
            start: 0.0,
            last_len: 1.0,
            track: 0,
            drag: None,
            inited: false,
            fit: false,
        }
    }
}
#[derive(Default)]
pub struct Out {
    pub commit: bool,
    pub audition: Option<(usize, i32, f32, f32)>,
    pub loop_changed: bool,
    pub toggle_play: bool,
}

impl RollUi {
    fn snap_v(&self, b: f32, floor: bool) -> f32 {
        if self.snap > 0.0 { (if floor { (b / self.snap + 1e-6).floor() } else { (b / self.snap).round() }) * self.snap } else { b }
    }
}
fn beats(r: &RollData) -> f32 {
    r.bars as f32 * r.ts[0] as f32 * (4.0 / r.ts[1].max(1) as f32)
}

pub fn toolbar(ui: &mut egui::Ui, st: &mut RollUi, song: &Song) {
    let Some(r) = &song.roll else { return };
    ui.horizontal(|ui| {
        for (t, l) in [(Tool::Pen, "Pen"), (Tool::Select, "Select"), (Tool::Erase, "Erase")] {
            if ui.selectable_label(st.tool == t, l).clicked() {
                st.tool = t;
            }
        }
        ui.label(egui::RichText::new("snap").small().weak());
        egui::ComboBox::from_id_salt("rollsnap")
            .width(100.0)
            .selected_text(SNAPS.iter().find(|s| (s.0 - st.snap).abs() < 1e-4).map_or("Off", |s| s.1))
            .show_ui(ui, |ui| {
                for (v, l) in SNAPS {
                    if ui.selectable_label((v - st.snap).abs() < 1e-4, l).clicked() {
                        st.snap = v;
                    }
                }
            });
        if crate::theme::icon_btn(ui, "minus", "Less").clicked() {
            st.ppb = (st.ppb / 1.25).max(8.0);
        }
        if crate::theme::icon_btn(ui, "plus", "Add").clicked() {
            st.ppb = (st.ppb * 1.25).min(240.0);
        }
        if crate::theme::small(ui, "Fit").clicked() {
            st.fit = true;
        }
        ui.add_space(8.0);
        let ti = st.track.min(r.tracks.len().saturating_sub(1));
        if let Some(t) = r.tracks.get(ti) {
            let (rc, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
            ui.painter().rect_filled(rc, 2.0, TRACK_COLORS[ti % 8]);
            ui.label(&t.name);
        }
        crate::forge_ui::callout(
            ui,
            crate::forge_ui::Tone::Teal,
            "click = note, drag edge = length, right-click = delete, Shift+drag ruler = loop, Ctrl+wheel = zoom",
        );
    });
}

pub fn show(ui: &mut egui::Ui, id: egui::Id, st: &mut RollUi, song: &mut Song, play_beat: Option<f32>, out: &mut Out) {
    let Some(r) = song.roll.as_mut() else { return };
    if r.tracks.is_empty() {
        return;
    }
    st.track = st.track.min(r.tracks.len() - 1);
    let ti = st.track;
    let avail = ui.available_rect_before_wrap();
    if avail.width() < 200.0 || avail.height() < 150.0 {
        return;
    }
    let (canvas, vel) = (
        Rect::from_min_max(avail.min, pos2(avail.max.x, avail.max.y - VEL_H - 4.0)),
        Rect::from_min_max(pos2(avail.min.x, avail.max.y - VEL_H), avail.max),
    );
    let resp = ui.interact(canvas, id, Sense::click_and_drag());
    let vresp = ui.interact(vel, id.with("vel"), Sense::click_and_drag());
    let (w, h) = (canvas.width(), canvas.height());
    if !st.inited {
        st.inited = true;
        st.sy = (HIGH - 82) as f32 * KH;
    }
    if st.fit {
        st.fit = false;
        st.ppb = ((w - KEYW - 20.0) / beats(r).max(1.0)).clamp(8.0, 240.0);
        st.sx = 0.0;
    }
    let (ppb, sx, sy) = (st.ppb, st.sx, st.sy);
    let _bx = |b: f32| canvas.min.x + KEYW + b * ppb - sx;
    let _py = |p: i32| canvas.min.y + RULER + (HIGH - p) as f32 * KH - sy;
    let xb = |x: f32| (x - canvas.min.x - KEYW + sx) / ppb;
    let _yp = |y: f32| HIGH - ((y - canvas.min.y - RULER + sy) / KH).floor() as i32;
    let focused = ui.memory(|m| m.has_focus(id));
    let pos = ui.input(|i| i.pointer.interact_pos());
    let hover = resp.hovered();

    if hover {
        let (zd, sd, shift) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.modifiers.shift));
        if (zd - 1.0).abs() > 1e-3 {
            if let Some(p) = pos {
                let bt = xb(p.x);
                st.ppb = (st.ppb * zd).clamp(8.0, 240.0);
                st.sx = bt * st.ppb - (p.x - canvas.min.x - KEYW);
            }
        } else {
            st.sx -= sd.x + if shift { sd.y } else { 0.0 };
            if !shift {
                st.sy -= sd.y;
            }
        }
        if ui.input(|i| i.pointer.button_down(PointerButton::Middle)) {
            let d = ui.input(|i| i.pointer.delta());
            st.sx -= d.x;
            st.sy -= d.y;
        }
    }
    let tot_w = KEYW + beats(r) * st.ppb + 40.0;
    let tot_h = RULER + (HIGH - LOW + 1) as f32 * KH + 20.0;
    st.sx = st.sx.clamp(0.0, (tot_w - w).max(0.0));
    st.sy = st.sy.clamp(0.0, (tot_h - h).max(0.0));
    let (ppb, sx, sy) = (st.ppb, st.sx, st.sy);
    let bx = |b: f32| canvas.min.x + KEYW + b * ppb - sx;
    let py = |p: i32| canvas.min.y + RULER + (HIGH - p) as f32 * KH - sy;
    let xb = |x: f32| (x - canvas.min.x - KEYW + sx) / ppb;
    let yp = |y: f32| HIGH - ((y - canvas.min.y - RULER + sy) / KH).floor() as i32;

    let (pressed, down, released, sec_pressed) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.pointer.button_pressed(PointerButton::Secondary),
        )
    });
    let shift = ui.input(|i| i.modifiers.shift);
    let ctrl = ui.input(|i| i.modifiers.command);
    let alt = ui.input(|i| i.modifiers.alt);
    let beats_total = beats(r);
    let _ = beats_total;
    if (pressed || sec_pressed) && hover && st.drag.is_none() {
        if let Some(p) = pos {
            ui.memory_mut(|m| {
                m.request_focus(id);
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: false },
                );
            });
            let (x, y) = (p.x - canvas.min.x, p.y - canvas.min.y);
            let b = xb(p.x);
            let pit = yp(p.y);
            if y < RULER && pressed {
                let b = st.snap_v(b, false).max(0.0);
                if shift || alt {
                    st.drag = Some(Drag::Loop { b0: b });
                    r.loop_ = LoopRegion { on: true, start: b, end: b + 1.0 };
                } else {
                    st.start = b;
                }
            } else if x < KEYW && y >= RULER {
                out.audition = Some((ti, pit, 0.4, 0.85));
                st.drag = Some(Drag::Key);
            } else if y >= RULER {
                let hit = r.tracks[ti].notes.iter().rposition(|n| n.p == pit && b >= n.t && b <= n.t + n.d.max(3.0 / ppb));
                if sec_pressed || st.tool == Tool::Erase {
                    if let Some(i) = hit {
                        r.tracks[ti].notes.remove(i);
                        st.sel.clear();
                        out.commit = true;
                    }
                    st.drag = Some(Drag::Erase);
                } else if let Some(i) = hit {
                    if st.tool == Tool::Select && shift {
                        if let Some(k) = st.sel.iter().position(|s| *s == i) {
                            st.sel.remove(k);
                        } else {
                            st.sel.push(i);
                        }
                    } else {
                        if !st.sel.contains(&i) {
                            st.sel = vec![i];
                        }
                        if ctrl {
                            let copies: Vec<Note> = st.sel.iter().map(|s| r.tracks[ti].notes[*s]).collect();
                            let base = r.tracks[ti].notes.len();
                            r.tracks[ti].notes.extend(copies);
                            st.sel = (base..r.tracks[ti].notes.len()).collect();
                        }
                        let n = r.tracks[ti].notes[i];
                        let near_edge = bx(n.t + n.d) - p.x < 7.0 && st.sel.len() == 1;
                        out.audition = Some((ti, n.p, 0.25, n.v / 127.0));
                        st.drag = Some(if near_edge {
                            Drag::Resize { idx: i, t0: n.t, created: false }
                        } else {
                            Drag::Move {
                                orig: st.sel.iter().map(|s| (*s, r.tracks[ti].notes[*s].t, r.tracks[ti].notes[*s].p)).collect(),
                                b0: b,
                                p0: pit,
                                anchor: i,
                            }
                        });
                    }
                } else if st.tool == Tool::Select {
                    if !shift {
                        st.sel.clear();
                    }
                    st.drag = Some(Drag::Band { x0: p.x, y0: p.y, x1: p.x, y1: p.y, add: shift });
                } else if (0..=127).contains(&pit) {
                    let t = st.snap_v(b, true).max(0.0);
                    r.tracks[ti].notes.push(Note { t, d: st.last_len, p: pit, v: 100.0 });
                    let idx = r.tracks[ti].notes.len() - 1;
                    st.sel = vec![idx];
                    out.audition = Some((ti, pit, 0.25, 0.8));
                    st.drag = Some(Drag::Resize { idx, t0: t, created: true });
                }
            }
        }
    }
    if let (Some(p), true) = (pos, down) {
        let b = xb(p.x);
        let snap = st.snap;
        let drag = st.drag.take();
        st.drag = match drag {
            Some(Drag::Erase) => {
                if let Some(i) = r.tracks[ti].notes.iter().rposition(|n| n.p == yp(p.y) && b >= n.t && b <= n.t + n.d.max(3.0 / ppb)) {
                    r.tracks[ti].notes.remove(i);
                    st.sel.clear();
                    out.commit = true;
                }
                Some(Drag::Erase)
            }
            Some(Drag::Loop { b0 }) => {
                let b = st.snap_v(b, false).max(0.0);
                r.loop_.start = b0.min(b);
                r.loop_.end = if b.max(b0) > 0.0 { b0.max(b) } else { b0 + 1.0 };
                out.loop_changed = true;
                Some(Drag::Loop { b0 })
            }
            Some(Drag::Band { x0, y0, add, .. }) => {
                let (lx, hx, ly, hy) = (x0.min(p.x), x0.max(p.x), y0.min(p.y), y0.max(p.y));
                if !add {
                    st.sel.clear();
                }
                for (i, n) in r.tracks[ti].notes.iter().enumerate() {
                    let (nx, nw, ny) = (bx(n.t), n.d * ppb, py(n.p));
                    if nx < hx && nx + nw > lx && ny < hy && ny + KH > ly && !st.sel.contains(&i) {
                        st.sel.push(i);
                    }
                }
                Some(Drag::Band { x0, y0, x1: p.x, y1: p.y, add })
            }
            Some(Drag::Move { orig, b0, p0, anchor }) => {
                let db = if snap > 0.0 { ((b - b0) / snap).round() * snap } else { b - b0 };
                let dp = yp(p.y) - p0;
                let min_t = orig.iter().map(|o| o.1).fold(f32::MAX, f32::min);
                let (max_p, min_p) = (orig.iter().map(|o| o.2).max().unwrap_or(0), orig.iter().map(|o| o.2).min().unwrap_or(0));
                let (dbf, dpf) = (db.max(-min_t), dp.clamp(-min_p, 127 - max_p));
                for o in &orig {
                    if let Some(n) = r.tracks[ti].notes.get_mut(o.0) {
                        let np = o.2 + dpf;
                        if o.0 == anchor && n.p != np {
                            out.audition = Some((ti, np, 0.15, 0.7));
                        }
                        n.t = o.1 + dbf;
                        n.p = np;
                    }
                }
                Some(Drag::Move { orig, b0, p0, anchor })
            }
            Some(Drag::Resize { idx, t0, created }) => {
                let end = if snap > 0.0 { st.snap_v(b, false).max(t0 + snap) } else { b.max(t0 + 0.05) };
                if let Some(n) = r.tracks[ti].notes.get_mut(idx) {
                    n.d = (end - t0).max(if snap > 0.0 { snap } else { 0.05 });
                }
                Some(Drag::Resize { idx, t0, created })
            }
            d => d,
        };
    }
    let vel_set = |st: &mut RollUi, r: &mut RollData, p: egui::Pos2| {
        let v = ((VEL_H - 2.0 - (p.y - vel.min.y)) / (VEL_H - 12.0) * 127.0).round().clamp(1.0, 127.0);
        let mut best: Option<usize> = None;
        let mut bd = 9.0;
        for (i, n) in r.tracks[ti].notes.iter().enumerate() {
            let dx = (bx(n.t) + 2.0 - p.x).abs();
            if dx < bd {
                bd = dx;
                best = Some(i);
            }
        }
        if let Some(b) = best {
            if st.sel.contains(&b) {
                for s in st.sel.clone() {
                    if let Some(n) = r.tracks[ti].notes.get_mut(s) {
                        n.v = v;
                    }
                }
            } else {
                r.tracks[ti].notes[b].v = v;
            }
        }
    };
    if let Some(p) = pos {
        if vresp.hovered() && pressed && p.x - vel.min.x > KEYW {
            st.drag = Some(Drag::Vel);
            vel_set(st, r, p);
        } else if matches!(st.drag, Some(Drag::Vel)) && down {
            vel_set(st, r, p);
        }
    }
    if released || (!down && st.drag.is_some()) {
        if let Some(d) = st.drag.take() {
            match d {
                Drag::Resize { idx, created, .. } => {
                    if let Some(n) = r.tracks[ti].notes.get(idx) {
                        st.last_len = n.d;
                    }
                    let _ = created;
                    out.commit = true;
                }
                Drag::Move { .. } | Drag::Erase | Drag::Vel => out.commit = true,
                Drag::Loop { .. } => {
                    out.loop_changed = true;
                    out.commit = true;
                }
                _ => {}
            }
            let end = r.tracks[ti].notes.iter().map(|n| n.t + n.d).fold(0.0, f32::max);
            if end > beats(r) {
                r.bars = (end / (r.ts[0] as f32 * (4.0 / r.ts[1].max(1) as f32))).ceil() as u32;
            }
        }
    }
    if focused {
        let evs: Vec<(Key, egui::Modifiers)> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(
                    |e| if let egui::Event::Key { key, pressed: true, modifiers, .. } = e { Some((*key, *modifiers)) } else { None },
                )
                .collect()
        });
        let copy = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy)));
        let paste = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
        let mut did_copy = copy;
        let mut did_paste = paste;
        for (k, m) in evs {
            let n_notes = r.tracks[ti].notes.len();
            st.sel.retain(|s| *s < n_notes);
            match k {
                Key::Delete | Key::Backspace if !st.sel.is_empty() => {
                    let sel = st.sel.clone();
                    let mut i = 0;
                    r.tracks[ti].notes.retain(|_| {
                        let keep = !sel.contains(&i);
                        i += 1;
                        keep
                    });
                    st.sel.clear();
                    out.commit = true;
                }
                Key::A if m.command => st.sel = (0..n_notes).collect(),
                Key::C if m.command && !did_copy => {
                    did_copy = true;
                    st.clip = st.sel.iter().map(|s| r.tracks[ti].notes[*s]).collect();
                }
                Key::V if m.command && !did_paste && !st.clip.is_empty() => {
                    did_paste = true;
                    let m0 = st.clip.iter().map(|n| n.t).fold(f32::MAX, f32::min);
                    let base = r.tracks[ti].notes.len();
                    let at = st.start;
                    for n in st.clip.clone() {
                        r.tracks[ti].notes.push(Note { t: n.t - m0 + at, ..n });
                    }
                    st.sel = (base..r.tracks[ti].notes.len()).collect();
                    out.commit = true;
                }
                Key::D if m.command && !st.sel.is_empty() => {
                    let (lo, hi) = st.sel.iter().fold((f32::MAX, 0f32), |a, s| {
                        let n = r.tracks[ti].notes[*s];
                        (a.0.min(n.t), a.1.max(n.t + n.d))
                    });
                    let len = hi - lo;
                    let base = r.tracks[ti].notes.len();
                    for s in st.sel.clone() {
                        let n = r.tracks[ti].notes[s];
                        r.tracks[ti].notes.push(Note { t: n.t + len, ..n });
                    }
                    st.sel = (base..r.tracks[ti].notes.len()).collect();
                    out.commit = true;
                }
                Key::Escape => st.sel.clear(),
                Key::Space => out.toggle_play = true,
                Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown if !st.sel.is_empty() => {
                    let step = if st.snap > 0.0 { st.snap } else { 0.25 };
                    let f = if m.shift { 4.0 } else { 1.0 };
                    let (dx, dy) = match k {
                        Key::ArrowLeft => (-1.0, 0),
                        Key::ArrowRight => (1.0, 0),
                        Key::ArrowUp => (0.0, 1),
                        _ => (0.0, -1),
                    };
                    for s in st.sel.clone() {
                        let n = &mut r.tracks[ti].notes[s];
                        n.t = (n.t + dx * step * f).max(0.0);
                        n.p = (n.p + dy * if m.shift { 12 } else { 1 }).clamp(0, 127);
                    }
                    out.commit = true;
                }
                _ => {}
            }
        }
    }

    let painter = ui.painter_at(avail);
    let c_bg = Color32::from_rgb(27, 22, 20);
    let c_black = Color32::from_rgb(22, 17, 16);
    let c_line = Color32::from_rgb(45, 36, 33);
    let c_beat = Color32::from_rgb(60, 48, 45);
    let c_bar = Color32::from_rgb(92, 73, 69);
    painter.rect_filled(canvas, 0.0, c_bg);
    for p in LOW..=HIGH {
        let y = py(p);
        if y > canvas.max.y || y + KH < canvas.min.y + RULER {
            continue;
        }
        painter.rect_filled(
            Rect::from_min_size(pos2(canvas.min.x + KEYW, y), vec2(w - KEYW, KH)),
            0.0,
            if is_black(p) { c_black } else { c_bg },
        );
        if p % 12 == 0 {
            painter.rect_filled(Rect::from_min_size(pos2(canvas.min.x + KEYW, y + KH - 1.0), vec2(w - KEYW, 1.0)), 0.0, c_beat);
        }
    }
    let bpbar = r.ts[0] as f32 * (4.0 / r.ts[1].max(1) as f32);
    let total = beats(r);
    let b0 = xb(canvas.min.x + KEYW).floor().max(0.0);
    let b1 = xb(canvas.max.x).ceil().min(total);
    let sub = if st.snap > 0.0 && st.snap * ppb >= 10.0 {
        st.snap
    } else if ppb >= 24.0 {
        1.0
    } else {
        0.0
    };
    if sub > 0.0 {
        let mut b = (b0 / sub).ceil() * sub;
        while b <= b1 + 1e-4 {
            let x = bx(b).round();
            painter.rect_filled(Rect::from_min_size(pos2(x, canvas.min.y + RULER), vec2(1.0, h - RULER)), 0.0, c_line);
            b += sub;
        }
    }
    let mut b = b0;
    while b <= b1 {
        let x = bx(b).round();
        painter.rect_filled(
            Rect::from_min_size(pos2(x, canvas.min.y + RULER), vec2(1.0, h - RULER)),
            0.0,
            if (b % bpbar).abs() < 1e-4 { c_bar } else { c_beat },
        );
        b += 1.0;
    }
    if r.loop_.on {
        let (x0, x1) = (bx(r.loop_.start), bx(r.loop_.end));
        painter.rect_filled(
            Rect::from_min_max(pos2(x0, canvas.min.y + RULER), pos2(x1, canvas.max.y)),
            0.0,
            Color32::from_rgba_unmultiplied(200, 255, 100, 26),
        );
    }
    let body = Rect::from_min_max(pos2(canvas.min.x + KEYW, canvas.min.y + RULER), canvas.max);
    let bp = ui.painter_at(body);
    for (k, tr) in r.tracks.iter().enumerate() {
        let col = TRACK_COLORS[k % 8];
        let active = k == ti;
        for (i, n) in tr.notes.iter().enumerate() {
            let (x, nw, y) = (bx(n.t), (n.d * ppb).max(3.0), py(n.p));
            if x > canvas.max.x || x + nw < body.min.x || y > canvas.max.y || y + KH < body.min.y {
                continue;
            }
            let c = if active { col } else { Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 70) };
            let nr = Rect::from_min_size(pos2(x, y + 1.0), vec2(nw - 1.0, KH - 2.0));
            bp.rect_filled(nr, 0.0, c);
            if active {
                bp.rect_filled(
                    Rect::from_min_size(pos2(x, y + KH - 4.0), vec2((nw - 1.0) * (n.v / 127.0).clamp(0.0, 1.0), 2.0)),
                    0.0,
                    Color32::from_black_alpha(90),
                );
                if st.sel.contains(&i) {
                    bp.rect_stroke(nr.shrink(0.5), 0.0, Stroke::new(2.0, Color32::from_rgb(255, 210, 63)), StrokeKind::Inside);
                }
            }
        }
    }
    if let Some(Drag::Band { x0, y0, x1, y1, .. }) = &st.drag {
        bp.rect_stroke(
            Rect::from_two_pos(pos2(*x0, *y0), pos2(*x1, *y1)),
            0.0,
            Stroke::new(1.0, Color32::from_rgb(255, 210, 63)),
            StrokeKind::Inside,
        );
    }
    if let Some(pb) = play_beat {
        let x = bx(pb);
        bp.rect_filled(Rect::from_min_size(pos2(x - 1.0, body.min.y), vec2(2.0, body.height())), 0.0, Color32::from_rgb(185, 227, 75));
    }
    painter.rect_filled(Rect::from_min_size(canvas.min, vec2(w, RULER)), 0.0, Color32::from_rgb(45, 36, 33));
    let rp = ui.painter_at(Rect::from_min_size(pos2(canvas.min.x + KEYW, canvas.min.y), vec2(w - KEYW, RULER)));
    let mut b = b0;
    while b <= b1 {
        let x = bx(b);
        if (b % bpbar).abs() < 1e-4 {
            rp.text(
                pos2(x + 4.0, canvas.min.y + RULER / 2.0 - 2.0),
                Align2::LEFT_CENTER,
                format!("{}", (b / bpbar) as i32 + 1),
                FontId::monospace(crate::theme::text::SMALL),
                Color32::from_rgb(207, 196, 166),
            );
            rp.rect_filled(
                Rect::from_min_size(pos2(x.round(), canvas.min.y + 2.0), vec2(1.0, RULER - 2.0)),
                0.0,
                Color32::from_white_alpha(80),
            );
        } else if ppb >= 36.0 {
            rp.rect_filled(
                Rect::from_min_size(pos2(x.round(), canvas.min.y + RULER - 6.0), vec2(1.0, 6.0)),
                0.0,
                Color32::from_white_alpha(34),
            );
        }
        b += 1.0;
    }
    if r.loop_.on {
        rp.rect_filled(
            Rect::from_min_max(pos2(bx(r.loop_.start), canvas.min.y + RULER - 5.0), pos2(bx(r.loop_.end), canvas.min.y + RULER - 1.0)),
            0.0,
            Color32::from_rgb(185, 227, 75),
        );
    }
    let sxm = bx(st.start);
    rp.add(egui::Shape::convex_polygon(
        vec![
            pos2(sxm - 5.0, canvas.min.y + RULER - 8.0),
            pos2(sxm + 5.0, canvas.min.y + RULER - 8.0),
            pos2(sxm, canvas.min.y + RULER - 1.0),
        ],
        Color32::from_rgb(255, 210, 63),
        Stroke::NONE,
    ));
    painter.rect_filled(
        Rect::from_min_max(pos2(canvas.min.x, canvas.min.y + RULER), pos2(canvas.min.x + KEYW, canvas.max.y)),
        0.0,
        Color32::from_rgb(217, 208, 182),
    );
    let kp = ui.painter_at(Rect::from_min_max(pos2(canvas.min.x, canvas.min.y + RULER), pos2(canvas.min.x + KEYW, canvas.max.y)));
    for p in LOW..=HIGH {
        let y = py(p);
        if y > canvas.max.y || y + KH < canvas.min.y + RULER {
            continue;
        }
        let blk = is_black(p);
        kp.rect_filled(
            Rect::from_min_size(pos2(canvas.min.x, y), vec2(if blk { KEYW * 0.62 } else { KEYW }, KH - 1.0)),
            0.0,
            if blk { Color32::from_rgb(45, 36, 33) } else { Color32::from_rgb(239, 231, 207) },
        );
        if p % 12 == 0 {
            kp.text(
                pos2(canvas.min.x + 6.0, y + KH / 2.0),
                Align2::LEFT_CENTER,
                note_name(p),
                FontId::monospace(crate::theme::text::SMALL),
                Color32::from_rgb(32, 26, 24),
            );
        }
    }
    painter.rect_filled(
        Rect::from_min_size(pos2(canvas.min.x + KEYW - 1.0, canvas.min.y), vec2(1.0, h)),
        0.0,
        Color32::from_rgb(32, 26, 24),
    );
    painter.rect_filled(vel, 0.0, Color32::from_rgb(22, 17, 16));
    painter.rect_filled(Rect::from_min_size(vel.min, vec2(KEYW, VEL_H)), 0.0, Color32::from_rgb(45, 36, 33));
    painter.text(
        vel.min + vec2(4.0, 10.0),
        Align2::LEFT_CENTER,
        "VELOCITY",
        FontId::monospace(crate::theme::text::SMALL),
        Color32::from_rgb(207, 196, 166),
    );
    let vp = ui.painter_at(Rect::from_min_max(pos2(vel.min.x + KEYW, vel.min.y), vel.max));
    let col = TRACK_COLORS[ti % 8];
    for (i, n) in r.tracks[ti].notes.iter().enumerate() {
        let x = bx(n.t);
        if x < vel.min.x + KEYW || x > vel.max.x {
            continue;
        }
        let hh = (n.v / 127.0).clamp(0.0, 1.0) * (VEL_H - 12.0);
        vp.rect_filled(
            Rect::from_min_size(pos2(x, vel.max.y - hh - 2.0), vec2(4.0, hh)),
            0.0,
            if st.sel.contains(&i) { Color32::from_rgb(255, 210, 63) } else { col },
        );
    }
    ui.advance_cursor_after_rect(avail);
}
