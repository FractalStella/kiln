use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NodeGroup {
    pub name: String,
    pub members: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub groups: Vec<NodeGroup>,
    pub bends: BTreeMap<String, Vec<[f32; 2]>>,
}

pub fn link_key(from: u32, out: usize, to: u32, input: usize) -> String {
    format!("{from}.{out}>{to}.{input}")
}

impl Layout {
    pub fn forget(&mut self, id: u32) {
        for g in &mut self.groups {
            g.members.retain(|m| *m != id);
        }
        self.groups.retain(|g| !g.members.is_empty());
        let a = format!("{id}.");
        let b = format!(">{id}.");
        self.bends.retain(|k, _| !k.starts_with(&a) && !k.contains(&b));
    }
    pub fn keep_links(&mut self, live: &BTreeSet<String>) {
        self.bends.retain(|k, v| live.contains(k) && !v.is_empty());
    }
    pub fn group(&mut self, members: &BTreeSet<u32>) -> Option<usize> {
        if members.is_empty() {
            return None;
        }
        for g in &mut self.groups {
            g.members.retain(|m| !members.contains(m));
        }
        self.groups.retain(|g| !g.members.is_empty());
        self.groups.push(NodeGroup { name: format!("Group {}", self.groups.len() + 1), members: members.iter().copied().collect() });
        Some(self.groups.len() - 1)
    }
}

#[derive(Default, Clone)]
enum Hold {
    #[default]
    None,
    Marquee(Pos2),
}

#[derive(Default)]
pub struct Picks {
    pub set: BTreeSet<u32>,
    hold: Hold,
    renaming: Option<(usize, String)>,
}

impl Picks {
    pub fn click(&mut self, id: u32, add: bool) {
        if add {
            if !self.set.remove(&id) {
                self.set.insert(id);
            }
        } else if !self.set.contains(&id) {
            self.set = BTreeSet::from([id]);
        }
    }
    pub fn moving(&self, id: u32) -> Vec<u32> {
        if self.set.contains(&id) && self.set.len() > 1 { self.set.iter().copied().collect() } else { vec![id] }
    }
    pub fn busy(&self) -> bool {
        !matches!(self.hold, Hold::None)
    }
}

pub struct Wire {
    pub key: String,
    pub a: Pos2,
    pub b: Pos2,
    pub stroke: Stroke,
}

fn cubic(a: Pos2, b: Pos2) -> [Pos2; 4] {
    let reach = ((b.x - a.x).abs() * 0.5).max(40.0);
    [a, a + vec2(reach, 0.0), b - vec2(reach, 0.0), b]
}

fn sample(c: [Pos2; 4], out: &mut Vec<Pos2>) {
    for k in 0..=16 {
        let t = k as f32 / 16.0;
        let u = 1.0 - t;
        let p = c[0].to_vec2() * (u * u * u)
            + c[1].to_vec2() * (3.0 * u * u * t)
            + c[2].to_vec2() * (3.0 * u * t * t)
            + c[3].to_vec2() * (t * t * t);
        out.push(p.to_pos2());
    }
}

pub fn path(a: Pos2, bends: &[[f32; 2]], b: Pos2) -> Vec<Pos2> {
    let mut stops = vec![a];
    stops.extend(bends.iter().map(|p| pos2(p[0], p[1])));
    stops.push(b);
    let mut out = vec![];
    for w in stops.windows(2) {
        sample(cubic(w[0], w[1]), &mut out);
    }
    out
}

pub fn draw_wires(ui: &Ui, layout: &Layout, wires: &[Wire], to_screen: &dyn Fn(Pos2) -> Pos2) {
    let painter = ui.painter();
    for w in wires {
        let bends = layout.bends.get(&w.key).map(Vec::as_slice).unwrap_or(&[]);
        let pts: Vec<Pos2> = path(w.a, bends, w.b).into_iter().map(to_screen).collect();
        painter.add(Shape::line(pts, w.stroke));
        for p in bends {
            painter.circle(to_screen(pos2(p[0], p[1])), 4.5, crate::theme::BAR, Stroke::new(2.0, w.stroke.color));
        }
    }
}

pub fn frame_rect(g: &NodeGroup, rect_of: &dyn Fn(u32) -> Option<Rect>) -> Option<Rect> {
    let mut r = Rect::NOTHING;
    for m in &g.members {
        if let Some(x) = rect_of(*m) {
            r = r.union(x);
        }
    }
    r.is_positive().then(|| Rect::from_min_max(r.min - vec2(16.0, 40.0), r.max + vec2(16.0, 16.0)))
}

fn title_of(r: Rect) -> Rect {
    Rect::from_min_size(r.min, vec2(r.width(), 26.0))
}

pub fn draw_frames(ui: &Ui, layout: &Layout, rect_of: &dyn Fn(u32) -> Option<Rect>, to_screen: &dyn Fn(Pos2) -> Pos2) {
    let painter = ui.painter();
    for g in &layout.groups {
        let Some(r) = frame_rect(g, rect_of) else { continue };
        let s = Rect::from_min_max(to_screen(r.min), to_screen(r.max));
        let tint = crate::theme::ACCENT;
        painter.rect_filled(s, 10.0, Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 18));
        painter.rect_stroke(
            s,
            10.0,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 90)),
            egui::StrokeKind::Inside,
        );
        let t = Rect::from_min_max(to_screen(title_of(r).min), to_screen(title_of(r).max));
        painter.with_clip_rect(t).text(
            t.left_center() + vec2(10.0, 0.0),
            Align2::LEFT_CENTER,
            &g.name,
            FontId::proportional(crate::theme::text::BODY),
            crate::theme::TEXT,
        );
    }
}

pub struct Outcome {
    pub moves: Vec<(u32, Vec2)>,
    pub changed: bool,
    pub over: bool,
}

pub fn interact(
    ui: &mut Ui,
    salt: impl std::hash::Hash + Copy + std::fmt::Debug,
    area: Rect,
    layout: &mut Layout,
    picks: &mut Picks,
    wires: &[Wire],
    rects: &[(u32, Rect)],
    to_screen: &dyn Fn(Pos2) -> Pos2,
    to_world: &dyn Fn(Pos2) -> Pos2,
) -> Outcome {
    let mut out = Outcome { moves: vec![], changed: false, over: false };
    let rect_of = |id: u32| rects.iter().find(|r| r.0 == id).map(|r| r.1);
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let over_node = pointer.is_some_and(|p| rects.iter().any(|(_, r)| Rect::from_min_max(to_screen(r.min), to_screen(r.max)).contains(p)));
    let mut drop_group = None;
    for k in 0..layout.groups.len() {
        let Some(r) = frame_rect(&layout.groups[k], &rect_of) else { continue };
        let t = title_of(r);
        let s = Rect::from_min_max(to_screen(t.min), to_screen(t.max)).intersect(area);
        if !s.is_positive() {
            continue;
        }
        if let Some((at, name)) = picks.renaming.as_mut().filter(|x| x.0 == k) {
            let _ = at;
            let edit =
                ui.put(s.shrink2(vec2(6.0, 3.0)), crate::theme::kit::TextEdit::singleline(name).id(Id::unique((salt, "group_name", k))));
            edit.request_focus();
            if edit.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let name = name.trim().to_string();
                if !name.is_empty() && layout.groups[k].name != name {
                    layout.groups[k].name = name;
                    out.changed = true;
                }
                picks.renaming = None;
            }
            continue;
        }
        let r = ui
            .interact(s, Id::unique((salt, "group", k)), Sense::click_and_drag())
            .on_hover_text("Drag to move the group. Double-click to rename. Right-click for more");
        out.over |= r.hovered();
        if r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if r.dragged() {
            let d = to_world(r.interact_pointer_pos().unwrap_or_default())
                - to_world(r.interact_pointer_pos().unwrap_or_default() - r.drag_delta());
            for m in &layout.groups[k].members {
                out.moves.push((*m, d));
            }
        }
        if r.double_clicked() {
            picks.renaming = Some((k, layout.groups[k].name.clone()));
        }
        if r.clicked() {
            picks.set = layout.groups[k].members.iter().copied().collect();
        }
        crate::ui::menu::right_click(&r, |ui| {
            if crate::ui::menu::item(ui, "pen", "Rename").clicked() {
                picks.renaming = Some((k, layout.groups[k].name.clone()));
                ui.close();
            }
            if crate::ui::menu::item(ui, "select", "Select its nodes").clicked() {
                picks.set = layout.groups[k].members.iter().copied().collect();
                ui.close();
            }
            if crate::ui::menu::item(ui, "group", "Ungroup").on_hover_text("The nodes stay; only the frame goes").clicked() {
                drop_group = Some(k);
                ui.close();
            }
        });
    }
    if let Some(k) = drop_group {
        layout.groups.remove(k);
        out.changed = true;
    }
    let mut remove_bend = None;
    for w in wires {
        let Some(list) = layout.bends.get(&w.key).cloned() else { continue };
        for (i, p) in list.iter().enumerate() {
            let s = to_screen(pos2(p[0], p[1]));
            let r = ui.interact(
                Rect::from_center_size(s, vec2(14.0, 14.0)).intersect(area),
                Id::unique((salt, "bend", &w.key, i)),
                Sense::click_and_drag(),
            );
            out.over |= r.hovered();
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
            }
            if r.dragged()
                && let Some(ptr) = r.interact_pointer_pos()
            {
                let wp = to_world(ptr);
                if let Some(b) = layout.bends.get_mut(&w.key).and_then(|v| v.get_mut(i)) {
                    *b = [wp.x.round(), wp.y.round()];
                    out.changed = true;
                }
            }
            if r.double_clicked() || r.secondary_clicked() {
                remove_bend = Some((w.key.clone(), i));
            }
        }
    }
    if let Some((k, i)) = remove_bend
        && let Some(v) = layout.bends.get_mut(&k)
    {
        v.remove(i);
        if v.is_empty() {
            layout.bends.remove(&k);
        }
        out.changed = true;
    }
    if !over_node
        && !out.over
        && ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary))
        && let Some(p) = pointer.filter(|p| area.contains(*p))
    {
        let wp = to_world(p);
        let mut best: Option<(f32, usize, usize)> = None;
        for (wi, w) in wires.iter().enumerate() {
            let bends = layout.bends.get(&w.key).cloned().unwrap_or_default();
            let mut stops = vec![w.a];
            stops.extend(bends.iter().map(|b| pos2(b[0], b[1])));
            stops.push(w.b);
            for (si, pair) in stops.windows(2).enumerate() {
                let mut pts = vec![];
                sample(cubic(pair[0], pair[1]), &mut pts);
                let d = pts.windows(2).map(|s| crate::ui::egui_util::seg_dist(wp, s[0], s[1])).fold(f32::MAX, f32::min);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, wi, si));
                }
            }
        }
        let reach = (to_world(p + vec2(10.0, 0.0)) - wp).length();
        if let Some((_d, wi, si)) = best.filter(|b| b.0 <= reach) {
            layout.bends.entry(wires[wi].key.clone()).or_default().insert(si, [wp.x.round(), wp.y.round()]);
            out.changed = true;
        }
    }
    let shift = ui.input(|i| i.modifiers.shift);
    if shift || picks.busy() {
        let r = ui.interact(area, Id::unique((salt, "marquee")), Sense::drag());
        if r.drag_started()
            && !over_node
            && let Some(p) = r.interact_pointer_pos()
        {
            picks.hold = Hold::Marquee(p);
        }
        if let (Hold::Marquee(from), Some(p)) = (picks.hold.clone(), pointer) {
            let s = Rect::from_two_pos(from, p);
            ui.painter().rect(
                s,
                2.0,
                crate::theme::a(crate::theme::ACCENT, 24),
                Stroke::new(1.0, crate::theme::ACCENT),
                egui::StrokeKind::Inside,
            );
            if r.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                let w = Rect::from_two_pos(to_world(from), to_world(p));
                if !shift {
                    picks.set.clear();
                }
                picks.set.extend(rects.iter().filter(|(_, r)| w.intersects(*r)).map(|(id, _)| *id));
                picks.hold = Hold::None;
            }
            ui.ctx().request_repaint();
        }
    }
    let typing = ui.ctx().egui_wants_keyboard_input();
    if !typing && ui.rect_contains_pointer(area) && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::G)) {
        if let Some(k) = layout.group(&picks.set) {
            picks.renaming = Some((k, layout.groups[k].name.clone()));
            out.changed = true;
        }
    }
    if !typing && ui.rect_contains_pointer(area) && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) {
        picks.set = rects.iter().map(|r| r.0).collect();
    }
    out
}

pub const HINT: &str = "Shift+drag selects several · Ctrl+click adds one · Ctrl+G groups them · double-click a line to bend it";

pub fn add_item(ui: &mut Ui, title: &str, tip: &str, colour: Color32) -> egui::Response {
    let w = ui.available_width().max(180.0);
    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(w, if tip.is_empty() { 26.0 } else { 38.0 }), Sense::click(), tip);
    let resp = resp.on_hover_text(tip);
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 6.0, crate::theme::DOCK);
    }
    p.rect_filled(Rect::from_min_size(r.min + vec2(6.0, 7.0), vec2(4.0, r.height() - 14.0)), 2.0, colour);
    p.text(r.min + vec2(18.0, 6.0), Align2::LEFT_TOP, title, FontId::proportional(crate::theme::text::BODY), crate::theme::TEXT);
    if !tip.is_empty() {
        let first: String = tip.split(['.', '\n']).next().unwrap_or("").chars().take(48).collect();
        p.with_clip_rect(r).text(
            r.min + vec2(18.0, 22.0),
            Align2::LEFT_TOP,
            first,
            FontId::proportional(crate::theme::text::SMALL),
            crate::theme::TEXT_MUTED,
        );
    }
    resp
}

#[cfg(test)]
#[path = "../../tests/unit/ui/nodekit/tests.rs"]
mod tests;
