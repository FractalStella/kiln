use crate::gfx::rig2d::masks::Follow;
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
    pub(crate) pictures: super::state::Pictures,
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
    /// The first of "anim1", "anim2"… that no clip has.
    pub fn free_clip_name(&self) -> String {
        crate::util::text::free_name(1, |n| format!("anim{n}"), |name| self.anims.iter().any(|a| a.name == name))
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
                                    smooth: false,
                                    correct: None,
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
                                    smooth: false,
                                    correct: None,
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
                            smooth: false,
                            correct: None,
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
    /// Moves the point a layer turns around, given as a part of its width and height, and leaves the picture where it is.
    pub fn set_pivot(&mut self, id: Id, to: [f32; 2]) -> Result<(), &'static str> {
        if self.anims.iter().any(|a| a.nodes.get(&id).is_some_and(|t| t.animates_trs())) {
            return Err("Move the pivot before animating this layer (it has keys)");
        }
        let rest = self.eval_pose(None, 0.0);
        let Some(l) = self.layer_mut(id) else { return Ok(()) };
        let by = [(to[0] - l.pivot[0]) * l.w as f32, (to[1] - l.pivot[1]) * l.h as f32];
        l.pivot = to;
        // A mesh around the outline is measured from the pivot; a grid is worked out from it. Neither moves on the canvas,
        // so the skin stays as it is.
        l.mesh.rest.chunks_exact_mut(2).for_each(|p| (p[0], p[1]) = (p[0] - by[0], p[1] - by[1]));
        l.rebuild_cpu();
        let (now, xf) = (&rest.nodes[id], &mut self.nodes[id].xf);
        let world = apply(&now.world, by[0], by[1]);
        [xf.x, xf.y] = apply(&inv(&now.parent_world), world[0], world[1]);
        // What is measured from the pivot too: masks that follow the layer, bends of it and holes in it.
        let there = trs(by[0], by[1], 0.0, 1.0, 1.0);
        for m in self.ext.masks.iter_mut().filter(|m| m.follow == Follow::Node(id)) {
            m.follow_ref = mul(&m.follow_ref, &there);
        }
        let back = |p: &mut [f32; 2]| *p = [p[0] - by[0], p[1] - by[1]];
        for b in &mut self.ext.bends {
            if b.target == id {
                back(&mut b.lo);
            }
            if let Some(p) = b.portal.as_mut().filter(|p| p.anchor == Some(id) && p.anchor_bone.is_none()) {
                back(&mut p.lc);
            }
        }
        Ok(())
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
