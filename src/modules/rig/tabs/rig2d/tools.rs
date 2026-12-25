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
    pub(super) tpl_name: Option<String>,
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
    pub(super) fn liquid_scale(&self) -> f32 {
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
    pub(super) fn follow_world(&self, f: Follow) -> Aff {
        match (f, &self.pose) {
            (Follow::Node(n), Some(p)) => p.nodes.get(n).map_or(IDENT, |x| x.world),
            (Follow::Bone(b), Some(p)) => p.bones.get(&b).map_or(IDENT, |x| x.world),
            _ => IDENT,
        }
    }
    pub(super) fn add_mask_shape(&mut self, shape: Shape) {
        let Some(target) = self.sel_node() else {
            self.status = "Select a layer or group first, then draw the mask".into();
            return;
        };
        let is_group = self.doc.as_ref().is_some_and(|d| matches!(d.nodes[target].kind, Kind::Group { .. }));
        let (op, feather, invert, tpl) =
            (self.ext_ui.mask_op, self.ext_ui.mask_feather, self.ext_ui.mask_invert, self.ext_ui.tpl_name.take());
        let follow = if is_group || self.ext_ui.follow_layer { Follow::Node(target) } else { Follow::None };
        let fref = self.follow_world(follow);
        // More strokes go into the picked brush mask when they are of the same kind; else they are a mask of their own.
        if let (Shape::Brush { strokes, radius }, Some(sm)) = (&shape, self.ext_ui.sel_mask) {
            let same = |m: &&mut MaskDef| m.id == sm && m.target == target && m.mode == op && m.invert == invert;
            if let Some(m) = self.doc.as_mut().and_then(|d| d.ext.masks.iter_mut().find(same)) {
                // The mask may have moved with what it follows, so the strokes go where it was drawn.
                let back = self.pose.as_ref().map_or(IDENT, |p| inv(&m.matrix(p)));
                if let Shape::Brush { strokes: old, radius: size } = &mut m.shape {
                    if *size == *radius {
                        old.extend(strokes.iter().map(|s| s.iter().map(|p| apply(&back, p[0], p[1])).collect()));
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
                    let s = crate::util::geom::simplify_line(&pts, 2.5 / self.view.zoom);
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
}

impl Rig2d {}
