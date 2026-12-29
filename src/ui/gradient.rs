//! The one gradient editor (docs/architecture.md, Reuse first): colour stops, how they mix, the strip that shows
//! them and the editor with a handle under each stop. Paint's gradient tool and gradient map and Forge's Gradient
//! resources use it. The editor says what the user did and the caller applies it where the gradient lives (`apply`
//! for stops kept in Kiln).

use crate::theme;
use eframe::egui::{self, Color32, Mesh, Stroke, StrokeKind, pos2, vec2};
use serde::{Deserialize, Serialize};

pub mod sets;

/// One colour of a multi-stop gradient: where it sits (0 to 1) and its straight RGBA colour.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub struct Stop {
    pub at: f32,
    pub col: [u8; 4],
}

/// What the user did to the stops.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edit {
    Add(f32),
    Move(usize, f32),
    Delete(usize),
    Colour(usize, [u8; 4]),
    Flip,
}

/// The stops sorted by position, positions clamped to 0 to 1. Fewer than two stops give the two-colour pair.
pub fn tidy(stops: &[Stop], fallback: ([u8; 4], [u8; 4])) -> Vec<Stop> {
    let mut v: Vec<Stop> = stops.iter().map(|s| Stop { at: s.at.clamp(0.0, 1.0), col: s.col }).collect();
    if v.len() < 2 {
        return vec![Stop { at: 0.0, col: fallback.0 }, Stop { at: 1.0, col: fallback.1 }];
    }
    v.sort_by(|a, b| a.at.total_cmp(&b.at));
    v
}

/// The two stops either side of `t` (sorted stops) and how far between them `t` is. Before the first or after the
/// last stop the end colour holds.
pub fn segment(stops: &[Stop], t: f32) -> ([u8; 4], [u8; 4], f32) {
    let first = stops[0];
    let last = stops[stops.len() - 1];
    if t <= first.at {
        return (first.col, first.col, 0.0);
    }
    if t >= last.at {
        return (last.col, last.col, 0.0);
    }
    for w in stops.windows(2) {
        if t <= w[1].at {
            let span = (w[1].at - w[0].at).max(1e-6);
            return (w[0].col, w[1].col, ((t - w[0].at) / span).clamp(0.0, 1.0));
        }
    }
    (last.col, last.col, 0.0)
}

/// The colour of sorted stops at `t`.
pub fn sample(stops: &[Stop], t: f32) -> [u8; 4] {
    let (a, b, k) = segment(stops, t);
    mix(a, b, k)
}

/// A point `t` of the way from `a` to `b`, mixed in premultiplied alpha so a clear end adds no grey.
pub fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    mix_noisy(a, b, t, 0.0)
}

/// `mix` with `noise` (from -0.5 to 0.5) added to each channel before it is rounded: a fine dither that hides the
/// bands of a long, gentle ramp.
pub fn mix_noisy(a: [u8; 4], b: [u8; 4], t: f32, noise: f32) -> [u8; 4] {
    let pre = |c: [u8; 4]| [c[0] as f32 * c[3] as f32, c[1] as f32 * c[3] as f32, c[2] as f32 * c[3] as f32, c[3] as f32];
    let (pa, pb) = (pre(a), pre(b));
    let m: [f32; 4] = std::array::from_fn(|k| pa[k] + (pb[k] - pa[k]) * t);
    if m[3] <= 0.0 {
        return [0; 4];
    }
    // The ends stay exact: noise only goes where the ramp has values between two steps.
    let q = |v: f32| if v.fract() == 0.0 { v } else { (v + noise).round() };
    [
        q(m[0] / m[3]).clamp(0.0, 255.0) as u8,
        q(m[1] / m[3]).clamp(0.0, 255.0) as u8,
        q(m[2] / m[3]).clamp(0.0, 255.0) as u8,
        q(m[3]).clamp(0.0, 255.0) as u8,
    ]
}

/// A plain two-colour ramp of opaque colours, dark end first.
pub fn two(a: [u8; 3], b: [u8; 3]) -> Vec<Stop> {
    vec![Stop { at: 0.0, col: [a[0], a[1], a[2], 255] }, Stop { at: 1.0, col: [b[0], b[1], b[2], 255] }]
}

/// Height of the editor's strip, and the size of one checker square in it.
const STRIP_H: f32 = 28.0;
const CHECK: f32 = 7.0;
const STRIP_ROUND: f32 = 4.0;
const HANDLE_W: f32 = 10.0;
const HANDLE_H: f32 = 12.0;

/// One ready-made gradient's swatch.
const SWATCH: egui::Vec2 = vec2(34.0, 18.0);

/// The ready-made gradients: a list of the sets, then the chosen set's swatches, each a small strip of its colours; a
/// click gives the stops. Where the gradient has no see-through (`opaque`, a gradient map) the see-through sets are greyed.
pub fn preset_row(ui: &mut egui::Ui, stops: &mut Vec<Stop>, opaque: bool) {
    let id = egui::Id::unique("gradient_set");
    let was: usize = ui.data_mut(|d| d.get_persisted(id)).unwrap_or(0).min(sets::SETS.len() - 1);
    let off = |i: usize| opaque && sets::see_through(sets::SETS[i].1);
    // A see-through set picked in the Gradient tool shows as the first one here, and stays picked there.
    let shown = if off(was) { 0 } else { was };
    let mut set = shown;
    theme::kit::ComboBox::from_id_salt(id).width(ui.available_width()).selected_text(sets::SETS[set].0).show_ui(ui, |ui| {
        for (i, (name, _)) in sets::SETS.iter().enumerate() {
            theme::enabled_group(ui, !off(i), "A gradient map has no see-through", |ui| {
                theme::kit::selectable_value(ui, &mut set, i, *name)
            });
        }
    });
    if set != shown {
        ui.data_mut(|d| d.insert_persisted(id, set));
    }
    // As tall as the longest set, so what follows stays put when another set is picked.
    let gap = ui.spacing().item_spacing;
    let per_row = ((ui.available_width() + gap.x) / (SWATCH.x + gap.x)).floor().max(1.0) as usize;
    let rows = sets::SETS.iter().map(|s| s.1.len()).max().unwrap_or(1).div_ceil(per_row);
    let top = ui.cursor().top();
    ui.horizontal_wrapped(|ui| {
        for &(name, cols) in sets::SETS[set].1 {
            let (rect, resp) = theme::kit::hand_drawn(ui, SWATCH, egui::Sense::click(), name);
            let ramp = sets::stops(cols);
            let p = ui.painter_at(rect);
            strip(&p, rect, &ramp);
            let edge = if resp.hovered() { theme::TEXT } else { theme::SEPARATOR };
            p.rect_stroke(rect, 3.0, Stroke::new(1.0, edge), StrokeKind::Inside);
            if resp.on_hover_text(name).clicked() {
                *stops = ramp;
            }
        }
    });
    let tall = rows as f32 * SWATCH.y + (rows - 1) as f32 * gap.y;
    ui.add_space((tall - (ui.cursor().top() - top - gap.y)).max(0.0));
}

/// Paints the stops across `rect` over a checkerboard.
pub fn strip(p: &egui::Painter, rect: egui::Rect, stops: &[Stop]) {
    let sorted = tidy(stops, ([0; 4], [0; 4]));
    let n = (rect.width() / 2.0).max(2.0) as usize;
    let colours: Vec<[u8; 4]> = (0..=n).map(|i| sample(&sorted, i as f32 / n as f32)).collect();
    ramp(p, rect, &colours);
}

/// Paints colours spread evenly across `rect` over a checkerboard.
fn ramp(p: &egui::Painter, rect: egui::Rect, colours: &[[u8; 4]]) {
    crate::ui::canvas2d::checker_with(p, rect, CHECK, theme::TEXT_MUTED, theme::CONTROL);
    let n = colours.len().saturating_sub(1).max(1) as f32;
    let uv = egui::epaint::WHITE_UV;
    let mut m = Mesh::default();
    for (i, c) in colours.iter().enumerate() {
        let col = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
        let x = rect.left() + rect.width() * i as f32 / n;
        m.vertices.push(egui::epaint::Vertex { pos: pos2(x, rect.top()), uv, color: col });
        m.vertices.push(egui::epaint::Vertex { pos: pos2(x, rect.bottom()), uv, color: col });
        if i > 0 {
            let k = (i * 2) as u32;
            m.indices.extend([k - 2, k - 1, k, k - 1, k, k + 1]);
        }
    }
    p.add(egui::Shape::mesh(m));
}

/// Where the gradient lives, as far as the editor cares.
pub struct Editor<'a> {
    pub stops: &'a [Stop],
    /// The strip as the owner samples it, when it mixes the stops its own way.
    pub preview: Option<&'a [[u8; 4]]>,
    /// Delete stops at this many.
    pub min: usize,
    /// The owner keeps its stops sorted, so a stop is not dragged past its neighbour.
    pub ordered: bool,
}

/// The strip with a handle under each stop: click the strip to add a stop, drag a handle to move it, pick the colour
/// of the chosen stop, delete it with the bin or a right-click, flip the whole gradient.
pub fn editor(ui: &mut egui::Ui, id: egui::Id, g: &Editor) -> Option<Edit> {
    let stops = g.stops;
    let sel_id = id.with("stop");
    // Stored unclamped: an owner elsewhere answers an Add a few frames late, and the new stop stays chosen.
    let mut sel: usize = ui.data(|d| d.get_temp(sel_id)).unwrap_or(0);
    let last = stops.len().saturating_sub(1);
    let mut edit = None;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, STRIP_H + HANDLE_H), egui::Sense::click_and_drag());
    let resp = theme::kit::name(ui, resp, "Gradient stops");
    let bar = egui::Rect::from_min_size(rect.min + vec2(HANDLE_W / 2.0, 0.0), vec2(w - HANDLE_W, STRIP_H));
    let p = ui.painter_at(rect);
    match g.preview {
        Some(colours) => ramp(&p, bar, colours),
        None => strip(&p, bar, stops),
    }
    p.rect_stroke(bar, STRIP_ROUND, Stroke::new(1.0, theme::SEPARATOR), StrokeKind::Inside);
    let to_x = |at: f32| bar.left() + bar.width() * at;
    let to_at = |x: f32| ((x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0);
    let held = |i: usize, at: f32| {
        if !g.ordered {
            return at;
        }
        let lo = if i == 0 { 0.0 } else { stops[i - 1].at };
        let hi = stops.get(i + 1).map_or(1.0, |s| s.at);
        at.clamp(lo, hi.max(lo))
    };
    let near = |pos: egui::Pos2| stops.iter().position(|s| (to_x(s.at) - pos.x).abs() <= HANDLE_W && pos.y > bar.bottom() - 4.0);
    // Only a drag that starts on a handle moves a stop.
    let grab_id = id.with("grab");
    let mut grabbed: bool = ui.data(|d| d.get_temp(grab_id)).unwrap_or(false);
    if let Some(pos) = resp.interact_pointer_pos() {
        if let Some(from) = crate::ui::pointer::drag_start(&resp) {
            let hit = near(from);
            grabbed = hit.is_some();
            ui.data_mut(|d| d.insert_temp(grab_id, grabbed));
            sel = hit.unwrap_or(sel);
        }
        if resp.clicked() {
            match near(pos) {
                Some(i) => sel = i,
                None if bar.expand(2.0).contains(pos) => {
                    let at = to_at(pos.x);
                    sel = if g.ordered { stops.iter().filter(|s| s.at < at).count() } else { stops.len() };
                    edit = Some(Edit::Add(at));
                }
                None => {}
            }
        }
        if resp.secondary_clicked()
            && let Some(i) = near(pos)
            && stops.len() > g.min
        {
            sel = i.saturating_sub(1);
            edit = Some(Edit::Delete(i));
        }
        if resp.dragged() && grabbed && sel < stops.len() {
            edit = Some(Edit::Move(sel, held(sel, to_at(pos.x))));
        }
    }
    let chosen = sel.min(last);
    for (i, s) in stops.iter().enumerate() {
        let c = pos2(to_x(s.at), bar.bottom() + HANDLE_H / 2.0);
        let r = egui::Rect::from_center_size(c, vec2(HANDLE_W, HANDLE_H));
        p.rect_filled(r, 2.0, Color32::from_rgb(s.col[0], s.col[1], s.col[2]));
        let edge = if i == chosen { theme::TEXT } else { theme::SEPARATOR };
        p.rect_stroke(r, 2.0, Stroke::new(if i == chosen { 2.0 } else { 1.0 }, edge), StrokeKind::Inside);
    }
    ui.horizontal(|ui| {
        if let Some(s) = stops.get(chosen) {
            let mut col = s.col;
            if crate::ui::colour::button(ui, &mut col).changed() {
                edit = Some(Edit::Colour(chosen, col));
            }
            let mut pct = s.at * 100.0;
            if ui.add(theme::drag_value(&mut pct).range(0.0..=100.0).suffix(" %")).changed() {
                edit = Some(Edit::Move(chosen, held(chosen, (pct / 100.0).clamp(0.0, 1.0))));
            }
        }
        let can = stops.len() > g.min;
        if theme::icon_btn_if(ui, can, "delete", "Delete this stop").clicked() && can {
            edit = Some(Edit::Delete(chosen));
            sel = chosen.saturating_sub(1);
        }
        if theme::icon_btn(ui, "swap", "Flip the gradient").clicked() {
            edit = Some(Edit::Flip);
            if g.ordered {
                sel = last - chosen;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(sel_id, sel));
    edit
}

/// Does `edit` to stops kept in Kiln. They keep the order they were added in; `tidy` sorts them for use.
pub fn apply(stops: &mut Vec<Stop>, edit: Edit) {
    match edit {
        Edit::Add(at) => {
            let col = sample(&tidy(stops, ([0; 4], [0; 4])), at);
            stops.push(Stop { at, col });
        }
        Edit::Move(i, at) => {
            if let Some(s) = stops.get_mut(i) {
                s.at = at;
            }
        }
        Edit::Delete(i) => {
            if i < stops.len() {
                stops.remove(i);
            }
        }
        Edit::Colour(i, col) => {
            if let Some(s) = stops.get_mut(i) {
                s.col = col;
            }
        }
        Edit::Flip => {
            for s in stops.iter_mut() {
                s.at = 1.0 - s.at;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/gradient/tests.rs"]
mod tests;
