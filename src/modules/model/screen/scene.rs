//! The scene as the shared renderer and picker want to see it (`gfx3d::render::Scene`, `gfx3d::pick::Bodies`).
use super::paintings::{Paintings, Shows};
use crate::{
    gfx::{
        gfx3d::{
            cast::Tri,
            environment::Env,
            lines::{HOT, HelperGeo, line},
            mesh::{
                Edge, Mesh,
                choice::Choice,
                layers::{COLOUR, FACE_SET, MASK, MATERIAL, Role, UV},
            },
            pick::{Bodies, MeshBvh, Shape},
            render::{
                Cage, Cages, Element, FogBox, Group, Lamp, Marks, Scene, Surface, Touched, Vertex, hash64,
                material::{AlphaMode, Material},
            },
        },
        picture::maps::Map,
    },
    modules::{
        SharedTex,
        model::doc::{
            self, Id, Kind, NO_MATERIAL,
            collision::Collision,
            flat::uv_maps,
            steps::Results,
            work::{Mode, State},
        },
    },
};
use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;

/// Half the length of the lines that show an empty, in metres.
const EMPTY: f32 = 0.25;
const WIRE: [f32; 4] = [0.62, 0.64, 0.68, 1.0];
/// The colour of what the game bumps into, that of a zone everywhere in Kiln.
fn bump() -> [f32; 4] {
    crate::theme::Thing::Zone.colour().to_array().map(|v| f32::from(v) / 255.0)
}

/// How the surfaces look, as chosen in the bar.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Look {
    /// Only the edges, so that everything behind shows too.
    Wire,
    /// Plain clay, to judge the shape.
    #[default]
    Solid,
    /// The materials, in an even light.
    Material,
    /// The materials, in a sun and sky as in a game.
    Lit,
}
impl Look {
    /// Those that show paint, with their icons.
    pub const PAINTED: [(Look, &'static str, &'static str, &'static str); 2] =
        [(Look::Material, "swatches", "Material", "The materials in an even light"), (Look::Lit, "light", "Lit", "As the game lights it")];
    pub const ALL: [(Look, &'static str, &'static str); 4] = [
        (Look::Wire, "Wire", "Only the edges"),
        (Look::Solid, "Solid", "Plain clay, to judge the shape"),
        (Look::Material, "Material", "The materials, in an even light"),
        (Look::Lit, "Lit", "The materials, in a sun and sky as in a game"),
    ];
}

pub struct Seen<'a> {
    state: &'a State,
    look: Look,
    env: &'a Env,
    paintings: &'a Paintings,
    results: &'a Results,
    /// Changes with what is selected.
    marks_key: u64,
    /// Changes with anything but a move.
    structure: u64,
    worlds: Vec<Mat4>,
    materials: Vec<Material>,
    /// What is selected or edited does not show, so nothing lies over the paint.
    is_plain: bool,
}

/// Which UV map of an object's mesh is worked on, counted from the first.
fn map_number(state: &State, o: &doc::Object) -> u64 {
    let Kind::Mesh(mesh) = o.kind else { return 0 };
    let Some(body) = state.doc.body(mesh) else { return 0 };
    let now = state.uv_map(mesh);
    uv_maps(&body.mesh).iter().position(|name| *name == now).unwrap_or_default() as u64
}
impl<'a> Seen<'a> {
    pub fn new(state: &'a State, look: Look, env: &'a Env, paintings: &'a Paintings, results: &'a Results, marks_key: u64) -> Seen<'a> {
        let doc = &state.doc;
        let drawn = |m: &doc::Material| drawn(m, look, paintings);
        let mut structure = look as u64 + 1;
        hash64(&mut structure, paintings.shows.number());
        for o in doc.objects() {
            let mesh = results.body_of(doc, o.id).map_or(0, |b| b.key());
            for x in [o.id as u64, o.parent.map_or(0, |p| p as u64 + 1), u64::from(state.is_shown(o.id)), mesh, map_number(state, o)] {
                hash64(&mut structure, x);
            }
        }
        let materials = std::iter::once(drawn(&doc::Material { id: NO_MATERIAL, double_sided: true, ..Default::default() }))
            .chain(doc.materials.iter().map(drawn))
            // A picture is the material of its own sheet.
            .chain(doc.pictures().map(|(id, _)| Material {
                alpha: AlphaMode::Blend,
                double_sided: true,
                unlit: true,
                ..Material::new(id, Some(id))
            }))
            .collect();
        Seen { state, look, env, paintings, results, marks_key, structure, worlds: doc.worlds(), materials, is_plain: false }
    }
    pub fn plain(self, is_plain: bool) -> Seen<'a> {
        Seen { is_plain, ..self }
    }
    /// The mesh as it is edited, without its modifiers.
    fn body(&self, i: usize) -> Option<&'a doc::Body> {
        match self.state.doc.objects()[i].kind {
            Kind::Mesh(mesh) => self.state.doc.body(mesh),
            Kind::Folder | Kind::Empty | Kind::Picture(_) => None,
        }
    }
    fn mesh(&self, i: usize) -> Option<&'a Mesh> {
        self.body(i).map(|b| &b.mesh)
    }
    /// The mesh with its modifiers done.
    fn whole(&self, i: usize) -> Option<&'a doc::Body> {
        self.results.body_of(&self.state.doc, self.state.doc.objects()[i].id)
    }
    fn index(&self, id: Id) -> Option<usize> {
        self.state.doc.objects().iter().position(|o| o.id == id)
    }
    /// Whether its surface is drawn. What the game never shows has one only while it is edited.
    fn has_faces(&self, i: usize) -> bool {
        let o = &self.state.doc.objects()[i];
        let is_drawn = !o.is_unseen || self.state.edited().is_some_and(|(id, _)| id == o.id);
        is_drawn && self.whole(i).is_some_and(|b| b.mesh.face_count() > 0)
    }
    fn edited_choice(&self) -> Option<(usize, &'a Mesh, &'a Choice)> {
        if self.is_plain {
            return None;
        }
        let (object, mesh) = self.state.edited()?;
        Some((self.index(object)?, &self.state.doc.body(mesh)?.mesh, self.state.choice(mesh)?))
    }
}

/// The colour of everything without its materials: dark enough for a lit side to show its shape.
const CLAY: [f32; 3] = [0.6; 3];

fn drawn(m: &doc::Material, look: Look, paintings: &Paintings) -> Material {
    let plain = Material::new(m.id, None);
    if matches!(look, Look::Wire | Look::Solid) {
        return Material { color: CLAY, double_sided: true, ..plain };
    }
    if paintings.shows != Shows::All {
        return alone(m, paintings, plain);
    }
    let [texture, packed, normal] = m.sheet.map_or([None; 3], |sheet| paintings.pictures_of(sheet));
    let skin = m.sheet.and_then(|sheet| paintings.numbers_of(sheet));
    let (roughness, metallic) = skin.unwrap_or((m.roughness, m.metal));
    Material {
        color: if texture.is_some() { [1.0; 3] } else { m.colour },
        texture,
        packed,
        normal: normal.map(|n| (n, 1.0)),
        alpha: m.alpha,
        cutoff: m.cutoff,
        double_sided: m.double_sided,
        emissive: m.glow,
        emissive_strength: m.glow_strength,
        roughness,
        metallic,
        ..plain
    }
}
/// A material with one of its maps alone, without light.
fn alone(m: &doc::Material, paintings: &Paintings, plain: Material) -> Material {
    let texture = m.sheet.map(|sheet| paintings.flat_of(sheet)).filter(|id| paintings.picture(*id).is_some());
    let grey = |v: f32| [v; 3];
    let (color, alpha) = match paintings.shows {
        Shows::All | Shows::Colour => (m.colour, m.alpha),
        Shows::One(Map::Rough) => (grey(m.roughness), AlphaMode::Opaque),
        Shows::One(Map::Metal) => (grey(m.metal), AlphaMode::Opaque),
        Shows::One(Map::Bumps) => (grey(0.5), AlphaMode::Opaque),
    };
    let color = if texture.is_some() { [1.0; 3] } else { color };
    Material { color, texture, alpha, cutoff: m.cutoff, double_sided: m.double_sided, unlit: true, ..plain }
}
/// The name of the first layer of a kind, which is the one that shows.
fn first(mesh: &Mesh, role: Role) -> Option<&str> {
    mesh.layers().iter().find(|l| l.role == role).map(|l| l.name.as_str())
}
/// The UV map called `map`, or else the first one.
fn map_of<'a>(mesh: &'a Mesh, map: &str) -> Option<&'a [[f32; 2]]> {
    mesh.layer(UV, map).or_else(|| mesh.layer(UV, first(mesh, Role::Uv)?))
}
/// What a sculpted mesh shows besides its surface: the mask darker, and each face set in a tint of its own.
struct Tints<'a> {
    mask: Option<&'a [f32]>,
    sets: Option<&'a [i32]>,
}
/// How dark the mask makes a surface.
const MASKED: f32 = 0.35;
/// How strong the tint of a face set is, and how far round the colours the next one lies.
const TINT: f32 = 0.35;
const NEXT_TINT: f32 = 0.618_034;
impl Tints<'_> {
    fn over(&self, colour: [f32; 3], point: u32, face: u32) -> [f32; 3] {
        let dark = self.mask.map_or(1.0, |mask| 1.0 - (1.0 - MASKED) * mask[point as usize].clamp(0.0, 1.0));
        let set = self.sets.map_or(0, |sets| sets[face as usize]);
        let hue = [0.0, 1.0 / 3.0, 2.0 / 3.0].map(|part| (std::f32::consts::TAU * (set as f32 * NEXT_TINT - part)).cos() * 0.5 + 0.5);
        [0, 1, 2].map(|k| dark * colour[k] * if set == 0 { 1.0 } else { 1.0 - TINT + TINT * hue[k] })
    }
}
/// `map`: the UV map that shows, where the mesh has it.
fn surface(mesh: &Mesh, map: &str, marks: Option<Tints>, material: impl Fn(i32) -> u32) -> Surface {
    let cut = mesh.triangles();
    let normals = mesh.corner_normals();
    let uv = map_of(mesh, map);
    let colour = first(mesh, Role::Colour).and_then(|name| mesh.layer(COLOUR, name));
    let slots = mesh.layer(MATERIAL, "");
    let hidden = mesh.hidden_faces();
    let slot = |t: u32| slots.map_or(MATERIAL.plain, |s| s[cut.face[t as usize] as usize]);
    let mut order: Vec<u32> = (0..cut.face.len() as u32).filter(|t| hidden.is_none_or(|h| !h[cut.face[*t as usize] as usize])).collect();
    order.par_sort_by_key(|t| slot(*t));
    let groups = order.chunk_by(|a, b| slot(*a) == slot(*b)).scan(0, |start, same| {
        let group = Group { material: Some(material(slot(same[0]))), start: *start, count: same.len() as u32 * 3 };
        *start += group.count;
        Some(group)
    });
    let vertex = |corner: u32, face: u32| {
        let c = corner as usize;
        let [u, v] = uv.map_or([0.0; 2], |uv| uv[c]);
        let [r, g, b, _] = colour.map_or([1.0; 4], |colour| colour[c]);
        let [r, g, b] = marks.as_ref().map_or([r, g, b], |marks| marks.over([r, g, b], mesh.corner_point(corner), face));
        // Pictures count their rows from the top, UVs from the bottom.
        Vertex { pos: mesh.point(mesh.corner_point(corner)).to_array(), nrm: normals[c].to_array(), uv: [u, 1.0 - v], col: [r, g, b] }
    };
    let groups = groups.collect();
    let vertices = order.par_iter().flat_map_iter(|t| cut.corners[*t as usize].map(|c| vertex(c, cut.face[*t as usize]))).collect();
    Surface { vertices, groups, skin: None }
}

/// What there is to paint a sheet on.
pub struct Painted {
    /// The triangles on the sheet, each with its object.
    pub on: Vec<(Id, Tri)>,
    /// Everything else that shows and can stand in front.
    pub others: Vec<[Vec3; 3]>,
    /// The edges of the faces on the sheet, from its top left.
    pub lines: Vec<[Vec2; 2]>,
}
/// Which surfaces `painted` finds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Whose {
    /// Those that show, and with a material only that one takes paint.
    Shown(Option<Id>),
    /// All of one object, also what is hidden.
    One(Id),
}
fn surfaces<'a>(state: &'a State, results: &'a Results, whose: Whose) -> impl Iterator<Item = (&'a doc::Object, Id, &'a doc::Body)> {
    let is_in = move |o: &&doc::Object| match whose {
        Whose::Shown(_) => state.is_shown(o.id) && !o.is_unseen,
        Whose::One(id) => o.id == id,
    };
    state.doc.objects().iter().filter(is_in).filter_map(|o| {
        let Kind::Mesh(mesh) = o.kind else { return None };
        Some((o, mesh, results.body_of(&state.doc, o.id)?))
    })
}
/// Whether paint on a sheet goes on a material of it.
fn takes_paint(state: &State, material: Id, sheet: Id, whose: Whose) -> bool {
    let only = if let Whose::Shown(only) = whose { only } else { None };
    state.doc.sheet_of(material).is_some_and(|s| s.id == sheet) && only.is_none_or(|only| only == material)
}
/// A number that changes with all that `painted` depends on.
pub fn painted_key(state: &State, results: &Results, sheet: Id, whose: Whose) -> u64 {
    let mut key = u64::from(sheet) + 1;
    if let Some(s) = state.doc.sheet(sheet) {
        s.size.iter().for_each(|n| hash64(&mut key, u64::from(*n)));
    }
    for (o, _, body) in surfaces(state, results, whose) {
        hash64(&mut key, u64::from(o.id));
        hash64(&mut key, body.key());
        hash64(&mut key, map_number(state, o));
        state.doc.world(o.id).to_cols_array().iter().for_each(|x| hash64(&mut key, u64::from(x.to_bits())));
        for m in &body.slots {
            hash64(&mut key, u64::from(takes_paint(state, *m, sheet, whose)));
        }
    }
    key
}
/// What of the scene is painted on by a sheet, and what stands around that.
pub fn painted(state: &State, results: &Results, sheet: Id, whose: Whose) -> Painted {
    let mut out = Painted { on: vec![], others: vec![], lines: vec![] };
    for (o, id, body) in surfaces(state, results, whose) {
        let (mesh, world) = (&body.mesh, state.doc.world(o.id));
        let is_on: Vec<bool> = body.slots.iter().map(|m| takes_paint(state, *m, sheet, whose)).collect();
        let slots = mesh.layer(MATERIAL, "");
        let uv = map_of(mesh, &state.uv_map(id));
        let hidden = mesh.hidden_faces().filter(|_| matches!(whose, Whose::Shown(_)));
        let shows = |face: u32| hidden.is_none_or(|h| !h[face as usize]);
        let has_sheet = |face: u32| {
            let slot = slots.map_or(MATERIAL.plain, |s| s[face as usize]);
            uv.is_some() && usize::try_from(slot).ok().and_then(|s| is_on.get(s)).is_some_and(|on| *on)
        };
        // Pictures count their rows from the top, UVs from the bottom.
        let place = |c: u32| uv.map_or(Vec2::ZERO, |uv| Vec2::new(uv[c as usize][0], 1.0 - uv[c as usize][1]));
        let cut = mesh.triangles();
        // A mirrored object's triangles run the other way round: their outside is kept outside.
        let is_mirrored = world.determinant() < 0.0;
        for (corners, face) in cut.corners.iter().zip(&cut.face).filter(|(_, face)| shows(**face)) {
            let [a, b, c] = *corners;
            let corners = if is_mirrored { [a, c, b] } else { [a, b, c] };
            let at = corners.map(|c| world.transform_point3(mesh.point(mesh.corner_point(c))));
            if has_sheet(*face) {
                out.on.push((o.id, Tri { at, uv: corners.map(place) }));
            } else {
                out.others.push(at);
            }
        }
        for face in (0..mesh.face_count() as u32).filter(|f| shows(*f) && has_sheet(*f)) {
            out.lines.extend(mesh.corners(face).map(|c| [place(c as u32), place(mesh.next_corner(c as u32))]));
        }
    }
    out
}

impl Cages for Seen<'_> {
    fn cage_id(&self, i: usize) -> u32 {
        self.state.doc.objects()[i].id
    }
    fn cage_key(&self, i: usize) -> u64 {
        self.body(i).map_or(0, |b| b.key())
    }
    fn cage_shape(&self, i: usize) -> u64 {
        let Some(mesh) = self.mesh(i) else { return 0 };
        let mut h = mesh.points().len() as u64;
        for &(a, b) in mesh.edges() {
            hash64(&mut h, (a as u64) << 32 | b as u64);
        }
        let hidden = mesh.hidden_faces();
        for f in 0..mesh.face_count() as u32 {
            hash64(&mut h, mesh.face(f).len() as u64 | u64::from(hidden.is_some_and(|x| x[f as usize])) << 40);
            mesh.face(f).iter().for_each(|p| hash64(&mut h, *p as u64));
        }
        h
    }
    fn cage_points(&self, i: usize) -> Vec<[f32; 4]> {
        let Some(mesh) = self.mesh(i) else { return vec![] };
        let place = |(p, at): (usize, &Vec3)| match mesh.is_hidden(Element::Point, p as u32) {
            true => [f32::MAX, f32::MAX, f32::MAX, 0.0],
            false => at.extend(0.0).to_array(),
        };
        mesh.points().par_iter().enumerate().map(place).collect()
    }
    fn cage_point(&self, i: usize, point: u32) -> Option<Vec3> {
        self.mesh(i)?.points().get(point as usize).copied()
    }
    fn cage(&self, i: usize) -> Cage {
        let empty = Mesh::default();
        let mesh = self.mesh(i).unwrap_or(&empty);
        let hidden = (0..mesh.edges().len() as u32).map(|e| mesh.is_hidden(Element::Edge, e)).collect();
        Cage { edges: mesh.edges().to_vec(), hidden, triangles: mesh.open_triangles(), faces: mesh.face_count() }
    }
}

impl Scene for Seen<'_> {
    fn count(&self) -> usize {
        self.state.doc.objects().len()
    }
    fn id(&self, i: usize) -> u32 {
        self.state.doc.objects()[i].id
    }
    fn name(&self, i: usize) -> &str {
        &self.state.doc.objects()[i].name
    }
    fn revision(&self) -> (u64, u64) {
        (self.structure, self.state.revision())
    }
    fn worlds(&self) -> &[Mat4] {
        &self.worlds
    }
    fn shown(&self) -> Vec<bool> {
        self.state.doc.objects().iter().map(|o| self.state.is_shown(o.id)).collect()
    }
    fn shown_key(&self) -> u64 {
        0
    }
    fn surface_key(&self, i: usize) -> Option<u64> {
        let mut key = self.whole(i).filter(|_| self.has_faces(i))?.key();
        hash64(&mut key, map_number(self.state, &self.state.doc.objects()[i]));
        Some(key)
    }
    fn surface(&self, i: usize) -> Surface {
        let Some(body) = self.whole(i) else { return Surface { vertices: vec![], groups: vec![], skin: None } };
        let map = match self.state.doc.objects()[i].kind {
            Kind::Mesh(mesh) => self.state.uv_map(mesh),
            _ => String::new(),
        };
        let is_sculpted = self.results.sculpted.as_ref().is_some_and(|(id, _)| *id == self.state.doc.objects()[i].id);
        let marks = is_sculpted.then(|| Tints { mask: body.mesh.layer(MASK, ""), sets: body.mesh.layer(FACE_SET, "") });
        surface(&body.mesh, &map, marks, |slot| {
            let id = usize::try_from(slot).ok().and_then(|slot| body.slots.get(slot));
            id.copied().filter(|id| self.materials.iter().any(|m| m.id == *id)).unwrap_or(NO_MATERIAL)
        })
    }
    fn solid(&self, i: usize) -> bool {
        let is_picture = matches!(self.state.doc.objects()[i].kind, Kind::Picture(_));
        (is_picture || self.look != Look::Wire) && self.has_faces(i)
    }
    fn pose(&self, _: usize, _: &[Mat4]) -> Option<Vec<Mat4>> {
        None
    }
    fn materials(&self) -> &[Material] {
        &self.materials
    }
    fn texture(&self, id: u32) -> Option<&SharedTex> {
        self.state.doc.picture(id).map(|p| &p.drawn).or_else(|| self.paintings.picture(id))
    }
    fn touched(&self, texture: u32) -> Option<Touched> {
        self.paintings.touched(texture)
    }
    fn environment(&self) -> &Env {
        self.env
    }
    fn grid(&self) -> f32 {
        1.0
    }
    fn lamps(&self, _: &[Mat4], _: &[bool], _: usize) -> Vec<Lamp> {
        vec![]
    }
    fn fog_boxes(&self, _: &[Mat4], _: &[bool], _: usize) -> Vec<FogBox> {
        vec![]
    }
    fn selection_key(&self) -> u64 {
        if self.is_plain { u64::MAX } else { self.marks_key }
    }
    fn outlines(&self, shown: &[bool]) -> Vec<(usize, Vec<[[f32; 3]; 2]>)> {
        if self.is_plain || self.state.selection.mode() != Mode::Object {
            return vec![];
        }
        let picked =
            self.state.doc.objects().iter().enumerate().filter(|(i, o)| shown[*i] && self.state.selection.objects().contains(&o.id));
        picked
            .filter_map(|(i, _)| Some((i, &self.whole(i)?.mesh)))
            .map(|(i, m)| (i, lines_of(m).map(|l| l.map(|p| p.to_array())).collect()))
            .collect()
    }
    fn active(&self) -> Option<usize> {
        self.index(self.state.selection.active()?)
    }
    fn helpers(&self, worlds: &[Mat4], shown: &[bool], _: bool) -> HelperGeo {
        let mut out = HelperGeo::default();
        let edited = self.edited().map(|(i, _)| i);
        for (i, o) in self.state.doc.objects().iter().enumerate().filter(|(i, _)| shown[*i]) {
            let at = |p: Vec3| worlds[i].transform_point3(p);
            if o.kind == Kind::Empty {
                let colour = if self.state.selection.objects().contains(&o.id) { HOT } else { WIRE };
                for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                    line(&mut out.lines_top, at(-axis * EMPTY), at(axis * EMPTY), colour);
                }
            }
            if !self.is_plain && (o.is_unseen || self.state.selection.objects().contains(&o.id)) {
                for [a, b] in self.results.collision_of(o.id) {
                    line(&mut out.lines, at(*a), at(*b), bump());
                }
            }
            // Edges without a surface would not show at all. The mesh that is edited shows its own.
            let is_bare = |m: &Mesh| self.look == Look::Wire || m.face_count() == 0 || (o.is_unseen && o.collision == Collision::None);
            let Some(mesh) = self.whole(i).map(|b| &b.mesh).filter(|m| edited != Some(i) && is_bare(m)) else {
                continue;
            };
            for [a, b] in lines_of(mesh) {
                line(&mut out.lines, at(a), at(b), WIRE);
            }
        }
        out
    }
    fn edited(&self) -> Option<(usize, Element)> {
        let (i, mesh, _) = self.edited_choice()?;
        (!mesh.points().is_empty()).then_some((i, self.state.selection.element()))
    }
    fn marks(&self) -> Marks {
        let Some((_, mesh, choice)) = self.edited_choice() else { return Marks::default() };
        let edges: Vec<u32> = if choice.kind() == Element::Point { vec![] } else { choice.edges(mesh).into_iter().collect() };
        let edges = edges.into_iter().map(|e| -> Edge { mesh.edges()[e as usize] }).collect();
        let faces = if choice.kind() == Element::Face { choice.pieces().iter().map(|f| *f as usize).collect() } else { Default::default() };
        Marks { points: choice.points(mesh).into_iter().collect(), edges, faces }
    }
}
fn lines_of(mesh: &Mesh) -> impl Iterator<Item = [Vec3; 2]> + '_ {
    mesh.edges().iter().map(|&(a, b)| [mesh.point(a), mesh.point(b)])
}

impl Bodies for Seen<'_> {
    type Id = Id;
    fn count(&self) -> usize {
        self.state.doc.objects().len()
    }
    fn id(&self, i: usize) -> Id {
        self.state.doc.objects()[i].id
    }
    fn world(&self, i: usize) -> Mat4 {
        self.worlds[i]
    }
    fn shape(&self, i: usize) -> Shape {
        match self.whole(i).map(|b| &b.mesh) {
            Some(mesh) if mesh.face_count() > 0 => Shape::Surface,
            Some(_) => Shape::Wires,
            None => Shape::Marker,
        }
    }
    fn key(&self, i: usize) -> u64 {
        self.whole(i).map_or(0, |b| b.key())
    }
    fn bounds(&self, i: usize) -> Option<(Vec3, Vec3)> {
        self.whole(i).map_or(Some((Vec3::splat(-EMPTY), Vec3::splat(EMPTY))), |b| b.mesh.bounds())
    }
    fn surface(&self, i: usize) -> MeshBvh {
        self.whole(i).map_or_else(|| MeshBvh::new(vec![], vec![]), |b| b.mesh.pick_surface())
    }
    fn wires(&self, i: usize) -> Vec<(Vec3, Vec3)> {
        self.whole(i).map_or(vec![], |b| lines_of(&b.mesh).map(|[a, b]| (a, b)).collect())
    }
    fn edited_key(&self, i: usize) -> Option<u64> {
        self.results.of(self.state.doc.objects()[i].id)?;
        Some(self.cage_key(i))
    }
    fn edited_surface(&self, i: usize) -> MeshBvh {
        self.mesh(i).map_or_else(|| MeshBvh::new(vec![], vec![]), Mesh::pick_surface)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/scene/tests.rs"]
mod tests;
