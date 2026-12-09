use crate::sfx::Pcm;
use crate::theme::{ACCENT, DECORATION, SURFACE_SUNKEN, TEXT, TEXT_MUTED};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke, pos2, vec2};
use std::sync::Arc;

const BLK: usize = 256;
pub struct Mip {
    pub pcm: Arc<Pcm>,
    blocks: Vec<(f32, f32)>,
}
impl Mip {
    pub fn new(pcm: Arc<Pcm>) -> Mip {
        let blocks = pcm.data.chunks(BLK).map(|c| c.iter().fold((0f32, 0f32), |(lo, hi), v| (lo.min(*v), hi.max(*v)))).collect();
        Mip { pcm, blocks }
    }
    pub fn secs(&self) -> f32 {
        self.pcm.secs()
    }
    fn range(&self, a: usize, b: usize) -> (f32, f32) {
        let d = &self.pcm.data;
        let (a, b) = (a.min(d.len()), b.min(d.len()));
        if a >= b {
            return (0.0, 0.0);
        }
        if b - a < BLK * 4 {
            return d[a..b].iter().fold((0f32, 0f32), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        }
        let (ba, bb) = (a / BLK, b.div_ceil(BLK).min(self.blocks.len()));
        self.blocks[ba..bb].iter().fold((0f32, 0f32), |(lo, hi), v| (lo.min(v.0), hi.max(v.1)))
    }
}

pub struct Region {
    pub id: u32,
    pub a: f32,
    pub b: f32,
    pub name: String,
    pub sel: bool,
    pub color: Color32,
}
#[derive(Default)]
pub struct Out {
    pub pick: Option<(u32, bool)>,
    pub play_region: Option<u32>,
    pub seek: Option<f32>,
    pub changed_sel: bool,
}
enum Drag {
    Sel(f32),
    Edge(bool),
    Pan(f32, f32),
}
pub struct WaveUi {
    pub v0: f32,
    pub span: f32,
    pub sel: Option<(f32, f32)>,
    drag: Option<Drag>,
    pub fit_for: Option<(u32, usize)>,
    pub cursor: f32,
}
impl Default for WaveUi {
    fn default() -> Self {
        WaveUi { v0: 0.0, span: 10.0, sel: None, drag: None, fit_for: None, cursor: 0.0 }
    }
}
impl WaveUi {
    pub fn fit(&mut self, secs: f32) {
        self.v0 = 0.0;
        self.span = secs.max(0.05) * 1.02;
    }
    pub fn zoom(&mut self, k: f32, at: f32, total: f32) {
        let ns = (self.span * k).clamp(0.01, total.max(0.05) * 1.5);
        self.v0 = (at - (at - self.v0) * ns / self.span).clamp(0.0, (total - ns * 0.5).max(0.0));
        self.span = ns;
    }
    pub fn sel_sorted(&self) -> Option<(f32, f32)> {
        self.sel.map(|(a, b)| (a.min(b), a.max(b))).filter(|(a, b)| b - a > 0.005)
    }
}

pub fn show(ui: &mut egui::Ui, st: &mut WaveUi, m: &Mip, key: (u32, usize), regions: &[Region], playhead: Option<f32>, height: f32) -> Out {
    let mut out = Out::default();
    let total = m.secs();
    if st.fit_for != Some(key) {
        st.fit_for = Some(key);
        st.fit(total);
        st.sel = None;
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, SURFACE_SUNKEN);
    let (v0, span) = (st.v0, st.span);
    let t2x = |t: f32| rect.left() + (t - v0) / span * rect.width();
    let x2t = |x: f32| (v0 + (x - rect.left()) / rect.width() * span).clamp(0.0, total);
    let step = [0.01f32, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0].into_iter().find(|s| st.span / s <= 12.0).unwrap_or(120.0);
    let mut t = (st.v0 / step).ceil() * step;
    while t < st.v0 + st.span {
        let x = t2x(t);
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 14)));
        p.text(
            pos2(x + 3.0, rect.bottom() - 2.0),
            Align2::LEFT_BOTTOM,
            if step < 1.0 { format!("{t:.2}s") } else { format!("{}:{:02}", (t / 60.0) as u32, t as u32 % 60) },
            FontId::monospace(crate::theme::text::SMALL),
            TEXT_MUTED,
        );
        t += step;
    }
    for r in regions {
        let (xa, xb) = (t2x(r.a), t2x(r.b));
        if xb < rect.left() || xa > rect.right() {
            continue;
        }
        let rr = Rect::from_x_y_ranges(xa.max(rect.left())..=xb.min(rect.right()), rect.top()..=rect.bottom());
        p.rect_filled(rr, 0.0, r.color.gamma_multiply(if r.sel { 0.32 } else { 0.14 }));
        p.line_segment([pos2(xa, rect.top()), pos2(xa, rect.bottom())], Stroke::new(1.0, r.color));
        p.line_segment([pos2(xb, rect.top()), pos2(xb, rect.bottom())], Stroke::new(1.0, r.color.gamma_multiply(0.5)));
        p.text(
            pos2(xa.max(rect.left()) + 3.0, rect.top() + 2.0),
            Align2::LEFT_TOP,
            &r.name,
            FontId::proportional(crate::theme::text::BODY),
            if r.sel { TEXT } else { r.color },
        );
    }
    let (mid, half) = (rect.center().y, rect.height() * 0.45);
    let w = rect.width().max(1.0) as usize;
    let rate = m.pcm.rate;
    let col = crate::theme::INFO;
    for i in 0..w {
        let t0 = st.v0 + i as f32 / w as f32 * st.span;
        let t1 = t0 + st.span / w as f32;
        if t0 > total {
            break;
        }
        let (lo, hi) = m.range((t0 * rate) as usize, ((t1 * rate) as usize).max((t0 * rate) as usize + 1));
        let x = rect.left() + i as f32 + 0.5;
        let c = if hi >= 0.999 || lo <= -0.999 { crate::theme::DANGER } else { col };
        p.line_segment([pos2(x, mid - hi * half), pos2(x, mid - lo * half + 0.5)], Stroke::new(1.0, c));
    }
    p.line_segment([pos2(rect.left(), mid), pos2(rect.right(), mid)], Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 25)));
    if let Some((a, b)) = st.sel_sorted() {
        let rr = Rect::from_x_y_ranges(t2x(a).max(rect.left())..=t2x(b).min(rect.right()), rect.top()..=rect.bottom());
        p.rect_filled(rr, 0.0, ACCENT.gamma_multiply(0.18));
        for x in [t2x(a), t2x(b)] {
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(2.0, ACCENT));
        }
        p.text(
            pos2(rr.center().x, rect.top() + 16.0),
            Align2::CENTER_TOP,
            format!("{:.2} s", b - a),
            FontId::monospace(crate::theme::text::SMALL),
            DECORATION,
        );
    }
    let cx = t2x(st.cursor);
    if cx >= rect.left() && cx <= rect.right() {
        p.line_segment([pos2(cx, rect.top()), pos2(cx, rect.bottom())], Stroke::new(1.0, TEXT_MUTED));
    }
    if let Some(ph) = playhead {
        let x = t2x(ph);
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(2.0, crate::theme::TEXT));
    }
    let sel0 = st.sel_sorted();
    let edge_hit = |x: f32| {
        sel0.and_then(|(a, b)| {
            if (x - t2x(a)).abs() < 6.0 {
                Some(true)
            } else if (x - t2x(b)).abs() < 6.0 {
                Some(false)
            } else {
                None
            }
        })
    };
    if let Some(hp) = resp.hover_pos() {
        if edge_hit(hp.x).is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let (scroll, zoom_d, shift) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.shift));
        if zoom_d != 1.0 {
            st.zoom(1.0 / zoom_d, x2t(hp.x), total);
        } else if shift && (scroll.y != 0.0 || scroll.x != 0.0) {
            let d = if scroll.x != 0.0 { scroll.x } else { scroll.y };
            st.v0 = (st.v0 - d / rect.width() * st.span).clamp(0.0, (total - st.span * 0.5).max(0.0));
        } else if scroll.y != 0.0 {
            st.zoom((-scroll.y * 0.004).exp(), x2t(hp.x), total);
        }
    }
    if resp.drag_started() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let mid_btn = ui.input(|i| i.pointer.middle_down() || i.modifiers.alt);
            st.drag = Some(if mid_btn {
                Drag::Pan(st.v0, pp.x)
            } else if let Some(left) = edge_hit(pp.x) {
                Drag::Edge(left)
            } else {
                let t = x2t(pp.x);
                st.sel = Some((t, t));
                Drag::Sel(t)
            });
        }
    }
    if resp.dragged() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let t = x2t(pp.x);
            match st.drag {
                Some(Drag::Sel(a)) => {
                    st.sel = Some((a, t));
                    out.changed_sel = true;
                }
                Some(Drag::Edge(left)) => {
                    if let Some((a, b)) = st.sel_sorted() {
                        st.sel = Some(if left { (t.min(b - 0.01), b) } else { (a, t.max(a + 0.01)) });
                        out.changed_sel = true;
                    }
                }
                Some(Drag::Pan(v0, x0)) => {
                    st.v0 = (v0 - (pp.x - x0) / rect.width() * st.span).clamp(0.0, (total - st.span * 0.5).max(0.0));
                }
                None => {}
            }
        }
    }
    if resp.drag_stopped() {
        st.drag = None;
    }
    if resp.clicked() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let t = x2t(pp.x);
            st.cursor = t;
            out.seek = Some(t);
            let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
            if let Some(r) = regions.iter().rev().find(|r| t >= r.a && t <= r.b) {
                out.pick = Some((r.id, ctrl));
                if !ctrl {
                    st.sel = Some((r.a, r.b));
                }
            } else {
                st.sel = None;
            }
            out.changed_sel = true;
        }
    }
    if resp.double_clicked() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let t = x2t(pp.x);
            if let Some(r) = regions.iter().rev().find(|r| t >= r.a && t <= r.b) {
                out.play_region = Some(r.id);
            }
        }
    }
    resp.on_hover_text("Drag: select  |  drag the orange edges: adjust  |  wheel: zoom  |  Shift+wheel or Alt/middle-drag: scroll  |  click a clip: pick it, double-click: play it");
    out
}
