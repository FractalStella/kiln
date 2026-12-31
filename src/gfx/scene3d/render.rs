//! What the shared renderer of the 3D views needs to know about a `BuildScene`.
use super::{emesh::Edge, helpers::*, matmore::MapKind, model::*, sel::*};
pub use crate::gfx::gfx3d::{
    render::{Hover, PickKind, lin3, srgb_of, take_warnings},
    view::{SHADINGS, ViewOpts, ViewUi, look_ui, shown_ui},
};
use crate::{
    gfx::gfx3d::{
        camera::Cam,
        render::{self as shared3d, Cage, Cages, Element, FogBox, Frame, Group, Lamp, Marks, Scene, SkinVertex, Surface, Vertex, hash64},
    },
    gpu::Gpu,
    modules::{Shared, SharedTex},
};
use eframe::{egui, egui_wgpu};
use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    ops::{Deref, DerefMut},
};

pub struct FrameParams<'a> {
    pub scene: &'a BuildScene,
    pub shared: &'a Shared,
    pub cam: &'a Cam,
    pub px: (u32, u32),
    pub view: &'a ViewOpts,
    pub sel: &'a Sel,
    pub work_y: f32,
    pub hover: Hover,
    pub transient: &'a HelperGeo,
    /// Objects this view leaves out (Isolate).
    pub aside: Option<&'a HashSet<ObjId>>,
}

/// The shared renderer, told about scenes the way Level and Model have them.
pub struct Renderer(shared3d::Renderer);
impl Deref for Renderer {
    type Target = shared3d::Renderer;
    fn deref(&self) -> &shared3d::Renderer {
        &self.0
    }
}
impl DerefMut for Renderer {
    fn deref_mut(&mut self) -> &mut shared3d::Renderer {
        &mut self.0
    }
}
impl Renderer {
    pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Renderer {
        Renderer(shared3d::Renderer::new(gpu, rs))
    }
    pub fn render(&mut self, fp: &FrameParams) -> Option<egui::TextureId> {
        let scene = SceneView::new(fp);
        self.0.render(&Frame {
            scene: &scene,
            cam: fp.cam,
            px: fp.px,
            view: fp.view,
            work_y: fp.work_y,
            hover: fp.hover,
            transient: fp.transient,
        })
    }
    pub fn pick_element(
        &mut self,
        scene: &BuildScene,
        obj: ObjId,
        kind: PickKind,
        cam: &Cam,
        px: (u32, u32),
        cursor: Vec2,
        rad: f32,
        xray: bool,
    ) -> Option<u32> {
        let i = scene.idx(obj).filter(|i| scene.objects[*i].is_mesh() && scene.objects[*i].mesh.has_geometry())?;
        self.0.pick_element(scene, i, scene.world_of(obj), kind, cam, px, cursor, rad, xray)
    }
    pub fn box_select(&mut self, scene: &BuildScene, obj: ObjId, cam: &Cam, px: (u32, u32), rect_px: [f32; 4]) -> Vec<bool> {
        let Some(i) = scene.idx(obj) else { return vec![] };
        self.0.box_select(scene, i, scene.world_of(obj), cam, px, rect_px)
    }
    pub fn box_select_objects(&mut self, scene: &BuildScene, cam: &Cam, px: (u32, u32), rect_px: [f32; 4], xray: bool) -> Vec<bool> {
        let ids: Vec<ObjId> = scene.objects.iter().map(|o| o.id).collect();
        self.0.box_select_objects(&ids, cam, px, rect_px, xray)
    }
}

impl Cages for BuildScene {
    fn cage_id(&self, i: usize) -> u32 {
        self.objects[i].id
    }
    fn cage_key(&self, i: usize) -> u64 {
        self.objects[i].rev
    }
    fn cage_shape(&self, i: usize) -> u64 {
        let m = &*self.objects[i].mesh;
        let mut h = m.verts.len() as u64;
        for f in &m.faces {
            hash64(&mut h, f.v.len() as u64 + ((f.hidden as u64) << 40));
            for &v in &f.v {
                hash64(&mut h, v as u64);
            }
        }
        for w in &m.wires {
            hash64(&mut h, ((w[0] as u64) << 32) | w[1] as u64 | (1 << 63));
        }
        h
    }
    fn cage_points(&self, i: usize) -> Vec<[f32; 4]> {
        let m = &*self.objects[i].mesh;
        let gone = super::model_ops::hidden_only(m);
        let place = |(i, p): (usize, &[f32; 3])| {
            if gone.contains(&(i as u32)) { [f32::MAX, f32::MAX, f32::MAX, 0.0] } else { [p[0], p[1], p[2], 0.0] }
        };
        m.verts.iter().enumerate().map(place).collect()
    }
    fn cage_point(&self, i: usize, point: u32) -> Option<Vec3> {
        self.objects[i].mesh.verts.get(point as usize).copied().map(Vec3::from)
    }
    fn cage(&self, i: usize) -> Cage {
        let m = &*self.objects[i].mesh;
        let et = super::emesh::EdgeTable::build(m);
        let lost = |pair: &[u32; 2]| {
            m.faces.get(pair[0] as usize).is_some_and(|f| f.hidden)
                && (pair[1] == u32::MAX || m.faces.get(pair[1] as usize).is_some_and(|f| f.hidden))
        };
        let mut hidden: Vec<bool> = et.faces.iter().map(lost).collect();
        let mut edges = et.edges;
        edges.extend(m.wire_edges());
        hidden.resize(edges.len(), false);
        let triangles = m.visible_triangles().into_iter().map(|(f, a, b, c)| [a, b, c, f]).collect();
        Cage { edges, hidden, triangles, faces: m.faces.len() }
    }
}

/// A scene as one view shows it: with the selection, without what is set aside.
struct SceneView<'a> {
    fp: &'a FrameParams<'a>,
    worlds: Vec<Mat4>,
    materials: Vec<shared3d::material::Material>,
    /// The size of each material's picture, for textures that lie on faces by themselves, and a sum of them all.
    sizes: (HashMap<MatId, (u32, u32)>, u64),
    edited: Option<usize>,
}
impl<'a> SceneView<'a> {
    fn new(fp: &'a FrameParams<'a>) -> SceneView<'a> {
        let (scene, sel) = (fp.scene, fp.sel);
        let mut sizes = (HashMap::new(), 0u64);
        for m in &scene.materials {
            if let Some(t) = m.tex.and_then(|t| fp.shared.texture(t)) {
                sizes.0.insert(m.id, (t.w, t.h));
                hash64(&mut sizes.1, m.id as u64);
                hash64(&mut sizes.1, (t.w as u64) << 32 | t.h as u64);
            }
        }
        let edited = sel
            .active()
            .filter(|_| sel.mode != Mode::Object)
            .and_then(|id| scene.idx(id))
            .filter(|i| scene.objects[*i].is_mesh() && scene.objects[*i].mesh.has_geometry());
        SceneView { fp, worlds: scene.world_matrices(), materials: scene.materials.iter().map(drawn).collect(), sizes, edited }
    }
    fn object(&self, i: usize) -> &'a Object {
        &self.fp.scene.objects[i]
    }
}
fn drawn(m: &Material) -> shared3d::material::Material {
    shared3d::material::Material {
        id: m.id,
        texture: m.tex,
        normal: m.normal_map().map(|t| (t, m.normal_strength())),
        maps: {
            use shared3d::material::{HEIGHT, METAL, OCCLUSION, ROUGHNESS};
            let mut maps = [None; 4];
            for kind in MapKind::ALL {
                let place = match kind {
                    MapKind::Roughness => ROUGHNESS,
                    MapKind::Metal => METAL,
                    MapKind::Occlusion => OCCLUSION,
                    MapKind::Height => HEIGHT,
                };
                maps[place] = m.map(kind);
            }
            maps
        },
        packed: None,
        color: m.color,
        alpha: m.alpha,
        cutoff: m.cutoff,
        double_sided: m.double_sided,
        unlit: m.unlit,
        emissive: m.emissive,
        emissive_strength: m.emissive_strength,
        roughness: m.roughness,
        metallic: m.metallic,
        coat: m.coat,
        shader: m.shader_id.clone(),
    }
}
impl Cages for SceneView<'_> {
    fn cage_id(&self, i: usize) -> u32 {
        self.fp.scene.cage_id(i)
    }
    fn cage_key(&self, i: usize) -> u64 {
        self.fp.scene.cage_key(i)
    }
    fn cage_shape(&self, i: usize) -> u64 {
        self.fp.scene.cage_shape(i)
    }
    fn cage_points(&self, i: usize) -> Vec<[f32; 4]> {
        self.fp.scene.cage_points(i)
    }
    fn cage_point(&self, i: usize, point: u32) -> Option<Vec3> {
        self.fp.scene.cage_point(i, point)
    }
    fn cage(&self, i: usize) -> Cage {
        self.fp.scene.cage(i)
    }
}
impl Scene for SceneView<'_> {
    fn count(&self) -> usize {
        self.fp.scene.objects.len()
    }
    fn id(&self, i: usize) -> u32 {
        self.object(i).id
    }
    fn name(&self, i: usize) -> &str {
        &self.object(i).name
    }
    fn revision(&self) -> (u64, u64) {
        (self.fp.scene.sgen, self.fp.scene.xgen)
    }
    fn worlds(&self) -> &[Mat4] {
        &self.worlds
    }
    fn shown(&self) -> Vec<bool> {
        self.fp.scene.visible_except(self.fp.aside)
    }
    fn shown_key(&self) -> u64 {
        let Some(aside) = self.fp.aside else { return 0 };
        let mut ids: Vec<ObjId> = aside.iter().copied().collect();
        ids.sort_unstable();
        let mut h = 1;
        ids.into_iter().for_each(|id| hash64(&mut h, id as u64 + 1));
        h
    }
    fn surface_key(&self, i: usize) -> Option<u64> {
        let (o, scene) = (self.object(i), self.fp.scene);
        if !o.is_mesh() || o.mesh.faces.is_empty() {
            return None;
        }
        let edited = self.edited == Some(i);
        let mut h = 0xcbf29ce484222325u64;
        if o.mesh.faces.iter().any(|f| f.tx.world && f.tx.auto) {
            for x in self.worlds[i].to_cols_array() {
                hash64(&mut h, x.to_bits() as u64);
            }
        }
        for x in o.scl {
            hash64(&mut h, x.to_bits() as u64);
        }
        for x in [
            o.rev,
            scene.texel.to_bits() as u64,
            self.sizes.1,
            u64::from(self.fp.view.colors_on),
            morph_sig(o),
            o.valid_skin().filter(|_| !edited).map_or(0, |s| (s.joints.len() as u64) << 1 | 1),
            super::modifiers::sig(o, false, edited),
        ] {
            hash64(&mut h, x);
        }
        Some(h)
    }
    fn surface(&self, i: usize) -> Surface {
        let edited = self.edited == Some(i);
        let shown = super::modifiers::shown(self.object(i), false, edited);
        let o = &*shown;
        let size = |m: Option<u32>| m.and_then(|m| self.sizes.0.get(&m).copied()).unwrap_or((64, 64));
        let (vertices, groups) = build_vertices(o, self.fp.scene.texel, &size, self.fp.view.colors_on, &self.worlds[i]);
        let skin = o.valid_skin().filter(|_| !edited).map(|s| shared3d::Skin {
            joints: s.joints.len(),
            vertices: corner_sources(o)
                .into_iter()
                .map(|v| SkinVertex { joints: s.j[v as usize].map(|x| x as u32), weights: s.w[v as usize] })
                .collect(),
        });
        Surface { vertices, groups, skin }
    }
    fn solid(&self, i: usize) -> bool {
        let o = self.object(i);
        o.is_mesh() && o.collision.role() != 2 && o.fog.is_none() && !o.cutter
    }
    fn pose(&self, i: usize, worlds: &[Mat4]) -> Option<Vec<Mat4>> {
        self.fp.scene.skin_matrices(i, worlds)
    }
    fn materials(&self) -> &[shared3d::material::Material] {
        &self.materials
    }
    fn texture(&self, id: u32) -> Option<&SharedTex> {
        self.fp.shared.texture(id)
    }
    fn environment(&self) -> &Env {
        &self.fp.scene.env
    }
    fn grid(&self) -> f32 {
        self.fp.scene.grid
    }
    fn lamps(&self, worlds: &[Mat4], shown: &[bool], most: usize) -> Vec<Lamp> {
        let lights = self.fp.scene.objects.iter().enumerate().filter(|(i, o)| o.kind == ObjKind::Light && shown[*i]);
        lights
            .take(most)
            .map(|(i, o)| {
                let l = o.light.clone().unwrap_or_default();
                Lamp {
                    at: worlds[i].transform_point3(Vec3::ZERO),
                    facing: worlds[i].transform_vector3(-Vec3::Z).normalize_or_zero(),
                    color: l.color,
                    energy: l.energy,
                    range: l.range,
                    angle: l.angle,
                    spot: l.kind == LightKind::Spot,
                }
            })
            .collect()
    }
    fn fog_boxes(&self, worlds: &[Mat4], shown: &[bool], most: usize) -> Vec<FogBox> {
        let volumes = self.fp.scene.objects.iter().enumerate().filter_map(|(i, o)| Some((i, o, o.fog.as_ref()?)));
        volumes
            .filter(|(i, o, _)| shown.get(*i).copied().unwrap_or(false) && !o.mesh.verts.is_empty())
            .take(most)
            .map(|(i, o, w)| {
                let (mn, mx) = BuildScene::local_bounds(o);
                let size = (mx - mn).max(Vec3::splat(0.001));
                FogBox {
                    place: worlds[i] * Mat4::from_translation((mn + mx) * 0.5) * Mat4::from_scale(size),
                    color: w.color,
                    density: w.density,
                    emission: w.emission,
                    kind: w.kind(),
                    height_falloff: w.height_falloff,
                    edge: w.edge,
                    height: worlds[i].w_axis.y,
                }
            })
            .collect()
    }
    fn selection_key(&self) -> u64 {
        let mut h = self.fp.sel.rev;
        hash64(&mut h, self.fp.sel.mode as u64);
        h
    }
    fn outlines(&self, shown: &[bool]) -> Vec<(usize, Vec<[[f32; 3]; 2]>)> {
        if self.fp.sel.mode != Mode::Object {
            return vec![];
        }
        let picked: Vec<usize> = self.fp.sel.objs.iter().filter_map(|id| self.fp.scene.idx(*id)).collect();
        picked
            .into_par_iter()
            .filter(|&i| self.object(i).is_mesh() && !self.object(i).mesh.faces.is_empty() && shown.get(i).copied().unwrap_or(false))
            .map(|i| {
                let d = super::modifiers::shown(self.object(i), false, false);
                let edges = super::emesh::EdgeTable::build(&d.mesh).edges;
                (i, edges.iter().map(|e| [d.mesh.verts[e.0 as usize], d.mesh.verts[e.1 as usize]]).collect())
            })
            .collect()
    }
    fn active(&self) -> Option<usize> {
        self.fp.sel.active().and_then(|id| self.fp.scene.idx(id))
    }
    fn helpers(&self, worlds: &[Mat4], shown: &[bool], colliders: bool) -> HelperGeo {
        let selected: HashSet<ObjId> = self.fp.sel.objs.iter().copied().collect();
        build_helpers(self.fp.scene, worlds, shown, &selected, colliders)
    }
    fn edited(&self) -> Option<(usize, Element)> {
        let element = match self.fp.sel.mode {
            Mode::Edge => Element::Edge,
            Mode::Face => Element::Face,
            _ => Element::Point,
        };
        self.edited.map(|i| (i, element))
    }
    fn marks(&self) -> Marks {
        let (Some(i), sel) = (self.edited, self.fp.sel) else { return Marks::default() };
        let m = &*self.object(i).mesh;
        let edges: HashSet<Edge> = match sel.mode {
            Mode::Edge => sel.edges.clone(),
            Mode::Face => super::emesh::edges_of_faces(m, &sel.faces),
            _ => HashSet::new(),
        };
        let faces = if sel.mode == Mode::Face { sel.faces.clone() } else { HashSet::new() };
        Marks { points: sel.sel_verts(m), edges, faces }
    }
}

fn morph_sig(o: &Object) -> u64 {
    let mut h = 0u64;
    for (i, m) in o.morphs.iter().enumerate() {
        if m.weight != 0.0 && m.verts.len() == o.mesh.verts.len() {
            hash64(&mut h, i as u64 + 1);
            hash64(&mut h, m.weight.to_bits() as u64);
        }
    }
    h
}
fn morphed(o: &Object) -> Option<Vec<[f32; 3]>> {
    let m = &*o.mesh;
    let act: Vec<&Morph> = o.active_morphs().collect();
    if act.is_empty() {
        return None;
    }
    Some(
        m.verts
            .par_iter()
            .enumerate()
            .map(|(i, b)| {
                let mut p = *b;
                for k in &act {
                    for c in 0..3 {
                        p[c] += k.weight * (k.verts[i][c] - b[c]);
                    }
                }
                p
            })
            .collect(),
    )
}
fn corner_sources(o: &Object) -> Vec<u32> {
    let m = &*o.mesh;
    let mut order: Vec<u32> = (0..m.faces.len() as u32).collect();
    order.par_sort_by_key(|&f| m.faces[f as usize].m.map(|x| x as i64).unwrap_or(-1));
    let mut out = Vec::new();
    for &fi in &order {
        let f = &m.faces[fi as usize];
        for i in 1..f.v.len().saturating_sub(1) {
            out.push(f.v[0]);
            out.push(f.v[i]);
            out.push(f.v[i + 1]);
        }
    }
    out
}
fn newell(verts: &[[f32; 3]], f: &super::emesh::Face) -> [f32; 3] {
    let mut n = Vec3::ZERO;
    let l = f.v.len();
    for i in 0..l {
        let (a, b) = (Vec3::from(verts[f.v[i] as usize]), Vec3::from(verts[f.v[(i + 1) % l] as usize]));
        n += Vec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
    }
    n.try_normalize().unwrap_or(Vec3::Y).to_array()
}
fn build_vertices(
    o: &Object,
    texel: f32,
    size_fn: &(dyn Fn(Option<u32>) -> (u32, u32) + Sync),
    colors: bool,
    world: &Mat4,
) -> (Vec<Vertex>, Vec<Group>) {
    let m = &*o.mesh;
    let mut order: Vec<u32> = (0..m.faces.len() as u32).collect();
    order.par_sort_by_key(|&f| m.faces[f as usize].m.map(|x| x as i64).unwrap_or(-1));
    let counts: Vec<usize> = order
        .iter()
        .map(|&f| {
            let f = &m.faces[f as usize];
            if f.hidden { 0 } else { f.v.len().saturating_sub(2) * 3 }
        })
        .collect();
    let total: usize = counts.iter().sum();
    let mut groups: Vec<Group> = vec![];
    let mut at = 0usize;
    for (k, &f) in order.iter().enumerate() {
        let mt = m.faces[f as usize].m;
        if groups.last().map(|g| g.material != mt).unwrap_or(true) {
            groups.push(Group { material: mt, start: at as u32, count: 0 });
        }
        groups.last_mut().unwrap().count += counts[k] as u32;
        at += counts[k];
    }
    let disp = morphed(o);
    let mut verts: Vec<Vertex> = vec![bytemuck::Zeroable::zeroed(); total];
    let sm =
        if o.smooth { Some(super::emesh::SmoothNormals::with_cos(disp.as_deref().unwrap_or(&m.verts), m, o.smooth_cos)) } else { None };
    let mut slices: Vec<&mut [Vertex]> = Vec::with_capacity(order.len());
    let mut rest: &mut [Vertex] = &mut verts;
    for &c in &counts {
        let (a, b) = rest.split_at_mut(c);
        slices.push(a);
        rest = b;
    }
    slices.par_iter_mut().zip(order.par_iter()).for_each(|(out, &fi)| {
        if out.is_empty() {
            return;
        }
        let f = &m.faces[fi as usize];
        let n = match &disp {
            Some(d) => newell(d, f),
            None => f.normal_for(m),
        };
        let uv = if f.tx.auto {
            let (w, h) = size_fn(f.m);
            super::emesh::project_face_w(m, f, o.scl, Some(world), w, h, texel)
        } else {
            f.uv.clone()
        };
        let corner = |c: usize| {
            let p = match &disp {
                Some(d) => d[f.v[c] as usize],
                None => m.verts[f.v[c] as usize],
            };
            let n = match &sm {
                Some(sn) => sn.corner(fi as usize, f.v[c], n),
                None => n,
            };
            let col = if colors { f.c.as_ref().map(|c2| c2[c]).unwrap_or([1.0; 3]) } else { [1.0; 3] };
            Vertex {
                pos: p,
                nrm: n,
                uv: {
                    let u = uv.get(c).copied().unwrap_or([0.0; 2]);
                    [u[0], 1.0 - u[1]]
                },
                col,
            }
        };
        for i in 1..f.v.len() - 1 {
            let k = (i - 1) * 3;
            out[k] = corner(0);
            out[k + 1] = corner(i);
            out[k + 2] = corner(i + 1);
        }
    });
    (verts, groups)
}
trait FaceNormal {
    fn normal_for(&self, m: &super::emesh::EMesh) -> [f32; 3];
}
impl FaceNormal for super::emesh::Face {
    fn normal_for(&self, m: &super::emesh::EMesh) -> [f32; 3] {
        m.face_normal(self).to_array()
    }
}
