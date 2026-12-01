use super::clip::*;
use crate::tabs::build::model::{BuildScene, ObjId};
use egui::{Color32, Pos2, Rect, Stroke, pos2, vec2};
use std::collections::HashSet;

const LEFT: f32 = 190.0;
const TOP: f32 = 24.0;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Curve {
    pub obj: ObjId,
    pub chan: Chan,
    pub part: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Scrub,
    Keys,
    Handle(usize, i32, bool),
    Pan,
    Box(Pos2),
}

pub struct GraphState {
    pub from: f32,
    pub to: f32,
    pub low: f32,
    pub high: f32,
    pub muted: HashSet<Curve>,
    pub chosen: HashSet<(Curve, i32)>,
    held: Option<(Held, Pos2)>,
    held_curve: Option<Curve>,
    framed: Option<(u32, Vec<ObjId>)>,
    pub only_selected_axis: Option<usize>,
}
impl Default for GraphState {
    fn default() -> Self {
        GraphState {
            from: -0.1,
            to: 2.2,
            low: -1.0,
            high: 1.0,
            muted: HashSet::new(),
            chosen: HashSet::new(),
            held: None,
            held_curve: None,
            framed: None,
            only_selected_axis: None,
        }
    }
}

#[derive(Default)]
pub struct Outcome {
    pub changed: bool,
    pub commit: bool,
}

pub fn shown(chan: &Chan, v: f32) -> f32 {
    if *chan == Chan::Rot { v.to_degrees() } else { v }
}
pub fn stored(chan: &Chan, v: f32) -> f32 {
    if *chan == Chan::Rot { v.to_radians() } else { v }
}

fn parts(chan: &Chan) -> usize {
    if matches!(chan, Chan::Morph(_)) { 1 } else { 3 }
}
fn colour(chan: &Chan, part: usize) -> Color32 {
    let base = [Color32::from_rgb(232, 90, 78), Color32::from_rgb(130, 205, 80), Color32::from_rgb(84, 150, 240)];
    match chan {
        Chan::Pos => base[part],
        Chan::Rot => [Color32::from_rgb(255, 146, 120), Color32::from_rgb(185, 227, 120), Color32::from_rgb(140, 190, 255)][part],
        Chan::Scl => [Color32::from_rgb(190, 90, 100), Color32::from_rgb(100, 165, 100), Color32::from_rgb(100, 120, 190)][part],
        Chan::Morph(_) => Color32::from_rgb(235, 190, 80),
    }
}

pub fn curves_of(anim: &Anim, objs: &[ObjId]) -> Vec<Curve> {
    let mut out = vec![];
    let list: Vec<ObjId> =
        if objs.iter().any(|o| anim.tracks.contains_key(o)) { objs.to_vec() } else { anim.tracks.keys().copied().collect() };
    for id in list {
        if let Some(t) = anim.tracks.get(&id) {
            for c in t.chans() {
                for part in 0..parts(&c) {
                    out.push(Curve { obj: id, chan: c.clone(), part });
                }
            }
        }
    }
    out
}

fn keys_of<'a>(anim: &'a Anim, c: &Curve) -> Option<&'a Vec<Key>> {
    anim.tracks.get(&c.obj)?.chan(&c.chan)
}

pub fn frame_values(anim: &Anim, curves: &[Curve]) -> (f32, f32) {
    let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
    for c in curves {
        if let Some(keys) = keys_of(anim, c) {
            for k in keys {
                let v = shown(&c.chan, k.v[c.part]);
                low = low.min(v);
                high = high.max(v);
            }
        }
    }
    if !low.is_finite() {
        return (-1.0, 1.0);
    }
    let pad = ((high - low) * 0.15).max(0.25);
    (low - pad, high + pad)
}

fn nice_step(span: f32, lines: f32) -> f32 {
    let raw = (span / lines.max(1.0)).max(1e-6);
    let mag = 10f32.powf(raw.log10().floor());
    let n = raw / mag;
    mag * if n <= 1.0 {
        1.0
    } else if n <= 2.0 {
        2.0
    } else if n <= 5.0 {
        5.0
    } else {
        10.0
    }
}

pub fn handles(keys: &[Key], i: usize, part: usize) -> (Option<[f32; 2]>, Option<[f32; 2]>) {
    let k = keys[i];
    let inward = (i > 0 && keys[i - 1].e == Ease::Bezier).then(|| {
        let span = k.t - keys[i - 1].t;
        k.b.map_or([-span / 3.0, 0.0], |b| b.before[part])
    });
    let outward = (k.e == Ease::Bezier && i + 1 < keys.len()).then(|| {
        let span = keys[i + 1].t - k.t;
        k.b.map_or([span / 3.0, 0.0], |b| b.after[part])
    });
    (inward, outward)
}

pub fn set_handle(keys: &mut [Key], i: usize, part: usize, after: bool, to: [f32; 2], mirrored: bool) {
    let spans = (if i > 0 { keys[i].t - keys[i - 1].t } else { 0.0 }, if i + 1 < keys.len() { keys[i + 1].t - keys[i].t } else { 0.0 });
    let mut b = keys[i].b.unwrap_or_else(|| Bez::flat(spans.0, spans.1));
    let (mine, span, other_span) = if after {
        ([to[0].clamp(0.0, spans.1.max(0.0)), to[1]], spans.1, spans.0)
    } else {
        ([to[0].clamp(-spans.0.max(0.0), 0.0), to[1]], spans.0, spans.1)
    };
    let _ = span;
    if after {
        b.after[part] = mine;
    } else {
        b.before[part] = mine;
    }
    if mirrored && other_span > 0.0 && mine[0].abs() > 1e-5 {
        let other = if after { &mut b.before[part] } else { &mut b.after[part] };
        let slope = mine[1] / mine[0];
        let x = other[0];
        *other = [x, slope * x];
    }
    keys[i].b = Some(b);
}

pub fn show(
    ui: &mut egui::Ui,
    g: &mut GraphState,
    anim: &mut Anim,
    scene: &BuildScene,
    objs: &[ObjId],
    time: &mut f32,
    playing: &mut bool,
) -> Outcome {
    let mut out = Outcome::default();
    let avail = ui.available_size();
    let (rect, resp) = ui.allocate_exact_size(avail, egui::Sense::click_and_drag());
    let ctx = ui.ctx().clone();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(20, 16, 15));
    let curves = curves_of(anim, objs);
    let visible: Vec<Curve> =
        curves.iter().filter(|c| !g.muted.contains(*c) && g.only_selected_axis.map_or(true, |a| a == c.part)).cloned().collect();
    let identity = (anim.id, objs.to_vec());
    if g.framed.as_ref() != Some(&identity) {
        g.framed = Some(identity);
        g.from = -anim.length * 0.04;
        g.to = anim.length * 1.08;
        (g.low, g.high) = frame_values(anim, &visible);
        g.chosen.clear();
    }
    let plot = Rect::from_min_max(pos2(rect.left() + LEFT, rect.top() + TOP), rect.max);
    let tx = |t: f32, g: &GraphState| plot.left() + (t - g.from) / (g.to - g.from).max(1e-4) * plot.width();
    let vy = |v: f32, g: &GraphState| plot.bottom() - (v - g.low) / (g.high - g.low).max(1e-4) * plot.height();
    let xt = |x: f32, g: &GraphState| g.from + (x - plot.left()) / plot.width().max(1.0) * (g.to - g.from);
    let yv = |y: f32, g: &GraphState| g.low + (plot.bottom() - y) / plot.height().max(1.0) * (g.high - g.low);
    let ptr = ctx.input(|i| i.pointer.latest_pos());
    let mods = ctx.input(|i| i.modifiers);
    if resp.hovered() {
        let (dy, dx) = ctx.input(|i| (i.smooth_scroll_delta.y, i.smooth_scroll_delta.x));
        if let Some(p) = ptr {
            if dy != 0.0 && mods.shift {
                let at = yv(p.y, g);
                let k = (-dy * 0.003).exp();
                g.low = at + (g.low - at) * k;
                g.high = at + (g.high - at) * k;
            } else if dy != 0.0 && (mods.command || mods.ctrl) {
                let at = xt(p.x, g);
                let k = (-dy * 0.003).exp();
                g.from = at + (g.from - at) * k;
                g.to = at + (g.to - at) * k;
            } else if dy != 0.0 || dx != 0.0 {
                let t = (g.to - g.from) / plot.width() * dx;
                let v = (g.high - g.low) / plot.height() * dy;
                g.from -= t;
                g.to -= t;
                g.low += v;
                g.high += v;
            }
        }
    }
    let clip = painter.with_clip_rect(plot);
    let tstep = nice_step(g.to - g.from, plot.width() / 70.0);
    let mut t = (g.from / tstep).floor() * tstep;
    while t <= g.to {
        let x = tx(t, g);
        clip.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, Color32::from_rgb(41, 33, 31)));
        if x > plot.left() + 4.0 && (x - tx(*time, g)).abs() > 34.0 {
            painter.text(
                pos2(x + 3.0, rect.top() + 5.0),
                egui::Align2::LEFT_TOP,
                format!("{t:.2}s"),
                egui::FontId::monospace(11.0),
                Color32::from_gray(130),
            );
        }
        t += tstep;
    }
    let vstep = nice_step(g.high - g.low, plot.height() / 34.0);
    let mut v = (g.low / vstep).floor() * vstep;
    while v <= g.high {
        let y = vy(v, g);
        clip.line_segment(
            [pos2(plot.left(), y), pos2(plot.right(), y)],
            Stroke::new(1.0, if v.abs() < vstep * 0.01 { Color32::from_rgb(78, 62, 58) } else { Color32::from_rgb(36, 29, 27) }),
        );
        clip.text(
            pos2(plot.left() + 4.0, y - 2.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{}", (v * 1000.0).round() / 1000.0),
            egui::FontId::monospace(11.0),
            Color32::from_gray(110),
        );
        v += vstep;
    }
    let end = tx(anim.length, g);
    if end < plot.right() {
        clip.rect_filled(Rect::from_min_max(pos2(end, plot.top()), plot.max), 0.0, Color32::from_rgba_unmultiplied(255, 106, 26, 14));
    }
    let mut dots: Vec<(Pos2, Curve, i32)> = vec![];
    let mut grips: Vec<(Pos2, Curve, i32, bool)> = vec![];
    for c in &visible {
        let Some(keys) = keys_of(anim, c) else { continue };
        if keys.is_empty() {
            continue;
        }
        let col = colour(&c.chan, c.part);
        let steps = (plot.width() / 3.0) as usize;
        let line: Vec<Pos2> = (0..=steps)
            .filter_map(|i| {
                let at = xt(plot.left() + i as f32 / steps.max(1) as f32 * plot.width(), g);
                sample_keys(keys, at, c.chan == Chan::Rot).map(|v| pos2(tx(at, g), vy(shown(&c.chan, v[c.part]), g)))
            })
            .collect();
        clip.add(egui::Shape::line(line, Stroke::new(1.4, col)));
        for (i, k) in keys.iter().enumerate() {
            let p = pos2(tx(k.t, g), vy(shown(&c.chan, k.v[c.part]), g));
            let id = ms(k.t);
            let on = g.chosen.contains(&(c.clone(), id));
            if on {
                let (a, b) = handles(keys, i, c.part);
                for (h, after) in [(a, false), (b, true)] {
                    if let Some(h) = h {
                        let q = pos2(tx(k.t + h[0], g), vy(shown(&c.chan, k.v[c.part] + h[1]), g));
                        clip.line_segment([p, q], Stroke::new(1.0, Color32::from_gray(170)));
                        clip.circle_filled(q, 3.5, Color32::from_gray(210));
                        grips.push((q, c.clone(), id, after));
                    }
                }
            }
            clip.rect_filled(Rect::from_center_size(p, vec2(7.0, 7.0)), 1.0, if on { Color32::WHITE } else { col });
            dots.push((p, c.clone(), id));
        }
    }
    let px = tx(*time, g);
    if px >= plot.left() && px <= plot.right() {
        painter.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.5, Color32::from_rgb(185, 227, 75)));
    }
    painter.rect_filled(Rect::from_min_max(rect.min, pos2(rect.left() + LEFT, rect.bottom())), 0.0, Color32::from_rgb(29, 23, 21));
    painter.text(rect.min + vec2(8.0, 6.0), egui::Align2::LEFT_TOP, "CURVES", egui::FontId::monospace(11.0), Color32::from_gray(120));
    let mut toggle: Option<Curve> = None;
    let rows = ((rect.height() - TOP) / 17.0).floor() as usize;
    for (i, c) in curves.iter().take(rows).enumerate() {
        let r = Rect::from_min_size(pos2(rect.left(), rect.top() + TOP + i as f32 * 17.0), vec2(LEFT, 17.0));
        let on = !g.muted.contains(c);
        let name = scene.obj(c.obj).map_or("?", |o| o.name.as_str());
        let part = if parts(&c.chan) == 1 { String::new() } else { format!(" {}", ["X", "Y", "Z"][c.part]) };
        painter.circle_filled(pos2(r.left() + 10.0, r.center().y), 4.0, if on { colour(&c.chan, c.part) } else { Color32::from_gray(70) });
        painter.with_clip_rect(r.shrink2(vec2(2.0, 0.0))).text(
            pos2(r.left() + 20.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            format!("{name}  {}{part}", c.chan.label()),
            egui::FontId::monospace(11.0),
            if on { Color32::from_rgb(232, 222, 196) } else { Color32::from_gray(105) },
        );
        if resp.clicked() && ptr.is_some_and(|p| r.contains(p)) {
            toggle = Some(c.clone());
        }
    }
    if let Some(c) = toggle {
        if !g.muted.remove(&c) {
            g.muted.insert(c);
        }
    }
    if curves.is_empty() {
        clip.text(
            plot.center(),
            egui::Align2::CENTER_CENTER,
            "No keys yet. Key a pose and its curves appear here.",
            egui::FontId::proportional(13.0),
            Color32::from_gray(150),
        );
    }

    let pressed = resp.hovered() && ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary));
    let middle = resp.hovered() && ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Middle));
    if middle {
        if let Some(p) = ptr {
            g.held = Some((Held::Pan, p));
        }
    }
    if pressed {
        if let Some(p) = ptr.filter(|p| p.x >= plot.left()) {
            *playing = false;
            let near = |q: Pos2| q.distance(p) < 8.0;
            if p.y < plot.top() {
                g.held = Some((Held::Scrub, p));
                *time = anim.snap(xt(p.x, g));
            } else if let Some((_, c, id, after)) =
                grips.iter().filter(|x| near(x.0)).min_by(|a, b| a.0.distance(p).total_cmp(&b.0.distance(p)))
            {
                g.held_curve = Some(c.clone());
                g.held = Some((Held::Handle(c.part, *id, *after), p));
            } else if let Some((_, c, id)) = dots.iter().filter(|x| near(x.0)).min_by(|a, b| a.0.distance(p).total_cmp(&b.0.distance(p))) {
                let hit = (c.clone(), *id);
                if mods.shift {
                    if !g.chosen.remove(&hit) {
                        g.chosen.insert(hit);
                    }
                } else if !g.chosen.contains(&hit) {
                    g.chosen.clear();
                    g.chosen.insert(hit);
                }
                g.held = Some((Held::Keys, p));
            } else {
                if !mods.shift {
                    g.chosen.clear();
                }
                g.held = Some((Held::Box(p), p));
            }
        }
    }
    if let (Some((held, last)), Some(p)) = (g.held, ptr) {
        let down = ctx.input(|i| i.pointer.primary_down() || i.pointer.middle_down());
        if down {
            match held {
                Held::Scrub => *time = anim.snap(xt(p.x, g)),
                Held::Pan => {
                    let t = (p.x - last.x) / plot.width() * (g.to - g.from);
                    let v = (p.y - last.y) / plot.height() * (g.high - g.low);
                    g.from -= t;
                    g.to -= t;
                    g.low += v;
                    g.high += v;
                    g.held = Some((held, p));
                }
                Held::Box(start) => {
                    clip.rect(
                        Rect::from_two_pos(start, p),
                        0.0,
                        Color32::from_rgba_unmultiplied(255, 106, 26, 28),
                        Stroke::new(1.0, Color32::from_rgb(255, 106, 26)),
                        egui::StrokeKind::Inside,
                    );
                }
                Held::Handle(part, id, after) => {
                    if let Some(c) = g.held_curve.clone() {
                        let (t, v) = (xt(p.x, g), stored(&c.chan, yv(p.y, g)));
                        if let Some(keys) = anim.tracks.get_mut(&c.obj).map(|tr| tr.chan_mut(&c.chan)) {
                            if let Some(i) = keys.iter().position(|k| ms(k.t) == id) {
                                let to = [t - keys[i].t, v - keys[i].v[part]];
                                set_handle(keys, i, part, after, to, !mods.alt);
                                out.changed = true;
                            }
                        }
                    }
                }
                Held::Keys => {
                    let frame = 1.0 / anim.fps.max(1.0);
                    let frames = ((xt(p.x, g) - xt(last.x, g)) / frame).round();
                    let shift = if mods.ctrl { 0.0 } else { frames * frame };
                    let lift = if mods.shift { 0.0 } else { yv(p.y, g) - yv(last.y, g) };
                    if shift != 0.0 || lift != 0.0 {
                        let mut values: Vec<(Curve, i32)> = g.chosen.iter().cloned().collect();
                        for (c, id) in &values {
                            if let Some(keys) = anim.tracks.get_mut(&c.obj).map(|tr| tr.chan_mut(&c.chan)) {
                                if let Some(k) = keys.iter_mut().find(|k| ms(k.t) == *id) {
                                    k.v[c.part] = stored(&c.chan, shown(&c.chan, k.v[c.part]) + lift);
                                }
                            }
                        }
                        if shift != 0.0 {
                            let ids: HashSet<KeyId> =
                                values.iter().map(|(c, id)| KeyId { obj: c.obj, chan: c.chan.clone(), ms: *id }).collect();
                            let earliest = ids.iter().map(|k| k.ms).min().unwrap_or(0) as f32 / 1000.0;
                            let latest = ids.iter().map(|k| k.ms).max().unwrap_or(0) as f32 / 1000.0;
                            let shift = shift.clamp(-earliest, (anim.length - latest).max(0.0));
                            if shift != 0.0 {
                                anim.move_keys(&ids, shift);
                                for (_, id) in values.iter_mut() {
                                    *id = ms(*id as f32 / 1000.0 + shift);
                                }
                            }
                        }
                        g.chosen = values.into_iter().collect();
                        let used_x = if shift != 0.0 { tx(xt(last.x, g) + shift, g) } else { last.x };
                        g.held = Some((held, pos2(used_x, if lift != 0.0 { p.y } else { last.y })));
                        out.changed = true;
                    }
                }
            }
        } else {
            if let Held::Box(start) = held {
                let r = Rect::from_two_pos(start, p);
                for (q, c, id) in &dots {
                    if r.contains(*q) {
                        g.chosen.insert((c.clone(), *id));
                    }
                }
            }
            if matches!(held, Held::Keys | Held::Handle(..)) {
                out.commit = true;
            }
            g.held = None;
            g.held_curve = None;
        }
    }
    let picked: HashSet<KeyId> = g.chosen.iter().map(|(c, id)| KeyId { obj: c.obj, chan: c.chan.clone(), ms: *id }).collect();
    resp.context_menu(|ui| {
        if ui.button("Frame all curves").clicked() {
            g.framed = None;
            ui.close();
        }
        if picked.is_empty() {
            ui.label("Click a key to edit it");
            return;
        }
        ui.separator();
        ui.label("Curve into the next key");
        for e in Ease::ALL {
            if ui.button(e.label()).clicked() {
                anim.set_ease(&picked, e);
                out.changed = true;
                out.commit = true;
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Flatten handles").clicked() {
            for (c, id) in &g.chosen {
                if let Some(keys) = anim.tracks.get_mut(&c.obj).map(|tr| tr.chan_mut(&c.chan)) {
                    if let Some(i) = keys.iter().position(|k| ms(k.t) == *id) {
                        let (a, b) = handles(keys, i, c.part);
                        if let Some(h) = a {
                            set_handle(keys, i, c.part, false, [h[0], 0.0], false);
                        }
                        if let Some(h) = b {
                            set_handle(keys, i, c.part, true, [h[0], 0.0], false);
                        }
                    }
                }
            }
            out.changed = true;
            out.commit = true;
            ui.close();
        }
        if ui.button(egui::RichText::new("Delete keys").color(crate::theme::DANGER)).clicked() {
            anim.delete_keys(&picked);
            g.chosen.clear();
            out.changed = true;
            out.commit = true;
            ui.close();
        }
    });
    painter.text(plot.right_bottom() - vec2(8.0, 6.0), egui::Align2::RIGHT_BOTTOM, "Drag keys (Shift keeps value, Ctrl keeps time)  ·  Ctrl+wheel time, Shift+wheel value, middle drag pans  ·  right-click for curve types", egui::FontId::proportional(11.0), Color32::from_gray(105));
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/animate/graph/tests.rs"]
mod tests;
