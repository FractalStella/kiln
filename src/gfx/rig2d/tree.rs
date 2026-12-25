// The tree of a rig's layers and groups: where a node sits among its neighbours, and changes that keep the picture as it
// is while nodes move, are grouped or copied. Deleting them is in `remove`.
use super::{
    bend::in_subtree,
    doc::*,
    ext::copy_tex,
    masks::Follow,
    model::Blend,
    rig::{tracks::rebase_track, *},
};
use crate::gpu::*;
use std::collections::HashMap;

/// A place among the nodes of one parent. The first is drawn first, so it is at the bottom.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Bottom,
    Top,
    Below(Id),
    Above(Id),
}

/// What a group could not hand to its nodes when it went.
pub struct Ungrouped {
    pub nodes: Vec<Id>,
    pub lost: Vec<&'static str>,
}

/// The ones of `ids` that are not inside another of them.
pub fn top_level(ids: &[usize], parent: impl Fn(usize) -> Option<usize>) -> Vec<usize> {
    ids.iter()
        .copied()
        .filter(|&i| {
            let mut p = parent(i);
            let mut n = 0;
            while let Some(x) = p {
                if ids.contains(&x) {
                    return false;
                }
                p = parent(x);
                n += 1;
                if n > 256 {
                    break;
                }
            }
            true
        })
        .collect()
}

impl Node {
    pub fn group(name: String) -> Node {
        Node { name, parent: None, hidden: false, xf: Xf::default(), kind: Kind::Group { children: vec![] } }
    }
    /// A layer that shows `color`, with a mesh of `cols` by `rows` cells.
    pub fn layer(g: &Gpu, name: String, xf: Xf, color: GpuTex, pick: PickMask, [cols, rows]: [u32; 2]) -> Node {
        let (w, h) = (color.w, color.h);
        let layer = LayerData {
            w,
            h,
            pivot: [0.5, 0.5],
            src: [0.0, 0.0, w as f32, h as f32],
            blend: Blend::Normal,
            tint: [1.0; 3],
            color,
            geo: LayerGeo::new(g, cols, rows),
            masks: vec![],
            clip: None,
            mesh: Mesh { cols, rows, ..Default::default() },
            bind: None,
            fx: vec![],
            pick,
        };
        Node { name, parent: None, hidden: false, xf, kind: Kind::Layer(layer) }
    }
    /// A layer of `w` by `h` pixels.
    pub fn picture(g: &Gpu, name: String, xf: Xf, (w, h): (u32, u32), rgba: &[u8]) -> Node {
        Node::layer(g, name, xf, GpuTex::rgba8(g, w, h, rgba), PickMask::from_rgba(w, h, rgba), mesh_cells(w, h))
    }
}
/// The cells of the first mesh of a layer of this size.
pub fn mesh_cells(w: u32, h: u32) -> [u32; 2] {
    [w, h].map(|side| ((side as f32 / 48.0).round() as u32).clamp(2, 12))
}

impl Doc {
    /// The nodes in `parent`, or those in no group, from the bottom up.
    pub fn neighbours(&self, parent: Option<Id>) -> &[Id] {
        parent.map_or(&self.roots, |p| self.children(p))
    }
    fn neighbours_mut(&mut self, parent: Option<Id>) -> Option<&mut Vec<Id>> {
        let Some(p) = parent else { return Some(&mut self.roots) };
        match &mut self.nodes.get_mut(p)?.kind {
            Kind::Group { children } => Some(children),
            Kind::Layer(_) => None,
        }
    }
    /// Puts a node that is in no list at `spot` in `parent`. Next to a node that is not there means on top.
    pub fn link(&mut self, id: Id, parent: Option<Id>, spot: Spot) {
        let Some(list) = self.neighbours_mut(parent) else { return };
        let place = |of: Id| list.iter().position(|x| *x == of);
        let at = match spot {
            Spot::Bottom => Some(0),
            Spot::Top => None,
            Spot::Below(of) => place(of),
            Spot::Above(of) => place(of).map(|i| i + 1),
        };
        list.insert(at.unwrap_or(list.len()), id);
        self.nodes[id].parent = parent;
    }
    /// Takes a node out of the tree, with what is in it. It keeps its number, for the undo steps.
    pub fn unlink(&mut self, id: Id) {
        let parent = self.nodes.get(id).and_then(|n| n.parent);
        if let Some(list) = self.neighbours_mut(parent) {
            list.retain(|x| *x != id);
        }
        if let Some(n) = self.nodes.get_mut(id) {
            n.parent = None;
        }
    }
    /// Puts a new node in the tree and returns its number.
    pub fn add(&mut self, node: Node, parent: Option<Id>, spot: Spot) -> Id {
        let id = self.nodes.len();
        self.nodes.push(node);
        self.link(id, parent, spot);
        id
    }
    /// Where something new goes for a selected node: into a group, right above a layer.
    pub fn beside(&self, selected: Option<Id>) -> (Option<Id>, Spot) {
        match selected.and_then(|i| Some((i, self.nodes.get(i)?))) {
            Some((i, Node { kind: Kind::Group { .. }, .. })) => (Some(i), Spot::Top),
            Some((i, n)) => (n.parent, Spot::Above(i)),
            None => (None, Spot::Top),
        }
    }

    /// All nodes, from the bottom up, each group before what is in it.
    pub fn paint_order(&self) -> Vec<Id> {
        let mut out = vec![];
        let mut todo: Vec<Id> = self.roots.iter().rev().copied().collect();
        while let Some(i) = todo.pop().filter(|_| out.len() < self.nodes.len()) {
            if i < self.nodes.len() {
                out.push(i);
                todo.extend(self.children(i).iter().rev());
            }
        }
        out
    }
    /// The ones of `ids` that are not inside another of them, from the bottom up.
    pub fn tops(&self, ids: &[Id]) -> Vec<Id> {
        let ids: Vec<Id> = ids.iter().copied().filter(|i| *i < self.nodes.len()).collect();
        let mut tops = top_level(&ids, |i| self.nodes.get(i).and_then(|n| n.parent));
        let order = self.paint_order();
        tops.sort_by_key(|i| order.iter().position(|x| x == i).unwrap_or(usize::MAX));
        tops
    }
    /// The pictures in `ids` and in the groups among them, without the effect layers.
    pub fn layers_under(&self, ids: &[Id]) -> Vec<Id> {
        let mut out: Vec<Id> = vec![];
        let mut todo: Vec<Id> = ids.iter().copied().filter(|i| *i < self.nodes.len()).collect();
        while let Some(i) = todo.pop() {
            todo.extend(self.children(i));
            if self.layer(i).is_some() && !self.fx.is_effect(i) && !out.contains(&i) {
                out.push(i);
            }
        }
        out.sort();
        out
    }

    /// Moves a node without moving it on the canvas: its place and its keys are measured anew from the new parent.
    /// `rest` is the pose without an animation, with both parents in it.
    fn rehome(&mut self, id: Id, parent: Option<Id>, spot: Spot, rest: &Pose) {
        let was = self.nodes[id].parent;
        self.unlink(id);
        self.link(id, parent, spot);
        // A pinned node is measured from its bone, whatever its parent.
        if was == parent || self.ext.scene.attach.contains_key(&id) {
            return;
        }
        let world = |p: Option<Id>| p.map_or(IDENT, |p| rest.nodes[p].world);
        let to = inv(&world(parent));
        let m = mul(&to, &world(was));
        let base = self.nodes[id].xf;
        for t in self.anims.iter_mut().filter_map(|a| a.nodes.get_mut(&id)) {
            rebase_track(t, &m, &base);
        }
        let d = decompose(&mul(&to, &rest.nodes[id].world));
        let xf = &mut self.nodes[id].xf;
        (xf.x, xf.y, xf.rot, xf.sx, xf.sy) = (d.x, d.y, d.rot, d.sx, d.sy);
    }
    /// Moves a node to `spot` in `parent`. False when that is inside the node itself.
    pub fn place(&mut self, id: Id, parent: Option<Id>, spot: Spot) -> bool {
        if parent.is_some_and(|p| in_subtree(self, p, id)) {
            return false;
        }
        // In another group it is that group it follows, not its bone.
        if self.nodes[id].parent != parent && self.ext.scene.attach.contains_key(&id) {
            self.set_attach(&[id], None);
        }
        let rest = self.eval_pose(None, 0.0);
        self.rehome(id, parent, spot, &rest);
        self.sync_switches();
        true
    }
    /// Swaps a node with the one `by` places above it.
    pub fn step(&mut self, id: Id, by: i32) {
        let parent = self.nodes[id].parent;
        let Some(list) = self.neighbours_mut(parent) else { return };
        let Some(i) = list.iter().position(|x| *x == id) else { return };
        if let Some(j) = i.checked_add_signed(by as isize).filter(|j| *j < list.len()) {
            list.swap(i, j);
        }
    }

    /// Puts nodes in a new group, where the lowest of them was. With none, the group is empty and on top.
    pub fn group(&mut self, ids: &[Id]) -> Id {
        let tops = self.tops(ids);
        let parent = tops.first().and_then(|i| self.nodes[*i].parent);
        let mut group = Node::group(format!("Group {}", self.nodes.len()));
        if let [one] = tops[..]
            && !self.ext.scene.attach.contains_key(&one)
        {
            // So that the group turns and scales around its one node.
            (group.xf.x, group.xf.y) = (self.nodes[one].xf.x, self.nodes[one].xf.y);
        }
        let group = self.add(group, parent, tops.first().map_or(Spot::Top, |i| Spot::Below(*i)));
        let rest = self.eval_pose(None, 0.0);
        for id in tops {
            self.rehome(id, Some(group), Spot::Top, &rest);
        }
        group
    }
    /// Puts what is in a group in its place. What the group added goes into its nodes and their keys.
    pub fn ungroup(&mut self, id: Id) -> Option<Ungrouped> {
        let Node { parent, hidden, xf, kind: Kind::Group { children }, .. } = self.nodes.get(id)? else { return None };
        if self.ext.scene.cameras.contains_key(&id) {
            return None;
        }
        let (nodes, parent, hidden, alpha) = (children.clone(), *parent, *hidden, xf.alpha);
        let blends = self.ext.groups.get(&id).is_some_and(|p| p.blend() != Blend::Normal || p.isolated);
        let moves = |t: &Track| t.animates_trs() || !t.alpha.is_empty() || !t.ffd.is_empty();
        let keyed = self.anims.iter().any(|a| a.nodes.get(&id).is_some_and(moves));
        let masked = self.ext.masks.iter().any(|m| m.target == id);
        let lost = [("blending", blends), ("animation", keyed), ("masks", masked)];
        let rest = self.eval_pose(None, 0.0);
        for &k in &nodes {
            self.rehome(k, parent, Spot::Below(id), &rest);
            self.nodes[k].hidden |= hidden;
            self.nodes[k].xf.alpha *= alpha;
            for t in self.anims.iter_mut().filter_map(|a| a.nodes.get_mut(&k)) {
                t.alpha.iter_mut().for_each(|key| key.v *= alpha);
            }
        }
        // What followed the group's bone goes on following it, unless it has a bone of its own.
        if let Some(pin) = self.attach_of(id).cloned() {
            let free: Vec<Id> = nodes.iter().copied().filter(|k| !self.is_bound(*k) && self.attach_of(*k).is_none()).collect();
            self.set_attach(&free, Some(pin));
        }
        self.remove(&[id], &[]);
        Some(Ungrouped { nodes, lost: lost.iter().filter(|l| l.1).map(|l| l.0).collect() })
    }
    /// A new group that shows one of its nodes at a time: `of`, or `of` and all its neighbours. Returns it and how many
    /// it holds.
    pub fn add_switch(&mut self, of: Option<Id>, neighbours: bool) -> (Id, usize) {
        let of = of.filter(|i| *i < self.nodes.len());
        let parent = of.and_then(|i| self.nodes[i].parent);
        let mut members: Vec<Id> = of.into_iter().collect();
        if neighbours && of.is_some() {
            members = self.neighbours(parent).iter().copied().filter(|i| !self.fx.is_effect(*i)).collect();
        }
        let name = format!("Switch {}", self.ext.rigx.switches.len() + 1);
        let id = self.add(Node::group(name), parent, members.first().map_or(Spot::Top, |m| Spot::Below(*m)));
        for m in &members {
            self.unlink(*m);
            self.link(*m, Some(id), Spot::Top);
        }
        self.make_switch(id);
        if let Some(sw) = self.ext.rigx.switches.get_mut(&id) {
            sw.active = sw.states.iter().position(|x| Some(*x) == of).unwrap_or(0);
        }
        (id, members.len())
    }
    /// Keeps the look of the whole picture above everything else. True when it had to be moved there.
    pub fn keep_filter_on_top(&mut self) -> bool {
        let Some(id) = self.ext.filter_layer.filter(|id| self.is_live(*id) && self.roots.last() != Some(id)) else { return false };
        if self.nodes[id].parent.is_some() {
            self.nodes[id].xf = Xf::default();
        }
        self.unlink(id);
        self.link(id, None, Spot::Top);
        true
    }

    /// Copies a node with all that is in it, a little aside so that the copy is seen. An effect layer has no copy.
    pub fn duplicate(&mut self, g: &Gpu, id: Id) -> Option<Id> {
        const ASIDE: V2 = [28.0, -28.0];
        let n = self.nodes.get(id).filter(|_| !self.fx.is_effect(id))?;
        let (name, parent) = (format!("{} copy", n.name), n.parent);
        let to_parent = inv(&self.eval_pose(None, 0.0).nodes[id].parent_world);
        let by = apply(&[to_parent[0], to_parent[1], to_parent[2], to_parent[3], 0.0, 0.0], ASIDE[0], ASIDE[1]);
        let copy = self.copy_node(g, id, name, by, parent, Spot::Above(id));
        self.relink_copy(id, copy);
        for t in self.anims.iter_mut().filter_map(|a| a.nodes.get_mut(&copy)) {
            t.x.iter_mut().for_each(|k| k.v += by[0]);
            t.y.iter_mut().for_each(|k| k.v += by[1]);
        }
        Some(copy)
    }
    fn copy_node(&mut self, g: &Gpu, id: Id, name: String, by: V2, parent: Option<Id>, spot: Spot) -> Id {
        let Node { hidden, xf, kind, .. } = &self.nodes[id];
        let (hidden, mut xf, mut fxs) = (*hidden, *xf, vec![]);
        (xf.x, xf.y) = (xf.x + by[0], xf.y + by[1]);
        let kind = match kind {
            Kind::Group { .. } => Kind::Group { children: vec![] },
            Kind::Layer(l) => {
                let color = procs::rgba_target(g, l.w, l.h);
                copy_tex(g, &l.color, &color);
                fxs = l.fx.clone();
                let mut copy = LayerData {
                    w: l.w,
                    h: l.h,
                    pivot: l.pivot,
                    src: l.src,
                    blend: l.blend,
                    tint: l.tint,
                    color,
                    geo: LayerGeo::new(g, l.mesh.cols, l.mesh.rows),
                    masks: l.masks.clone(),
                    clip: l.clip,
                    mesh: l.mesh.clone(),
                    bind: l.bind.clone(),
                    fx: vec![],
                    pick: PickMask { w: l.pick.w, h: l.pick.h, a: l.pick.a.clone() },
                };
                copy.rebuild_geo(g);
                Kind::Layer(copy)
            }
        };
        let new = self.add(Node { name, parent, hidden, xf, kind }, parent, spot);
        fxs.iter_mut().for_each(|f| f.id = self.new_id());
        if let Some(l) = self.layer_mut(new) {
            l.fx = fxs;
        }
        for k in self.children(id).to_vec() {
            let name = self.nodes[k].name.clone();
            self.copy_node(g, k, name, [0.0; 2], Some(new), Spot::Top);
        }
        if let Some(l) = self.ext.liquids.get(&id).cloned() {
            self.ext.liquids.insert(new, l);
        }
        if let Some(f) = self.ext.fills.get(&id).cloned() {
            self.ext.fills.insert(new, f);
        }
        if let Some(t) = self.ext.texts.get(&id).cloned() {
            self.ext.texts.insert(new, t);
        }
        if let Some(gp) = self.ext.groups.get(&id).copied() {
            self.ext.groups.insert(new, gp);
        }
        if self.ext.deform.contains(&id) {
            self.ext.deform.insert(new);
        }
        if let Some(st) = self.fx.layer_stacks.get(&id).cloned() {
            self.fx.layer_stacks.insert(new, st);
        }
        let portal_masks: Vec<u32> = self.ext.bends.iter().filter_map(|b| b.mask_id).collect();
        let ms: Vec<_> = self.ext.masks.iter().filter(|m| m.target == id && !portal_masks.contains(&m.id)).cloned().collect();
        for mut m in ms {
            m.id = self.ext.next_mask_id();
            m.target = new;
            self.ext.masks.push(m);
        }
        for a in &mut self.anims {
            if let Some(t) = a.nodes.get(&id).cloned() {
                a.nodes.insert(new, t);
            }
        }
        if self.ext.liquids.contains_key(&new) || self.ext.fills.contains_key(&new) {
            self.fix_procedural(g);
            self.update_src(new);
        }
        new
    }
    /// What points at nodes by number (swap sets, pins, cameras, clips and masks) goes to the copy too, and points into
    /// the copy where it pointed into the copied tree.
    fn relink_copy(&mut self, from: Id, to: Id) {
        let mut map: HashMap<Id, Id> = HashMap::new();
        let mut todo = vec![(from, to)];
        while let Some((old, new)) = todo.pop() {
            map.insert(old, new);
            todo.extend(self.children(old).iter().copied().zip(self.children(new).iter().copied()));
        }
        let moved = |i: Id| map.get(&i).copied().unwrap_or(i);
        for (&old, &new) in &map {
            if let Some(mut s) = self.ext.rigx.switches.get(&old).cloned() {
                s.states.iter_mut().for_each(|i| *i = moved(*i));
                self.ext.rigx.switches.insert(new, s);
            }
            if let Some(a) = self.ext.scene.attach.get(&old).cloned() {
                self.ext.scene.attach.insert(new, a);
            }
            if let Some(c) = self.ext.scene.cameras.get(&old).cloned() {
                self.ext.scene.cameras.insert(new, c);
            }
            if let Some(l) = self.layer_mut(new) {
                l.clip = l.clip.map(moved);
            }
            if let Some(f) = self.ext.fills.get_mut(&new) {
                f.target = f.target.map(moved);
            }
            for m in self.ext.masks.iter_mut().filter(|m| m.target == new) {
                if let Follow::Node(n) = m.follow {
                    m.follow = Follow::Node(moved(n));
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/rig2d/tree/tests.rs"]
mod tests;
