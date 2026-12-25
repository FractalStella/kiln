use crate::gfx::rig2d::model::*;
use crate::gfx::rig2d::rig::*;
use crate::gpu::*;
use std::{collections::HashMap, sync::Arc};

pub type Id = usize;
static DRAWS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn draw_generation() -> u64 {
    DRAWS.load(std::sync::atomic::Ordering::Relaxed)
}
pub struct LayerData {
    pub w: u32,
    pub h: u32,
    pub pivot: [f32; 2],
    pub src: [f32; 4],
    pub blend: Blend,
    pub tint: [f32; 3],
    pub color: GpuTex,
    pub geo: LayerGeo,
    pub masks: Vec<Arc<GpuMask>>,
    pub clip: Option<Id>,
    pub mesh: Mesh,
    pub bind: Option<Bind>,
    pub fx: Vec<Fx>,
    pub pick: PickMask,
}
pub struct PickMask {
    pub w: u32,
    pub h: u32,
    pub a: Vec<u8>,
}
impl PickMask {
    pub fn from_rgba(w: u32, h: u32, rgba: &[u8]) -> Self {
        let (pw, ph) = ((w + 7) / 8, (h + 7) / 8);
        let mut a = vec![0u8; (pw * ph) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let v = rgba[(y * w as usize + x) * 4 + 3];
                let i = (y / 8) * pw as usize + x / 8;
                if v > a[i] {
                    a[i] = v;
                }
            }
        }
        Self { w: pw, h: ph, a }
    }
    pub fn hit(&self, u: f32, v: f32) -> bool {
        let (x, y) = (((u * self.w as f32) as i32).clamp(0, self.w as i32 - 1), ((v * self.h as f32) as i32).clamp(0, self.h as i32 - 1));
        self.a[(y as u32 * self.w + x as u32) as usize] > 12
    }
}
impl LayerData {
    pub fn tight_cells(&self) -> Vec<bool> {
        let (cols, rows) = (self.mesh.cols as usize, self.mesh.rows as usize);
        let (pw, ph) = (self.pick.w as usize, self.pick.h as usize);
        (0..rows * cols)
            .map(|k| {
                let (i, j) = (k % cols, k / cols);
                let (x0, x1) = (i * pw / cols, ((i + 1) * pw + cols - 1) / cols);
                let (y0, y1) = (j * ph / rows, ((j + 1) * ph + rows - 1) / rows);
                (y0..y1.min(ph).max(y0 + 1).min(ph)).any(|y| (x0..x1.min(pw).max(x0 + 1).min(pw)).any(|x| self.pick.a[y * pw + x] > 0))
            })
            .collect()
    }
    fn keep_cells(&self) -> Vec<bool> {
        if self.mesh.tight && !self.mesh.is_contour() { self.tight_cells() } else { vec![] }
    }
    pub fn rebuild_cpu(&mut self) {
        let b = Bounds {
            x0: -self.pivot[0] * self.w as f32,
            x1: (1.0 - self.pivot[0]) * self.w as f32,
            y0: -self.pivot[1] * self.h as f32,
            y1: (1.0 - self.pivot[1]) * self.h as f32,
        };
        if self.mesh.is_contour() {
            self.mesh.keep.clear();
            self.mesh.uv = self
                .mesh
                .rest
                .chunks(2)
                .flat_map(|p| [(p[0] - b.x0) / self.w.max(1) as f32, (b.y1 - p[1]) / self.h.max(1) as f32])
                .collect();
            self.mesh.idx = self.mesh.tris.clone();
        } else {
            self.mesh.contour = false;
            if self.mesh.cols == 0 {
                self.mesh.cols = 1;
            }
            if self.mesh.rows == 0 {
                self.mesh.rows = 1;
            }
            self.mesh.keep = self.keep_cells();
            let (c, r) = (self.mesh.cols as usize, self.mesh.rows as usize);
            self.mesh.uv = grid_uv(c, r);
            self.mesh.idx = grid_tris(c, r, &self.mesh.keep);
        }
    }
    pub fn rebuild_geo(&mut self, g: &Gpu) {
        self.rebuild_cpu();
        self.geo = LayerGeo::from_mesh(g, &self.mesh.uv, &self.mesh.idx, self.mesh.cols, self.mesh.rows);
    }
    pub fn tris(&self) -> std::borrow::Cow<'_, [u32]> {
        if !self.mesh.idx.is_empty() {
            std::borrow::Cow::Borrowed(&self.mesh.idx)
        } else if self.mesh.is_contour() {
            std::borrow::Cow::Borrowed(&self.mesh.tris)
        } else {
            std::borrow::Cow::Owned(grid_tris(self.mesh.cols.max(1) as usize, self.mesh.rows.max(1) as usize, &[]))
        }
    }
    pub fn uvs(&self) -> std::borrow::Cow<'_, [f32]> {
        if !self.mesh.uv.is_empty() {
            std::borrow::Cow::Borrowed(&self.mesh.uv)
        } else {
            std::borrow::Cow::Owned(grid_uv(self.mesh.cols.max(1) as usize, self.mesh.rows.max(1) as usize))
        }
    }
}
pub enum Kind {
    Group { children: Vec<Id> },
    Layer(LayerData),
}
pub struct Node {
    pub name: String,
    pub parent: Option<Id>,
    pub hidden: bool,
    pub xf: Xf,
    pub kind: Kind,
}
pub struct Doc {
    pub width: u32,
    pub height: u32,
    pub nodes: Vec<Node>,
    pub roots: Vec<Id>,
    pub notes: Vec<String>,
    pub bones: Vec<Bone>,
    pub anims: Vec<Anim>,
    pub next_id: u32,
    pub ext: crate::gfx::rig2d::ext::Ext,
    pub fx: crate::screenfx::rigdoc::FxDoc,
    pub(crate) pictures: Pictures,
}

fn rect_of(n: &ImpNode) -> [f32; 4] {
    match n {
        ImpNode::Layer { x, y, w, h, .. } => [*x as f32, *y as f32, (*x + *w as i32) as f32, (*y + *h as i32) as f32],
        ImpNode::Group { children, .. } => {
            let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for c in children {
                let b = rect_of(c);
                r = [r[0].min(b[0]), r[1].min(b[1]), r[2].max(b[2]), r[3].max(b[3])];
            }
            if r[0] > r[2] { [0.0; 4] } else { r }
        }
    }
}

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

impl Doc {
    /// The picture of a new layer; one the graphics card cannot hold becomes see-through, with a note.
    fn layer_picture(&mut self, g: &Gpu, name: &str, (w, h): (u32, u32), rgba: Vec<u8>) -> (u32, u32, Vec<u8>) {
        let most = g.device.limits().max_texture_dimension_2d;
        if w.max(h) <= most && w.min(h) > 0 {
            return (w, h, rgba);
        }
        self.notes.push(format!("{name}: {w} by {h} pixels is not a size this graphics card can show, so it is empty"));
        (1, 1, vec![0; 4])
    }
    pub fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }
    pub fn from_import(g: &Gpu, imp: ImpDoc) -> Doc {
        if let Some(rig) = imp.rig {
            return Doc::from_gltf_rig(g, rig);
        }
        let mut doc = Doc {
            width: imp.width,
            height: imp.height,
            nodes: vec![],
            roots: vec![],
            notes: imp.notes,
            bones: vec![],
            anims: vec![],
            next_id: 100,
            ext: Default::default(),
            fx: Default::default(),
            pictures: Default::default(),
        };
        let mut masks: HashMap<*const Mask, Arc<GpuMask>> = HashMap::new();
        let (cx, cy) = (imp.width as f32 / 2.0, imp.height as f32 / 2.0);
        doc.roots = doc.add_children(g, imp.nodes, None, [cx, cy], &mut masks);
        doc
    }
    pub fn from_gltf_rig(g: &Gpu, rig: crate::import::gltf_rig::GltfRig) -> Doc {
        let mut doc = Doc {
            width: rig.width,
            height: rig.height,
            nodes: vec![],
            roots: vec![],
            notes: rig.notes.clone(),
            bones: vec![],
            anims: vec![],
            next_id: 100,
            ext: Default::default(),
            fx: Default::default(),
            pictures: Default::default(),
        };
        let ids: Vec<u32> = rig.bones.iter().map(|_| doc.new_id()).collect();
        for (i, b) in rig.bones.iter().enumerate() {
            doc.bones.push(Bone {
                id: ids[i],
                name: b.name.clone(),
                parent: b.parent.map(|p| ids[p]),
                x: b.x,
                y: b.y,
                rot: b.rot,
                sx: b.sx,
                sy: b.sy,
                len: b.len,
                phys: Default::default(),
            });
        }
        for l in rig.layers {
            let (w, h, rgba) = doc.layer_picture(g, &l.name, (l.w, l.h), l.rgba);
            let color = GpuTex::rgba8(g, w, h, &rgba);
            let mut ld = LayerData {
                w,
                h,
                pivot: [0.5, 0.5],
                src: [0.0, 0.0, w as f32, h as f32],
                blend: Blend::Normal,
                tint: [1.0; 3],
                color,
                geo: LayerGeo::new(g, 1, 1),
                masks: vec![],
                clip: None,
                mesh: Mesh { cols: 1, rows: 1, off: l.off, tight: true, contour: true, rest: l.rest, tris: l.tris, ..Default::default() },
                bind: None,
                fx: vec![],
                pick: PickMask::from_rgba(w, h, &rgba),
            };
            ld.bind = l.bind.map(|b| Bind { bones: b.bones.iter().map(|i| ids[*i]).collect(), idx: b.idx, wt: b.wt });
            ld.rebuild_geo(g);
            let id = doc.nodes.len();
            doc.nodes.push(Node { name: l.name, parent: None, hidden: false, xf: Xf::default(), kind: Kind::Layer(ld) });
            doc.roots.push(id);
            doc.update_src(id);
        }
        for c in rig.clips {
            let mut a = Anim::new(doc.new_id(), &c.name);
            a.length = c.length.max(0.1);
            a.fps = 30.0;
            for (b, ch, keys) in c.tracks {
                let tr = a.bones.entry(ids[b]).or_default();
                let v = match ch {
                    Chan::X => &mut tr.x,
                    Chan::Y => &mut tr.y,
                    Chan::Rot => &mut tr.rot,
                    Chan::Sx => &mut tr.sx,
                    Chan::Sy => &mut tr.sy,
                    Chan::Alpha => &mut tr.alpha,
                };
                *v = keys.into_iter().map(|(t, val, e)| Key::new(t, val, e)).collect();
            }
            doc.anims.push(a);
        }
        doc
    }
    fn add_children(
        &mut self,
        g: &Gpu,
        nodes: Vec<ImpNode>,
        parent: Option<Id>,
        origin: [f32; 2],
        masks: &mut HashMap<*const Mask, Arc<GpuMask>>,
    ) -> Vec<Id> {
        let mut ids: Vec<Id> = Vec::new();
        for n in nodes {
            let r = rect_of(&n);
            let c = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
            let local = |p: [f32; 2]| [p[0] - origin[0], -(p[1] - origin[1])];
            match n {
                ImpNode::Group { name, opacity, hidden, blend, isolated, children } => {
                    let id = self.nodes.len();
                    let l = local(c);
                    self.ext.groups.insert(id, GroupProps { blend: blend.index(), isolated });
                    self.nodes.push(Node {
                        name,
                        parent,
                        hidden,
                        xf: Xf { x: l[0], y: l[1], alpha: opacity, ..Default::default() },
                        kind: Kind::Group { children: vec![] },
                    });
                    let kids = self.add_children(g, children, Some(id), c, masks);
                    self.nodes[id].kind = Kind::Group { children: kids };
                    ids.push(id);
                }
                ImpNode::Layer { name, opacity, hidden, blend, x, y, w, h, rgba, masks: ms, clip_base } => {
                    let (w, h, rgba) = self.layer_picture(g, &name, (w, h), rgba);
                    let gm: Vec<Arc<GpuMask>> = ms
                        .iter()
                        .map(|m| {
                            masks
                                .entry(Arc::as_ptr(m))
                                .or_insert_with(|| {
                                    Arc::new(GpuMask { tex: GpuTex::r8(g, m.w, m.h, &m.a), x: m.x, y: m.y, init: m.init as f32 / 255.0 })
                                })
                                .clone()
                        })
                        .collect();
                    let id = self.nodes.len();
                    let l = local(c);
                    let (cols, rows) = (((w as f32 / 48.0).round() as u32).clamp(2, 12), ((h as f32 / 48.0).round() as u32).clamp(2, 12));
                    let clip = clip_base.and_then(|i| ids.get(i).copied());
                    let mut ld = LayerData {
                        w,
                        h,
                        pivot: [0.5, 0.5],
                        src: [x as f32, y as f32, w as f32, h as f32],
                        blend,
                        tint: [1.0; 3],
                        color: GpuTex::rgba8(g, w, h, &rgba),
                        geo: LayerGeo::new(g, cols, rows),
                        masks: gm,
                        clip,
                        mesh: Mesh { cols, rows, ..Default::default() },
                        bind: None,
                        fx: vec![],
                        pick: PickMask::from_rgba(w, h, &rgba),
                    };
                    ld.rebuild_cpu();
                    self.nodes.push(Node {
                        name,
                        parent,
                        hidden,
                        xf: Xf { x: l[0], y: l[1], alpha: opacity, ..Default::default() },
                        kind: Kind::Layer(ld),
                    });
                    ids.push(id);
                }
            }
        }
        ids
    }
    pub fn layer(&self, id: Id) -> Option<&LayerData> {
        if let Kind::Layer(l) = &self.nodes[id].kind { Some(l) } else { None }
    }
    pub fn layer_mut(&mut self, id: Id) -> Option<&mut LayerData> {
        if let Kind::Layer(l) = &mut self.nodes[id].kind { Some(l) } else { None }
    }
    pub fn children(&self, id: Id) -> &[Id] {
        if let Kind::Group { children } = &self.nodes[id].kind { children } else { &[] }
    }

    pub fn draw_list(
        &self,
        anim: Option<&Anim>,
        t: f32,
        with_fx: bool,
        to_px: &dyn Fn([f32; 2]) -> [f32; 2],
    ) -> (Vec<DrawLayer<'_>>, Pose) {
        let fx_anim = anim.and_then(|a| self.drive_effect_anim(a, t));
        let anim = fx_anim.as_ref().or(anim);
        let pose = self.eval_pose(anim, t);
        let _rs = self.rest_scope();
        if !self.ext.frozen.load(std::sync::atomic::Ordering::Relaxed) {
            DRAWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let mut out = Vec::new();
        fn go<'a>(
            d: &'a Doc,
            ids: &[Id],
            pose: &Pose,
            anim: Option<&Anim>,
            t: f32,
            fx: bool,
            to_px: &dyn Fn([f32; 2]) -> [f32; 2],
            out: &mut Vec<DrawLayer<'a>>,
            base: f32,
        ) {
            for &id in ids {
                if pose.nodes[id].hidden {
                    continue;
                }
                match &d.nodes[id].kind {
                    Kind::Group { children } => {
                        let gp = d.ext.groups.get(&id).copied().unwrap_or_default();
                        let ea = pose.nodes[id].eff_alpha;
                        if gp.isolated
                            && ea > 1e-6
                            && (gp.blend() != Blend::Normal || (ea / base - 1.0).abs() > 1e-4 || d.needs_isolation(children))
                        {
                            let start = out.len();
                            go(d, children, pose, anim, t, fx, to_px, out, ea);
                            if out.len() > start {
                                let (color, geo) = (out[start].color, out[start].geo);
                                let mk = |grp, opacity, blend| DrawLayer {
                                    shade: [0.0; 4],
                                    grp,
                                    color,
                                    geo,
                                    positions: vec![],
                                    src: [0.0; 4],
                                    opacity,
                                    blend,
                                    tint: [1.0; 3],
                                    tint_as_colour: false,
                                    masks: vec![],
                                    clip: None,
                                    rt_masks: vec![],
                                    fx: None,
                                };
                                out.insert(start, mk(GRP_BEGIN, ea / base, gp.blend()));
                                out.push(mk(GRP_END, 1.0, Blend::Normal));
                            }
                        } else {
                            go(d, children, pose, anim, t, fx, to_px, out, base)
                        }
                    }
                    Kind::Layer(l) => {
                        if d.fx.is_effect(id) {
                            if let Some(p) = d.fx.effect_pass(id, anim, t).filter(|_| fx || anim.is_none()) {
                                out.push(DrawLayer {
                                    shade: [0.0; 4],
                                    grp: 0,
                                    color: &l.color,
                                    geo: &l.geo,
                                    positions: vec![],
                                    src: l.src,
                                    opacity: pose.nodes[id].eff_alpha / base,
                                    blend: l.blend,
                                    tint: [1.0; 3],
                                    tint_as_colour: false,
                                    masks: vec![],
                                    clip: None,
                                    rt_masks: d.ext.rt_masks_stage(d, id, pose, to_px),
                                    fx: Some(p),
                                });
                            }
                            continue;
                        }
                        let def = d.deform(id, anim, t, pose, fx);
                        let ldrv = d.drive_eval_node(id, anim, t);
                        if ldrv.has_liquid(id) {
                            d.ext.prepare_liquid_driven(l, id, fx, t, &ldrv);
                        } else {
                            d.ext.prepare_liquid(l, id, fx, t);
                        }
                        let positions: Vec<[f32; 2]> = def.world.iter().map(|p| to_px(*p)).collect();
                        let rt_masks = d.ext.rt_masks(d, id, pose, to_px, &positions);
                        let clip = l.clip.and_then(|c| d.layer(c).map(|b| (&b.color, b.src)));
                        let mut tint = l.tint;
                        if let Some((c, a)) = def.tint {
                            for k in 0..3 {
                                tint[k] *= 1.0 + (c[k] - 1.0) * a;
                            }
                        }
                        out.push(DrawLayer {
                            shade: l.mesh.shade.uniform(),
                            grp: 0,
                            color: &l.color,
                            geo: &l.geo,
                            positions,
                            src: l.src,
                            opacity: def.alpha / base,
                            blend: l.blend,
                            tint,
                            tint_as_colour: false,
                            masks: l.masks.iter().map(|m| &**m).collect(),
                            clip,
                            rt_masks,
                            fx: d.fx.layer_pass(id, anim, t).filter(|_| fx || anim.is_none()),
                        });
                    }
                }
            }
        }
        go(self, &self.roots, &pose, anim, t, with_fx, to_px, &mut out, 1.0);
        (out, pose)
    }
    fn needs_isolation(&self, ids: &[Id]) -> bool {
        ids.iter().any(|&id| match &self.nodes[id].kind {
            Kind::Layer(l) => l.blend != Blend::Normal || self.fx.is_effect(id),
            Kind::Group { children } => {
                self.ext.groups.get(&id).is_some_and(|g| g.isolated && g.blend() != Blend::Normal) || self.needs_isolation(children)
            }
        })
    }
    pub fn set_grid(&mut self, g: &Gpu, id: Id, cols: u32, rows: u32) {
        if let Some(l) = self.layer_mut(id) {
            let m = &l.mesh;
            l.mesh = Mesh {
                cols: cols.clamp(1, 120),
                rows: rows.clamp(1, 120),
                tight: false,
                detail: m.detail,
                density: m.density,
                margin: m.margin,
                shade: m.shade,
                ..Default::default()
            };
            l.rebuild_geo(g);
            l.bind = None;
        }
        for a in &mut self.anims {
            if let Some(t) = a.nodes.get_mut(&id) {
                t.ffd.clear();
            }
        }
    }
    pub fn set_contour(&mut self, g: &Gpu, id: Id, detail: f32, density: f32, margin: f32) -> anyhow::Result<(usize, usize)> {
        self.set_contour_sharp(g, id, detail, density, margin, 2.0)
    }
    pub fn set_contour_sharp(
        &mut self,
        g: &Gpu,
        id: Id,
        detail: f32,
        density: f32,
        margin: f32,
        sharp: f32,
    ) -> anyhow::Result<(usize, usize)> {
        let Some(l) = self.layer(id) else { anyhow::bail!("not a layer") };
        let px = g.read_tex(&l.color, 4);
        let alpha: Vec<u8> = px.chunks_exact(4).map(|p| p[3]).collect();
        self.set_contour_alpha(g, id, &alpha, detail, density, margin, sharp)
    }
    pub fn set_contour_alpha(
        &mut self,
        g: &Gpu,
        id: Id,
        alpha: &[u8],
        detail: f32,
        density: f32,
        margin: f32,
        sharp: f32,
    ) -> anyhow::Result<(usize, usize)> {
        let Some(l) = self.layer(id) else { anyhow::bail!("not a layer") };
        let (w, h, pv) = (l.w as usize, l.h as usize, l.pivot);
        if alpha.len() < w * h {
            anyhow::bail!("pixel size mismatch");
        }
        let mg = crate::gfx::rig2d::rig::meshgen::generate(alpha, w, h, &meshgen::Params { detail, density, margin });
        if mg.tris.is_empty() {
            anyhow::bail!("the layer has no visible pixels to fit a contour to");
        }
        let (x0, y1) = (-pv[0] * w as f32, (1.0 - pv[1]) * h as f32);
        let rest: Vec<f32> = mg.pts.iter().flat_map(|p| [x0 + p[0], y1 - p[1]]).collect();
        let counts = (mg.pts.len(), mg.tris.len() / 3);
        let bound: Option<Vec<u32>> = l.bind.as_ref().map(|b| b.bones.clone());
        if let Some(l) = self.layer_mut(id) {
            l.mesh = Mesh {
                cols: l.mesh.cols.max(1),
                rows: l.mesh.rows.max(1),
                off: vec![],
                tight: true,
                contour: true,
                rest,
                tris: mg.tris,
                detail,
                density,
                margin,
                shade: l.mesh.shade,
                ..Default::default()
            };
            l.rebuild_geo(g);
            l.bind = None;
        }
        for a in &mut self.anims {
            if let Some(t) = a.nodes.get_mut(&id) {
                t.ffd.clear();
            }
        }
        if let Some(b) = bound {
            self.auto_bind(id, &b, sharp);
        }
        Ok(counts)
    }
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
        all.1.push(Kept { id, tex: l.color.tex.clone(), view: l.color.view.clone(), pick });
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
    #[serde(default)]
    ext: crate::gfx::rig2d::ext::Ext,
    #[serde(default)]
    fx: crate::screenfx::rigdoc::FxDoc,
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
            ext: crate::gfx::rig2d::ext::Ext {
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
                src_keys: self.ext.src_keys.clone(),
                src_skip: self.ext.src_skip.clone(),
                ..Default::default()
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
        self.fx = st.fx;
        let (pt, fz, drawn) =
            (self.ext.preview_t, self.ext.frozen.load(std::sync::atomic::Ordering::Relaxed), std::mem::take(&mut self.ext.text_drawn));
        self.ext = st.ext;
        self.ext.preview_t = pt;
        self.ext.frozen.store(fz, std::sync::atomic::Ordering::Relaxed);
        self.ext.text_drawn = drawn;
        self.fix_procedural(g);
        self.fix_texts(g);
        for id in self.ext.liquids.keys().copied().collect::<Vec<_>>() {
            self.update_src(id);
        }
        bump_rev();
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

impl Doc {
    pub fn project_json(&self, masks_out: &mut Vec<Arc<GpuMask>>) -> String {
        let mut layers = HashMap::new();
        let mut meta = Vec::new();
        for (id, n) in self.nodes.iter().enumerate() {
            if let Kind::Layer(l) = &n.kind {
                let mut ix = vec![];
                for m in &l.masks {
                    let pos = masks_out.iter().position(|x| Arc::ptr_eq(x, m)).unwrap_or_else(|| {
                        masks_out.push(m.clone());
                        masks_out.len() - 1
                    });
                    ix.push(pos);
                }
                layers.insert(id, LayerMeta { src: l.src, masks: ix });
            }
        }
        for m in masks_out.iter() {
            meta.push(MaskMeta { x: m.x, y: m.y, w: m.tex.w, h: m.tex.h, init: m.init });
        }
        let state = serde_json::to_value(self.state(false)).unwrap_or_default();
        serde_json::to_string(&Project { width: self.width, height: self.height, notes: self.notes.clone(), state, layers, masks: meta })
            .unwrap_or_default()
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
#[path = "../../../tests/unit/gfx/rig2d/doc/tests.rs"]
mod tests;
