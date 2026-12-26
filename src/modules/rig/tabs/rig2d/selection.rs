use super::*;
use crate::theme;
use crate::{gfx::rig2d::tree::top_level, util::list::range_between};

#[derive(Clone, Copy)]
pub struct GItem {
    t: Target,
    rot0: f32,
    sx0: f32,
    sy0: f32,
    pw: Aff,
    o0: V2,
}
#[derive(Clone, Copy)]
pub enum GKind {
    Move { w0: V2 },
    Rot { a0: f32 },
    Scale { d0: f32 },
}
pub struct GroupDrag {
    items: Vec<GItem>,
    pivot: V2,
    kind: GKind,
}

#[derive(Clone, Default)]
pub struct Band {
    pub origin: Pos2,
    pub from: Pos2,
    pub to: Pos2,
    pub add: bool,
    pub inside: bool,
    pub base: (Vec<Id>, Vec<u32>),
}

#[derive(Default)]
pub struct Multi {
    pub nodes: Vec<Id>,
    pub bones: Vec<u32>,
    seen: Option<Sel>,
    pub anchor: Option<Sel>,
    pub band: Option<Band>,
    pub confirm: bool,
    pub tl_hover: bool,
    pub scene_hover: bool,
    pub mods: egui::Modifiers,
    pub last_click: std::cell::Cell<Option<Pos2>>,
    pub drop: Option<(Id, Id, i8)>,
    pub img_rx: Option<std::sync::mpsc::Receiver<Option<Vec<std::path::PathBuf>>>>,
    /// Pictures being read for new layers.
    pub img_load: Option<(std::sync::mpsc::Receiver<super::images::Pictures>, crate::modules::Working)>,
    pub view_mid: crate::gfx::rig2d::rig::V2,
    pub undo_rev: u64,
    pub bone_q: String,
}

pub fn toggle_in<T: PartialEq + Copy>(v: &mut Vec<T>, x: T) -> bool {
    if let Some(p) = v.iter().position(|y| *y == x) {
        v.remove(p);
        false
    } else {
        v.push(x);
        true
    }
}
pub fn seg_hits_rect(a: Pos2, b: Pos2, r: Rect) -> bool {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let d = b - a;
    for (p, q) in [(-d.x, a.x - r.min.x), (d.x, r.max.x - a.x), (-d.y, a.y - r.min.y), (d.y, r.max.y - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                if t > t1 {
                    return false;
                }
                t0 = t0.max(t);
            } else {
                if t < t0 {
                    return false;
                }
                t1 = t1.min(t);
            }
        }
    }
    true
}
pub fn rot_about(p: V2, c: V2, deg: f32) -> V2 {
    let (s, k) = deg.to_radians().sin_cos();
    let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
    [c[0] + dx * k - dy * s, c[1] + dx * s + dy * k]
}
pub fn bounds_of(pts: impl Iterator<Item = Pos2>) -> Option<Rect> {
    let mut r: Option<Rect> = None;
    for p in pts {
        r = Some(match r {
            Some(b) => b.union(Rect::from_min_max(p, p)),
            None => Rect::from_min_max(p, p),
        });
    }
    r
}

impl Rig2d {
    pub(super) fn sel_items(&self) -> (Vec<Id>, Vec<u32>) {
        if self.multi.seen == Some(self.sel) {
            return (self.multi.nodes.clone(), self.multi.bones.clone());
        }
        match self.sel {
            Sel::Node(i) => (vec![i], vec![]),
            Sel::Bone(b) => (vec![], vec![b]),
            Sel::None => (vec![], vec![]),
        }
    }
    /// The selected bone that layer `id` follows: the Layers list marks the layer with its colour.
    pub(super) fn picked_bone_of(&self, id: Id) -> Option<u32> {
        let (skinned, pinned) = self.layer_bones(id);
        self.sel_items().1.into_iter().find(|b| skinned.contains(b) || pinned == Some(*b))
    }
    pub(super) fn sel_count(&self) -> usize {
        let (n, b) = self.sel_items();
        n.len() + b.len()
    }
    pub(super) fn set_items(&mut self, nodes: Vec<Id>, bones: Vec<u32>, prefer: Option<Sel>) {
        let has = |s: Sel| match s {
            Sel::Node(i) => nodes.contains(&i),
            Sel::Bone(b) => bones.contains(&b),
            Sel::None => false,
        };
        let primary = [prefer, Some(self.sel)]
            .into_iter()
            .flatten()
            .find(|s| has(*s))
            .or_else(|| nodes.last().map(|i| Sel::Node(*i)))
            .or_else(|| bones.last().map(|b| Sel::Bone(*b)))
            .unwrap_or(Sel::None);
        self.sel = primary;
        self.multi.nodes = nodes;
        self.multi.bones = bones;
        self.multi.seen = Some(primary);
    }
    pub(super) fn sel_only(&mut self, it: Sel) {
        match it {
            Sel::Node(i) => self.set_items(vec![i], vec![], Some(it)),
            Sel::Bone(b) => self.set_items(vec![], vec![b], Some(it)),
            Sel::None => self.set_items(vec![], vec![], None),
        }
    }
    pub(super) fn sel_add(&mut self, it: Sel) {
        let (mut n, mut b) = self.sel_items();
        match it {
            Sel::Node(i) => {
                if !n.contains(&i) {
                    n.push(i)
                }
            }
            Sel::Bone(x) => {
                if !b.contains(&x) {
                    b.push(x)
                }
            }
            Sel::None => {}
        }
        self.set_items(n, b, Some(it));
    }
    pub(super) fn sel_toggle(&mut self, it: Sel) {
        let (mut n, mut b) = self.sel_items();
        let on = match it {
            Sel::Node(i) => toggle_in(&mut n, i),
            Sel::Bone(x) => toggle_in(&mut b, x),
            Sel::None => false,
        };
        self.set_items(n, b, if on { Some(it) } else { None });
    }
    pub(super) fn is_node_sel(&self, id: Id) -> bool {
        self.sel_items().0.contains(&id)
    }
    pub(super) fn prune_multi(&mut self) {
        let Some(d) = &self.doc else { return };
        let (n, b) = self.sel_items();
        let n2: Vec<Id> = n.iter().copied().filter(|i| d.is_live(*i)).collect();
        let b2: Vec<u32> = b.iter().copied().filter(|x| d.bones.iter().any(|y| y.id == *x)).collect();
        if self.wp_bone.is_some_and(|w| d.bones.iter().all(|x| x.id != w)) {
            self.wp_bone = None;
        }
        if self.ext_ui.sel_mask.is_some_and(|m| d.ext.masks.iter().all(|x| x.id != m)) {
            self.ext_ui.sel_mask = None;
        }
        if n2.len() != n.len() || b2.len() != b.len() {
            self.set_items(n2, b2, None);
        }
    }
    pub(super) fn list_click(&mut self, it: Sel, order: &[Sel]) {
        let m = self.multi.mods;
        if m.command {
            self.sel_toggle(it);
            self.multi.anchor = Some(it);
        } else if m.shift {
            let anchor = self
                .multi
                .anchor
                .filter(|a| std::mem::discriminant(a) == std::mem::discriminant(&it))
                .or(Some(self.sel).filter(|a| std::mem::discriminant(a) == std::mem::discriminant(&it)))
                .unwrap_or(it);
            let range = range_between(order, anchor, it);
            let (mut n, mut b) = self.sel_items();
            match it {
                Sel::Node(_) => n = range.iter().filter_map(|s| if let Sel::Node(i) = s { Some(*i) } else { None }).collect(),
                Sel::Bone(_) => b = range.iter().filter_map(|s| if let Sel::Bone(i) = s { Some(*i) } else { None }).collect(),
                Sel::None => {}
            }
            self.set_items(n, b, Some(it));
        } else {
            self.sel_only(it);
            self.multi.anchor = Some(it);
        }
    }
    pub(super) fn select_all_layers(&mut self) {
        let Some(d) = &self.doc else { return };
        let mut out = vec![];
        let mut stack: Vec<Id> = d.roots.iter().rev().copied().collect();
        while let Some(i) = stack.pop() {
            if i >= d.nodes.len() {
                continue;
            }
            match &d.nodes[i].kind {
                Kind::Layer(_) => {
                    if !self.node_locked(i) {
                        out.push(i)
                    }
                }
                Kind::Group { children } => stack.extend(children.iter().rev().copied()),
            }
        }
        let n = out.len();
        self.set_items(out, vec![], None);
        self.status = crate::util::text::pl(format!("{n} layer(s) selected (Ctrl+click to toggle, Del deletes)"));
    }
    pub(super) fn tree_order(&self) -> Vec<Sel> {
        let Some(d) = &self.doc else { return vec![] };
        let mut out = vec![];
        fn walk(d: &Doc, ids: &[Id], out: &mut Vec<Sel>) {
            for &i in ids.iter().rev() {
                if i >= d.nodes.len() {
                    continue;
                }
                out.push(Sel::Node(i));
                if let Kind::Group { children } = &d.nodes[i].kind {
                    walk(d, children, out);
                }
            }
        }
        walk(d, &d.roots, &mut out);
        out
    }

    pub(super) fn node_locked(&self, id: Id) -> bool {
        let Some(d) = &self.doc else { return false };
        let mut p = Some(id);
        let mut n = 0;
        while let Some(x) = p {
            if d.ext.locked.contains(&x) {
                return true;
            }
            p = d.nodes.get(x).and_then(|n| n.parent);
            n += 1;
            if n > 256 {
                break;
            }
        }
        false
    }
    pub(super) fn bone_locked(&self, id: u32) -> bool {
        self.doc.as_ref().is_some_and(|d| d.ext.locked_bones.contains(&id))
    }
    pub(super) fn set_locks(&mut self, nodes: &[Id], bones: &[u32], on: bool) {
        let Some(d) = self.doc.as_mut() else { return };
        for i in nodes {
            if on {
                d.ext.locked.insert(*i);
            } else {
                d.ext.locked.remove(i);
            }
        }
        for b in bones {
            if on {
                d.ext.locked_bones.insert(*b);
            } else {
                d.ext.locked_bones.remove(b);
            }
        }
        self.commit();
    }
    pub(super) fn toggle_lock_row(&mut self, it: Sel) {
        let (n, b) = self.sel_items();
        let member = match it {
            Sel::Node(i) => n.contains(&i),
            Sel::Bone(x) => b.contains(&x),
            Sel::None => false,
        };
        let on = match it {
            Sel::Node(i) => !self.doc.as_ref().is_some_and(|d| d.ext.locked.contains(&i)),
            Sel::Bone(x) => !self.bone_locked(x),
            Sel::None => return,
        };
        if member && n.len() + b.len() > 1 {
            self.set_locks(&n, &b, on);
        } else {
            match it {
                Sel::Node(i) => self.set_locks(&[i], &[], on),
                Sel::Bone(x) => self.set_locks(&[], &[x], on),
                Sel::None => {}
            }
        }
        self.status = if on {
            "Locked: it can no longer be picked or moved on the canvas (still editable from the lists and the inspector)".into()
        } else {
            "Unlocked".into()
        };
    }
    pub(super) fn lock_all_others(&mut self) {
        let keep = self.sel_items().0;
        let Some(d) = self.doc.as_ref() else { return };
        let all = self.doc.as_ref().map(|d| d.paint_order()).unwrap_or_default();
        let others: Vec<Id> = all.into_iter().filter(|i| !keep.contains(i) && d.layer(*i).is_some()).collect();
        let n = others.len();
        self.set_locks(&others, &[], true);
        self.status = crate::util::text::pl(format!("{n} other layer(s) locked"));
    }
    pub(super) fn unlock_all(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            d.ext.locked.clear();
            d.ext.locked_bones.clear();
        }
        self.commit();
        self.status = "Everything unlocked".into();
    }

    pub(super) fn hit_item(&self, origin: Pos2, p: Pos2, w: V2) -> Option<Sel> {
        if self.show_bones {
            if let Some(b) = self.hit_bone(origin, p) {
                return Some(Sel::Bone(b));
            }
        }
        if let Some(c) = self.camera_hit(origin, p) {
            return Some(Sel::Node(c));
        }
        let hit = self.smart_pick(p, w);
        self.multi.last_click.set(Some(p));
        hit.map(Sel::Node)
    }
    pub(super) fn canvas_select(&mut self, hit: Option<Sel>) {
        let m = self.multi.mods;
        match hit {
            None => {
                if !(m.shift || m.command) {
                    self.sel_only(Sel::None)
                }
            }
            Some(h) => {
                if m.command {
                    self.sel_toggle(h)
                } else if m.shift {
                    self.sel_add(h)
                } else {
                    self.sel_only(h)
                }
                self.multi.anchor = Some(h);
            }
        }
    }
    fn group_items(&self) -> Vec<GItem> {
        let (Some(doc), Some(pose)) = (&self.doc, &self.pose) else { return vec![] };
        let (nodes, bones) = self.sel_items();
        let animate = self.mode == Mode::Animate;
        let mut v = vec![];
        let moving: Vec<u32> = bones.iter().copied().filter(|b| !self.bone_locked(*b)).collect();
        for i in doc.tops(&nodes) {
            // What is pinned to one of the bones goes with it already.
            if self.node_locked(i) || (animate && doc.is_bound(i)) || doc.is_pinned_to(i, &moving) {
                continue;
            }
            let Some(p) = pose.nodes.get(i) else { continue };
            let t = Target::Node(i);
            v.push(GItem { t, rot0: p.xf.rot, sx0: p.xf.sx, sy0: p.xf.sy, pw: p.parent_world, o0: [p.world[4], p.world[5]] });
        }
        for b in top_level(&bones.iter().map(|b| *b as usize).collect::<Vec<_>>(), |b| {
            doc.bones.iter().find(|x| x.id as usize == b).and_then(|x| x.parent).map(|p| p as usize)
        }) {
            let b = b as u32;
            if self.bone_locked(b) {
                continue;
            }
            let (Some(pb), Some(bone)) = (pose.bones.get(&b), doc.bones.iter().find(|x| x.id == b)) else { continue };
            let pw = bone.parent.and_then(|p| pose.bones.get(&p)).map_or(IDENT, |q| q.world);
            v.push(GItem { t: Target::Bone(b), rot0: pb.prot, sx0: pb.sx, sy0: pb.sy, pw, o0: apply(&pb.world, 0.0, 0.0) });
        }
        v
    }
    fn group_pivot(items: &[GItem]) -> V2 {
        let n = items.len().max(1) as f32;
        [items.iter().map(|i| i.o0[0]).sum::<f32>() / n, items.iter().map(|i| i.o0[1]).sum::<f32>() / n]
    }
    fn group_gizmo(&self, origin: Pos2) -> Option<(Pos2, V2, Vec<GItem>)> {
        let items = self.group_items();
        if items.is_empty() {
            return None;
        }
        let wp = Self::group_pivot(&items);
        Some((self.w2s(origin, wp), wp, items))
    }
    pub(super) fn multi_drag_begin(&mut self, origin: Pos2, p: Pos2, w: V2) -> bool {
        if self.tool != Tool::Select {
            return false;
        }
        let m = self.multi.mods;
        let additive = m.shift || m.command;
        let n = self.sel_count();
        if n > 1 {
            if let Some((o, wp, items)) = self.group_gizmo(origin) {
                let (r, s) = (o + vec2(0.0, -64.0), o + vec2(64.0, 0.0));
                let kind = if (p - r).length() < 10.0 {
                    Some(GKind::Rot { a0: (o.y - p.y).atan2(p.x - o.x) })
                } else if (p - s).length() < 10.0 {
                    Some(GKind::Scale { d0: (p - o).length().max(1.0) })
                } else if (p - o).length() < 12.0 {
                    Some(GKind::Move { w0: w })
                } else {
                    None
                };
                if let Some(kind) = kind {
                    self.drag = Some(Drag::Group(GroupDrag { items, pivot: wp, kind }));
                    return true;
                }
            }
        }
        let hit = self.hit_item(origin, p, w);
        if additive {
            let Some(h) = hit else { return false };
            if m.command {
                self.sel_toggle(h)
            } else {
                self.sel_add(h)
            }
            self.multi.anchor = Some(h);
            return self.begin_group_move(w) || true;
        }
        if n > 1 {
            if let Some(h) = hit {
                let (nn, bb) = self.sel_items();
                let member = match h {
                    Sel::Node(i) => nn.contains(&i),
                    Sel::Bone(b) => bb.contains(&b),
                    Sel::None => false,
                };
                if member {
                    return self.begin_group_move(w);
                }
            }
        }
        false
    }
    fn begin_group_move(&mut self, w: V2) -> bool {
        let items = self.group_items();
        if items.is_empty() {
            self.drag = None;
            return false;
        }
        if self.mode == Mode::Animate
            && self.sel_items().0.iter().any(|i| self.doc.as_ref().is_some_and(|d| *i < d.nodes.len() && d.is_bound(*i)))
        {
            self.status = "Layers that follow bones are skipped: animate the bones instead".into();
        }
        let pivot = Self::group_pivot(&items);
        self.drag = Some(Drag::Group(GroupDrag { items, pivot, kind: GKind::Move { w0: w } }));
        true
    }
    pub(super) fn group_drag_update(&mut self, g: &GroupDrag, origin: Pos2, p: Pos2) {
        let w = self.s2w(origin, p);
        let po = self.w2s(origin, g.pivot);
        for it in &g.items {
            let (nw, rot, k) = match g.kind {
                GKind::Move { w0 } => ([it.o0[0] + w[0] - w0[0], it.o0[1] + w[1] - w0[1]], None, None),
                GKind::Rot { a0 } => {
                    let a = (po.y - p.y).atan2(p.x - po.x);
                    let da = wrap_deg((a - a0).to_degrees());
                    (rot_about(it.o0, g.pivot, da), Some(turn_from(self.cur_val(it.t, Chan::Rot), it.rot0 + da)), None)
                }
                GKind::Scale { d0 } => {
                    let k = ((p - po).length() / d0).max(0.01);
                    ([g.pivot[0] + (it.o0[0] - g.pivot[0]) * k, g.pivot[1] + (it.o0[1] - g.pivot[1]) * k], None, Some(k))
                }
            };
            let l = apply(&inv(&it.pw), nw[0], nw[1]);
            if !self.set_chan_nr(it.t, Chan::X, l[0]) {
                continue;
            }
            self.set_chan_nr(it.t, Chan::Y, l[1]);
            if let Some(r) = rot {
                self.set_chan_nr(it.t, Chan::Rot, r);
            }
            if let Some(k) = k {
                self.set_chan_nr(it.t, Chan::Sx, it.sx0 * k);
                self.set_chan_nr(it.t, Chan::Sy, it.sy0 * k);
            }
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
    }

    pub(super) fn band_begin(&mut self, origin: Pos2, p: Pos2) {
        let m = self.multi.mods;
        let add = m.shift || m.command;
        let base = if add { self.sel_items() } else { (vec![], vec![]) };
        self.multi.band = Some(Band { origin, from: p, to: p, add, inside: m.alt, base });
        self.drag = Some(Drag::Band);
    }
    pub(super) fn band_update(&mut self, p: Pos2) {
        let alt = self.multi.mods.alt;
        if let Some(b) = &mut self.multi.band {
            b.to = p;
            b.inside = alt;
        }
    }
    pub(super) fn band_pick(&self, origin: Pos2, r: Rect, inside: bool) -> (Vec<Id>, Vec<u32>) {
        let mut nodes = vec![];
        let mut bones = vec![];
        let Some(doc) = &self.doc else { return (nodes, bones) };
        for (id, verts) in &self.layer_world {
            if self.node_locked(*id) {
                continue;
            }
            let Some(bb) = bounds_of(verts.iter().map(|v| self.w2s(origin, *v))) else { continue };
            if if inside { r.contains_rect(bb) } else { r.intersects(bb) } {
                nodes.push(*id);
            }
        }
        nodes.sort_unstable();
        if self.show_bones {
            for b in &doc.bones {
                if self.bone_locked(b.id) {
                    continue;
                }
                let Some((h, t, _)) = self.bone_ends(b.id) else { continue };
                let (a, c) = (self.w2s(origin, h), self.w2s(origin, t));
                if if inside { r.contains(a) && r.contains(c) } else { seg_hits_rect(a, c, r) } {
                    bones.push(b.id);
                }
            }
        }
        (nodes, bones)
    }
    pub(super) fn band_end(&mut self) {
        let Some(b) = self.multi.band.take() else { return };
        let r = Rect::from_two_pos(b.from, b.to);
        if r.width() < 3.0 && r.height() < 3.0 {
            if !b.add {
                self.sel_only(Sel::None);
            }
            return;
        }
        let (mut n, mut bo) = self.band_pick(b.origin, r, b.inside);
        if b.add {
            for i in &b.base.0 {
                if !n.contains(i) {
                    n.push(*i);
                }
            }
            for x in &b.base.1 {
                if !bo.contains(x) {
                    bo.push(*x);
                }
            }
        }
        let cnt = n.len() + bo.len();
        self.set_items(n, bo, None);
        self.status = if cnt == 0 {
            "Nothing inside the box".into()
        } else {
            format!("{cnt} selected{}", if b.inside { " (fully inside the box)" } else { " (touching the box; hold Alt for fully inside)" })
        };
    }

    pub(super) fn node_screen_bounds(&self, origin: Pos2, id: Id) -> Option<Rect> {
        let doc = self.doc.as_ref()?;
        let mut stack = vec![id];
        let mut pts: Vec<Pos2> = vec![];
        while let Some(i) = stack.pop() {
            if i >= doc.nodes.len() {
                continue;
            }
            match &doc.nodes[i].kind {
                Kind::Group { children } => stack.extend(children.iter().copied()),
                Kind::Layer(_) => {
                    if let Some((_, v)) = self.layer_world.iter().find(|(x, _)| *x == i) {
                        pts.extend(v.iter().map(|q| self.w2s(origin, *q)));
                    }
                }
            }
        }
        bounds_of(pts.into_iter())
    }
    pub(super) fn selection_overlay(&self, painter: &egui::Painter, origin: Pos2) {
        let (nodes, bones) = self.sel_items();
        let multi = nodes.len() + bones.len() > 1;
        for id in &nodes {
            let Some(bb) = self.node_screen_bounds(origin, *id) else { continue };
            let prim = self.sel == Sel::Node(*id);
            let locked = self.node_locked(*id);
            let col = if locked {
                theme::TEXT_MUTED
            } else if prim {
                theme::ACCENT
            } else {
                theme::DECORATION
            };
            painter.rect_stroke(bb, 0.0, Stroke::new(if prim { 1.6 } else { 1.0 }, col), egui::StrokeKind::Outside);
            for c in [bb.left_top(), bb.right_top(), bb.left_bottom(), bb.right_bottom()] {
                painter.rect_filled(Rect::from_center_size(c, vec2(5.0, 5.0)), 0.0, col);
            }
            if locked {
                theme::glyph(painter, "lock", bb.right_top() + vec2(-11.0, 13.0), theme::TEXT_SECONDARY);
            }
        }
        if multi {
            if let Some((o, _, _)) = self.group_gizmo(origin) {
                if self.tool == Tool::Select {
                    let col = theme::DECORATION;
                    let (r, s) = (o + vec2(0.0, -64.0), o + vec2(64.0, 0.0));
                    painter.line_segment([o, r], Stroke::new(1.0, col));
                    painter.line_segment([o, s], Stroke::new(1.0, col));
                    painter.circle_filled(r, 6.0, col);
                    painter.rect_filled(Rect::from_center_size(s, vec2(10.0, 10.0)), 0.0, col);
                    painter.circle_stroke(o, 7.0, Stroke::new(1.5, col));
                    painter.line_segment([o - vec2(11.0, 0.0), o + vec2(11.0, 0.0)], Stroke::new(1.0, col));
                    painter.line_segment([o - vec2(0.0, 11.0), o + vec2(0.0, 11.0)], Stroke::new(1.0, col));
                    painter.text(
                        o + vec2(10.0, 12.0),
                        egui::Align2::LEFT_TOP,
                        format!("{} selected", nodes.len() + bones.len()),
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        theme::TEXT,
                    );
                }
            }
        }
        if let Some(b) = &self.multi.band {
            let r = Rect::from_two_pos(b.from, b.to);
            let (pn, pb) = self.band_pick(b.origin, r, b.inside);
            for id in pn {
                if let Some(bb) = self.node_screen_bounds(origin, id) {
                    painter.rect_stroke(bb, 0.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Outside);
                }
            }
            for id in pb {
                if let Some((h, t, _)) = self.bone_ends(id) {
                    painter.line_segment([self.w2s(origin, h), self.w2s(origin, t)], Stroke::new(3.0, theme::ACCENT));
                }
            }
            painter.rect_filled(r, 0.0, theme::a(theme::ACCENT, 30));
            painter.rect_stroke(r, 0.0, Stroke::new(1.2, theme::ACCENT), egui::StrokeKind::Inside);
            painter.text(
                r.right_bottom() + vec2(6.0, 4.0),
                egui::Align2::LEFT_TOP,
                if b.inside { "fully inside" } else { "touching (Alt: inside)" },
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT,
            );
        }
    }

    pub(super) fn delete_pressed(&mut self) {
        if self.multi.tl_hover {
            if !self.x.ksel.is_empty() || !self.x.frames.is_empty() {
                self.delete_key();
            }
            return;
        }
        if (!self.x.ksel.is_empty() || !self.x.frames.is_empty()) && !self.multi.scene_hover {
            self.delete_key();
            return;
        }
        self.request_delete();
    }
    pub(super) fn request_delete(&mut self) {
        if self.tool == Tool::Mask {
            if let Some(mid) = self.ext_ui.sel_mask {
                if let Some(d) = self.doc.as_mut() {
                    if d.ext.masks.iter().any(|m| m.id == mid) {
                        d.ext.masks.retain(|m| m.id != mid);
                        self.ext_ui.sel_mask = None;
                        bump_rev();
                        self.dirty = true;
                        self.status = "Mask deleted".into();
                        self.commit();
                        return;
                    }
                }
            }
        }
        if self.sel_count() == 0 {
            return;
        }
        if self.mode == Mode::Animate {
            self.multi.confirm = true;
        } else {
            self.delete_selection();
        }
    }
    pub(super) fn delete_selection(&mut self) {
        let (nodes, bones) = self.sel_items();
        let Some(doc) = self.doc.as_mut() else { return };
        let gone = doc.remove(&nodes, &bones);
        if !gone.bones.is_empty() {
            self.refresh_deform_groups(None);
        }
        self.set_items(vec![], vec![], None);
        self.unpick_all();
        self.prune_multi();
        self.status = crate::pl(format!("Deleted {} item(s) (Ctrl+Z undoes)", gone.items));
        self.changed();
    }
    /// Puts the chosen layers in a new group; with none chosen, the group is empty.
    pub(super) fn group_selection(&mut self) {
        if self.refused_while_posing() {
            return;
        }
        let nodes = self.sel_items().0;
        let Some(doc) = self.doc.as_mut() else { return };
        let group = doc.group(&nodes);
        self.status = match doc.children(group).len() {
            0 => "Added an empty group".into(),
            n => crate::util::text::pl(format!("Grouped {n} layer(s) (Ctrl+Z undoes)")),
        };
        self.set_items(vec![group], vec![], None);
        self.changed();
    }
    pub(super) fn ungroup(&mut self, id: Id) {
        if self.refused_while_posing() {
            return;
        }
        let Some(gone) = self.doc.as_mut().and_then(|d| d.ungroup(id)) else { return };
        self.status = crate::pl(format!("Ungrouped: {} item(s) moved up (Ctrl+Z undoes)", gone.nodes.len()));
        if !gone.lost.is_empty() {
            self.status += &format!(" · the group's own {} could not be kept", gone.lost.join(" and "));
        }
        self.set_items(gone.nodes, vec![], None);
        self.changed();
    }
    pub(super) fn duplicate_selection(&mut self) {
        let nodes = self.sel_items().0;
        if nodes.is_empty() {
            self.status = "Duplicate: select a layer or group first".into();
            return;
        }
        let Some(doc) = self.doc.as_mut() else { return };
        let made: Vec<Id> = doc.tops(&nodes).into_iter().filter_map(|id| doc.duplicate(&self.gpu, id)).collect();
        if made.is_empty() {
            self.status = "Nothing to duplicate (effect layers cannot be duplicated)".into();
            return;
        }
        self.status = crate::pl(format!("Duplicated {} item(s), offset a little so the copy is visible", made.len()));
        self.set_items(made, vec![], None);
        self.changed();
    }
    pub(super) fn selection_set_hidden(&mut self, ids: &[Id], hidden: bool) {
        self.set_visible_many(ids, !hidden);
    }
    pub(super) fn selection_set_blend(&mut self, b: Blend) {
        let ids = self.sel_items().0;
        if let Some(d) = self.doc.as_mut() {
            for i in ids {
                if let Some(l) = d.layer_mut(i) {
                    l.blend = b;
                }
            }
        }
        self.commit();
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/selection/tests.rs"]
mod tests;
