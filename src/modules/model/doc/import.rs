//! Models from files, as scenes of their own that another scene then takes in.
//!
//! A mesh keeps its points, faces, UV maps, colours and smoothing. Files of triangles say nothing about the edges that
//! were hard, so those are read from the normals.
mod skins;

use super::{Doc, Id, Kind, Material, Object, Place, collision::Collision, game::BODIES, game::SHAPES, sheets::Sheet, sheets::Skins};
use crate::{
    formats::{glb, mesh::Part, mesh::obj},
    gfx::gfx3d::{
        mesh::{
            Edge, Mesh,
            layers::{COLOUR, MATERIAL, SHARP, SMOOTH, UV},
            shapes::FIRST_UV,
        },
        render::{material::AlphaMode, srgb_of},
    },
    util::{names::Names, text::pl},
};
use anyhow::{Context as _, anyhow};
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

/// The name of the vertex colours of a mesh from a file.
const PAINT: &str = "Colour";
/// More would be read from a file but no engine uses them.
const MOST_UV_MAPS: usize = 2;
/// The cosine of the angle from which two normals count as another way to look: about a degree.
const SAME_WAY: f32 = 0.9998;

/// A file as a scene, and what of it had to stay out.
#[derive(Debug)]
pub struct Imported {
    pub doc: Doc,
    /// The pictures of its sheets.
    pub skins: Skins,
    pub left_out: Vec<String>,
}

/// What another scene took in, by its numbers there.
pub struct Taken {
    /// The objects that are under nothing.
    pub roots: Vec<Id>,
    /// The new number of each sheet.
    pub sheets: BTreeMap<Id, Id>,
}

/// One corner of a face in a file.
#[derive(Clone, Copy)]
struct Corner {
    /// Zero when the file does not say.
    normal: Vec3,
    uv: [[f32; 2]; MOST_UV_MAPS],
    colour: [f32; 4],
}
impl Default for Corner {
    fn default() -> Self {
        Corner { normal: Vec3::ZERO, uv: [[0.0; 2]; MOST_UV_MAPS], colour: [1.0; 4] }
    }
}

/// A mesh while it is put together.
#[derive(Default)]
struct Draft {
    points: Vec<Vec3>,
    /// The point at each place, so that triangles that touch share it.
    at: HashMap<[u32; 3], u32>,
    loose: Vec<Edge>,
    /// The corners of each face, and its place in the list of materials.
    faces: Vec<(Vec<u32>, i32)>,
    corners: Vec<Corner>,
    maps: usize,
    is_painted: bool,
}
impl Draft {
    fn point(&mut self, p: [f32; 3]) -> u32 {
        // Nothing at one side of zero is the same place as nothing at the other.
        let key = p.map(|v| if v == 0.0 { 0 } else { v.to_bits() });
        *self.at.entry(key).or_insert_with(|| {
            self.points.push(p.into());
            self.points.len() as u32 - 1
        })
    }
    fn mesh(self) -> Mesh {
        let (mut mesh, kept) = Mesh::new(self.points, &self.loose, self.faces.iter().map(|f| &f.0));
        let starts: Vec<usize> = self.faces.iter().scan(0, |next, f| Some(std::mem::replace(next, *next + f.0.len()))).collect();
        let corners: Vec<Corner> =
            kept.iter().flat_map(|f| self.corners[starts[*f as usize]..][..self.faces[*f as usize].0.len()].iter().copied()).collect();
        if self.faces.iter().any(|f| f.1 != MATERIAL.plain) {
            let slots = mesh.layer_mut(MATERIAL, "");
            slots.iter_mut().zip(&kept).for_each(|(slot, f)| *slot = self.faces[*f as usize].1);
        }
        for map in 0..self.maps {
            let name = if map == 0 { FIRST_UV.to_owned() } else { format!("{FIRST_UV} {}", map + 1) };
            mesh.layer_mut(UV, &name).iter_mut().zip(&corners).for_each(|(uv, c)| *uv = c.uv[map]);
        }
        if self.is_painted {
            mesh.layer_mut(COLOUR, PAINT).iter_mut().zip(&corners).for_each(|(colour, c)| *colour = c.colour);
        }
        shade(&mut mesh, &corners);
        mesh
    }
}
/// Makes the faces smooth whose normals say so, and the edges sharp where two of them part.
fn shade(mesh: &mut Mesh, corners: &[Corner]) {
    let turned = |c: usize, way: Vec3| corners[c].normal != Vec3::ZERO && corners[c].normal.dot(way) < SAME_WAY;
    let smooth: Vec<bool> = (0..mesh.face_count() as u32)
        .into_par_iter()
        .map(|f| {
            let way = mesh.face_normal(f);
            mesh.corners(f).any(|c| turned(c, way))
        })
        .collect();
    if !smooth.contains(&true) {
        return;
    }
    let t = mesh.topology();
    let sharp: Vec<bool> = (0..mesh.edges().len() as u32)
        .into_par_iter()
        .map(|e| {
            let &[one, other] = t.edge_corners.row(e) else { return false };
            if ![one, other].iter().all(|c| smooth[t.corner_face[*c as usize] as usize]) {
                return false;
            }
            let ends = |c: u32| [c, mesh.next_corner(c)];
            let parts = |a: u32| {
                let same = ends(other).into_iter().find(|b| mesh.corner_point(*b) == mesh.corner_point(a));
                same.is_some_and(|b| turned(a as usize, corners[b as usize].normal))
            };
            ends(one).into_iter().any(parts)
        })
        .collect();
    mesh.layer_mut(SMOOTH, "").copy_from_slice(&smooth);
    if sharp.contains(&true) {
        mesh.layer_mut(SHARP, "").copy_from_slice(&sharp);
    }
}

impl Imported {
    /// From a file without bones or a tree of objects. `colours`: what its materials look like, by name.
    pub fn from_parts(parts: Vec<Part>, colours: &[obj::Material]) -> Imported {
        let mut doc = Doc::default();
        let mut known: BTreeMap<String, Id> = BTreeMap::new();
        for part in parts {
            let mut slot = |name: &String| {
                if name.is_empty() {
                    return super::NO_MATERIAL;
                }
                *known.entry(name.clone()).or_insert_with(|| {
                    let id = doc.add_material(name);
                    let look = colours.iter().find(|m| m.name == *name);
                    if let Some((m, look)) = doc.material_mut(id).zip(look) {
                        m.colour = look.colour.unwrap_or(m.colour);
                        m.roughness = look.rough.map_or(m.roughness, |v| v.clamp(0.0, 1.0));
                        m.metal = look.metal.map_or(m.metal, |v| v.clamp(0.0, 1.0));
                        m.glow = look.glow.map_or(m.glow, |c| c.map(|v| v.clamp(0.0, 1.0)));
                        m.alpha = if look.alpha.is_some_and(|a| a < 1.0) { AlphaMode::Blend } else { m.alpha };
                    }
                    id
                })
            };
            let slots = part.materials.iter().map(&mut slot).collect();
            let name = if part.name.is_empty() { "Object".into() } else { part.name.clone() };
            doc.add_mesh(&name, mesh_of(part), slots, None, Place::default());
        }
        let has_pictures = colours.iter().any(|m| m.picture.is_some() || m.normal.is_some());
        Imported { doc, skins: Skins::new(), left_out: has_pictures.then(no_pictures).into_iter().collect() }
    }
    /// From the bytes of a .glb or .gltf file. `base`: its folder, for the files that it names.
    pub fn from_gltf(bytes: &[u8], base: Option<&Path>) -> anyhow::Result<Imported> {
        let file = gltf::Gltf::from_slice(bytes).context("Kiln cannot read this glTF file")?;
        let raw = glb::json_of(bytes).unwrap_or_default();
        let mut buffers: Vec<Vec<u8>> = vec![];
        for buffer in file.buffers() {
            buffers.push(match buffer.source() {
                gltf::buffer::Source::Bin => file.blob.clone().ok_or_else(|| anyhow!("The file ends too soon"))?,
                gltf::buffer::Source::Uri(uri) => glb::load_uri(uri, base)?,
            });
        }
        let mut doc = Doc::default();
        let materials: Vec<Id> = file.materials().filter(|m| m.index().is_some()).map(|m| add_material(&mut doc, &m)).collect();
        let (skins, broken) = add_skins(&mut doc, &file, &materials, &buffers, base);
        let shown: HashSet<usize> = file.nodes().filter_map(|n| n.mesh()).map(|m| m.index()).collect();
        let meshes: Vec<gltf::Mesh> = file.meshes().filter(|m| shown.contains(&m.index())).collect();
        let made: anyhow::Result<Vec<(usize, Mesh, Vec<Id>)>> = meshes
            .into_par_iter()
            .map(|m| {
                let slots = m.primitives().map(|p| p.material().index().map_or(super::NO_MATERIAL, |i| materials[i])).collect();
                Ok((m.index(), gltf_mesh(&m, &buffers)?, slots))
            })
            .collect();
        let bodies = made?.into_iter().map(|(at, mesh, slots)| (at, doc.add_body(super::Body::new(mesh, slots)))).collect();
        let mut tree = Tree { doc, names: Names::default(), bodies, raw: &raw, buffers: &buffers, bones: HashSet::new(), lamps: 0 };
        tree.bones = file.skins().flat_map(|s| s.joints().map(|j| j.index()).collect::<Vec<_>>()).collect();
        let first = file.default_scene().or_else(|| file.scenes().next());
        if let Some(scene) = first {
            tree.add_all(&scene);
        }
        let mut left_out = broken;
        if !tree.bones.is_empty() || file.animations().len() > 0 {
            left_out.push("its bones and animations".into());
        }
        if tree.lamps > 0 {
            left_out.push(pl(format!("{} light(s) and camera(s)", tree.lamps)));
        }
        let mut doc = tree.doc;
        doc.drop_unused();
        if doc.objects.is_empty() {
            return Err(anyhow!("There is no model in this file"));
        }
        let skins = skins.into_iter().filter(|(id, _)| doc.sheet(*id).is_some()).collect();
        Ok(Imported { doc, skins, left_out })
    }
}
fn no_pictures() -> String {
    "the pictures of its materials".into()
}

fn mesh_of(part: Part) -> Mesh {
    let mut draft = Draft {
        points: part.points.into_iter().map(Vec3::from).collect(),
        loose: part.edges.into_iter().map(|[a, b]| (a, b)).collect(),
        maps: usize::from(part.faces.iter().any(|f| !f.uvs.is_empty())),
        is_painted: !part.colours.is_empty(),
        ..Default::default()
    };
    for face in part.faces {
        let corner = |(k, point): (usize, &u32)| {
            let [r, g, b] = part.colours.get(*point as usize).copied().unwrap_or([1.0; 3]);
            let uv = [face.uvs.get(k).copied().unwrap_or_default(), [0.0; 2]];
            let normal = face.normals.get(k).map_or(Vec3::ZERO, |n| Vec3::from(*n).normalize_or_zero());
            Corner { normal, uv, colour: [r, g, b, 1.0] }
        };
        draft.corners.extend(face.points.iter().enumerate().map(corner));
        draft.faces.push((face.points, face.material as i32));
    }
    draft.mesh()
}
fn gltf_mesh(mesh: &gltf::Mesh, buffers: &[Vec<u8>]) -> anyhow::Result<Mesh> {
    use gltf::mesh::Mode;
    let mut draft = Draft::default();
    for (slot, part) in mesh.primitives().enumerate() {
        let read = part.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
        let Some(places) = read.read_positions() else { continue };
        let places: Vec<[f32; 3]> = places.collect();
        if !places.as_flattened().iter().all(|v| v.is_finite()) {
            return Err(anyhow!("This file is damaged: it has points that are nowhere"));
        }
        let points: Vec<u32> = places.into_iter().map(|p| draft.point(p)).collect();
        let normals: Vec<[f32; 3]> = read.read_normals().map(Iterator::collect).unwrap_or_default();
        let maps: Vec<Vec<[f32; 2]>> =
            (0..MOST_UV_MAPS as u32).map_while(|k| Some(read.read_tex_coords(k)?.into_f32().collect())).collect();
        let colours: Vec<[f32; 4]> = read.read_colors(0).map(|c| c.into_rgba_f32().collect()).unwrap_or_default();
        draft.maps = draft.maps.max(maps.len());
        draft.is_painted |= !colours.is_empty();
        let order: Vec<u32> = read.read_indices().map_or_else(|| (0..points.len() as u32).collect(), |i| i.into_u32().collect());
        // A broken file can name points that it does not have.
        let is_there = |face: &[u32]| face.iter().all(|i| (*i as usize) < points.len());
        let pair = |a: u32, b: u32| Some([a, b]).filter(|e| is_there(e)).map(|e| (points[e[0] as usize], points[e[1] as usize]));
        let triangles: Vec<[u32; 3]> = match part.mode() {
            Mode::Triangles => order.as_chunks::<3>().0.to_vec(),
            Mode::TriangleStrip => {
                let turned = |(k, w): (usize, &[u32])| if k % 2 == 0 { [w[0], w[1], w[2]] } else { [w[1], w[0], w[2]] };
                order.windows(3).enumerate().map(turned).collect()
            }
            Mode::TriangleFan => order.windows(2).skip(1).map(|w| [order[0], w[0], w[1]]).collect(),
            Mode::Points => vec![],
            Mode::Lines => {
                draft.loose.extend(order.as_chunks::<2>().0.iter().filter_map(|&[a, b]| pair(a, b)));
                vec![]
            }
            Mode::LineStrip | Mode::LineLoop => {
                draft.loose.extend(order.windows(2).filter_map(|w| pair(w[0], w[1])));
                let ends = order.first().zip(order.last()).filter(|_| part.mode() == Mode::LineLoop);
                draft.loose.extend(ends.and_then(|(a, b)| pair(*b, *a)));
                vec![]
            }
        };
        for triangle in triangles.into_iter().filter(|t| is_there(t)) {
            draft.corners.extend(triangle.map(|i| {
                let i = i as usize;
                let mut corner =
                    Corner { normal: normals.get(i).map_or(Vec3::ZERO, |n| Vec3::from(*n).normalize_or_zero()), ..Default::default() };
                for (uv, map) in corner.uv.iter_mut().zip(&maps) {
                    // Pictures count their rows from the top, UVs from the bottom.
                    *uv = map.get(i).filter(|uv| uv.iter().all(|v| v.is_finite())).map_or([0.0; 2], |[u, v]| [*u, 1.0 - v]);
                }
                corner.colour = colours.get(i).copied().unwrap_or(corner.colour);
                corner
            }));
            draft.faces.push((triangle.map(|i| points[i as usize]).to_vec(), slot as i32));
        }
    }
    Ok(draft.mesh())
}
fn add_material(doc: &mut Doc, m: &gltf::Material) -> Id {
    let id = doc.add_material(m.name().unwrap_or("Material"));
    let look = m.pbr_metallic_roughness();
    let [r, g, b, _] = look.base_color_factor();
    let colour = |c: [f32; 3]| c.map(|v| srgb_of(v.clamp(0.0, 1.0)));
    if let Some(made) = doc.material_mut(id) {
        made.colour = colour([r, g, b]);
        made.roughness = look.roughness_factor();
        made.metal = look.metallic_factor();
        made.glow = colour(m.emissive_factor());
        made.glow_strength = m.emissive_strength().unwrap_or(1.0);
        made.alpha = match m.alpha_mode() {
            gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
            gltf::material::AlphaMode::Mask => AlphaMode::Cutout,
            gltf::material::AlphaMode::Blend => AlphaMode::Blend,
        };
        made.cutoff = m.alpha_cutoff().unwrap_or(made.cutoff);
        made.double_sided = m.double_sided();
    }
    id
}

/// Gives the painted materials of a file their sheets. Materials with the same pictures and numbers share one. Also
/// answers with what could not be read.
fn add_skins(doc: &mut Doc, file: &gltf::Gltf, ids: &[Id], buffers: &[Vec<u8>], base: Option<&Path>) -> (Skins, Vec<String>) {
    let mut left_out = vec![];
    // What tells one sheet from another: the pictures by their places in the file, and the numbers with them.
    let mut known: HashMap<([Option<usize>; 3], [u32; 5], bool), Id> = HashMap::new();
    let mut wanted = vec![];
    for (m, id) in file.materials().filter(|m| m.index().is_some()).zip(ids) {
        let look = m.pbr_metallic_roughness();
        let colour = look.base_color_texture().map(|t| t.texture());
        let surface = look.metallic_roughness_texture().map(|t| t.texture());
        let normal = m.normal_texture().map(|t| t.texture());
        if colour.is_none() && surface.is_none() && normal.is_none() {
            continue;
        }
        let Some(own) = doc.material(*id).cloned() else { continue };
        let is_opaque = own.alpha == AlphaMode::Opaque;
        let pictures = [&colour, &surface, &normal].map(|t| t.as_ref().map(|t| t.source().index()));
        let [r, g, b] = own.colour;
        let key = (pictures, [r, g, b, own.roughness, own.metal].map(f32::to_bits), is_opaque);
        if let Some(sheet) = known.get(&key) {
            doc.set_sheet(*id, Some(*sheet));
            continue;
        }
        // The size is known when the pictures are read.
        let Some(sheet) = doc.add_sheet(*id, [1, 1]) else { continue };
        known.insert(key, sheet);
        let mut bytes = |t: Option<gltf::Texture>| {
            let file = skins::file_of(&t?, buffers, base);
            if file.is_none() {
                left_out.push(format!("a picture of the material {}, which is not beside it", own.name));
            }
            file
        };
        let (colour, surface, normal) = (bytes(colour), bytes(surface), bytes(normal));
        // glTF keeps how rough it is in green, and how metal in blue.
        let files = skins::Files {
            colour,
            rough: surface.clone().map(|f| (f, 1)),
            metal: surface.map(|f| (f, 2)),
            normal,
            tint: own.colour,
            roughness: own.roughness,
            metalness: own.metal,
            is_opaque,
        };
        wanted.push((sheet, own.name, files));
    }
    let read: Vec<_> = wanted
        .into_par_iter()
        .map(|(sheet, name, files)| {
            let mut broken = vec![];
            (sheet, name, files.skin(&mut broken), broken)
        })
        .collect();
    let mut skins = Skins::new();
    for (sheet, name, skin, broken) in read {
        left_out.extend(broken.iter().map(|what| format!("the {what} picture of the material {name}, which Kiln cannot read")));
        match skin {
            Some(skin) => {
                if let Some(s) = doc.sheet_mut(sheet) {
                    s.size = skin.size;
                }
                skins.insert(sheet, skin);
            }
            None => doc.delete_sheet(sheet),
        }
    }
    (skins, left_out)
}

/// The objects of a glTF file while they are read.
struct Tree<'a> {
    doc: Doc,
    names: Names,
    /// The mesh that each of the file's became.
    bodies: HashMap<usize, Id>,
    raw: &'a Value,
    buffers: &'a [Vec<u8>],
    bones: HashSet<usize>,
    lamps: usize,
}
impl Tree<'_> {
    fn add_all(&mut self, scene: &gltf::Scene) {
        let worlds = worlds(scene);
        // A list, not a function that calls itself: a broken file can be deep enough to end Kiln that way.
        let mut next: Vec<(gltf::Node, Option<Id>, Mat4)> = scene.nodes().map(|n| (n, None, Mat4::IDENTITY)).collect();
        next.reverse();
        // A broken file can have a node under itself.
        let mut seen = HashSet::new();
        while let Some((node, parent, above)) = next.pop() {
            if seen.insert(node.index()) {
                let (parent, above) = self.add(&node, parent, above, &worlds);
                let first = next.len();
                next.extend(node.children().map(|child| (child, parent, above)));
                next[first..].reverse();
            }
        }
    }
    /// `above`: from the space of the node to that of `parent`, for what lies between them and stays out. Answers with
    /// both for what is under the node.
    fn add(&mut self, node: &gltf::Node, parent: Option<Id>, above: Mat4, worlds: &HashMap<usize, Mat4>) -> (Option<Id>, Mat4) {
        let place = above * Mat4::from_cols_array_2d(&node.transform().matrix());
        let mesh = node.mesh().and_then(|m| self.bodies.get(&m.index())).copied();
        if mesh.is_none()
            && let Some((collision, object)) = self.collision(node).zip(parent.and_then(|p| self.doc.object_mut(p)))
        {
            object.collision = collision;
            return (parent, place);
        }
        let is_lamp = mesh.is_none() && (node.camera().is_some() || node.light().is_some());
        self.lamps += usize::from(is_lamp);
        if (is_lamp && node.children().len() == 0) || (mesh.is_none() && self.bones.contains(&node.index())) {
            return (parent, place);
        }
        let name = node.name().or_else(|| node.mesh()?.name()).unwrap_or(if mesh.is_some() { "Object" } else { "Empty" });
        let name = self.names.free(name);
        let kind = mesh.map_or(Kind::Empty, Kind::Mesh);
        if let Some(skin) = node.skin() {
            // It stands where its bones hold it, whatever it is under.
            let at_rest = placed(self.held_by(&skin, worlds));
            self.doc.push(name, kind, None, at_rest);
            return (parent, place);
        }
        (Some(self.doc.push(name, kind, parent, placed(place))), Mat4::IDENTITY)
    }
    /// Where the first bone of a skin holds a mesh. At rest the others hold it in the same place.
    fn held_by(&self, skin: &gltf::Skin, worlds: &HashMap<usize, Mat4>) -> Mat4 {
        let bone = skin.joints().next().and_then(|j| worlds.get(&j.index())).copied().unwrap_or_default();
        let read = skin.reader(|b| self.buffers.get(b.index()).map(Vec::as_slice));
        let back = read.read_inverse_bind_matrices().and_then(|mut all| all.next());
        bone * back.map_or(Mat4::IDENTITY, |m| Mat4::from_cols_array_2d(&m))
    }
    /// What a game bumps into, for a node that stands for nothing else.
    fn collision(&self, node: &gltf::Node) -> Option<Collision> {
        let shape = self.raw["nodes"][node.index()]["extensions"][BODIES]["collider"]["shape"].as_u64()?;
        Some(match self.raw["extensions"][SHAPES]["shapes"][shape as usize]["type"].as_str()? {
            "box" => Collision::Box,
            "sphere" => Collision::Ball,
            "capsule" => Collision::Capsule,
            "convex" => Collision::Hull,
            "trimesh" => Collision::Mesh,
            _ => return None,
        })
    }
}

/// Where every node of a scene stands.
fn worlds(scene: &gltf::Scene) -> HashMap<usize, Mat4> {
    let mut worlds = HashMap::new();
    let mut next: Vec<(gltf::Node, Mat4)> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((node, above)) = next.pop() {
        let world = above * Mat4::from_cols_array_2d(&node.transform().matrix());
        if worlds.insert(node.index(), world).is_none() {
            next.extend(node.children().map(|child| (child, world)));
        }
    }
    worlds
}
/// A broken file can name places that are no numbers.
fn placed(m: Mat4) -> Place {
    Some(Place::from_matrix(m, Default::default())).filter(Place::is_finite).unwrap_or_default()
}

impl Doc {
    /// Puts all that is in another scene into this one. A material that is here already is not added again, unless it
    /// is painted.
    pub fn take_in(&mut self, other: Doc) -> Taken {
        let mut now: HashMap<Id, Id> = HashMap::new();
        let mut sheets = BTreeMap::new();
        for theirs in &other.sheets {
            let id = self.next();
            let name = crate::util::text::numbered_name(&theirs.name, " ", |n| self.sheets.iter().any(|s| s.name == n));
            self.sheets.push(Sheet { id, name, ..theirs.clone() });
            sheets.insert(theirs.id, id);
        }
        for mut theirs in other.materials {
            theirs.sheet = theirs.sheet.and_then(|s| sheets.get(&s).copied());
            let twin = self.materials.iter().find(|m| Material { id: theirs.id, ..(*m).clone() } == theirs).map(|m| m.id);
            let id = twin.unwrap_or_else(|| {
                let id = self.add_material(&theirs.name);
                if let Some(m) = self.material_mut(id) {
                    *m = Material { id, name: std::mem::take(&mut m.name), ..theirs.clone() };
                }
                id
            });
            now.insert(theirs.id, id);
        }
        for (theirs, body) in other.bodies {
            let slots = body.slots.iter().map(|m| now.get(m).copied().unwrap_or(super::NO_MATERIAL)).collect();
            now.insert(theirs, self.add_body(super::Body { slots, key: super::stamp(), ..(*body).clone() }));
        }
        // A parent can stand behind its children in the list.
        for o in &other.objects {
            let id = self.next();
            now.insert(o.id, id);
        }
        let there = |id: Id| now.get(&id).copied().unwrap_or(id);
        let mut names = self.names();
        let mut roots = vec![];
        for o in other.objects {
            let kind = match o.kind {
                Kind::Mesh(mesh) => Kind::Mesh(there(mesh)),
                // No file that is imported has one.
                Kind::Picture(_) => continue,
                kind => kind,
            };
            let name = names.free(&o.name);
            let mut o = Object { id: there(o.id), name, kind, parent: o.parent.map(there), ..o };
            o.steps.iter_mut().filter_map(|s| s.what.other_mut()).for_each(|id| *id = there(*id));
            if o.parent.is_none() {
                roots.push(o.id);
            }
            self.objects.push(o);
        }
        Taken { roots, sheets }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/import/tests.rs"]
mod tests;
