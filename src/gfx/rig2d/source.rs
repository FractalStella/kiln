// The layered file a rig was made from (.clip, .psd): which of its layers is which here, and taking over its changes
// while bones, weights and keys stay.
use super::{
    doc::*,
    ext::Source,
    masks::{Follow, Shape},
    mesh_carry::{MeshData, carry_mesh, carry_shape},
    model::{ImpDoc, ImportOpts},
    rig::{
        meshgen::{self, Params},
        tracks::shift_position,
        *,
    },
    tree::Spot,
};
use crate::gpu::*;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

pub fn mtime(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_nanos() as u64)
}
pub fn syncable(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["clip", "psd", "psb"].contains(&e.to_lowercase().as_str()))
}
pub fn canon(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn stem(path: &Path) -> Option<String> {
    path.file_stem().map(|s| s.to_string_lossy().into_owned())
}

/// The key of each node in the tree: its place in the file by name, with a number for the ones that share a name.
pub fn keys(d: &Doc) -> Vec<(Id, String)> {
    fn walk(d: &Doc, ids: &[Id], prefix: &str, out: &mut Vec<(Id, String)>, depth: usize) {
        if depth > 64 {
            return;
        }
        let mut seen: HashMap<(&str, bool), usize> = HashMap::new();
        for &i in ids {
            let Some(n) = d.nodes.get(i) else { continue };
            let g = matches!(n.kind, Kind::Group { .. });
            let c = seen.entry((n.name.as_str(), g)).or_default();
            let k = format!("{prefix}/{}{}#{}", if g { "g:" } else { "" }, n.name, *c);
            *c += 1;
            out.push((i, k.clone()));
            walk(d, d.children(i), &k, out, depth + 1);
        }
    }
    let mut out = vec![];
    walk(d, &d.roots, "", &mut out, 0);
    out
}

/// Where a node rests on the canvas while no group above it is turned or scaled, as in a freshly read file.
fn rest_pos(d: &Doc, id: Id) -> [f32; 2] {
    let (mut p, mut x, mut n) = (Some(id), [0.0f32; 2], 0);
    while let Some(i) = p {
        let Some(nd) = d.nodes.get(i) else { break };
        x[0] += nd.xf.x;
        x[1] += nd.xf.y;
        p = nd.parent;
        n += 1;
        if n > 256 {
            break;
        }
    }
    x
}

/// A picture's place on the source canvas (y down) and its size.
type Placed = ([f32; 4], [u32; 2]);

/// The pivot of a layer whose picture went from `was` to `now`, and how far that moves it on the canvas (y up). A
/// picture of the same size takes its pivot along; painting that made it larger or smaller leaves the pivot where it
/// was put, so that the pose and the keys still turn around the same joint. `scale` is how much larger the whole file got:
/// a picture that only grew with it is the same picture, so its pivot goes along too.
fn follow_pivot(pivot: [f32; 2], was: Placed, now: Placed, scale: f32) -> ([f32; 2], V2) {
    let on_canvas = |p: [f32; 2], (src, [w, h]): Placed| [src[0] + p[0] * w as f32, src[1] + (1.0 - p[1]) * h as f32];
    let old = on_canvas(pivot, was);
    // Rounding makes a rescaled layer up to a pixel larger or smaller at each edge.
    const NEAR: f32 = 2.0;
    let rescaled = scale != 1.0 && was.1.iter().zip(now.1).all(|(a, b)| (*a as f32 * scale - b as f32).abs() <= NEAR);
    if was.1 != now.1 && !rescaled {
        let (src, size) = (now.0, now.1.map(|side| side.max(1) as f32));
        return ([(old[0] - src[0]) / size[0], 1.0 - (old[1] - src[1]) / size[1]], [0.0; 2]);
    }
    let new = on_canvas(pivot, now);
    (pivot, [new[0] - old[0], old[1] - new[1]])
}
/// A step in a node's own space as its parent, or the bone it is pinned to, measures it.
fn step_in_parent(xf: &Xf, by: V2) -> V2 {
    apply(&trs(0.0, 0.0, xf.rot, xf.sx, xf.sy), by[0], by[1])
}

/// Gives a layer the picture `new` from the file. True when its mesh had to be made again.
fn refresh_layer(doc: &mut Doc, g: &Gpu, id: Id, new: LayerData, clip: Option<Id>, scale: f32) -> bool {
    let Some(l) = doc.layer(id) else { return false };
    let resized = l.w != new.w || l.h != new.h || l.src[0] != new.src[0] || l.src[1] != new.src[1];
    let reshaped = l.mesh.is_contour() && (l.pick.w != new.pick.w || l.pick.h != new.pick.h || l.pick.a != new.pick.a);
    let remake = resized || reshaped;
    let (pv, by) = follow_pivot(l.pivot, (l.src, [l.w, l.h]), (new.src, [new.w, new.h]), scale);
    let old = remake.then(|| MeshData::of(doc, id).measured_from(by));
    let Node { xf, kind: Kind::Layer(l), .. } = &mut doc.nodes[id] else { return false };
    (l.color, l.pick, l.masks, l.clip) = (new.color, new.pick, new.masks, clip.or(l.clip));
    let Some(old) = old else {
        if l.mesh.tight {
            l.rebuild_geo(g);
        }
        return false;
    };
    let step = step_in_parent(xf, by);
    (xf.x, xf.y) = (xf.x + step[0], xf.y + step[1]);
    (l.w, l.h, l.src, l.pivot) = (new.w, new.h, new.src, pv);
    let m = &l.mesh;
    let mut mesh =
        Mesh { cols: m.cols, rows: m.rows, detail: m.detail, density: m.density, margin: m.margin, shade: m.shade, ..Default::default() };
    if m.is_contour() {
        let alpha: Vec<u8> = g.read_tex(&l.color, 4).chunks_exact(4).map(|p| p[3]).collect();
        let fit = meshgen::generate(&alpha, l.w as usize, l.h as usize, &Params { detail: m.detail, density: m.density, margin: m.margin });
        if !fit.tris.is_empty() {
            let (x0, y1) = (-pv[0] * l.w as f32, (1.0 - pv[1]) * l.h as f32);
            (mesh.cols, mesh.rows, mesh.tight, mesh.contour) = (m.cols.max(1), m.rows.max(1), true, true);
            mesh.rest = fit.pts.iter().flat_map(|p| [x0 + p[0], y1 - p[1]]).collect();
            mesh.tris = fit.tris;
        }
    } else {
        mesh.tight = m.tight;
    }
    (l.mesh, l.bind) = (mesh, None);
    l.rebuild_geo(g);
    for t in doc.anims.iter_mut().filter_map(|a| a.nodes.get_mut(&id)) {
        shift_position(t, step);
    }
    carry_mesh(doc, id, &old);
    carry_shape(doc, g, id, &old);
    true
}

/// Takes the source file's new canvas size. Positions are measured from the canvas centre, so what has no parent moves
/// by half the difference to stay on the same pixels.
fn recentre(doc: &mut Doc, width: u32, height: u32) {
    let by = [(doc.width as f32 - width as f32) / 2.0, (height as f32 - doc.height as f32) / 2.0];
    (doc.width, doc.height) = (width, height);
    if by == [0.0, 0.0] {
        return;
    }
    // What is pinned is measured from its bone, and a camera that follows something from what it follows.
    let scene = &doc.ext.scene;
    let follows = |i: &Id| scene.attach.contains_key(i) || scene.cameras.get(i).is_some_and(|c| c.follow.target.is_some());
    let roots: Vec<Id> = doc.roots.iter().copied().filter(|i| !follows(i)).collect();
    let bones: Vec<u32> = doc.bones.iter().filter(|b| b.parent.is_none()).map(|b| b.id).collect();
    for &i in &roots {
        doc.nodes[i].xf.x += by[0];
        doc.nodes[i].xf.y += by[1];
    }
    for b in doc.bones.iter_mut().filter(|b| b.parent.is_none()) {
        b.x += by[0];
        b.y += by[1];
    }
    // Masks and bends are drawn on the canvas itself, and a following mask's reference place moves with its owner.
    let moved = |p: &mut V2| *p = [p[0] + by[0], p[1] + by[1]];
    for m in &mut doc.ext.masks {
        match &mut m.shape {
            Shape::Polygon(p) => p.iter_mut().for_each(moved),
            Shape::Ellipse { c, .. } => moved(c),
            Shape::Brush { strokes, .. } => strokes.iter_mut().flatten().for_each(moved),
        }
        if m.follow != Follow::None {
            m.follow_ref[4] += by[0];
            m.follow_ref[5] += by[1];
        }
    }
    for b in &mut doc.ext.bends {
        moved(&mut b.origin);
        b.path.iter_mut().for_each(moved);
    }
    for a in &mut doc.anims {
        for (id, t) in &mut a.nodes {
            if roots.contains(id) {
                shift_position(t, by);
            }
        }
        for (id, t) in &mut a.bones {
            if bones.contains(id) {
                shift_position(t, by);
            }
        }
    }
}

/// What reading the file again changed: layers updated, new ones, meshes made again, and layers of the file left out
/// because they are not in this rig.
#[derive(Default)]
pub struct Synced {
    pub updated: usize,
    pub added: usize,
    pub refitted: usize,
    pub left_out: usize,
}

impl Doc {
    /// What the rig is called before it has a file of its own: the name of the picture it was made from.
    pub fn title(&self) -> Option<String> {
        self.ext.made_from.clone().or_else(|| stem(Path::new(&self.ext.source.as_ref()?.path)))
    }
    /// Follows the file at `path` from now on; the rig was just made from it, read with `opts`. A file that cannot be
    /// followed is none, but the rig still has its name from it.
    pub fn follow_file(&mut self, path: &Path, opts: ImportOpts) {
        self.ext.made_from = stem(path);
        let path = canon(path);
        let mtime = mtime(&path).unwrap_or(0);
        self.ext.source = syncable(&path).then(|| Source { path: path.to_string_lossy().into(), mtime, first: false, opts });
        self.ext.src_skip.clear();
        self.ext.src_keys = if self.ext.source.is_some() { keys(self).into_iter().collect() } else { Default::default() };
    }

    /// Takes over what changed in the file `imp` was read from. Its layers are known by their keys, then by their names.
    pub fn sync_with(&mut self, g: &Gpu, imp: ImpDoc) -> Synced {
        let mut fresh = Doc::from_import(g, imp);
        let fresh_keys = keys(&fresh);
        let places: Vec<[f32; 2]> = (0..fresh.nodes.len()).map(|i| rest_pos(&fresh, i)).collect();
        let first = self.ext.source.as_ref().is_some_and(|s| s.first);
        if self.ext.src_keys.is_empty() {
            self.ext.src_keys = keys(self).into_iter().collect();
        }
        let mut map = self.known_nodes(&fresh, &fresh_keys);
        for (f, k) in &fresh_keys {
            if let Some(i) = map.get(f) {
                self.ext.src_keys.insert(*i, k.clone());
            }
        }
        // Only a file that kept its shape can be a rescaled one; else the canvas was made larger or cropped.
        let (long, short) = if self.width >= self.height {
            ([self.width, fresh.width], [self.height, fresh.height])
        } else {
            ([self.height, fresh.height], [self.width, fresh.width])
        };
        let grew = long[1] as f32 / long[0].max(1) as f32;
        let scale = if (short[0] as f32 * grew - short[1] as f32).abs() <= 1.0 { grew } else { 1.0 };
        recentre(self, fresh.width, fresh.height);
        let mut done = Synced::default();
        for (f, k) in &fresh_keys {
            let clip = fresh.layer(*f).and_then(|l| l.clip).and_then(|c| map.get(&c).copied());
            if let Some(&id) = map.get(f) {
                if self.is_live(id)
                    && let Some(new) = take_layer(&mut fresh, *f)
                {
                    done.refitted += refresh_layer(self, g, id, new, clip, scale) as usize;
                    done.updated += 1;
                }
                continue;
            }
            let is_layer = fresh.layer(*f).is_some();
            if first || self.ext.src_skip.contains(k) {
                done.left_out += (self.ext.src_skip.insert(k.clone()) && is_layer) as usize;
                continue;
            }
            let from = fresh.nodes[*f].parent;
            let parent = from.and_then(|p| map.get(&p).copied());
            // In a group of the file that is not in this rig, or no longer.
            if from.is_some() && !parent.is_some_and(|p| self.is_live(p)) {
                continue;
            }
            let mut node = Node::group(fresh.nodes[*f].name.clone());
            (node.xf, node.hidden) = (fresh.nodes[*f].xf, fresh.nodes[*f].hidden);
            node.xf = self.xf_at(parent, places[*f], &node.xf);
            if let Some(mut l) = take_layer(&mut fresh, *f) {
                l.clip = clip;
                node.kind = Kind::Layer(l);
                done.added += 1;
            }
            // Above the nearest layer below it in the file that is here in the same group.
            let list = fresh.neighbours(from);
            let below = list.iter().take_while(|x| *x != f).filter_map(|x| map.get(x).copied());
            let below = below.filter(|i| self.nodes[*i].parent == parent && self.is_live(*i)).last();
            let id = self.add(node, parent, below.map_or(Spot::Bottom, Spot::Above));
            if let Some(gp) = fresh.ext.groups.get(f) {
                self.ext.groups.insert(id, *gp);
            }
            map.insert(*f, id);
            self.ext.src_keys.insert(id, k.clone());
        }
        done
    }
    /// The transform that puts something at `place` on the canvas, upright, as a child of `parent`: a group here can be
    /// turned, or pinned to a bone. Opacity is taken from `xf`.
    fn xf_at(&self, parent: Option<Id>, place: V2, xf: &Xf) -> Xf {
        let world = parent.map_or(IDENT, |p| self.eval_pose(None, 0.0).nodes[p].world);
        let d = decompose(&mul(&inv(&world), &trs(place[0], place[1], 0.0, 1.0, 1.0)));
        Xf { x: d.x, y: d.y, rot: d.rot, sx: d.sx, sy: d.sy, ..*xf }
    }
    /// The nodes of `fresh` that are here already, with their numbers here; also those that were deleted here.
    fn known_nodes(&self, fresh: &Doc, fresh_keys: &[(Id, String)]) -> HashMap<Id, Id> {
        let is_group = |d: &Doc, i: Id| matches!(d.nodes[i].kind, Kind::Group { .. });
        let by_key: HashMap<&str, Id> =
            self.ext.src_keys.iter().filter(|(i, _)| **i < self.nodes.len()).map(|(i, k)| (k.as_str(), *i)).collect();
        let same =
            |(f, k): &(Id, String)| by_key.get(k.as_str()).copied().filter(|i| is_group(self, *i) == is_group(fresh, *f)).map(|i| (*f, i));
        let mut map: HashMap<Id, Id> = fresh_keys.iter().filter_map(same).collect();
        let used: HashSet<Id> = map.values().copied().collect();
        let mut named: HashMap<(&str, bool), VecDeque<Id>> = HashMap::new();
        for (i, _) in keys(self) {
            if !used.contains(&i) && !self.fx.is_effect(i) {
                named.entry((self.nodes[i].name.as_str(), is_group(self, i))).or_default().push_back(i);
            }
        }
        for (f, k) in fresh_keys {
            // A layer that was left out or deleted here must not take the place of another with its name.
            if map.contains_key(f) || self.ext.src_skip.contains(k) {
                continue;
            }
            let name = (fresh.nodes[*f].name.as_str(), is_group(fresh, *f));
            if let Some(i) = named.get_mut(&name).and_then(|q| q.pop_front()) {
                map.insert(*f, i);
            }
        }
        map
    }
}
/// The layer out of a node of a document that is thrown away afterwards.
fn take_layer(doc: &mut Doc, id: Id) -> Option<LayerData> {
    doc.layer(id)?;
    match std::mem::replace(&mut doc.nodes[id].kind, Kind::Group { children: vec![] }) {
        Kind::Layer(l) => Some(l),
        Kind::Group { .. } => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/rig2d/source/tests.rs"]
mod tests;
