use super::liquid2;
use super::masks::{self, Follow, MaskDef, MaskMode, Shape};
use super::*;
use crate::modules::SharedTex;

#[derive(Clone, Copy, PartialEq)]
pub enum MaskKind {
    Polygon,
    Freehand,
    Ellipse,
    Brush,
}
#[derive(Clone, Copy, PartialEq)]
enum Handle {
    LiqPoint(usize),
    MaskPoint(u32, usize),
    MaskBody(u32, V2),
}

pub struct ExtUi {
    pub shared: Vec<SharedTex>,
    pub gtex: std::collections::HashMap<(u32, u32), GpuTex>,
    pub thumbs: std::collections::HashMap<u32, (u32, egui::TextureHandle)>,
    pub assets_open: bool,
    pub assets_q: String,
    pub asset_sel: Option<u32>,
    liq_draft: Vec<V2>,
    liq_start: Option<V2>,
    cursor: Option<V2>,
    handle: Option<Handle>,
    pub mask_kind: MaskKind,
    pub mask_op: MaskMode,
    pub mask_feather: f32,
    pub mask_invert: bool,
    pub brush_r: f32,
    pub follow_layer: bool,
    tpl_name: Option<String>,
    mask_draft: Vec<V2>,
    drag0: Option<V2>,
    pub sel_mask: Option<u32>,
    pub liq_preview: bool,
    pub liq_play: bool,
    pub liq_t: f32,
    pub x2: super::x2ui::Ui2,
}
impl Default for ExtUi {
    fn default() -> Self {
        ExtUi {
            shared: vec![],
            gtex: Default::default(),
            thumbs: Default::default(),
            assets_open: false,
            assets_q: String::new(),
            asset_sel: None,
            liq_draft: vec![],
            liq_start: None,
            cursor: None,
            handle: None,
            mask_kind: MaskKind::Polygon,
            mask_op: MaskMode::Add,
            mask_feather: 0.0,
            mask_invert: false,
            brush_r: 40.0,
            follow_layer: false,
            tpl_name: None,
            mask_draft: vec![],
            drag0: None,
            sel_mask: None,
            liq_preview: false,
            liq_play: false,
            liq_t: 0.0,
            x2: Default::default(),
        }
    }
}

impl Rig2d {
    pub(super) fn is_ext_tool(&self) -> bool {
        matches!(self.tool, Tool::Liquid | Tool::Mask | Tool::Hole | Tool::Text)
    }
    pub(super) fn has_options_bar(&self) -> bool {
        self.doc.is_some() && self.tool != Tool::Select
    }
    pub(super) fn ext_cancel(&mut self) -> bool {
        let u = &mut self.ext_ui;
        let had = !u.liq_draft.is_empty() || !u.mask_draft.is_empty() || u.liq_start.is_some() || u.drag0.is_some();
        u.liq_draft.clear();
        u.mask_draft.clear();
        u.liq_start = None;
        u.drag0 = None;
        u.tpl_name = None;
        had
    }
    pub(super) fn sel_node(&self) -> Option<Id> {
        if let Sel::Node(i) = self.sel { Some(i) } else { None }
    }
    fn liquid_scale(&self) -> f32 {
        self.doc.as_ref().map_or(1.0, |d| (d.height as f32 / 1200.0).clamp(0.3, 4.0))
    }
    pub(super) fn world_to_local(&self, id: Id, w: V2) -> Option<V2> {
        let p = self.pose.as_ref()?.nodes.get(id)?;
        Some(apply(&inv(&p.world), w[0], w[1]))
    }

    pub fn finish_liquid(&mut self) {
        let path = std::mem::take(&mut self.ext_ui.liq_draft);
        self.ext_ui.liq_start = None;
        if path.len() < 2 {
            return;
        }
        let parent = match self.sel {
            Sel::Node(i) => {
                let d = self.doc.as_ref().unwrap();
                if matches!(d.nodes[i].kind, Kind::Group { .. }) { Some(i) } else { d.nodes[i].parent }
            }
            _ => None,
        };
        let (g, sc) = (self.gpu.clone(), self.liquid_scale());
        let (nm, np) = (self.ext_ui.x2.new_mode, self.ext_ui.x2.new_preset);
        let Some(doc) = self.doc.as_mut() else { return };
        let id = doc.add_liquid(&g, parent, &path, sc);
        if let Some(lq) = doc.ext.liquids.get_mut(&id) {
            lq.v2.mode = nm;
            if np > 0 {
                liquid2::apply_preset(lq, liquid2::PRESETS[np]);
            }
        }
        doc.relayout_liquid(&g, id, true);
        self.sel = Sel::Node(id);
        self.status =
            "Liquid created - tune it in the inspector; scrub the timeline in Animate mode or tick Preview to watch it grow and drip"
                .into();
        self.ext_ui.liq_preview = true;
        self.ext_ui.liq_play = false;
        self.ext_ui.liq_t = self.doc.as_ref().unwrap().ext.liquids[&id].settled_t();
        bump_rev();
        self.refresh_pose();
        self.commit();
    }
    fn liquid_handle_hit(&self, origin: Pos2, p: Pos2) -> Option<usize> {
        let id = self.sel_node()?;
        let doc = self.doc.as_ref()?;
        let lq = doc.ext.liquids.get(&id)?;
        let w = self.pose.as_ref()?.nodes.get(id)?.world;
        lq.path.iter().position(|q| (self.w2s(origin, apply(&w, q[0], q[1])) - p).length() < 12.0)
    }

    fn mask_def(&self, id: u32) -> Option<&MaskDef> {
        self.doc.as_ref()?.ext.masks.iter().find(|m| m.id == id)
    }
    fn follow_world(&self, f: Follow) -> Aff {
        match (f, &self.pose) {
            (Follow::Node(n), Some(p)) => p.nodes.get(n).map_or(IDENT, |x| x.world),
            (Follow::Bone(b), Some(p)) => p.bones.get(&b).map_or(IDENT, |x| x.world),
            _ => IDENT,
        }
    }
    fn add_mask_shape(&mut self, shape: Shape) {
        let Some(target) = self.sel_node() else {
            self.status = "Select a layer or group first, then draw the mask".into();
            return;
        };
        let is_group = self.doc.as_ref().is_some_and(|d| matches!(d.nodes[target].kind, Kind::Group { .. }));
        let (op, feather, invert, tpl) =
            (self.ext_ui.mask_op, self.ext_ui.mask_feather, self.ext_ui.mask_invert, self.ext_ui.tpl_name.take());
        let follow = if is_group || self.ext_ui.follow_layer { Follow::Node(target) } else { Follow::None };
        let fref = self.follow_world(follow);
        if let (Shape::Brush { strokes, .. }, Some(sm)) = (&shape, self.ext_ui.sel_mask) {
            if let Some(doc) = self.doc.as_mut() {
                if let Some(m) = doc.ext.masks.iter_mut().find(|m| m.id == sm && m.target == target) {
                    if let Shape::Brush { strokes: old, .. } = &mut m.shape {
                        old.extend(strokes.clone());
                        self.dirty = true;
                        self.commit();
                        return;
                    }
                }
            }
        }
        let Some(doc) = self.doc.as_mut() else { return };
        let id = doc.ext.next_mask_id();
        let name = tpl.unwrap_or_else(|| {
            format!(
                "{} {}",
                match &shape {
                    Shape::Polygon(_) => "Polygon",
                    Shape::Ellipse { .. } => "Ellipse",
                    Shape::Brush { .. } => "Brush",
                },
                id
            )
        });
        let mut m = MaskDef::new(id, target, &name, shape);
        m.mode = op;
        m.feather = feather;
        m.invert = invert;
        m.follow = follow;
        m.follow_ref = fref;
        doc.ext.masks.push(m);
        self.ext_ui.sel_mask = Some(id);
        self.status = format!("Mask '{name}' added - edit it in the inspector, drag its handles, or animate what it follows");
        self.dirty = true;
        self.commit();
    }
    pub fn finish_mask(&mut self) {
        let pts = std::mem::take(&mut self.ext_ui.mask_draft);
        if pts.len() >= 3 {
            self.add_mask_shape(Shape::Polygon(pts));
        }
    }
    fn mask_points_world(&self, m: &MaskDef) -> Vec<V2> {
        let mat = self.pose.as_ref().map_or(IDENT, |p| m.matrix(p));
        m.points().iter().map(|p| apply(&mat, p[0], p[1])).collect()
    }
    fn mask_handles(&self, m: &MaskDef) -> Vec<V2> {
        let mat = self.pose.as_ref().map_or(IDENT, |p| m.matrix(p));
        match &m.shape {
            Shape::Ellipse { c, rx, ry, rot } => {
                let (s, co) = rot.to_radians().sin_cos();
                vec![apply(&mat, c[0], c[1]), apply(&mat, c[0] + rx * co, c[1] + rx * s), apply(&mat, c[0] - ry * s, c[1] + ry * co)]
            }
            _ => self.mask_points_world(m),
        }
    }
    fn mask_handle_hit(&self, origin: Pos2, p: Pos2) -> Option<Handle> {
        let id = self.ext_ui.sel_mask?;
        let m = self.mask_def(id)?;
        if Some(m.target) != self.sel_node() {
            return None;
        }
        if let Some(i) = self.mask_handles(m).iter().position(|q| (self.w2s(origin, *q) - p).length() < 11.0) {
            return Some(Handle::MaskPoint(id, i));
        }
        let w = self.s2w(origin, p);
        let inside = match &m.shape {
            Shape::Brush { radius, .. } => self.mask_points_world(m).iter().any(|q| (q[0] - w[0]).hypot(q[1] - w[1]) < *radius),
            _ => masks::point_in_poly(&self.mask_points_world(m), w),
        };
        if inside {
            return Some(Handle::MaskBody(id, w));
        }
        None
    }
    fn set_mask_point(&mut self, id: u32, i: usize, w: V2) {
        let Some(pose) = self.pose.take() else { return };
        let Some(m) = self.doc.as_mut().and_then(|d| d.ext.masks.iter_mut().find(|m| m.id == id)) else {
            self.pose = Some(pose);
            return;
        };
        let q = apply(&inv(&m.matrix(&pose)), w[0], w[1]);
        self.pose = Some(pose);
        let Some(m) = self.doc.as_mut().and_then(|d| d.ext.masks.iter_mut().find(|m| m.id == id)) else { return };
        match &mut m.shape {
            Shape::Polygon(p) => {
                if i < p.len() {
                    p[i] = q
                }
            }
            Shape::Ellipse { c, rx, ry, rot } => match i {
                0 => *c = q,
                1 => {
                    *rx = (q[0] - c[0]).hypot(q[1] - c[1]).max(2.0);
                    *rot = (q[1] - c[1]).atan2(q[0] - c[0]).to_degrees();
                }
                _ => {
                    let (s, co) = rot.to_radians().sin_cos();
                    let (dx, dy) = (q[0] - c[0], q[1] - c[1]);
                    *ry = (-dx * s + dy * co).abs().max(2.0);
                }
            },
            Shape::Brush { strokes, .. } => {
                let mut k = i;
                for s in strokes {
                    if k < s.len() {
                        s[k] = q;
                        break;
                    }
                    k -= s.len();
                }
            }
        }
        self.dirty = true;
    }
    fn move_mask_body(&mut self, id: u32, from: V2, to: V2) {
        let Some(pose) = self.pose.take() else { return };
        let Some(m0) = self.doc.as_ref().and_then(|d| d.ext.masks.iter().find(|m| m.id == id)) else {
            self.pose = Some(pose);
            return;
        };
        let iv = inv(&m0.matrix(&pose));
        self.pose = Some(pose);
        let (a, b) = (apply(&iv, from[0], from[1]), apply(&iv, to[0], to[1]));
        let d = [b[0] - a[0], b[1] - a[1]];
        let Some(m) = self.doc.as_mut().and_then(|d| d.ext.masks.iter_mut().find(|m| m.id == id)) else { return };
        match &mut m.shape {
            Shape::Polygon(p) => {
                for q in p {
                    q[0] += d[0];
                    q[1] += d[1];
                }
            }
            Shape::Ellipse { c, .. } => {
                c[0] += d[0];
                c[1] += d[1];
            }
            Shape::Brush { strokes, .. } => {
                for s in strokes {
                    for q in s {
                        q[0] += d[0];
                        q[1] += d[1];
                    }
                }
            }
        }
        self.dirty = true;
    }

    pub(super) fn ext_click(&mut self, origin: Pos2, p: Pos2) {
        let w = self.s2w(origin, p);
        match self.tool {
            Tool::Liquid => {
                self.ext_ui.liq_draft.push(w);
                self.status =
                    "Liquid: click more points for a polyline, double-click or Enter to finish (drag = straight start -> end)".into();
            }
            Tool::Text => {
                let hit = self.pick(w).filter(|i| self.doc.as_ref().is_some_and(|d| d.ext.texts.contains_key(i)));
                match hit {
                    Some(i) => {
                        self.sel_only(Sel::Node(i));
                        self.text_edit = Some(i);
                        self.text_focus = true;
                    }
                    None => {
                        let td = text::preset(&self.text_preset.clone());
                        self.add_text(w, td);
                        self.text_focus = true;
                    }
                }
            }
            Tool::Hole => match self.sel_node() {
                Some(id) => self.make_hole(id, w, None),
                None => {
                    let hit = self.pick(w);
                    if hit.is_some() {
                        self.canvas_select(hit.map(Sel::Node));
                        self.status = "Now drag (or click) where the hole is".into();
                    }
                }
            },
            Tool::Mask => match self.ext_ui.mask_kind {
                MaskKind::Polygon => {
                    if self.ext_ui.mask_draft.is_empty() {
                        if let Some(h) = self.mask_handle_hit(origin, p) {
                            let _ = h;
                            return;
                        }
                    }
                    if self.ext_ui.mask_draft.len() >= 3 && (self.w2s(origin, self.ext_ui.mask_draft[0]) - p).length() < 10.0 {
                        self.finish_mask();
                    } else {
                        self.ext_ui.mask_draft.push(w);
                    }
                }
                MaskKind::Brush => {
                    let r = self.ext_ui.brush_r;
                    self.add_mask_shape(Shape::Brush { strokes: vec![vec![w]], radius: r });
                }
                _ => {}
            },
            _ => {}
        }
    }
    pub(super) fn ext_double_click(&mut self) {
        match self.tool {
            Tool::Liquid => self.finish_liquid(),
            Tool::Mask => self.finish_mask(),
            _ => {}
        }
    }
    pub(super) fn ext_enter(&mut self) {
        self.ext_double_click();
    }
    pub(super) fn ext_drag_begin(&mut self, origin: Pos2, p: Pos2) {
        let w = self.s2w(origin, p);
        self.drag = Some(Drag::Ext);
        match self.tool {
            Tool::Liquid => {
                if let Some(i) = self.liquid_handle_hit(origin, p) {
                    self.ext_ui.handle = Some(Handle::LiqPoint(i));
                    return;
                }
                if self.ext_ui.liq_draft.is_empty() {
                    self.ext_ui.liq_start = Some(w);
                    self.ext_ui.liq_draft = vec![w, w];
                } else {
                    self.drag = Some(Drag::Pan);
                }
            }
            Tool::Text => {
                self.drag = Some(Drag::Pan);
            }
            Tool::Hole => {
                if self.sel_node().is_some() {
                    self.ext_ui.drag0 = Some(w);
                    self.ext_ui.cursor = Some(w);
                } else {
                    self.drag = Some(Drag::Pan);
                }
            }
            Tool::Mask => {
                if let Some(h) = self.mask_handle_hit(origin, p) {
                    if self.ext_ui.mask_draft.is_empty() {
                        self.ext_ui.handle = Some(h);
                        return;
                    }
                }
                match self.ext_ui.mask_kind {
                    MaskKind::Freehand => {
                        self.ext_ui.mask_draft = vec![w];
                    }
                    MaskKind::Ellipse => {
                        self.ext_ui.drag0 = Some(w);
                    }
                    MaskKind::Brush => {
                        self.ext_ui.drag0 = Some(w);
                        self.ext_ui.mask_draft = vec![w];
                    }
                    MaskKind::Polygon => {
                        self.drag = Some(Drag::Pan);
                    }
                }
            }
            _ => {}
        }
    }
    pub(super) fn ext_drag_move(&mut self, origin: Pos2, p: Pos2) {
        let w = self.s2w(origin, p);
        self.ext_ui.cursor = Some(w);
        if let Some(h) = self.ext_ui.handle {
            match h {
                Handle::LiqPoint(i) => {
                    let Some(id) = self.sel_node() else { return };
                    let Some(l) = self.world_to_local(id, w) else { return };
                    let g = self.gpu.clone();
                    if let Some(doc) = self.doc.as_mut() {
                        if let Some(lq) = doc.ext.liquids.get_mut(&id) {
                            if i < lq.path.len() {
                                lq.path[i] = l;
                            }
                        }
                        doc.relayout_liquid(&g, id, false);
                    }
                    self.refresh_pose();
                    self.dirty = true;
                }
                Handle::MaskPoint(id, i) => self.set_mask_point(id, i, w),
                Handle::MaskBody(id, from) => {
                    self.move_mask_body(id, from, w);
                    self.ext_ui.handle = Some(Handle::MaskBody(id, w));
                }
            }
            return;
        }
        match self.tool {
            Tool::Liquid => {
                if let Some(s) = self.ext_ui.liq_start {
                    self.ext_ui.liq_draft = vec![s, w];
                }
            }
            Tool::Mask => match self.ext_ui.mask_kind {
                MaskKind::Freehand | MaskKind::Brush => {
                    if let Some(last) = self.ext_ui.mask_draft.last() {
                        if (self.w2s(origin, *last) - p).length() > 4.0 {
                            self.ext_ui.mask_draft.push(w);
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    pub(super) fn ext_drag_end(&mut self) {
        if let Some(h) = self.ext_ui.handle.take() {
            if let Handle::LiqPoint(_) = h {
                let (g, id) = (self.gpu.clone(), self.sel_node());
                if let (Some(id), Some(doc)) = (id, self.doc.as_mut()) {
                    doc.relayout_liquid(&g, id, true);
                }
                self.refresh_pose();
            }
            self.commit();
            return;
        }
        match self.tool {
            Tool::Hole => {
                if let (Some(a), Some(b), Some(id)) = (self.ext_ui.drag0.take(), self.ext_ui.cursor, self.sel_node()) {
                    let r = (b[0] - a[0]).hypot(b[1] - a[1]);
                    if r * self.view.zoom > 6.0 {
                        self.make_hole(id, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], Some(b));
                    } else {
                        self.make_hole(id, a, None);
                    }
                }
            }
            Tool::Liquid => {
                if let Some(s) = self.ext_ui.liq_start.take() {
                    let e = self.ext_ui.liq_draft.last().copied().unwrap_or(s);
                    if (s[0] - e[0]).hypot(s[1] - e[1]) * self.view.zoom > 10.0 {
                        self.ext_ui.liq_draft = vec![s, e];
                        self.finish_liquid();
                    } else {
                        self.ext_ui.liq_draft.clear();
                    }
                }
            }
            Tool::Mask => match self.ext_ui.mask_kind {
                MaskKind::Freehand => {
                    let pts = std::mem::take(&mut self.ext_ui.mask_draft);
                    let s = masks::simplify(&pts, 2.5 / self.view.zoom);
                    if s.len() >= 3 {
                        self.add_mask_shape(Shape::Polygon(s));
                    }
                }
                MaskKind::Ellipse => {
                    if let (Some(a), Some(b)) = (self.ext_ui.drag0.take(), self.ext_ui.cursor) {
                        let (rx, ry) = ((b[0] - a[0]).abs() / 2.0, (b[1] - a[1]).abs() / 2.0);
                        if rx * self.view.zoom > 3.0 && ry * self.view.zoom > 3.0 {
                            self.add_mask_shape(Shape::Ellipse { c: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], rx, ry, rot: 0.0 });
                        }
                    }
                }
                MaskKind::Brush => {
                    self.ext_ui.drag0 = None;
                    let pts = std::mem::take(&mut self.ext_ui.mask_draft);
                    if !pts.is_empty() {
                        let r = self.ext_ui.brush_r;
                        self.add_mask_shape(Shape::Brush { strokes: vec![pts], radius: r });
                    }
                }
                _ => {}
            },
            _ => {}
        }
        self.ext_ui.cursor = None;
    }

    pub(super) fn ext_overlay(&self, painter: &egui::Painter, origin: Pos2, hover: Option<Pos2>) {
        let Some(doc) = &self.doc else { return };
        let s = |q: V2| self.w2s(origin, q);
        let col = crate::theme::GROUP_6;
        let accent = accent();
        if let Some(id) = self.sel_node() {
            if self.tool == Tool::Liquid {
                if let (Some(lq), Some(p)) = (doc.ext.liquids.get(&id), &self.pose) {
                    let w = p.nodes[id].world;
                    let pts: Vec<Pos2> = lq.path.iter().map(|q| s(apply(&w, q[0], q[1]))).collect();
                    painter.add(egui::Shape::line(pts.clone(), Stroke::new(1.5, accent)));
                    for q in pts {
                        painter.circle_filled(q, 6.0, accent);
                        painter.circle_stroke(q, 6.0, Stroke::new(1.0, crate::theme::BACKGROUND));
                    }
                }
            }
            if self.tool == Tool::Mask || doc.ext.masks.iter().any(|m| m.target == id && Some(m.id) == self.ext_ui.sel_mask) {
                for m in doc.ext.masks.iter().filter(|m| m.target == id) {
                    let sel = Some(m.id) == self.ext_ui.sel_mask;
                    let c = if !m.enabled {
                        crate::theme::TEXT_MUTED
                    } else if m.mode == MaskMode::Subtract {
                        crate::theme::GROUP_1
                    } else {
                        col
                    };
                    let st = Stroke::new(if sel { 2.0 } else { 1.0 }, c);
                    match &m.shape {
                        Shape::Brush { strokes, radius } => {
                            let mat = self.pose.as_ref().map_or(IDENT, |p| m.matrix(p));
                            for sk in strokes {
                                let pts: Vec<Pos2> = sk.iter().map(|q| s(apply(&mat, q[0], q[1]))).collect();
                                painter.add(egui::Shape::line(pts.clone(), Stroke::new(1.0, c)));
                                if let Some(f) = pts.first() {
                                    painter.circle_stroke(*f, radius * self.view.zoom, st);
                                }
                                if let Some(l) = pts.last() {
                                    painter.circle_stroke(*l, radius * self.view.zoom, st);
                                }
                            }
                        }
                        _ => {
                            let pts: Vec<Pos2> = self.mask_points_world(m).iter().map(|q| s(*q)).collect();
                            painter.add(egui::Shape::closed_line(pts, st));
                        }
                    }
                    if sel && self.tool == Tool::Mask {
                        for q in self.mask_handles(m) {
                            painter.rect_filled(Rect::from_center_size(s(q), vec2(9.0, 9.0)), 0.0, crate::theme::TEXT);
                            painter.rect_stroke(
                                Rect::from_center_size(s(q), vec2(9.0, 9.0)),
                                0.0,
                                Stroke::new(1.0, crate::theme::BACKGROUND),
                                egui::StrokeKind::Middle,
                            );
                        }
                    }
                }
            }
        }
        let u = &self.ext_ui;
        if self.tool == Tool::Liquid && !u.liq_draft.is_empty() {
            let mut pts: Vec<Pos2> = u.liq_draft.iter().map(|q| s(*q)).collect();
            if u.liq_start.is_none() {
                if let Some(h) = hover {
                    pts.push(h);
                }
            }
            painter.add(egui::Shape::line(pts.clone(), Stroke::new(2.0, accent)));
            for q in pts {
                painter.circle_filled(q, 4.0, accent);
            }
        }
        if self.tool == Tool::Hole {
            if let (Some(a), Some(b)) = (u.drag0, u.cursor) {
                let (c, r) = ([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], (b[0] - a[0]).hypot(b[1] - a[1]) / 2.0);
                let rot = (b[1] - a[1]).atan2(b[0] - a[0]);
                let poly = masks::ellipse_poly(c, r, r * 0.35, rot.to_degrees(), 40);
                painter.add(egui::Shape::convex_polygon(
                    poly.iter().map(|q| s(*q)).collect(),
                    crate::theme::a(crate::theme::SHADOW, 170),
                    Stroke::new(2.0, crate::theme::GROUP_8),
                ));
            }
        }
        if self.tool == Tool::Mask {
            match u.mask_kind {
                MaskKind::Polygon if !u.mask_draft.is_empty() => {
                    let mut pts: Vec<Pos2> = u.mask_draft.iter().map(|q| s(*q)).collect();
                    if let Some(h) = hover {
                        pts.push(h);
                    }
                    painter.add(egui::Shape::line(pts, Stroke::new(1.5, accent)));
                    for q in &u.mask_draft {
                        painter.circle_filled(s(*q), 4.0, accent);
                    }
                    painter.circle_stroke(s(u.mask_draft[0]), 9.0, Stroke::new(1.0, accent));
                }
                MaskKind::Freehand if !u.mask_draft.is_empty() => {
                    painter.add(egui::Shape::line(u.mask_draft.iter().map(|q| s(*q)).collect(), Stroke::new(1.5, accent)));
                }
                MaskKind::Ellipse => {
                    if let (Some(a), Some(b)) = (u.drag0, u.cursor) {
                        let (sa, sb) = (s(a), s(b));
                        painter.add(egui::Shape::ellipse_stroke(
                            (sa + sb.to_vec2()) / 2.0,
                            (sb - sa).abs() / 2.0,
                            Stroke::new(1.5, accent),
                        ));
                    }
                }
                MaskKind::Brush => {
                    if !u.mask_draft.is_empty() {
                        painter.add(egui::Shape::line(
                            u.mask_draft.iter().map(|q| s(*q)).collect(),
                            Stroke::new((u.brush_r * 2.0 * self.view.zoom).max(1.0), crate::theme::a(crate::theme::ACCENT, 90)),
                        ));
                    }
                    if let Some(h) = hover {
                        painter.circle_stroke(h, u.brush_r * self.view.zoom, Stroke::new(1.0, accent));
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn ext_options_bar(&mut self, ui: &mut egui::Ui) {
        match self.tool {
            Tool::Liquid => {
                ui.horizontal(|ui| { ui.strong("Liquid"); for m in [liquid2::Mode::Pour, liquid2::Mode::Jet] { crate::theme::kit::selectable_value(ui, &mut self.ext_ui.x2.new_mode, m, m.label()).on_hover_text("New liquids start in this mode (Jet: the first point is the source, the last the target)"); } crate::theme::kit::ComboBox::from_id_salt("liq_new_preset").selected_text(liquid2::PRESETS[self.ext_ui.x2.new_preset]).show_ui(ui, |ui| { for (i, n) in liquid2::PRESETS.iter().enumerate() { crate::theme::kit::selectable_value(ui, &mut self.ext_ui.x2.new_preset, i, *n); } }); ui.label("drag start -> end, or click points of a path (double-click / Enter to finish). The result is a layer: tune it in the inspector, drag its path points to re-aim. Select a group first to create inside it."); });
            }
            Tool::Text => self.text_options_bar(ui),
            Tool::Hole => {
                ui.horizontal(|ui| { ui.strong("Hole"); ui.label(match self.sel_node() { Some(_) => "drag across the opening (its width and tilt), or click for an automatic one. Then move the object near it: it bends in by itself.", None => "click the thing that should go in first." }); });
            }
            Tool::Mask => {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Mask");
                    for (k, l) in [
                        (MaskKind::Polygon, "Polygon"),
                        (MaskKind::Freehand, "Freehand"),
                        (MaskKind::Ellipse, "Ellipse"),
                        (MaskKind::Brush, "Brush"),
                    ] {
                        crate::theme::kit::selectable_value(ui, &mut self.ext_ui.mask_kind, k, l);
                    }
                    ui.separator();
                    crate::theme::kit::ComboBox::from_id_salt("mask_op").selected_text(self.ext_ui.mask_op.label()).show_ui(ui, |ui| {
                        for m in MaskMode::ALL {
                            crate::theme::kit::selectable_value(ui, &mut self.ext_ui.mask_op, m, m.label());
                        }
                    });
                    ui.add(crate::theme::drag_value(&mut self.ext_ui.mask_feather).range(0.0..=300.0).prefix("feather "));
                    crate::forge_ui::toggle(ui, &mut self.ext_ui.mask_invert, "invert", "");
                    if self.ext_ui.mask_kind == MaskKind::Brush {
                        ui.add(crate::theme::drag_value(&mut self.ext_ui.brush_r).range(2.0..=400.0).prefix("brush radius "));
                    }
                    crate::forge_ui::toggle(
                        ui,
                        &mut self.ext_ui.follow_layer,
                        "follow layer",
                        "The mask moves with the selected layer; otherwise it stays fixed in the scene (groups always carry their masks)",
                    );
                    ui.weak(if self.ext_ui.mask_kind == MaskKind::Polygon {
                        "click points, click the first one / double-click / Enter to close"
                    } else {
                        "drag in the view"
                    });
                });
            }
            Tool::Mesh => self.mesh_options(ui),
            Tool::Weights => self.weights_options(ui),
            Tool::Pivot => {
                ui.horizontal(|ui| {
                    ui.strong("Pivot");
                    ui.separator();
                    match self.sel_node().filter(|i| self.doc.as_ref().is_some_and(|d| d.layer(*i).is_some())) {
                        Some(id) => {
                            ui.label("Snap to");
                            self.pivot_grid(ui, id);
                            crate::forge_ui::callout(
                                ui,
                                crate::forge_ui::Tone::Gold,
                                "or click anywhere in the view. Tip: in the Select tool, Alt+drag the origin cross.",
                            );
                        }
                        None => {
                            crate::forge_ui::callout(
                                ui,
                                crate::forge_ui::Tone::Gold,
                                "Select a layer, then click where it should rotate and scale from.",
                            );
                        }
                    }
                });
            }
            Tool::Bone => {
                ui.horizontal(|ui| { ui.strong("Bone"); ui.separator(); ui.weak(if matches!(self.sel, Sel::Bone(_)) { "Drag to add a child of the selected bone; keep dragging for a chain. Esc ends the chain, Alt+drag draws an unparented bone." } else { "Drag to draw a root bone. The next bone auto-parents to it. Alt+drag draws unparented." }); });
            }
            _ => {}
        }
    }
    pub(super) fn pivot_grid(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(pv) = self.doc.as_ref().and_then(|d| d.layer(id)).map(|l| l.pivot) else { return };
        let (rect, resp) = crate::theme::kit::hand_drawn(
            ui,
            vec2(54.0, 40.0),
            egui::Sense::click(),
            "Pivot: the point the layer rotates and scales around",
        );
        let p = ui.painter();
        p.rect_stroke(rect.shrink(4.0), 1.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Inside);
        let at = |x: f32, y: f32| pos2(rect.min.x + 6.0 + x * (rect.width() - 12.0), rect.max.y - 6.0 - y * (rect.height() - 12.0));
        let hov = resp.hover_pos();
        let mut pick = None;
        for y in [0.0f32, 0.5, 1.0] {
            for x in [0.0f32, 0.5, 1.0] {
                let c = at(x, y);
                let on = (pv[0] - x).abs() < 0.02 && (pv[1] - y).abs() < 0.02;
                let hot = hov.is_some_and(|h| (h - c).length() < 7.0);
                if on {
                    p.circle_filled(c, 4.0, theme::ACCENT);
                } else {
                    p.circle_stroke(c, 3.0, Stroke::new(1.2, if hot { crate::theme::TEXT } else { theme::TEXT_MUTED }));
                }
                if hot && resp.clicked() {
                    pick = Some((x, y));
                }
            }
        }
        let resp = resp.on_hover_text("Pivot: the point the layer rotates and scales around");
        let _ = resp;
        if let Some((x, y)) = pick {
            self.set_pivot(id, x, y);
        }
    }

    pub(super) fn liquid_card(&mut self, ui: &mut egui::Ui, id: Id) {
        if !self.doc.as_ref().is_some_and(|d| d.ext.liquids.contains_key(&id)) {
            return;
        }
        if !crate::theme::kit::fold(ui, "liquid", "Liquid", true) {
            return;
        }
        self.liquid2_section(ui, id);
        self.liquid_inspector(ui, id);
    }
    pub(super) fn fill_card(&mut self, ui: &mut egui::Ui, id: Id) {
        if !self.doc.as_ref().is_some_and(|d| d.ext.fills.contains_key(&id)) {
            return;
        }
        if !crate::theme::kit::fold(ui, "fill", "Tiled fill", true) {
            return;
        }
        self.fill_inspector(ui, id);
    }
    fn liquid_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(mut lq) = self.doc.as_ref().and_then(|d| d.ext.liquids.get(&id)).cloned() else { return };
        let before = lq.clone();
        let (mut done, mut moved) = (false, false);
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, "Edit path (L)").on_hover_text("Liquid tool: drag the path points in the view").clicked() {
                self.tool = Tool::Liquid;
            }
            if crate::forge_ui::toggle(
                ui,
                &mut self.ext_ui.liq_preview,
                "Preview",
                "Play the effect in Setup mode too (Animate / playback always shows it)",
            ) {
                self.dirty = true;
            }
            if self.ext_ui.liq_preview {
                if crate::theme::btn_any(ui, if self.ext_ui.liq_play { "Pause" } else { "Play" }).clicked() {
                    self.ext_ui.liq_play = !self.ext_ui.liq_play;
                }
            }
        });
        if self.ext_ui.liq_preview {
            let r = ui.add(crate::theme::slider(&mut self.ext_ui.liq_t, 0.0..=liquid2::preview_len(&lq)).text("time s"));
            if r.changed() {
                self.ext_ui.liq_play = false;
                self.dirty = true;
            }
        }
        macro_rules! sl {
            ($f:expr, $r:expr, $t:expr) => {{
                let r = ui.add(crate::theme::slider(&mut $f, $r).text($t));
                moved |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
            }};
        }
        ui.horizontal(|ui| {
            let mut c = egui::Color32::from_rgb((lq.color[0] * 255.0) as u8, (lq.color[1] * 255.0) as u8, (lq.color[2] * 255.0) as u8);
            if crate::theme::kit::color_edit_button_srgba(ui, &mut c).changed() {
                lq.color = [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0];
                moved = true;
                done = true;
            }
            ui.label("colour");
        });
        sl!(lq.thickness, 2.0..=160.0, "thickness px");
        sl!(lq.amount, 0.0..=2.0, "amount of liquid");
        sl!(lq.grow, 0.0..=10.0, "grow duration s");
        crate::theme::kit::Fold::new("Advanced").id_salt(("liq_adv", id)).show(ui, |ui| {
            macro_rules! sl {
                ($f:expr, $r:expr, $t:expr) => {{
                    let r = ui.add(crate::theme::slider(&mut $f, $r).text($t));
                    moved |= r.changed();
                    done |= r.drag_stopped() || r.lost_focus();
                }};
            }
            sl!(lq.opacity, 0.1..=1.0, "opacity");
            sl!(lq.gloss, 0.0..=2.0, "specular");
            sl!(lq.edge_dark, 0.0..=1.0, "edge darkening");
            sl!(lq.thick_var, 0.0..=1.0, "thickness variation");
            sl!(lq.viscosity, 0.0..=1.0, "viscosity");
            {
                let mut d = lq.drips as i32;
                let r = ui.add(crate::theme::slider(&mut d, 0..=liquid::MAX_DRIPS as i32).text("drip count"));
                lq.drips = d as u32;
                moved |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
            }
            sl!(lq.drip_speed, 0.1..=4.0, "drip speed");
            sl!(lq.gravity, 0.1..=4.0, "gravity");
            sl!(lq.sag, 0.0..=240.0, "sag px");
            sl!(lq.wobble, 0.0..=2.0, "wobble");
            sl!(lq.start, 0.0..=20.0, "start time s");
            sl!(lq.loop_len, 0.0..=20.0, "loop length s (0 = free)");
            sl!(lq.fall, 0.0..=1500.0, "fall distance px");
            {
                let mut sd = lq.seed as i32;
                let r = ui.add(crate::theme::drag_value(&mut sd).range(0..=9999).prefix("seed "));
                lq.seed = sd as u32;
                moved |= r.changed();
                done |= r.lost_focus() || r.drag_stopped();
            }
        });
        if lq != before {
            let g = self.gpu.clone();
            if let Some(doc) = self.doc.as_mut() {
                doc.ext.liquids.insert(id, lq);
                doc.relayout_liquid(&g, id, false);
            }
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
        }
        if done {
            let g = self.gpu.clone();
            if let Some(doc) = self.doc.as_mut() {
                doc.relayout_liquid(&g, id, true);
            }
            self.commit();
        }
    }
    fn fill_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(mut f) = self.doc.as_ref().and_then(|d| d.ext.fills.get(&id)).cloned() else { return };
        let before = f.clone();
        let mut done = false;
        let name = self.ext_ui.shared.iter().find(|t| t.id == f.tex).map_or("(texture missing)".to_string(), |t| t.name.clone());
        crate::theme::kit::ComboBox::from_id_salt("fill_tex").selected_text(name).show_ui(ui, |ui| {
            for t in &self.ext_ui.shared {
                crate::theme::kit::selectable_value(ui, &mut f.tex, t.id, &t.name);
            }
        });
        macro_rules! sl {
            ($f:expr, $r:expr, $t:expr) => {{
                let r = ui.add(crate::theme::slider(&mut $f, $r).text($t));
                done |= r.drag_stopped() || r.lost_focus();
            }};
        }
        sl!(f.scale, 0.05..=8.0, "scale");
        sl!(f.rot, -180.0..=180.0, "rotation");
        sl!(f.off[0], -2000.0..=2000.0, "offset x");
        sl!(f.off[1], -2000.0..=2000.0, "offset y");
        sl!(f.opacity, 0.0..=1.0, "opacity");
        ui.horizontal(|ui| {
            let mut c = egui::Color32::from_rgb((f.tint[0] * 255.0) as u8, (f.tint[1] * 255.0) as u8, (f.tint[2] * 255.0) as u8);
            if crate::theme::kit::color_edit_button_srgba(ui, &mut c).changed() {
                f.tint = [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0];
                done = true;
            }
            ui.label("tint");
        });
        if f != before {
            if let Some(d) = self.doc.as_mut() {
                d.ext.fills.insert(id, f);
            }
            self.refill(id);
        }
        if done {
            self.commit();
        }
        crate::forge_ui::callout(
            ui,
            crate::forge_ui::Tone::Gold,
            "Re-rendered on the GPU from the library texture; the result is saved with the layer.",
        );
    }
    pub(super) fn mask_section(&mut self, ui: &mut egui::Ui, id: Id, is_layer: bool) {
        let (n, clip) = {
            let d = self.doc.as_ref().unwrap();
            (d.ext.masks_of(id).count(), d.layer(id).and_then(|l| l.clip))
        };
        let title = if n + clip.is_some() as usize == 0 {
            "Masks & clipping".to_string()
        } else {
            format!("Masks & clipping  ·  {}", n + clip.is_some() as usize)
        };
        if !crate::theme::kit::fold(ui, "masks", &title, n > 0 || clip.is_some()) {
            return;
        }
        crate::theme::kit::menu_button(ui, "+ Add mask", |ui| {
            if chrome::menu_item(
                ui,
                "mask",
                "Draw a mask  (K)",
                "Mask tool: polygon, freehand, ellipse or brush shapes that show / hide parts of it",
            )
            .clicked()
            {
                self.tool = Tool::Mask;
                ui.close();
            }
            if chrome::menu_item(
                ui,
                "hole",
                "Hide beyond an opening",
                "Draw the region where it must disappear (e.g. behind a front lip layer) so it seems to slide in / out",
            )
            .clicked()
            {
                self.tool = Tool::Mask;
                self.ext_ui.mask_op = MaskMode::Subtract;
                self.ext_ui.mask_kind = MaskKind::Polygon;
                self.ext_ui.tpl_name = Some("Opening (hidden beyond)".into());
                self.status = "Hide beyond an opening: click the outline of the region where it must be hidden".into();
                ui.close();
            }
            if chrome::menu_item(
                ui,
                "camview",
                "Reveal wipe",
                "A soft-edged wipe that uncovers it over 1 s, driven by a 'Wipe control' group (edit its keys in the timeline)",
            )
            .clicked()
            {
                self.make_wipe(id);
                ui.close();
            }
        });
        if is_layer {
            let d = self.doc.as_ref().unwrap();
            let others: Vec<(Id, String)> = d
                .nodes
                .iter()
                .enumerate()
                .filter(|(i, n)| *i != id && matches!(n.kind, Kind::Layer(_)) && d.is_live(*i))
                .map(|(i, n)| (i, n.name.clone()))
                .collect();
            let cur = d.layer(id).and_then(|l| l.clip);
            let mut pick = cur;
            ui.horizontal(|ui| {
                ui.label("Clip to")
                    .on_hover_text("Only draw where this other layer has pixels (like a clipping layer in Photoshop / Clip Studio)");
                crate::theme::kit::ComboBox::from_id_salt("clip_to")
                    .selected_text(
                        cur.and_then(|c| others.iter().find(|o| o.0 == c).map(|o| o.1.clone())).unwrap_or_else(|| "nothing".into()),
                    )
                    .show_ui(ui, |ui| {
                        crate::theme::kit::selectable_value(ui, &mut pick, None, "nothing");
                        for (i, n) in &others {
                            crate::theme::kit::selectable_value(ui, &mut pick, Some(*i), n);
                        }
                    });
            });
            if pick != cur {
                if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) {
                    l.clip = pick;
                }
                self.dirty = true;
                self.commit();
            }
        }
        let list: Vec<MaskDef> = self.doc.as_ref().unwrap().ext.masks_of(id).cloned().collect();
        if list.is_empty() {
            crate::forge_ui::empty(
                ui,
                "plus",
                "No masks",
                "Masks are vector shapes that never change the pixels; a group's masks cut everything inside it.",
            );
        }
        let nodes: Vec<(Id, String)> = {
            let d = self.doc.as_ref().unwrap();
            d.nodes.iter().enumerate().filter(|(i, _)| d.is_live(*i)).map(|(i, n)| (i, n.name.clone())).collect()
        };
        let bones: Vec<(u32, String)> = self.doc.as_ref().unwrap().bones.iter().map(|b| (b.id, b.name.clone())).collect();
        let (mut del, mut changed, mut commit) = (None, false, false);
        let mut new_follow: Option<(u32, Follow)> = None;
        for mut m in list {
            let before = m.clone();
            let sel = self.ext_ui.sel_mask == Some(m.id);
            crate::theme::group_frame().fill(if sel { crate::theme::DOCK } else { Color32::TRANSPARENT }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if crate::forge_ui::toggle(ui, &mut m.enabled, "", "") {
                        commit = true;
                    }
                    if crate::theme::kit::selectable_label(ui, sel, &m.name).clicked() {
                        self.ext_ui.sel_mask = Some(m.id);
                    }
                    if crate::theme::icon_btn(ui, "close", "").on_hover_text("Delete this mask").clicked() {
                        del = Some(m.id);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    crate::theme::kit::ComboBox::from_id_salt(("mm", m.id)).selected_text(m.mode.label()).show_ui(ui, |ui| {
                        for k in MaskMode::ALL {
                            if crate::theme::kit::selectable_value(ui, &mut m.mode, k, k.label()).changed() {
                                commit = true;
                            }
                        }
                    });
                    if crate::forge_ui::toggle(ui, &mut m.invert, "invert", "") {
                        commit = true;
                    }
                    let r = ui.add(crate::theme::drag_value(&mut m.feather).range(0.0..=400.0).prefix("feather "));
                    if r.drag_stopped() || r.lost_focus() {
                        commit = true;
                    }
                    if let Shape::Brush { radius, .. } = &mut m.shape {
                        let r = ui.add(crate::theme::drag_value(radius).range(1.0..=500.0).prefix("radius "));
                        if r.drag_stopped() || r.lost_focus() {
                            commit = true;
                        }
                    }
                });
                let cur = match m.follow {
                    Follow::None => "scene (fixed)".to_string(),
                    Follow::Node(n) => format!("node: {}", nodes.iter().find(|x| x.0 == n).map_or("?", |x| x.1.as_str())),
                    Follow::Bone(b) => format!("bone: {}", bones.iter().find(|x| x.0 == b).map_or("?", |x| x.1.as_str())),
                };
                ui.horizontal(|ui| {
                    ui.label("moves with");
                    crate::theme::kit::ComboBox::from_id_salt(("mf", m.id)).selected_text(cur).show_ui(ui, |ui| {
                        if crate::theme::kit::selectable_label(ui, m.follow == Follow::None, "scene (fixed)").clicked() {
                            new_follow = Some((m.id, Follow::None));
                        }
                        if crate::theme::kit::selectable_label(ui, m.follow == Follow::Node(id), "this layer / group").clicked() {
                            new_follow = Some((m.id, Follow::Node(id)));
                        }
                        for (n, nm) in &nodes {
                            if *n != id
                                && crate::theme::kit::selectable_label(ui, m.follow == Follow::Node(*n), format!("node: {nm}")).clicked()
                            {
                                new_follow = Some((m.id, Follow::Node(*n)));
                            }
                        }
                        for (b, bn) in &bones {
                            if crate::theme::kit::selectable_label(ui, m.follow == Follow::Bone(*b), format!("bone: {bn}")).clicked() {
                                new_follow = Some((m.id, Follow::Bone(*b)));
                            }
                        }
                    });
                });
            });
            if m != before {
                changed = true;
                if let Some(d) = self.doc.as_mut() {
                    if let Some(x) = d.ext.masks.iter_mut().find(|x| x.id == m.id) {
                        *x = m;
                    }
                }
            }
        }
        if let Some((mid, f)) = new_follow {
            let w = self.follow_world(f);
            let pose = self.pose.take();
            if let (Some(d), Some(pose)) = (self.doc.as_mut(), &pose) {
                if let Some(x) = d.ext.masks.iter_mut().find(|x| x.id == mid) {
                    let mat = x.matrix(pose);
                    remap_points(&mut x.shape, &mat);
                    x.follow = f;
                    x.follow_ref = w;
                }
            }
            self.pose = pose;
            changed = true;
            commit = true;
        }
        if let Some(mid) = del {
            if let Some(d) = self.doc.as_mut() {
                d.ext.masks.retain(|m| m.id != mid);
            }
            if self.ext_ui.sel_mask == Some(mid) {
                self.ext_ui.sel_mask = None;
            }
            changed = true;
            commit = true;
        }
        if changed {
            self.dirty = true;
        }
        if commit {
            self.commit();
        }
    }
    fn make_wipe(&mut self, id: Id) {
        let Some(verts) = self.layer_world.iter().find(|(i, _)| *i == id).map(|(_, v)| v.clone()).or_else(|| {
            let d = self.doc.as_ref()?;
            let mut all = vec![];
            let mut st = vec![id];
            while let Some(n) = st.pop() {
                st.extend_from_slice(d.children(n));
                if let Some((_, v)) = self.layer_world.iter().find(|(i, _)| *i == n) {
                    all.extend(v.iter().copied());
                }
            }
            if all.is_empty() { None } else { Some(all) }
        }) else {
            self.status = "Nothing to wipe: select a visible layer or group".into();
            return;
        };
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for v in &verts {
            x0 = x0.min(v[0]);
            x1 = x1.max(v[0]);
            y0 = y0.min(v[1]);
            y1 = y1.max(v[1]);
        }
        let wd = (x1 - x0).max(10.0);
        let feather = (wd * 0.04).max(4.0);
        let pad = feather * 2.0 + 20.0;
        let aid = self.ensure_anim();
        let len = self.anim.and_then(|a| self.doc.as_ref()?.anims.iter().find(|x| x.id == a)).map_or(1.0, |a| a.length).min(1.0);
        let Some(doc) = self.doc.as_mut() else { return };
        let cid = doc.nodes.len();
        doc.nodes.push(Node {
            name: format!("Wipe control {}", doc.ext.masks.len() + 1),
            parent: None,
            hidden: false,
            xf: Xf::default(),
            kind: Kind::Group { children: vec![] },
        });
        doc.roots.push(cid);
        let mid = doc.ext.next_mask_id();
        let mut m = MaskDef::new(
            mid,
            id,
            "Reveal wipe",
            Shape::Polygon(vec![
                [x0 - wd * 2.0 - pad, y0 - pad],
                [x0 - feather, y0 - pad],
                [x0 - feather, y1 + pad],
                [x0 - wd * 2.0 - pad, y1 + pad],
            ]),
        );
        m.feather = feather;
        m.follow = Follow::Node(cid);
        m.follow_ref = IDENT;
        doc.ext.masks.push(m);
        if let Some(a) = aid.and_then(|a| doc.anims.iter_mut().find(|x| x.id == a)) {
            let tr = a.nodes.entry(cid).or_default();
            set_key(&mut tr.x, 0.0, 0.0);
            set_key(&mut tr.x, len, wd + feather * 2.0 + 4.0);
        }
        self.ext_ui.sel_mask = Some(mid);
        bump_rev();
        self.refresh_pose();
        self.dirty = true;
        self.commit();
        self.status = "Reveal wipe added: select the 'Wipe control' group and edit its X keys in Animate mode to retime it".into();
    }
}
fn remap_points(shape: &mut Shape, m: &Aff) {
    let f = |p: &mut V2| {
        *p = apply(m, p[0], p[1]);
    };
    match shape {
        Shape::Polygon(p) => p.iter_mut().for_each(f),
        Shape::Ellipse { c, rx, ry, rot } => {
            let (s, co) = rot.to_radians().sin_cos();
            let (a, b) = (apply(m, c[0] + *rx * co, c[1] + *rx * s), apply(m, c[0] - *ry * s, c[1] + *ry * co));
            *c = apply(m, c[0], c[1]);
            *rx = (a[0] - c[0]).hypot(a[1] - c[1]);
            *ry = (b[0] - c[0]).hypot(b[1] - c[1]);
            *rot = (a[1] - c[1]).atan2(a[0] - c[0]).to_degrees();
        }
        Shape::Brush { strokes, .. } => strokes.iter_mut().flatten().for_each(f),
    }
}

impl Rig2d {
    pub(super) fn scenario_ext(&mut self) {
        let Some(doc) = self.doc.as_ref() else { return };
        let ids: Vec<Id> = (0..doc.nodes.len()).filter(|i| doc.layer(*i).is_some()).collect();
        let big = *ids.iter().max_by_key(|i| doc.layer(**i).map_or(0, |l| l.w * l.h)).unwrap();
        self.refresh_pose();
        self.recompose();
        let v = self.layer_world.iter().find(|(i, _)| *i == big).map(|(_, v)| v.clone()).unwrap_or_default();
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &v {
            x0 = x0.min(p[0]);
            x1 = x1.max(p[0]);
            y0 = y0.min(p[1]);
            y1 = y1.max(p[1]);
        }
        let (g, sc) = (self.gpu.clone(), self.liquid_scale());
        let lid = self.doc.as_mut().unwrap().add_liquid(
            &g,
            None,
            &[[x0 + (x1 - x0) * 0.3, y0 + (y1 - y0) * 0.7], [x0 + (x1 - x0) * 0.75, y0 + (y1 - y0) * 0.72]],
            sc,
        );
        let other = ids.iter().copied().find(|i| *i != big).unwrap_or(big);
        self.sel = Sel::Node(other);
        self.ext_ui.mask_op = MaskMode::Subtract;
        self.ext_ui.mask_feather = 12.0;
        self.add_mask_shape(Shape::Ellipse {
            c: [(x0 + x1) / 2.0, y0 + (y1 - y0) * 0.15],
            rx: (x1 - x0) * 0.3,
            ry: (y1 - y0) * 0.2,
            rot: 0.0,
        });
        if let Some(t) = self.ext_ui.shared.first().cloned() {
            self.asset_fill(&t, big);
        }
        self.sel = Sel::Node(ids[0]);
        self.make_wipe(ids[0]);
        self.sel = Sel::Node(lid);
        self.ext_ui.liq_preview = false;
        self.dirty = true;
        self.recompose();
        let t0 = std::time::Instant::now();
        for k in 0..30 {
            self.t = k as f32 * 0.1;
            self.dirty = true;
            self.mode = Mode::Animate;
            self.recompose();
        }
        println!("ext scenario: 30 composed frames (liquid + masks + fill) in {:.1} ms each", t0.elapsed().as_secs_f32() * 1000.0 / 30.0);
        self.t = 0.0;
    }
}
