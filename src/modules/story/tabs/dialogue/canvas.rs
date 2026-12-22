use super::model::*;
use super::{DialogueTab, Images};
use eframe::egui::{self, Align2, Color32, FontId, PointerButton, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use std::collections::HashMap;

pub const HDR: f32 = 24.0;
pub const ROW: f32 = 22.0;
pub const PAD: f32 = 6.0;
/// Kiln never zooms out further than this on its own: node text gets too small to read. The Fit button still shows everything.
pub const READ_ZOOM: f32 = 0.75;
/// Below this zoom a node shows only its name, at a fixed text size.
const TITLE_ZOOM: f32 = 0.6;
/// The furthest out the Fit button goes.
pub const FIT_ALL_ZOOM: f32 = 0.2;

pub fn node_w(ty: Ty) -> f32 {
    match ty {
        Ty::Choice => 270.0,
        Ty::Comment => 220.0,
        _ => 244.0,
    }
}
fn text_h(n: &Node) -> f32 {
    match n.ty {
        Ty::Line => 96.0,
        Ty::Choice | Ty::Random => 0.0,
        Ty::Comment => {
            let lines: usize = n.text.lines().map(|l| l.chars().count().div_ceil(34).max(1)).sum::<usize>().max(1);
            lines.clamp(8, 14) as f32 * 14.5 + 12.0
        }
        _ => 22.0,
    }
}
pub fn node_h(n: &Node) -> f32 {
    HDR + PAD + text_h(n) + n.port_count() as f32 * ROW + 4.0
}
pub fn port_pos(n: &Node, i: usize) -> Pos2 {
    pos2(n.x + node_w(n.ty), n.y + HDR + PAD + text_h(n) + i as f32 * ROW + ROW / 2.0)
}
pub fn in_pos(n: &Node) -> Pos2 {
    pos2(n.x, n.y + HDR / 2.0)
}

/// One group colour per node kind (docs/design.md, Colours); Jump and Wait only pass the flow on, so they stay quiet.
pub fn ty_colour(ty: Ty) -> Color32 {
    use crate::theme::*;
    match ty {
        Ty::Start => GROUP_4,
        Ty::Line => GROUP_2,
        Ty::Choice => GROUP_6,
        Ty::Condition => GROUP_7,
        Ty::Set => GROUP_3,
        Ty::Call => GROUP_5,
        Ty::Jump | Ty::Wait => TEXT_MUTED,
        Ty::Random => GROUP_8,
        Ty::End => GROUP_1,
        Ty::Comment => DECORATION,
    }
}

fn glyph(t: Ty) -> &'static str {
    match t {
        Ty::Start => "▶",
        Ty::Line => "💬",
        Ty::Choice => "⑂",
        Ty::Condition => "?",
        Ty::Set => "=",
        Ty::Call => "ƒ",
        Ty::Jump => "↪",
        Ty::Random => "⚄",
        Ty::Wait => "⏱",
        Ty::End => "■",
        Ty::Comment => "✎",
    }
}

pub fn type_row(ui: &mut egui::Ui, t: Ty) -> bool {
    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width().max(300.0), 40.0), Sense::click(), "Node type");
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 6.0, crate::theme::CONTROL);
    }
    let tile = Rect::from_min_size(r.min + vec2(5.0, 5.0), vec2(30.0, 30.0));
    p.rect_filled(tile, 6.0, ty_colour(t));
    p.text(tile.center(), Align2::CENTER_CENTER, glyph(t), FontId::proportional(crate::theme::text::ICON), crate::theme::BACKGROUND);
    crate::theme::text_fit(
        p,
        pos2(tile.right() + 10.0, r.top() + 12.0),
        Align2::LEFT_CENTER,
        t.label(),
        FontId::new(crate::theme::text::BODY, crate::theme::semibold()),
        crate::theme::TEXT,
        r.right() - tile.right() - 14.0,
        false,
    );
    crate::theme::text_fit(
        p,
        pos2(tile.right() + 10.0, r.top() + 29.0),
        Align2::LEFT_CENTER,
        t.desc(),
        FontId::proportional(crate::theme::text::SMALL),
        crate::theme::TEXT_MUTED,
        r.right() - tile.right() - 14.0,
        false,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t.label()));
    resp.on_hover_text(t.desc()).clicked()
}

pub fn group_rect(g: &Graph, group: &Group) -> Option<Rect> {
    g.nodes
        .iter()
        .filter(|n| group.members.contains(&n.id))
        .map(|n| Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(n))))
        .reduce(|a, b| a.union(b))
        .map(|r| Rect::from_min_max(r.min - vec2(18.0, 42.0), r.max + vec2(18.0, 18.0)))
}
fn title_of(r: Rect) -> Rect {
    Rect::from_min_size(r.min, vec2(r.width(), 24.0))
}

fn anchor_at(g: &Graph, wp: Pos2, reach: f32) -> Option<(String, String, usize)> {
    g.nodes.iter().find_map(|n| {
        n.bends.iter().find_map(|(port, list)| {
            list.iter().position(|q| pos2(q[0], q[1]).distance(wp) <= reach).map(|k| (n.id.clone(), port.clone(), k))
        })
    })
}
pub fn hex_color(s: &str) -> Option<Color32> {
    let t = s.trim().trim_start_matches('#');
    if t.is_ascii() && (t.len() == 6 || t.len() == 8) {
        let p = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
        return Some(Color32::from_rgb(p(0)?, p(2)?, p(4)?));
    }
    Some(match s.trim().to_lowercase().as_str() {
        "red" => crate::theme::DANGER,
        "green" => crate::theme::GROUP_4,
        "blue" => crate::theme::GROUP_6,
        "yellow" => crate::theme::WARNING,
        "white" => crate::theme::TEXT,
        "black" => crate::theme::BACKGROUND,
        "orange" => crate::theme::ACCENT,
        "purple" => crate::theme::GROUP_8,
        "pink" => crate::theme::GROUP_1,
        "cyan" => crate::theme::GROUP_6,
        "gray" | "grey" => crate::theme::TEXT_MUTED,
        _ => return None,
    })
}
fn trunc(s: &str, k: usize) -> String {
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > k {
        let mut o: String = t.chars().take(k - 1).collect();
        o.push('…');
        o
    } else {
        t
    }
}

#[derive(Default, Clone)]
pub enum Drag {
    #[default]
    None,
    Pan,
    Node {
        id: String,
        off: Vec2,
        moved: bool,
    },
    Wire {
        node: String,
        port: usize,
    },
    Marquee {
        from: Pos2,
    },
    Bend {
        node: String,
        port: String,
        at: usize,
    },
    Frame {
        members: Vec<String>,
        last: Pos2,
    },
}
pub struct Menu {
    pub pos: Pos2,
    pub world: Pos2,
    pub from: Option<(String, usize)>,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Inline {
    Node(String),
    Option(String, usize),
    Group(usize),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    None,
    Node(usize),
    Close(usize),
    Port(usize, usize),
}

pub struct Cv {
    pub card: Option<String>,
    pub card_fresh: bool,
    pub pan: Vec2,
    pub zoom: f32,
    pub drag: Drag,
    pub menu: Option<Menu>,
    pub size: Vec2,
    pub fit_next: bool,
    pub drawn: (usize, usize),
    idx: HashMap<String, usize>,
    idx_stamp: (String, usize, u64),
    pub rev: u64,
}
impl Default for Cv {
    fn default() -> Self {
        Cv {
            card: None,
            card_fresh: false,
            pan: vec2(30.0, 30.0),
            zoom: 1.0,
            drag: Drag::None,
            menu: None,
            size: vec2(800.0, 600.0),
            fit_next: true,
            drawn: (0, 0),
            idx: HashMap::new(),
            idx_stamp: (String::new(), 0, 0),
            rev: 0,
        }
    }
}

impl DialogueTab {
    pub(super) fn fit(&mut self, gi: usize, size: Vec2, min: f32) {
        let g = &self.d.graphs[gi];
        if g.nodes.is_empty() {
            return;
        }
        let mut r = Rect::NOTHING;
        for n in &g.nodes {
            r = r.union(Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(n))));
        }
        let z = ((size.x - 60.0) / r.width().max(1.0)).min((size.y - 60.0) / r.height().max(1.0)).clamp(min, 1.0);
        self.cv.zoom = z;
        let mut pan = (size - r.size() * z) * 0.5 - r.min.to_vec2() * z;
        // Too big to show at a readable size: open where the conversation starts.
        if let Some(s) = g.node(&g.start) {
            if r.width() * z > size.x - 60.0 {
                pan.x = 30.0 - s.x * z;
            }
            if r.height() * z > size.y - 60.0 {
                let mid = size.y * 0.5 - (s.y + node_h(s) / 2.0) * z;
                pan.y = mid.max(size.y - 30.0 - r.max.y * z).min(30.0 - r.min.y * z);
            }
        }
        self.cv.pan = pan;
    }
    fn find(&self, g: &Graph, id: &str) -> Option<usize> {
        if let Some(&i) = self.cv.idx.get(id) {
            if g.nodes.get(i).is_some_and(|n| n.id == id) {
                return Some(i);
            }
        }
        g.nodes.iter().position(|n| n.id == id)
    }
    fn hit(&self, g: &Graph, p: Pos2, origin: Pos2, z: f32) -> Hit {
        let wp = ((p - origin) / z).to_pos2();
        let pr = 9.0 / z.min(1.0);
        let sel = g.nodes.iter().position(|n| n.id == self.sel);
        for i in 0..g.nodes.len() {
            let n = &g.nodes[i];
            let r = Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(n))).expand(pr + 2.0);
            if !r.contains(wp) {
                continue;
            }
            for k in 0..n.port_count() {
                if (port_pos(n, k) - wp).length() <= pr {
                    return Hit::Port(i, k);
                }
            }
        }
        let order = sel.into_iter().chain((0..g.nodes.len()).rev().filter(|i| Some(*i) != sel));
        for i in order {
            let n = &g.nodes[i];
            let r = Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(n)));
            if r.contains(wp) {
                // Zoomed out, the x is not drawn, so it must not delete.
                if z >= TITLE_ZOOM
                    && n.ty != Ty::Start
                    && Rect::from_min_size(pos2(n.x + r.width() - 22.0, n.y + 3.0), vec2(18.0, 18.0)).contains(wp)
                {
                    return Hit::Close(i);
                }
                return Hit::Node(i);
            }
        }
        Hit::None
    }
    fn input_port_at(&self, g: &Graph, p: Pos2, origin: Pos2, z: f32, exclude: &str) -> Option<usize> {
        let wp = ((p - origin) / z).to_pos2();
        let pr = 10.0 / z.min(1.0);
        g.nodes.iter().position(|n| n.id != exclude && n.ty.has_input() && (in_pos(n) - wp).length() <= pr)
    }
    fn wire_pts(a: Pos2, b: Pos2, z: f32) -> [Pos2; 4] {
        let dx = (40.0f32).max((b.x - a.x).abs() * 0.5) * z;
        [a, a + vec2(dx, 0.0), b - vec2(dx, 0.0), b]
    }
    fn wire_curves(n: &Node, k: usize, to: &Node, origin: Pos2, z: f32) -> Vec<[Pos2; 4]> {
        let screen = |q: Pos2| origin + q.to_vec2() * z;
        let mut stops = vec![screen(port_pos(n, k))];
        if let Some(list) = n.bends.get(&n.port_id(k)) {
            stops.extend(list.iter().map(|q| screen(pos2(q[0], q[1]))));
        }
        stops.push(screen(in_pos(to)));
        let last = stops.len() - 2;
        (0..=last)
            .map(|i| {
                let (a, b) = (stops[i], stops[i + 1]);
                if last == 0 {
                    return Self::wire_pts(a, b, z);
                }
                let pull = ((b.x - a.x).abs() * 0.35).max(12.0 * z);
                [
                    a,
                    if i == 0 { a + vec2(pull, 0.0) } else { a + (b - a) * 0.33 },
                    if i == last { b - vec2(pull, 0.0) } else { b - (b - a) * 0.33 },
                    b,
                ]
            })
            .collect()
    }
    fn wire_at(&self, g: &Graph, p: Pos2, origin: Pos2, z: f32) -> Option<(usize, usize, usize)> {
        let mut best: Option<(f32, usize, usize, usize)> = None;
        for (ni, n) in g.nodes.iter().enumerate() {
            for (k, t) in n.targets() {
                let Some(ti) = self.find(g, t) else { continue };
                for (stretch, pts) in Self::wire_curves(n, k, &g.nodes[ti], origin, z).into_iter().enumerate() {
                    let bez = egui::epaint::CubicBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, Stroke::NONE);
                    let mut prev = pts[0];
                    for s in 1..=24 {
                        let q = bez.sample(s as f32 / 24.0);
                        let d = dist_seg(p, prev, q);
                        if d < 7.0 && best.is_none_or(|b| d < b.0) {
                            best = Some((d, ni, k, stretch));
                        }
                        prev = q;
                    }
                }
            }
        }
        best.map(|b| (b.1, b.2, b.3))
    }
    pub(super) fn picked(&self, id: &str) -> bool {
        self.sel == id || self.more.contains(id)
    }
    pub(super) fn picked_ids(&self) -> Vec<String> {
        let mut v: Vec<String> = self.more.iter().cloned().collect();
        if !self.sel.is_empty() && !self.more.contains(&self.sel) {
            v.push(self.sel.clone());
        }
        v
    }
    pub(super) fn toggle_pick(&mut self, id: &str) {
        if self.sel.is_empty() {
            self.sel = id.to_string();
        } else if self.sel == id {
            self.more.remove(id);
            self.sel = self.more.iter().next().cloned().unwrap_or_default();
            let next = self.sel.clone();
            self.more.remove(&next);
        } else if !self.more.remove(id) {
            self.more.insert(id.to_string());
        }
    }
    pub(super) fn delete_picked(&mut self) {
        for id in self.picked_ids() {
            self.remove_node(&id);
        }
        self.more.clear();
    }
    pub(super) fn duplicate_picked(&mut self) {
        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else { return };
        let ids = self.picked_ids();
        let mut renamed: HashMap<String, String> = HashMap::new();
        let mut copies = vec![];
        for n in self.d.graphs[gi].nodes.iter().filter(|n| ids.contains(&n.id) && n.ty != Ty::Start) {
            let mut c = n.clone();
            c.id = uid("n");
            c.x += 40.0;
            c.y += 40.0;
            for list in c.bends.values_mut() {
                for q in list {
                    q[0] += 40.0;
                    q[1] += 40.0;
                }
            }
            renamed.insert(n.id.clone(), c.id.clone());
            copies.push(c);
        }
        for c in &mut copies {
            for i in 0..c.port_count() {
                let port = c.port_id(i);
                if let Some(new) = renamed.get(c.port_target(&port)) {
                    let new = new.clone();
                    c.set_port(&port, &new);
                }
            }
        }
        if copies.is_empty() {
            return;
        }
        self.more = copies.iter().skip(1).map(|c| c.id.clone()).collect();
        self.sel = copies[0].id.clone();
        self.d.graphs[gi].nodes.extend(copies);
        self.mark_struct();
    }
    pub(super) fn group_picked(&mut self) {
        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else { return };
        let members = self.picked_ids();
        if members.is_empty() {
            return;
        }
        let g = &mut self.d.graphs[gi];
        for old in &mut g.groups {
            old.members.retain(|m| !members.contains(m));
        }
        g.groups.retain(|x| !x.members.is_empty());
        g.groups.push(Group { name: format!("Group {}", g.groups.len() + 1), members });
        let at = g.groups.len() - 1;
        self.inline = Some(Inline::Group(at));
        self.mark_struct();
    }

    fn cut_wire_at(&mut self, gi: usize, p: Pos2, origin: Pos2, z: f32) -> bool {
        let found = self.wire_at(&self.d.graphs[gi], p, origin, z);
        if let Some((ni, k, _)) = found {
            let g = &mut self.d.graphs[gi];
            let port = g.nodes[ni].port_id(k);
            g.nodes[ni].set_port(&port, "");
            g.nodes[ni].bends.remove(&port);
            true
        } else {
            false
        }
    }
    pub(super) fn add_child(&mut self, parent: &str, ty: Ty) {
        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else { return };
        let Some(p) = self.d.graphs[gi].node(parent).cloned() else { return };
        let Some(free) = (0..p.port_count()).find(|k| p.port_target(&p.port_id(*k)).is_empty()) else { return };
        if let Some(id) = self.add_node_at(ty, pos2(p.x, p.y + node_h(&p) + DOCK_GAP), Some((p.id.clone(), free))) {
            if let Some(n) = self.d.graphs[gi].node_mut(&id) {
                n.parent = p.id.clone();
            }
            self.cv.card = Some(id);
            self.cv.card_fresh = true;
        }
    }
    fn add_after_selected(&mut self, rect: Rect) {
        let Some(n) = self.d.graphs.iter().find(|g| g.id == self.gid).and_then(|g| g.node(&self.sel)).cloned() else { return };
        let free = (0..n.port_count()).find(|k| n.port_target(&n.port_id(*k)).is_empty());
        let world = pos2(n.x, n.y + node_h(&n) + DOCK_GAP);
        let origin = rect.min + self.cv.pan;
        let at = origin + world.to_vec2() * self.cv.zoom;
        let pos = pos2(
            at.x.clamp(rect.left() + 8.0, (rect.right() - 270.0).max(rect.left() + 8.0)),
            at.y.clamp(rect.top() + 8.0, (rect.bottom() - 360.0).max(rect.top() + 8.0)),
        );
        self.inline = None;
        self.cv.card = None;
        self.cv.menu = Some(Menu { pos, world: world + vec2(20.0, 10.0), from: free.map(|k| (n.id.clone(), k)) });
    }

    pub(super) fn add_node_at(&mut self, ty: Ty, world: Pos2, from: Option<(String, usize)>) -> Option<String> {
        let gi = self.d.graphs.iter().position(|g| g.id == self.gid)?;
        let mut n = Node::new(ty, world.x.round(), world.y.round());
        let id = n.id.clone();
        let g = &mut self.d.graphs[gi];
        if ty == Ty::Line
            && let Some((fid, _)) = &from
        {
            let mut seen = 0;
            let mut at = g.node(fid);
            while let Some(f) = at {
                if f.ty == Ty::Line {
                    n.speaker = f.speaker.clone();
                    n.expression = f.expression.clone();
                    n.side = f.side.clone();
                    break;
                }
                seen += 1;
                if seen > 6 {
                    break;
                }
                let id = f.id.clone();
                at = g.nodes.iter().find(|x| x.targets().any(|(_, t)| t == id));
            }
        }
        g.nodes.push(n);
        if let Some((fid, k)) = from {
            if let Some(f) = g.node_mut(&fid) {
                let port = f.port_id(k);
                f.set_port(&port, &id);
            }
        }
        self.sel = id.clone();
        self.cv.card = Some(id.clone());
        self.cv.card_fresh = true;
        self.mark_struct();
        Some(id)
    }

    pub(super) fn canvas(&mut self, ui: &mut egui::Ui, images: &mut Images) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        crate::wallpaper::solid(ui, rect, crate::wallpaper::Solid::Canvas);
        self.cv.size = rect.size();
        #[cfg(test)]
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("story_canvas_for_tests"), rect));
        let ctx = ui.ctx().clone();
        if self.prompt.is_none() && !self.sel.is_empty() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
            self.add_after_selected(rect);
        }
        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else {
            if crate::theme::empty_state(ui, rect, "No conversation yet", "", &["New conversation"]).is_some() {
                self.prompt = Some(super::Prompt {
                    kind: super::PromptKind::NewGraph,
                    title: "New conversation",
                    text: format!("Conversation {}", self.d.graphs.len() + 1),
                });
            }
            return;
        };
        if self.cv.fit_next {
            self.fit(gi, rect.size(), READ_ZOOM);
            self.cv.fit_next = false;
        }
        {
            let g = &self.d.graphs[gi];
            let st = (self.gid.clone(), g.nodes.len(), self.cv.rev);
            if self.cv.idx_stamp != st {
                self.cv.idx = g.nodes.iter().enumerate().map(|(i, n)| (n.id.clone(), i)).collect();
                self.cv.idx_stamp = st;
            }
        }

        if resp.hovered() {
            let sc = ctx.input(|i| i.smooth_scroll_delta.y);
            let pinch = ctx.input(|i| i.zoom_delta());
            let f = (sc * 0.0015).exp() * pinch;
            if (f - 1.0).abs() > 1e-4 {
                if let Some(m) = resp.hover_pos() {
                    let before = (m - rect.min - self.cv.pan) / self.cv.zoom;
                    self.cv.zoom = (self.cv.zoom * f).clamp(0.12, 2.5);
                    self.cv.pan = m - rect.min - before * self.cv.zoom;
                }
            }
        }
        if dock(&mut self.d.graphs[gi], &node_h) {
            self.cv.rev += 1;
        }
        let z = self.cv.zoom;
        let ptr = ctx.input(|i| i.pointer.latest_pos());
        let origin = rect.min + self.cv.pan;
        let s2w = |p: Pos2| ((p - origin) / z).to_pos2();
        if resp.drag_started_by(PointerButton::Primary) {
            if let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
                let h = self.hit(&self.d.graphs[gi], p, origin, z);
                self.cv.menu = None;
                match h {
                    Hit::Port(i, k) => {
                        self.cv.drag = Drag::Wire { node: self.d.graphs[gi].nodes[i].id.clone(), port: k };
                    }
                    Hit::Node(i) => {
                        let n = self.d.graphs[gi].nodes[i].clone();
                        if !self.picked(&n.id) {
                            if ctx.input(|i| i.modifiers.shift) {
                                self.toggle_pick(&n.id);
                            } else {
                                self.sel = n.id.clone();
                                self.more.clear();
                            }
                        }
                        self.cv.drag = Drag::Node { id: n.id.clone(), off: pos2(n.x, n.y) - s2w(p), moved: false };
                    }
                    Hit::Close(_) => {}
                    Hit::None => {
                        let g = &self.d.graphs[gi];
                        self.cv.drag = if ctx.input(|i| i.modifiers.shift) {
                            Drag::Marquee { from: s2w(p) }
                        } else if let Some((node, port, at)) = anchor_at(g, s2w(p), 9.0 / z.min(1.0)) {
                            Drag::Bend { node, port, at }
                        } else if let Some(group) = g.groups.iter().find(|x| group_rect(g, x).is_some_and(|r| title_of(r).contains(s2w(p))))
                        {
                            Drag::Frame { members: group.members.clone(), last: s2w(p) }
                        } else if let Some((ni, k, stretch)) = self.wire_at(g, p, origin, z) {
                            let w = s2w(p);
                            let n = &mut self.d.graphs[gi].nodes[ni];
                            let port = n.port_id(k);
                            let list = n.bends.entry(port.clone()).or_default();
                            let at = stretch.min(list.len());
                            list.insert(at, [w.x.round(), w.y.round()]);
                            self.dirty = true;
                            Drag::Bend { node: n.id.clone(), port, at }
                        } else {
                            Drag::Pan
                        };
                    }
                }
            }
        } else if resp.drag_started_by(PointerButton::Middle) {
            self.cv.drag = Drag::Pan;
        }
        if resp.dragged() {
            match self.cv.drag.clone() {
                Drag::Pan => self.cv.pan += resp.drag_delta(),
                Drag::Node { id, off, .. } => {
                    if let Some(p) = ptr {
                        self.cv.card = None;
                        let w = s2w(p) + off;
                        let mut together = if self.picked(&id) { self.picked_ids() } else { vec![id.clone()] };
                        let g = &mut self.d.graphs[gi];
                        if let Some(n) = g.node_mut(&id)
                            && !n.parent.is_empty()
                            && !together.contains(&n.parent)
                        {
                            n.parent.clear();
                        }
                        for k in together.clone() {
                            for c in children(g, &k) {
                                if !together.contains(&c) {
                                    together.push(c);
                                }
                            }
                        }
                        let (nx, ny) = (w.x.round(), w.y.round());
                        let step = g.node(&id).map_or(vec2(0.0, 0.0), |n| vec2(nx - n.x, ny - n.y));
                        if step != vec2(0.0, 0.0) {
                            shift_nodes(g, &together, step);
                            self.dirty = true;
                            if let Drag::Node { moved, .. } = &mut self.cv.drag {
                                *moved = true;
                            }
                        }
                    }
                }
                Drag::Frame { members, last } => {
                    if let Some(p) = ptr {
                        let now = s2w(p);
                        let step = vec2((now.x - last.x).round(), (now.y - last.y).round());
                        if step != vec2(0.0, 0.0) {
                            shift_nodes(&mut self.d.graphs[gi], &members, step);
                            self.dirty = true;
                            self.cv.drag = Drag::Frame { members, last: last + step };
                        }
                    }
                }
                Drag::Bend { node, port, at } => {
                    if let Some(p) = ptr {
                        let w = s2w(p);
                        if let Some(q) = self.d.graphs[gi].node_mut(&node).and_then(|n| n.bends.get_mut(&port)).and_then(|l| l.get_mut(at))
                        {
                            *q = [w.x.round(), w.y.round()];
                            self.dirty = true;
                        }
                    }
                }
                Drag::Marquee { .. } => ctx.request_repaint(),
                _ => {}
            }
            if matches!(self.cv.drag, Drag::Wire { .. } | Drag::Node { .. }) {
                ctx.request_repaint();
            }
        }
        if resp.drag_stopped() {
            if let (Drag::Marquee { from }, Some(p)) = (self.cv.drag.clone(), ptr) {
                let area = Rect::from_two_pos(from, s2w(p));
                for n in self.d.graphs[gi].nodes.clone() {
                    if area.intersects(Rect::from_min_size(pos2(n.x, n.y), vec2(node_w(n.ty), node_h(&n)))) && !self.picked(&n.id) {
                        self.toggle_pick(&n.id);
                    }
                }
                self.cv.drag = Drag::None;
            }
            if let (Drag::Wire { node, port }, Some(p)) = (std::mem::take(&mut self.cv.drag), ptr) {
                let g = &self.d.graphs[gi];
                match self.hit(g, p, origin, z) {
                    Hit::Node(i) | Hit::Close(i) => {
                        let t = g.nodes[i].clone();
                        if t.id != node && t.ty.has_input() {
                            let g = &mut self.d.graphs[gi];
                            if let Some(f) = g.node_mut(&node) {
                                let pid = f.port_id(port);
                                f.set_port(&pid, &t.id);
                            }
                            self.dirty = true;
                        }
                    }
                    Hit::None if self.input_port_at(g, p, origin, z, &node).is_some() => {
                        let ti = self.input_port_at(g, p, origin, z, &node).unwrap();
                        let tid = g.nodes[ti].id.clone();
                        let g = &mut self.d.graphs[gi];
                        if let Some(f) = g.node_mut(&node) {
                            let pid = f.port_id(port);
                            f.set_port(&pid, &tid);
                        }
                        self.dirty = true;
                    }
                    Hit::None if rect.contains(p) => self.cv.menu = Some(Menu { pos: p, world: s2w(p), from: Some((node, port)) }),
                    _ => {}
                }
            } else {
                self.cv.drag = Drag::None;
            }
        }
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                self.cv.menu = None;
                match self.hit(&self.d.graphs[gi], p, origin, z) {
                    Hit::Close(i) => {
                        let id = self.d.graphs[gi].nodes[i].id.clone();
                        self.remove_node(&id);
                    }
                    Hit::Node(i) => {
                        let id = self.d.graphs[gi].nodes[i].id.clone();
                        if ctx.input(|i| i.modifiers.shift || i.modifiers.command) {
                            self.toggle_pick(&id);
                            self.cv.card = None;
                        } else {
                            if self.cv.card.as_deref() != Some(id.as_str()) {
                                self.cv.card_fresh = true;
                            }
                            self.cv.card = Some(id.clone());
                            self.sel = id;
                            self.more.clear();
                        }
                    }
                    Hit::None => {
                        self.cv.card = None;
                        if !ctx.input(|i| i.modifiers.shift) {
                            self.sel.clear();
                            self.more.clear();
                        }
                    }
                    Hit::Port(..) => {}
                }
            }
        }
        if resp.secondary_clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                match self.hit(&self.d.graphs[gi], p, origin, z) {
                    Hit::Port(i, k) => {
                        let g = &mut self.d.graphs[gi];
                        let n = &mut g.nodes[i];
                        let pid = n.port_id(k);
                        if !n.port_target(&pid).is_empty() {
                            n.set_port(&pid, "");
                            self.dirty = true;
                        }
                    }
                    Hit::None => {
                        if let Some((node, port, at)) = anchor_at(&self.d.graphs[gi], s2w(p), 9.0 / z.min(1.0)) {
                            if let Some(n) = self.d.graphs[gi].node_mut(&node) {
                                if let Some(list) = n.bends.get_mut(&port) {
                                    list.remove(at);
                                    if list.is_empty() {
                                        n.bends.remove(&port);
                                    }
                                }
                                self.dirty = true;
                            }
                        } else if let Some(k) = (0..self.d.graphs[gi].groups.len()).find(|k| {
                            group_rect(&self.d.graphs[gi], &self.d.graphs[gi].groups[*k]).is_some_and(|r| title_of(r).contains(s2w(p)))
                        }) {
                            self.d.graphs[gi].groups.remove(k);
                            self.mark_struct();
                            self.status = "Group removed; its nodes stay".into();
                        } else {
                            self.cv.menu = Some(Menu { pos: p, world: s2w(p), from: None });
                        }
                    }
                    Hit::Node(i) => {
                        let id = self.d.graphs[gi].nodes[i].id.clone();
                        if !self.picked(&id) {
                            self.sel = id.clone();
                            self.more.clear();
                        }
                        if self.cv.card.as_deref() != Some(id.as_str()) {
                            self.cv.card_fresh = true;
                        }
                        self.cv.card = Some(id);
                    }
                    Hit::Close(_) => {}
                }
            }
        }
        if resp.double_clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            match self.hit(&self.d.graphs[gi], p, origin, z) {
                Hit::Node(i) => {
                    let n = &self.d.graphs[gi].nodes[i];
                    let wp = s2w(p);
                    let target = match n.ty {
                        Ty::Comment => Some(Inline::Node(n.id.clone())),
                        Ty::Choice => (0..n.options.len())
                            .find(|k| (port_pos(n, *k).y - wp.y).abs() <= ROW / 2.0)
                            .map(|k| Inline::Option(n.id.clone(), k)),
                        _ => None,
                    };
                    if target.is_some() {
                        if z < 0.75 {
                            let centre = pos2(n.x + node_w(n.ty) / 2.0, n.y + node_h(n) / 2.0);
                            self.cv.zoom = 1.0;
                            self.cv.pan = rect.size() * 0.5 - centre.to_vec2();
                        }
                        self.sel = n.id.clone();
                        self.more.clear();
                        self.inline = target;
                    }
                }
                Hit::None => {
                    let g = &self.d.graphs[gi];
                    if let Some(k) =
                        (0..g.groups.len()).find(|k| group_rect(g, &g.groups[*k]).is_some_and(|r| title_of(r).contains(s2w(p))))
                    {
                        self.inline = Some(Inline::Group(k));
                    } else if self.cut_wire_at(gi, p, origin, z) {
                        self.dirty = true;
                    }
                }
                _ => {}
            }
        }
        if !ctx.text_edit_focused() && self.inline.is_none() {
            if !self.sel.is_empty() && ctx.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
                self.delete_picked();
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)) {
                self.duplicate_picked();
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::G)) {
                self.group_picked();
            }
        }

        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else { return };
        let g = &self.d.graphs[gi];
        let painter = painter.with_clip_rect(rect);
        let w2s = |p: Pos2| origin + p.to_vec2() * z;
        if z >= 0.3 {
            let mut step = 24.0 * z;
            while step < 14.0 {
                step *= 2.0;
            }
            let (x0, y0) = (rect.min.x + (origin.x - rect.min.x).rem_euclid(step), rect.min.y + (origin.y - rect.min.y).rem_euclid(step));
            let dot = crate::theme::SELECTED;
            let mut y = y0;
            while y < rect.max.y {
                let mut x = x0;
                while x < rect.max.x {
                    painter.rect_filled(Rect::from_min_size(pos2(x, y), vec2(2.0, 2.0)), 0.0, dot);
                    x += step;
                }
                y += step;
            }
        }
        let view = rect.expand(80.0);
        for group in &g.groups {
            let Some(r) = group_rect(g, group) else { continue };
            let r = Rect::from_min_max(w2s(r.min), w2s(r.max));
            if !r.intersects(view) {
                continue;
            }
            painter.rect_filled(r, 10.0 * z, crate::theme::a(crate::theme::ACCENT, 14));
            painter.rect_stroke(r, 10.0 * z, Stroke::new(1.5, crate::theme::a(crate::theme::ACCENT, 120)), egui::StrokeKind::Inside);
            painter.with_clip_rect(r.intersect(rect)).text(
                r.min + vec2(12.0, 6.0) * z,
                Align2::LEFT_TOP,
                &group.name,
                FontId::new((14.0 * z).max(8.0), crate::theme::semibold()),
                crate::theme::ACCENT,
            );
        }
        let mut wires = 0;
        for n in &g.nodes {
            for (k, t) in n.targets() {
                let Some(ti) = self.find(g, t) else { continue };
                if g.nodes[ti].parent == n.id {
                    let child = &g.nodes[ti];
                    let top = w2s(pos2(child.x + 22.0, child.y - DOCK_GAP));
                    let bottom = w2s(pos2(child.x + 22.0, child.y));
                    painter.line_segment([top, bottom], Stroke::new(4.0 * z.max(0.6), ty_colour(child.ty)));
                    continue;
                }
                let curves = Self::wire_curves(n, k, &g.nodes[ti], origin, z);
                if !curves.iter().fold(Rect::NOTHING, |r, c| r.union(Rect::from_two_pos(c[0], c[3]))).expand(60.0 * z).intersects(view) {
                    continue;
                }
                let hot = n.id == self.sel || g.nodes[ti].id == self.sel;
                let stroke = Stroke::new(
                    (if hot { 3.0 } else { 2.2 }) * z.max(0.6),
                    if hot { crate::theme::ACCENT } else { crate::theme::TEXT_SECONDARY },
                );
                let joints = curves.len().saturating_sub(1);
                for (stretch, pts) in curves.iter().enumerate() {
                    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(*pts, false, Color32::TRANSPARENT, stroke));
                    if stretch < joints {
                        painter.circle(pts[3], 5.0 * z.max(0.7), crate::theme::FIELD, Stroke::new(2.0, stroke.color));
                    }
                }
                wires += 1;
            }
        }
        let mut drawn = 0;
        let mut sel_idx = None;
        for (i, n) in g.nodes.iter().enumerate() {
            if n.id == self.sel {
                sel_idx = Some(i);
                continue;
            }
            let r = Rect::from_min_size(w2s(pos2(n.x, n.y)), vec2(node_w(n.ty), node_h(n)) * z);
            if r.expand(8.0).intersects(rect) {
                draw_node(&painter, &ctx, images, &self.d, n, r, z, self.more.contains(&n.id));
                drawn += 1;
            }
        }
        if let Some(i) = sel_idx {
            let n = &g.nodes[i];
            let r = Rect::from_min_size(w2s(pos2(n.x, n.y)), vec2(node_w(n.ty), node_h(n)) * z);
            let outline = self.cv.card.as_deref() != Some(n.id.as_str());
            draw_node(&painter, &ctx, images, &self.d, n, r, z, outline);
            drawn += 1;
        }
        self.cv.drawn = (drawn, wires);
        if let Some(playing) = self.runner.as_ref().filter(|r| self.side == 2 && r.graph == g.id).and_then(|r| g.node(&r.node)) {
            let r = Rect::from_min_size(w2s(pos2(playing.x, playing.y)), vec2(node_w(playing.ty), node_h(playing)) * z);
            painter.rect_stroke(r.expand(6.0), 8.0, Stroke::new(3.5, crate::theme::ACCENT), egui::StrokeKind::Outside);
            let tag = Rect::from_min_size(r.min - vec2(6.0, 30.0), vec2(86.0, 20.0));
            painter.rect_filled(tag, 6.0, crate::theme::ACCENT);
            painter.text(
                tag.center(),
                Align2::CENTER_CENTER,
                "▶ playing",
                FontId::proportional(crate::theme::text::BODY),
                crate::theme::BACKGROUND,
            );
        }
        if let (Drag::Marquee { from }, Some(p)) = (&self.cv.drag, ptr) {
            let area = Rect::from_two_pos(w2s(*from), p);
            painter.rect_filled(area, 2.0, crate::theme::a(crate::theme::ACCENT, 24));
            painter.rect_stroke(area, 2.0, Stroke::new(1.0, crate::theme::ACCENT), egui::StrokeKind::Inside);
        }
        if let Some(p) = ptr {
            if rect.contains(p) {
                if let Hit::Port(i, k) = self.hit(g, p, origin, z) {
                    painter.circle_filled(w2s(port_pos(&g.nodes[i], k)), 9.0 * z.max(0.6), crate::theme::a(crate::theme::ACCENT, 110));
                }
            }
        }
        if let (Drag::Wire { node, port }, Some(p)) = (&self.cv.drag, ptr) {
            if let Some(n) = g.node(node) {
                painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                    Self::wire_pts(w2s(port_pos(n, *port)), p, z),
                    false,
                    Color32::TRANSPARENT,
                    Stroke::new(2.2 * z.max(0.6), crate::theme::ACCENT),
                ));
            }
        }
        if let Some(m) = &self.cv.menu {
            let (pos, world, from) = (m.pos, m.world, m.from.clone());
            let mut pick = None;
            let mut close = false;
            let area =
                egui::Area::new(egui::Id::NULL.with("dlg_add_menu")).order(egui::Order::Foreground).fixed_pos(pos).show(&ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(250.0);
                        let numbers = [
                            egui::Key::Num1,
                            egui::Key::Num2,
                            egui::Key::Num3,
                            egui::Key::Num4,
                            egui::Key::Num5,
                            egui::Key::Num6,
                            egui::Key::Num7,
                            egui::Key::Num8,
                            egui::Key::Num9,
                        ];
                        for (i, t) in ADD_ORDER.into_iter().enumerate() {
                            let pressed = numbers.get(i).is_some_and(|k| ui.input_mut(|x| x.consume_key(egui::Modifiers::NONE, *k)));
                            if type_row(ui, t) || pressed {
                                pick = Some(t);
                            }
                        }
                    });
                });
            if ctx.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer() {
                close = true;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
            if let Some(t) = pick {
                let made = self.add_node_at(t, world - vec2(20.0, 10.0), from);
                if let Some(id) = made {
                    self.sel = id.clone();
                    self.more.clear();
                    self.cv.card = Some(id);
                    self.cv.card_fresh = true;
                }
                self.cv.menu = None;
            } else if close {
                self.cv.menu = None;
            }
        }
        self.inline_editor(ui, rect, origin, z);
        // The tab's pictures are lent to the canvas; the opened node draws the portrait from them too.
        std::mem::swap(&mut self.images, images);
        self.node_card(ui, rect, origin, z);
        std::mem::swap(&mut self.images, images);
    }
}

fn shift_nodes(g: &mut Graph, ids: &[String], by: Vec2) {
    for n in &mut g.nodes {
        if !ids.contains(&n.id) {
            continue;
        }
        n.x += by.x;
        n.y += by.y;
        let inside: Vec<String> = (0..n.port_count()).map(|i| n.port_id(i)).filter(|p| ids.iter().any(|x| x == n.port_target(p))).collect();
        for port in inside {
            if let Some(list) = n.bends.get_mut(&port) {
                for q in list {
                    q[0] += by.x;
                    q[1] += by.y;
                }
            }
        }
    }
}

impl DialogueTab {
    fn node_card(&mut self, ui: &mut egui::Ui, view: Rect, origin: Pos2, z: f32) {
        let Some(id) = self.cv.card.clone() else { return };
        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else {
            self.cv.card = None;
            return;
        };
        let Some(n) = self.d.graphs[gi].node(&id).cloned() else {
            self.cv.card = None;
            return;
        };
        if self.sel != id || !self.more.is_empty() {
            self.cv.card = None;
            return;
        }
        if !matches!(self.cv.drag, Drag::None) || self.cv.menu.is_some() || self.inline.is_some() {
            return;
        }
        let ctx = ui.ctx().clone();
        let width = 360.0f32.min(view.width() - 16.0);
        let at = origin + vec2(n.x, n.y) * z;
        let room = (view.height() - 70.0).max(80.0);
        let corner = pos2(
            at.x.clamp(view.left() + 8.0, (view.right() - width - 8.0).max(view.left() + 8.0)),
            at.y.clamp(view.top() + 8.0, (view.bottom() - 420.0).max(view.top() + 8.0)),
        );
        let tall = 360.0f32.min(room);
        let mut close = false;
        let mut drag = Vec2::ZERO;
        let mut child: Option<Ty> = None;
        let mut detach = false;
        let colour = ty_colour(n.ty);
        egui::Area::new(egui::Id::unique("story_node_card")).order(egui::Order::Middle).fixed_pos(corner).constrain_to(view).show(
            &ctx,
            |ui| {
                if let Some(look) = &self.look {
                    ui.set_style(look.clone());
                }
                egui::Frame::new().fill(crate::theme::CONTROL).stroke(Stroke::new(2.0, crate::theme::ACCENT)).corner_radius(6.0).show(
                    ui,
                    |ui| {
                        ui.set_width(width);
                        let (bar, grip) = ui.allocate_exact_size(vec2(width, 28.0), Sense::drag());
                        ui.painter().rect_filled(bar, egui::CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, colour);
                        ui.painter().text(
                            bar.left_center() + vec2(10.0, 0.0),
                            Align2::LEFT_CENTER,
                            format!("{}  {}", glyph(n.ty), n.ty.label()),
                            FontId::new(crate::theme::text::BODY, crate::theme::semibold()),
                            crate::theme::TEXT,
                        );
                        let x = Rect::from_center_size(bar.right_center() - vec2(14.0, 0.0), vec2(20.0, 20.0));
                        let shut = ui.interact(x, ui.scope_id().with("card_close"), Sense::click()).on_hover_text("Fold back (Esc)");
                        shut.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Fold the node"));
                        ui.painter().text(
                            x.center(),
                            Align2::CENTER_CENTER,
                            "–",
                            FontId::proportional(crate::theme::text::ICON),
                            if shut.hovered() { crate::theme::TEXT } else { crate::theme::a(crate::theme::TEXT, 190) },
                        );
                        if shut.clicked() {
                            close = true;
                        }
                        if grip.dragged() {
                            drag = grip.drag_delta();
                        }
                        if grip.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }
                        egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                            ui.set_width(width - 20.0);
                            egui::ScrollArea::vertical()
                                .id_salt(("story_card_scroll", &id))
                                .max_height(tall)
                                .min_scrolled_height(tall)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if matches!(n.ty, Ty::Choice | Ty::Condition | Ty::Random)
                                        && let Some((who, line)) = asked_by(&self.d, &self.d.graphs[gi], &id)
                                    {
                                        let name = who.map_or("(narrator)".to_string(), |c| c.name.clone());
                                        let tint = who.and_then(|c| hex_color(&c.color)).unwrap_or(crate::theme::TEXT);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(egui::RichText::new("After").small().color(crate::theme::TEXT_MUTED));
                                            ui.label(egui::RichText::new(name).strong().color(tint));
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(format!("“{}”", trunc(&line.text, 80)))
                                                        .small()
                                                        .color(crate::theme::TEXT),
                                                )
                                                .wrap(),
                                            );
                                        });
                                        ui.separator();
                                    }
                                    self.inspector(ui, &ui.ctx().clone());
                                    let free = (0..n.port_count()).any(|k| n.port_target(&n.port_id(k)).is_empty())
                                        && children(&self.d.graphs[gi], &id).is_empty();
                                    if n.ty != Ty::Comment && free {
                                        ui.separator();
                                        ui.label(egui::RichText::new("Add under this node").small().color(crate::theme::TEXT_MUTED));
                                        ui.horizontal_wrapped(|ui| {
                                            for (ty, label) in [
                                                (Ty::Choice, "+ Choices"),
                                                (Ty::Line, "+ Line"),
                                                (Ty::Condition, "+ If"),
                                                (Ty::Set, "+ Set var"),
                                                (Ty::Call, "+ Call"),
                                            ] {
                                                if crate::theme::btn_any(ui, label).clicked() {
                                                    child = Some(ty);
                                                }
                                            }
                                        });
                                    }
                                    if !n.parent.is_empty()
                                        && crate::theme::btn_any(ui, "Detach from the node above")
                                            .on_hover_text("It stays connected, and you can move it on its own")
                                            .clicked()
                                    {
                                        detach = true;
                                    }
                                });
                        });
                    },
                );
            },
        );
        self.cv.card_fresh = false;
        if drag != Vec2::ZERO
            && let Some(g) = self.d.graphs.get_mut(gi)
        {
            if let Some(node) = g.node_mut(&id) {
                node.parent.clear();
            }
            let mut together = vec![id.clone()];
            together.extend(children(g, &id));
            shift_nodes(g, &together, drag / z);
            self.dirty = true;
        }
        if detach && let Some(node) = self.d.graphs[gi].node_mut(&id) {
            node.parent.clear();
            node.x += 300.0;
            self.mark_struct();
        }
        if let Some(ty) = child {
            self.add_child(&id, ty);
        }
        if close || (ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(&ctx)) {
            self.cv.card = None;
        }
    }

    fn inline_editor(&mut self, ui: &mut egui::Ui, view: Rect, origin: Pos2, z: f32) {
        let Some(target) = self.inline.clone() else { return };
        let Some(gi) = self.d.graphs.iter().position(|g| g.id == self.gid) else {
            self.inline = None;
            return;
        };
        let screen = |a: Pos2, size: Vec2| Rect::from_min_size(origin + a.to_vec2() * z, size * z);
        let frame = match &target {
            Inline::Group(k) => self.d.graphs[gi].groups.get(*k).and_then(|x| group_rect(&self.d.graphs[gi], x)),
            _ => None,
        };
        let g = &mut self.d.graphs[gi];
        let found: Option<(Rect, &mut String, bool, f32)> = match &target {
            Inline::Node(id) => g.node_mut(id).map(|n| {
                let (top, high) = if n.ty == Ty::Comment { (HDR + PAD, node_h(n) - HDR - PAD - 4.0) } else { (HDR + PAD + 44.0, 52.0) };
                (screen(pos2(n.x + 6.0, n.y + top), vec2(node_w(n.ty) - 12.0, high.max(34.0))), &mut n.text, true, 11.5)
            }),
            Inline::Option(id, k) => g.node_mut(id).and_then(|n| {
                let y = port_pos(n, *k).y;
                let (x, w) = (n.x, node_w(n.ty));
                n.options.get_mut(*k).map(|o| (screen(pos2(x + 6.0, y - ROW / 2.0), vec2(w - 20.0, ROW)), &mut o.text, false, 11.0))
            }),
            Inline::Group(k) => frame.and_then(|r| {
                g.groups
                    .get_mut(*k)
                    .map(|x| (screen(r.min + vec2(8.0, 2.0), vec2((r.width() - 16.0).min(240.0), 22.0)), &mut x.name, false, 13.0))
            }),
        };
        let Some((area, text, lines, size)) = found else {
            self.inline = None;
            return;
        };
        if !view.intersects(area) {
            self.inline = None;
            return;
        }
        let id = egui::Id::unique(("story_inline", format!("{target:?}")));
        let editor = if lines { crate::theme::kit::TextEdit::multiline(text) } else { crate::theme::kit::TextEdit::singleline(text) };
        let fresh = !ui.memory(|m| m.data.get_temp::<bool>(id).unwrap_or(false));
        let out = ui.put(
            area,
            editor
                .id(id)
                .font(FontId::proportional((size * z).max(9.0)))
                .desired_width(area.width())
                .desired_rows(1)
                .background_color(crate::theme::FIELD),
        );
        if fresh {
            out.request_focus();
            ui.memory_mut(|m| m.data.insert_temp(id, true));
        }
        if out.changed() {
            self.dirty = true;
            self.cv.rev += 1;
        }
        if (!fresh && out.lost_focus()) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.memory_mut(|m| m.data.remove::<bool>(id));
            self.inline = None;
        }
    }
}

use crate::ui::egui_util::seg_dist as dist_seg;

#[allow(clippy::too_many_arguments)]
fn draw_node(painter: &egui::Painter, ctx: &egui::Context, images: &mut Images, d: &Dialogue, n: &Node, r: Rect, z: f32, sel: bool) {
    let col = ty_colour(n.ty);
    let comment = n.ty == Ty::Comment;
    painter.rect_filled(r.translate(vec2(4.0, 4.0) * z), 0.0, crate::theme::BACKGROUND);
    painter.rect_filled(r, 0.0, if comment { crate::theme::DECORATION } else { crate::theme::CONTROL });
    let hdr = Rect::from_min_size(r.min, vec2(r.width(), HDR * z));
    painter.rect_filled(hdr, 0.0, col);
    painter.rect_stroke(r, 0.0, Stroke::new(2.0 * z.max(0.5), crate::theme::SEPARATOR), egui::StrokeKind::Inside);
    if sel {
        painter.rect_stroke(r.expand(3.0), 0.0, Stroke::new(3.0, crate::theme::ACCENT), egui::StrokeKind::Outside);
    }
    let pr = 6.0 * z.max(0.5);
    if n.ty.has_input() {
        painter.circle(r.min + vec2(0.0, HDR / 2.0 * z), pr, crate::theme::FIELD, Stroke::new(2.0, crate::theme::SEPARATOR));
    }
    for i in 0..n.port_count() {
        let c = r.min + (port_pos(n, i) - pos2(n.x, n.y)) * z;
        painter.circle(
            c,
            pr,
            if n.targets().any(|(k, _)| k == i) { crate::theme::GROUP_4 } else { crate::theme::PLAY },
            Stroke::new(2.0, crate::theme::SEPARATOR),
        );
    }
    if z < TITLE_ZOOM {
        let name = match n.ty {
            Ty::Line => d.character(&n.speaker).map_or("Narrator", |c| c.name.as_str()),
            _ => n.ty.label(),
        };
        crate::theme::text_fit(
            painter,
            // Under the header band, where the light text reads.
            pos2(r.center().x, ((hdr.bottom() + r.bottom()) / 2.0).max(hdr.bottom() + crate::theme::text::SMALL * 0.6)),
            Align2::CENTER_CENTER,
            name,
            FontId::new(crate::theme::text::SMALL, crate::theme::semibold()),
            if comment { crate::theme::BACKGROUND } else { crate::theme::TEXT },
            r.width() - 4.0,
            false,
        );
        return;
    }
    let txt = painter.with_clip_rect(r.intersect(painter.clip_rect()));
    let f = |s: f32| FontId::proportional(s * z);
    let mono = |s: f32| FontId::monospace(s * z);
    let hc = if comment { crate::theme::BACKGROUND } else { crate::theme::TEXT };
    let asker = if matches!(n.ty, Ty::Choice) {
        d.graphs
            .iter()
            .find(|g| g.node(&n.id).is_some())
            .and_then(|g| asked_by(d, g, &n.id))
            .map(|(who, _)| who.map_or("narrator".to_string(), |c| c.name.clone()))
    } else {
        None
    };
    txt.text(
        r.min + vec2(16.0, HDR / 2.0) * z,
        Align2::LEFT_CENTER,
        match asker {
            Some(name) => format!("{} · after {}", n.ty.label(), trunc(&name, 16)),
            None => n.ty.label().to_string(),
        },
        f(11.0),
        hc,
    );
    if n.ty != Ty::Start {
        txt.text(r.min + vec2(node_w(n.ty) - 14.0, HDR / 2.0) * z, Align2::CENTER_CENTER, "x", f(12.0), hc);
    }
    let body_y = r.min.y + (HDR + PAD) * z;
    let tx = r.min.x + 10.0 * z;
    let body = |s: String, mono_f: bool| {
        txt.text(pos2(tx, body_y + 2.0 * z), Align2::LEFT_TOP, s, if mono_f { mono(11.0) } else { f(11.5) }, crate::theme::TEXT);
    };
    match n.ty {
        Ty::Line => {
            let ch = d.character(&n.speaker);
            let face = Rect::from_min_size(pos2(tx, body_y + 2.0 * z), vec2(40.0, 40.0) * z);
            txt.rect_filled(face, 0.0, crate::theme::SELECTED);
            if let Some(id) = ch
                .and_then(|c| c.portraits.iter().find(|p| p.name == n.expression).or_else(|| c.portraits.iter().find(|p| p.tex.is_some())))
                .and_then(|p| p.tex)
                .and_then(|t| images.tex(ctx, t))
            {
                txt.image(id, face, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
            }
            txt.rect_stroke(face, 0.0, Stroke::new(2.0, crate::theme::SEPARATOR), egui::StrokeKind::Inside);
            txt.text(
                pos2(tx + 48.0 * z, body_y + 8.0 * z),
                Align2::LEFT_CENTER,
                ch.map(|c| c.name.as_str()).unwrap_or("(narrator)"),
                f(12.0),
                ch.and_then(|c| hex_color(&c.color)).unwrap_or(crate::theme::TEXT),
            );
            txt.text(
                pos2(tx + 48.0 * z, body_y + 26.0 * z),
                Align2::LEFT_CENTER,
                format!("{} · {}", if n.expression.is_empty() { "neutral" } else { &n.expression }, n.side),
                f(10.0),
                crate::theme::TEXT_MUTED,
            );
            let mut job = egui::text::LayoutJob::simple(
                if n.text.is_empty() { "...".into() } else { trunc(&n.text, 90) },
                f(11.5),
                crate::theme::TEXT,
                (node_w(n.ty) - 20.0) * z,
            );
            job.wrap.max_rows = 3;
            let gal = txt.layout_job(job);
            txt.galley(pos2(tx, body_y + 46.0 * z), gal, crate::theme::TEXT);
        }
        Ty::Condition => body(trunc(&n.expr, 40), true),
        Ty::Set => body(format!("{} {} {}", if n.variable.is_empty() { "?" } else { &n.variable }, n.op, trunc(&n.value, 24)), true),
        Ty::Call => body(format!("{}({})", if n.func.is_empty() { "?" } else { &n.func }, trunc(&n.args.join(", "), 26)), true),
        Ty::Jump => body(
            format!("-> {}", d.graphs.iter().find(|g| g.id == n.graph).map(|g| g.name.as_str()).unwrap_or("(pick a conversation)")),
            false,
        ),
        Ty::Wait => body(format!("{}s", num_text(n.seconds)), false),
        Ty::End => body("[] finish".into(), false),
        Ty::Start => body("> begins here".into(), false),
        Ty::Comment => {
            let mut job = egui::text::LayoutJob::simple(n.text.clone(), f(11.5), crate::theme::BACKGROUND, (node_w(n.ty) - 20.0) * z);
            job.wrap.max_rows = 14;
            let gal = txt.layout_job(job);
            txt.galley(pos2(tx, body_y + 2.0 * z), gal, crate::theme::BACKGROUND);
        }
        Ty::Choice | Ty::Random => {}
    }
    for i in 0..n.port_count() {
        let y = r.min.y + (port_pos(n, i).y - n.y) * z;
        if i > 0 || text_h(n) > 0.0 {
            txt.line_segment(
                [pos2(r.min.x + 6.0 * z, y - ROW / 2.0 * z), pos2(r.max.x - 6.0 * z, y - ROW / 2.0 * z)],
                Stroke::new(1.0, crate::theme::SELECTED),
            );
        }
        let label = match n.ty {
            Ty::Condition => {
                if i == 0 {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            Ty::Choice => {
                let o = &n.options[i];
                if o.text.is_empty() { "(empty)".into() } else { trunc(&o.text, 30) }
            }
            Ty::Random => format!("w {}", num_text(n.outs[i].weight)),
            _ => "next".into(),
        };
        txt.text(pos2(r.min.x + 10.0 * z, y), Align2::LEFT_CENTER, label, f(11.0), crate::theme::TEXT);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/canvas/by_hand.rs"]
mod by_hand;
