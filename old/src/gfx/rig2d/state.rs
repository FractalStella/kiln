// How a rig is kept: as an undo step (every layer and group in its place) and as a project file (only what is in use).
use crate::{
    gfx::rig2d::{
        bend::Bend,
        doc::*,
        ext::Ext,
        masks::Follow,
        model::Blend,
        rig::{
            drive::{Drive, Prop, RigX},
            scene::{FTarget, Scene},
            *,
        },
    },
    gpu::*,
    screenfx::rigdoc::{self, FxDoc},
};
use std::{collections::HashMap, sync::Arc};

/// An error for a rig whose parts point at parts that are not there: it would crash Kiln later.
fn check(st: &State) -> anyhow::Result<()> {
    let n = st.nodes.len();
    let mut seen = vec![false; n];
    let mut todo = st.roots.clone();
    while let Some(id) = todo.pop() {
        anyhow::ensure!(id < n && !std::mem::replace(&mut seen[id], true), "this rig is damaged: its layer tree does not fit together");
        todo.extend(st.nodes[id].children.iter().flatten());
    }
    for node in &st.nodes {
        let known = |id: &Option<Id>| id.is_none_or(|id| id < n);
        let fits = node.layer.as_ref().is_none_or(|l| {
            let verts = l.mesh.n_verts();
            let mesh = l.mesh.tris.iter().all(|i| (*i as usize) < verts) && l.mesh.rest.len() % 2 == 0;
            let bind = l.bind.as_ref().is_none_or(|b| {
                b.idx.len() == verts * 4
                    && b.wt.len() == b.idx.len()
                    && b.idx.iter().zip(&b.wt).all(|(i, w)| *w <= 0.0 || (*i as usize) < b.bones.len())
            });
            known(&l.clip) && mesh && bind
        });
        anyhow::ensure!(fits && known(&node.parent), "this rig is damaged: the layer {} is not whole", node.name);
    }
    // A parent that is not a group with this node in it, up to a loop, would never end when places are worked out.
    for start in 0..n {
        let mut at = st.nodes[start].parent;
        let mut steps = 0;
        while let Some(id) = at {
            steps += 1;
            anyhow::ensure!(steps <= n, "this rig is damaged: a group is inside itself");
            at = st.nodes[id].parent;
        }
    }
    let parent_of = |id: u32| st.bones.iter().find(|b| b.id == id).and_then(|b| b.parent);
    for b in &st.bones {
        let (mut at, mut steps) = (b.parent, 0);
        while let Some(id) = at {
            steps += 1;
            anyhow::ensure!(steps <= st.bones.len(), "this rig is damaged: the bone {} is its own parent", b.name);
            at = parent_of(id);
        }
    }
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize)]
struct LayerS {
    pivot: [f32; 2],
    blend: u32,
    tint: [f32; 3],
    mesh: Mesh,
    bind: Option<Bind>,
    fx: Vec<Fx>,
    clip: Option<Id>,
    /// Which picture the layer shows (`Pictures`); only in undo steps, never in a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture: Option<PictureS>,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct PictureS {
    id: u64,
    w: u32,
    h: u32,
    src: [f32; 4],
}

/// The pictures of the layers as the undo steps know them, by number. They are shared with the layers, not copied; one
/// no layer shows any more stays for undo until such pictures take more than `KEPT_BYTES`.
#[derive(Default)]
pub(crate) struct Pictures(std::sync::Mutex<(u64, Vec<Kept>)>);
struct Kept {
    id: u64,
    masks: Vec<Arc<GpuMask>>,
    tex: eframe::wgpu::Texture,
    view: eframe::wgpu::TextureView,
    pick: PickMask,
}
const KEPT_BYTES: u64 = 256 << 20;

impl Pictures {
    fn id_of(&self, l: &LayerData) -> u64 {
        let Ok(mut all) = self.0.lock() else { return 0 };
        if let Some(k) = all.1.iter_mut().find(|k| k.tex == l.color.tex) {
            return k.id;
        }
        all.0 += 1;
        let id = all.0;
        let pick = PickMask { w: l.pick.w, h: l.pick.h, a: l.pick.a.clone() };
        all.1.push(Kept { id, masks: l.masks.clone(), tex: l.color.tex.clone(), view: l.color.view.clone(), pick });
        id
    }
    /// Lets the oldest pictures go that no layer shows, down to `KEPT_BYTES`.
    fn tidy(&self, shown: &[u64]) {
        let Ok(mut all) = self.0.lock() else { return };
        let mut room = KEPT_BYTES;
        let mut keep: Vec<bool> = Vec::with_capacity(all.1.len());
        for k in all.1.iter().rev() {
            let bytes = k.tex.width() as u64 * k.tex.height() as u64 * 4;
            let stays = shown.contains(&k.id) || bytes <= room;
            if stays && !shown.contains(&k.id) {
                room -= bytes;
            }
            keep.push(stays);
        }
        let mut keep = keep.into_iter().rev();
        all.1.retain(|_| keep.next().unwrap_or(true));
    }
    fn put_back(&self, l: &mut LayerData, was: &PictureS) {
        let Ok(all) = self.0.lock() else { return };
        let Some(k) = all.1.iter().find(|k| k.id == was.id) else { return };
        if k.tex != l.color.tex {
            l.color = GpuTex { tex: k.tex.clone(), view: k.view.clone(), w: k.tex.width(), h: k.tex.height() };
            l.pick = PickMask { w: k.pick.w, h: k.pick.h, a: k.pick.a.clone() };
            l.masks = k.masks.clone();
        }
        (l.w, l.h, l.src) = (was.w, was.h, was.src);
    }
}
#[derive(serde::Serialize, serde::Deserialize)]
struct NodeS {
    name: String,
    parent: Option<Id>,
    hidden: bool,
    xf: Xf,
    children: Option<Vec<Id>>,
    layer: Option<LayerS>,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct State {
    nodes: Vec<NodeS>,
    roots: Vec<Id>,
    bones: Vec<Bone>,
    anims: Vec<Anim>,
    next_id: u32,
    /// The canvas; only in undo steps, a file has it beside this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<[u32; 2]>,
    #[serde(default)]
    ext: Ext,
    #[serde(default)]
    fx: FxDoc,
}
impl Doc {
    /// The rig as one undo step.
    pub fn snapshot(&self) -> String {
        let step = self.state(true);
        let shown: Vec<u64> = step.nodes.iter().filter_map(|n| Some(n.layer.as_ref()?.picture.as_ref()?.id)).collect();
        self.pictures.tidy(&shown);
        serde_json::to_string(&step).unwrap_or_default()
    }
    fn state(&self, pictures: bool) -> State {
        let nodes = self
            .nodes
            .iter()
            .map(|n| NodeS {
                name: n.name.clone(),
                parent: n.parent,
                hidden: n.hidden,
                xf: n.xf,
                children: if let Kind::Group { children } = &n.kind { Some(children.clone()) } else { None },
                layer: if let Kind::Layer(l) = &n.kind {
                    Some(LayerS {
                        pivot: l.pivot,
                        blend: l.blend.index(),
                        tint: l.tint,
                        mesh: l.mesh.clone(),
                        bind: l.bind.clone(),
                        fx: l.fx.clone(),
                        clip: l.clip,
                        picture: pictures.then(|| PictureS { id: self.pictures.id_of(l), w: l.w, h: l.h, src: l.src }),
                    })
                } else {
                    None
                },
            })
            .collect();
        State {
            nodes,
            roots: self.roots.clone(),
            bones: self.bones.clone(),
            anims: self.anims.clone(),
            next_id: self.next_id,
            size: pictures.then_some([self.width, self.height]),
            ext: Ext {
                liquids: self.ext.liquids.clone(),
                masks: self.ext.masks.clone(),
                fills: self.ext.fills.clone(),
                rigx: self.ext.rigx.clone(),
                locked: self.ext.locked.clone(),
                locked_bones: self.ext.locked_bones.clone(),
                bends: self.ext.bends.clone(),
                texts: self.ext.texts.clone(),
                filter_layer: self.ext.filter_layer,
                deform: self.ext.deform.clone(),
                groups: self.ext.groups.clone(),
                scene: self.ext.scene.clone(),
                source: self.ext.source.clone(),
                made_from: self.ext.made_from.clone(),
                src_keys: self.ext.src_keys.clone(),
                src_skip: self.ext.src_skip.clone(),
                // The export list remembers it for this computer (`exportui`): it is a path here.
                export_to: None,
                preview_t: None,
                frozen: Default::default(),
                text_drawn: HashMap::new(),
            },
            fx: self.fx.clone(),
        }
    }
    pub fn restore(&mut self, g: &Gpu, snap: &str) {
        let Ok(st) = serde_json::from_str::<State>(snap) else { return };
        for (i, ns) in st.nodes.into_iter().enumerate() {
            let Some(n) = self.nodes.get_mut(i) else { continue };
            n.name = ns.name;
            n.parent = ns.parent;
            n.hidden = ns.hidden;
            n.xf = ns.xf;
            if let (Kind::Group { children }, Some(c)) = (&mut n.kind, ns.children) {
                *children = c;
            }
            if let (Kind::Layer(l), Some(ls)) = (&mut n.kind, ns.layer) {
                l.pivot = ls.pivot;
                l.blend = Blend::ALL[(ls.blend as usize).min(Blend::ALL.len() - 1)];
                l.tint = ls.tint;
                l.bind = ls.bind;
                l.fx = ls.fx;
                l.clip = ls.clip;
                if let Some(was) = &ls.picture {
                    self.pictures.put_back(l, was);
                }
                let rebuild = !l.mesh.same_topo(&ls.mesh) || l.geo.n_vert as usize != ls.mesh.n_verts();
                l.mesh = ls.mesh;
                if rebuild {
                    l.rebuild_geo(g);
                } else {
                    l.rebuild_cpu();
                }
            }
        }
        self.roots = st.roots;
        self.bones = st.bones;
        self.anims = st.anims;
        self.next_id = st.next_id;
        if let Some(size) = st.size {
            [self.width, self.height] = size;
        }
        self.fx = st.fx;
        let was = std::mem::replace(&mut self.ext, st.ext);
        (self.ext.preview_t, self.ext.frozen, self.ext.text_drawn, self.ext.export_to) =
            (was.preview_t, was.frozen, was.text_drawn, was.export_to);
        self.fix_procedural(g);
        self.fix_texts(g);
        for id in self.ext.liquids.keys().copied().collect::<Vec<_>>() {
            self.update_src(id);
        }
        bump_rev();
    }
}

/// The number each layer and group gets in a file. A deleted one keeps its place in the open rig, because the undo steps
/// name layers by place; a file leaves it out, so the ones after it move up.
struct Places(Vec<Option<Id>>);
impl Places {
    fn without_deleted(doc: &Doc) -> Places {
        let mut next = 0..;
        Places(rigdoc::live_nodes(doc).into_iter().map(|live| if live { next.next() } else { None }).collect())
    }
    fn of(&self, id: Id) -> Option<Id> {
        self.0.get(id).copied().flatten()
    }
    /// Gives `id` its new number. False when it has none.
    fn keep(&self, id: &mut Id) -> bool {
        let new = self.of(*id);
        *id = new.unwrap_or(*id);
        new.is_some()
    }
    fn maybe(&self, id: &mut Option<Id>) {
        *id = id.and_then(|i| self.of(i));
    }
    fn list<M: Default + IntoIterator<Item = Id> + FromIterator<Id>>(&self, ids: &mut M) {
        *ids = std::mem::take(ids).into_iter().filter_map(|i| self.of(i)).collect();
    }
    fn keys<V, M: Default + IntoIterator<Item = (Id, V)> + FromIterator<(Id, V)>>(&self, map: &mut M) {
        *map = std::mem::take(map).into_iter().filter_map(|(i, v)| Some((self.of(i)?, v))).collect();
    }
    /// The name of an animated value; an effect's starts with the number of its layer.
    fn value(&self, name: &mut String) -> bool {
        let Some((id, rest)) = rigdoc::split_prefix(name) else { return true };
        let Some(id) = self.of(id) else { return false };
        *name = format!("{}{rest}", rigdoc::prefix(id));
        true
    }
    fn prop(&self, p: &mut Prop) -> bool {
        match p {
            Prop::Node { id, .. }
            | Prop::Switch(id)
            | Prop::Visible(id)
            | Prop::Ffd(id)
            | Prop::Fx { node: id, .. }
            | Prop::Liquid { node: id, .. } => self.keep(id),
            Prop::Effect(name) => self.value(name),
            Prop::Bone { .. } => true,
        }
    }
}
impl State {
    /// Leaves out what `to` has no number for, and gives the rest their new numbers wherever a layer or group is named.
    /// The fields of the document's own parts are all listed, so a new one does not compile until it is decided here. A new
    /// layer number inside a clip, mask, bend, drive or camera is not caught: give it its new number here too.
    fn renumber(&mut self, to: &Places) {
        let State { nodes, roots, bones: _, anims, next_id: _, size: _, ext, fx } = self;
        let mut old = 0..;
        nodes.retain(|_| old.next().is_some_and(|i| to.of(i).is_some()));
        to.list(roots);
        for NodeS { name: _, parent, hidden: _, xf: _, children, layer } in nodes {
            to.maybe(parent);
            children.iter_mut().for_each(|c| to.list(c));
            layer.iter_mut().for_each(|l| to.maybe(&mut l.clip));
        }
        for a in anims {
            to.keys(&mut a.nodes);
            a.params = std::mem::take(&mut a.params).into_iter().filter_map(|(mut n, k)| to.value(&mut n).then_some((n, k))).collect();
        }
        let FxDoc { effect_layers, layer_stacks } = fx;
        to.keys(effect_layers);
        to.keys(layer_stacks);
        let Ext {
            export_to: _,
            liquids,
            masks,
            fills,
            rigx,
            locked,
            deform,
            locked_bones: _,
            bends,
            filter_layer,
            texts,
            groups,
            scene,
            source: _,
            made_from: _,
            src_keys,
            src_skip,
            preview_t: _,
            frozen: _,
            text_drawn: _,
        } = ext;
        // Sync knows a deleted layer of the source file by its place here; without one it would bring the layer back.
        src_skip.extend(src_keys.iter().filter(|(i, _)| to.of(**i).is_none()).map(|(_, k)| k.clone()));
        to.keys(src_keys);
        to.keys(liquids);
        to.keys(texts);
        to.keys(groups);
        to.list(locked);
        to.list(deform);
        to.maybe(filter_layer);
        to.keys(fills);
        fills.values_mut().for_each(|f| to.maybe(&mut f.target));
        masks.retain_mut(|m| {
            if let Follow::Node(id) = &mut m.follow
                && !to.keep(id)
            {
                (m.follow, m.follow_ref) = (Follow::None, IDENT);
            }
            to.keep(&mut m.target)
        });
        bends.retain_mut(|Bend { target, portal, .. }| {
            if let Some(p) = portal {
                to.maybe(&mut p.body);
                to.maybe(&mut p.anchor);
            }
            to.keep(target)
        });
        let RigX { drives, switches, next_id: _ } = rigx;
        for Drive { anchor, binds, .. } in drives {
            to.maybe(anchor);
            binds.retain_mut(|b| to.prop(&mut b.prop));
        }
        to.keys(switches);
        switches.values_mut().for_each(|s| to.list(&mut s.states));
        let Scene { attach, env: _, cameras, active_cam, cam_export: _, mirror: _ } = scene;
        to.keys(attach);
        to.keys(cameras);
        to.maybe(active_cam);
        for c in cameras.values_mut() {
            if let Some(FTarget::Node(id)) = &mut c.follow.target
                && !to.keep(id)
            {
                c.follow.target = None;
            }
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct LayerMeta {
    src: [f32; 4],
    masks: Vec<usize>,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct MaskMeta {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    init: f32,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Project {
    width: u32,
    height: u32,
    notes: Vec<String>,
    state: serde_json::Value,
    layers: HashMap<Id, LayerMeta>,
    masks: Vec<MaskMeta>,
}
pub struct LoadedMask {
    pub w: u32,
    pub h: u32,
    pub a: Vec<u8>,
}

/// A rig as its project file holds it: the text, and the pictures of the layers and masks under their numbers there.
pub struct Saved<'a> {
    pub json: String,
    pub layers: Vec<(Id, &'a LayerData)>,
    pub masks: Vec<Arc<GpuMask>>,
}

impl Doc {
    pub fn saved(&self) -> Saved<'_> {
        let to = Places::without_deleted(self);
        let mut state = self.state(false);
        state.renumber(&to);
        let mut pictures: Vec<(Id, &LayerData)> = vec![];
        let mut layers = HashMap::new();
        let mut masks: Vec<Arc<GpuMask>> = vec![];
        for (id, n) in self.nodes.iter().enumerate() {
            let (Some(id), Kind::Layer(l)) = (to.of(id), &n.kind) else { continue };
            let mut ix = vec![];
            for m in &l.masks {
                ix.push(masks.iter().position(|x| Arc::ptr_eq(x, m)).unwrap_or(masks.len()));
                if ix.last() == Some(&masks.len()) {
                    masks.push(m.clone());
                }
            }
            layers.insert(id, LayerMeta { src: l.src, masks: ix });
            pictures.push((id, l));
        }
        let meta = masks.iter().map(|m| MaskMeta { x: m.x, y: m.y, w: m.tex.w, h: m.tex.h, init: m.init }).collect();
        let state = serde_json::to_value(state).unwrap_or_default();
        let project = Project { width: self.width, height: self.height, notes: self.notes.clone(), state, layers, masks: meta };
        Saved { json: serde_json::to_string(&project).unwrap_or_default(), layers: pictures, masks }
    }
    pub fn from_project(
        g: &Gpu,
        json: &str,
        tex: &dyn Fn(Id) -> Option<(u32, u32, Vec<u8>)>,
        mask: &dyn Fn(usize) -> Option<LoadedMask>,
    ) -> anyhow::Result<Doc> {
        let p: Project = serde_json::from_str(json)?;
        let st: State = serde_json::from_value(p.state)?;
        check(&st)?;
        let masks: Vec<Option<Arc<GpuMask>>> = p
            .masks
            .iter()
            .enumerate()
            .map(|(i, m)| mask(i).map(|d| Arc::new(GpuMask { tex: GpuTex::r8(g, d.w, d.h, &d.a), x: m.x, y: m.y, init: m.init })))
            .collect();
        let mut nodes = Vec::new();
        for (id, ns) in st.nodes.into_iter().enumerate() {
            let kind = if let Some(ls) = ns.layer {
                let lm = p.layers.get(&id).ok_or_else(|| anyhow::anyhow!("missing layer meta {id}"))?;
                let (w, h, rgba) = tex(id).ok_or_else(|| anyhow::anyhow!("missing pixels for layer {id}"))?;
                {
                    let mut ld = LayerData {
                        w,
                        h,
                        pivot: ls.pivot,
                        src: lm.src,
                        blend: Blend::ALL[(ls.blend as usize).min(Blend::ALL.len() - 1)],
                        tint: ls.tint,
                        color: GpuTex::rgba8(g, w, h, &rgba),
                        geo: LayerGeo::new(g, ls.mesh.cols, ls.mesh.rows),
                        masks: lm.masks.iter().filter_map(|i| masks.get(*i).cloned().flatten()).collect(),
                        clip: ls.clip,
                        mesh: ls.mesh,
                        bind: ls.bind,
                        fx: ls.fx,
                        pick: PickMask::from_rgba(w, h, &rgba),
                    };
                    ld.rebuild_geo(g);
                    Kind::Layer(ld)
                }
            } else {
                Kind::Group { children: ns.children.unwrap_or_default() }
            };
            nodes.push(Node { name: ns.name, parent: ns.parent, hidden: ns.hidden, xf: ns.xf, kind });
        }
        let mut doc = Doc {
            width: p.width,
            height: p.height,
            nodes,
            roots: st.roots,
            notes: p.notes,
            bones: st.bones,
            anims: st.anims,
            next_id: st.next_id,
            ext: st.ext,
            fx: st.fx,
            pictures: Default::default(),
        };
        doc.fix_procedural(g);
        doc.fix_texts(g);
        Ok(doc)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/rig2d/state/tests.rs"]
mod tests;
