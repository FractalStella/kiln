//! The trying area: one paper with sample strokes on it, to see the brush, and room to draw over them.
use super::{Brushes, CH_LEAST, CH_MOST, CH_STEP, CW, DARK_PAPER, DRAW_TIME};
use crate::gfx::brush::engine::{self, Buf, Dab, Look, Pics, Pt};
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::key;
use crate::theme::{self, size};
use eframe::egui::{self, Rect, pos2, vec2};
use std::f32::consts::{FRAC_PI_4, PI, TAU};

/// Sample strokes finished in one frame when they are not drawn slowly, so a settings slider stays quick.
const STROKES_PER_FRAME: usize = 4;
/// The brush is shrunk to at most this share of the paper's height.
const BRUSH_SHARE: f32 = 0.08;
/// The paper is shown at most this much larger than it is drawn.
const MOST_ZOOM: f32 = 1.5;

/// A sample stroke, and whether it is laid in the second colour.
pub(super) struct Sample {
    pub second: bool,
    pub points: Vec<Pt>,
}

fn line(n: usize, at: impl Fn(f32) -> (f32, f32), pressure: impl Fn(f32) -> f32, tilt: impl Fn(f32) -> f32) -> Vec<Pt> {
    (0..=n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let (x, y) = at(u);
            let speed = 0.25 + 0.6 * (u * PI).sin();
            Pt { x, y, p: pressure(u), tilt: tilt(u), az: FRAC_PI_4 * 3.0, speed, time: u * 1.5, ..Pt::default() }
        })
        .collect()
}

/// The sample strokes of a `w` x `h` paper, in the order they are laid: two long waves that swell with pressure,
/// strokes pressed ever harder, strokes crossing the second colour, a spiral, short flicks in both colours and a block
/// shaded with the pen leaning ever further.
pub(super) fn samples(w: f32, h: f32) -> Vec<Sample> {
    let mut all = vec![];
    let mut add = |second: bool, points: Vec<Pt>| all.push(Sample { second, points });
    let swell = |u: f32| (u * PI).sin().max(0.0).powf(0.9);
    let flat = |_: f32| 0.0;
    for (second, x0, x1) in [(false, 0.05, 0.47), (true, 0.56, 0.95)] {
        let at = move |u: f32| (w * (x0 + (x1 - x0) * u), h * (0.13 + 0.06 * (u * TAU).sin()));
        add(second, line(120, at, swell, flat));
    }
    for (row, press) in [0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
        let y = h * (0.30 + 0.065 * row as f32);
        add(false, line(40, |u| (w * (0.06 + 0.22 * u), y), |_| press, flat));
    }
    for col in 0..4 {
        let x = w * (0.37 + 0.055 * col as f32);
        add(true, line(40, |u| (x, h * (0.29 + 0.25 * u)), |_| 0.8, flat));
    }
    for row in 0..3 {
        let y = h * (0.33 + 0.08 * row as f32);
        add(false, line(40, |u| (w * (0.34 + 0.23 * u), y + h * 0.015 * (u * PI).sin()), |_| 0.7, flat));
    }
    let spiral = |u: f32| {
        let (turn, out) = (u * TAU * 2.25, 0.2 + 0.8 * u);
        (w * (0.79 + 0.15 * out * turn.cos()), h * (0.45 + 0.15 * out * turn.sin()))
    };
    add(false, line(220, spiral, |u| 0.35 + 0.5 * u, flat));
    for i in 0..10 {
        let x = w * (0.05 + 0.043 * i as f32);
        let at = move |u: f32| (x + w * (0.045 * u + 0.008 * (u * PI).sin()), h * (0.90 - 0.20 * u));
        add(i % 2 == 1, line(30, at, swell, flat));
    }
    for row in 0..6 {
        let y = h * (0.71 + 0.038 * row as f32);
        add(false, line(60, |u| (w * (0.57 + 0.37 * u), y), |_| 0.65, |u| u));
    }
    all
}

/// The stamps of every sample, and where each sample's stamps end.
fn plan(b: &Brush, w: f32, h: f32, scale: f32, look: &Look) -> (Vec<Dab>, Vec<usize>) {
    let all = samples(w, h);
    // Each colour is planned with the other's strokes left empty, so every stroke keeps its own number (its random seed).
    let of = |second: bool, look: Look| {
        let strokes: Vec<Vec<Pt>> = all.iter().map(|s| if s.second == second { s.points.clone() } else { vec![] }).collect();
        engine::plan_strokes(b, w, h, scale, &look, &strokes)
    };
    let main = of(false, *look);
    let other = of(true, Look { main: look.second, second: look.main, ..*look });
    let (mut dabs, mut ends) = (vec![], vec![]);
    for (mut a, b) in main.into_iter().zip(other) {
        dabs.append(&mut a);
        dabs.extend(b);
        ends.push(dabs.len());
    }
    (dabs, ends)
}

/// How much a big brush is shrunk so its strokes fit a paper `ch` high.
fn scale_for(b: &Brush, ch: usize) -> f32 {
    (ch as f32 * BRUSH_SHARE / b.num(key::SIZE).max(1.0)).min(1.0)
}

/// The height of the paper's picture, drawn CW wide, so that shown `width` wide it fills `room`. Pure.
pub(super) fn paper_h(width: f32, room: f32) -> usize {
    let whole = room * CW as f32 / width.max(1.0);
    ((whole / CH_STEP).floor() * CH_STEP).clamp(CH_LEAST as f32, CH_MOST as f32) as usize
}

struct Laid {
    key: (Brush, Look, usize),
    pics: Pics,
    dabs: Vec<Dab>,
    ends: Vec<usize>,
    /// The samples alone, without what was drawn on them.
    buf: Buf,
    done: usize,
    t: f32,
}

#[derive(Default)]
pub(super) struct Paper {
    laid: Option<Laid>,
    strokes: Vec<Vec<Pt>>,
    pen: Option<f32>,
    texture: Option<egui::TextureHandle>,
    /// The picture no longer shows what is drawn.
    stale: bool,
    /// Whether the picture shows finished strokes (wet edges and the like come only then).
    finished: bool,
}

impl Paper {
    /// Lays the samples again from the start.
    pub(super) fn redraw(&mut self) {
        self.laid = None;
    }

    /// Paints what this frame owes and uploads the picture. `drawing` while the pen is down.
    fn step(&mut self, ctx: &egui::Context, b: &Brush, look: Look, ch: usize, playing: bool, drawing: bool) {
        let scale = scale_for(b, ch);
        let key = (b.clone(), look, ch);
        if self.laid.as_ref().is_none_or(|l| l.key != key) {
            let (dabs, ends) = plan(b, CW as f32, ch as f32, scale, &look);
            self.laid = Some(Laid { key, pics: Pics::of(b), dabs, ends, buf: Buf::new(CW, ch), done: 0, t: 0.0 });
            self.stale = true;
        }
        let Some(l) = &mut self.laid else { return };
        let n = l.dabs.len();
        let to = if playing {
            l.t += ctx.input(|i| i.stable_dt).min(0.05) / DRAW_TIME;
            ((l.t.min(1.0) * n as f32).ceil() as usize).min(n)
        } else {
            let next = l.ends.partition_point(|&end| end <= l.done);
            l.ends.get(next + STROKES_PER_FRAME - 1).copied().unwrap_or(n)
        };
        if to > l.done {
            engine::paint(b, &l.pics, &mut l.buf, &l.dabs[l.done..to]);
            l.done = to;
            self.stale = true;
        }
        if l.done < n {
            ctx.request_repaint();
        }
        let finished = l.done >= n && !drawing;
        if !self.stale && self.finished == finished && self.texture.is_some() {
            return;
        }
        let mut drawn;
        let buf = if self.strokes.is_empty() {
            &l.buf
        } else {
            drawn = l.buf.clone();
            for dabs in engine::plan_strokes(b, CW as f32, ch as f32, scale, &look, &self.strokes) {
                engine::paint(b, &l.pics, &mut drawn, &dabs);
            }
            &drawn
        };
        let px = engine::compose(b, std::slice::from_ref(buf), &look, &[finished], scale);
        let img = egui::ColorImage::from_rgba_unmultiplied([CW, ch], &px);
        match &mut self.texture {
            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
            None => self.texture = Some(ctx.load_texture("brush_paper", img, egui::TextureOptions::LINEAR)),
        }
        self.stale = false;
        self.finished = finished;
    }
}

impl Brushes {
    /// The paper with its heading, filling `ui`.
    pub(super) fn paper_ui(&mut self, ui: &mut egui::Ui) {
        let b = self.set[self.info.cur].clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Try it yourself").font(egui::FontId::new(theme::text::BODY, theme::semibold())).color(theme::TEXT),
            );
            let any = !self.paper.strokes.is_empty();
            let undo = theme::enabled_group(ui, any, "Draw on the paper first", |ui| theme::btn(ui, "Undo stroke"));
            let clear = theme::enabled_group(ui, any, "Draw on the paper first", |ui| theme::btn(ui, "Clear"));
            if undo.inner.clicked() {
                self.paper.strokes.pop();
                self.paper.stale = true;
            }
            if clear.inner.clicked() {
                self.paper.strokes.clear();
                self.paper.stale = true;
            }
            // Left out where it would take a line of its own from the paper.
            let hint = "Draw on the paper with the mouse or a pen";
            let font = egui::TextStyle::Body.resolve(ui.style());
            let hint = ui.painter().layout_no_wrap(hint.to_string(), font, theme::TEXT_MUTED);
            if hint.size().x <= ui.available_size_before_wrap().x {
                ui.label(hint);
            }
        });
        let room = ui.available_size();
        let ch = paper_h(room.x, room.y);
        // Never taller than the room: a low window shows the paper narrower, keeping its shape.
        let wide = room.x.min(CW as f32 * MOST_ZOOM).min(room.y * CW as f32 / ch as f32).max(1.0);
        let (r, resp) = ui.allocate_exact_size(vec2(wide, wide * ch as f32 / CW as f32), egui::Sense::drag());
        let resp = theme::kit::name(ui, resp, "Paper to try the brush on");
        let held = self.paper.pen;
        let vp = ui.ctx().viewport_id();
        let (force, down) = ui.input(|i| {
            (
                crate::platform::tablet::merged(vp, &i.events).iter().fold(held, |held, e| {
                    if let egui::Event::Touch { phase, force, .. } = e { crate::modules::pen_force(held, *phase, *force) } else { held }
                }),
                i.pointer.any_down(),
            )
        });
        self.paper.pen = if down { force } else { None };
        if (resp.drag_started() || resp.dragged())
            && let Some(at) = resp.interact_pointer_pos()
        {
            let point = pos2((at.x - r.left()) / r.width() * CW as f32, (at.y - r.top()) / r.height() * ch as f32);
            if resp.drag_started() {
                self.paper.strokes.push(vec![]);
            }
            if let Some(stroke) = self.paper.strokes.last_mut()
                && stroke.last().is_none_or(|q| pos2(q.x, q.y).distance(point) > 1.0)
            {
                let far = stroke.last().map_or(0.0, |q| pos2(q.x, q.y).distance(point));
                stroke.push(Pt {
                    x: point.x,
                    y: point.y,
                    p: force.unwrap_or(0.75),
                    speed: (far / 24.0).clamp(0.05, 1.0),
                    ..Default::default()
                });
                self.paper.stale = true;
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        let look = self.look();
        self.paper.step(ui.ctx(), &b, look, ch, self.playing, resp.dragged());
        crate::wallpaper::exclude(r);
        if let Some(t) = &self.paper.texture {
            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
        }
        ui.painter().rect_stroke(r, size::GAP_S, egui::Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Outside);
        let scale = scale_for(&b, ch);
        if scale < 0.999 {
            // On the paper's corner, so it takes no room from it.
            let ink = if self.info.bg == DARK_PAPER { theme::TEXT_MUTED } else { theme::PAPER_TEXT };
            ui.painter().text(
                r.right_bottom() - vec2(size::GAP_M, size::GAP_S),
                egui::Align2::RIGHT_BOTTOM,
                format!("Shown at {:.0}%", scale * 100.0),
                egui::FontId::proportional(theme::text::SMALL),
                ink,
            );
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/brushes/tabs/brushes/paper/tests.rs"]
mod tests;
