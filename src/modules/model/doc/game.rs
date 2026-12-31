//! The scene as a game or another program gets it: one glTF file, with what a game bumps into in it.
//!
//! What is hidden stays out, such as a shape that only cuts holes into another, and so do reference pictures. A folder
//! or an empty is a point without a shape, to find things by and to hang things on.
use super::{
    Body, Doc, Id, Kind, Material, NO_MATERIAL, Object, Place,
    collision::Bumper,
    flat::uv_maps,
    sheets::{Skin, Skins},
    steps::Stage,
};
use crate::{
    formats::glb::Bin,
    gfx::gfx3d::{
        mesh::{
            Mesh,
            layers::{COLOUR, MATERIAL, Role, UV},
        },
        render::{lin3, material::AlphaMode},
    },
    util::names::Names,
};
use glam::Vec3;
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

/// glTF gives the second one to light baking; engines read no more than two.
const MOST_UV_MAPS: usize = 2;
/// The scale under which something has no thickness.
const FLAT: f32 = 1e-6;
/// The extensions that say what a game bumps into. Godot reads them by itself.
pub(super) const SHAPES: &str = "OMI_physics_shape";
pub(super) const BODIES: &str = "OMI_physics_body";
const STRENGTH: &str = "KHR_materials_emissive_strength";

/// All that one corner of a triangle says. Corners that say the same share a point in the file.
#[derive(PartialEq, Eq, Hash)]
struct Point {
    at: u32,
    normal: [u32; 3],
    uv: [[u32; 2]; MOST_UV_MAPS],
    colour: [u32; 4],
}

/// The lists of the file while it is made.
#[derive(Default)]
struct Out {
    bin: Bin,
    nodes: Vec<Value>,
    meshes: Vec<Value>,
    materials: Vec<Value>,
    shapes: Vec<Value>,
    /// The place of each material in the file. Only those that a face has go in.
    material: HashMap<Id, usize>,
    images: Vec<Value>,
    /// The pictures of each sheet in the file, which its materials share.
    skins: HashMap<Id, Painted>,
    glows: bool,
}

/// The places of a sheet's pictures in the file.
#[derive(Clone, Copy)]
struct Painted {
    colour: usize,
    surface: Option<usize>,
    normal: Option<usize>,
}

impl Doc {
    /// Whether there is anything that a game would see or bump into.
    pub fn has_game_meshes(&self) -> bool {
        self.objects
            .iter()
            .any(|o| self.is_in_game(o) && self.mesh_of(o.id).and_then(|m| self.body(m)).is_some_and(|b| b.mesh.face_count() > 0))
    }
    fn is_in_game(&self, o: &Object) -> bool {
        self.is_shown(o.id) && !matches!(o.kind, Kind::Picture(_))
    }
    /// Linked copies share a mesh in the file, unless modifiers make another one of it.
    fn game_mesh(&self, o: &Object) -> Option<Id> {
        let own = o.steps.iter().any(|s| s.in_game);
        self.mesh_of(o.id).map(|mesh| if own { o.id } else { mesh })
    }
    /// The .glb file. `name` is what the scene is called in it, `skins` the pictures of its sheets.
    pub fn glb(&self, name: &str, skins: &Skins) -> anyhow::Result<Vec<u8>> {
        let objects: Vec<&Object> = self.objects.iter().filter(|o| self.is_in_game(o)).collect();
        let firsts: BTreeMap<Id, Id> = objects.iter().rev().filter_map(|o| Some((self.game_mesh(o)?, o.id))).collect();
        let finish = |(mesh, object): (Id, Id)| Some((mesh, self.finished(object, Stage::Game)?.body));
        let bodies: BTreeMap<Id, Body> = firsts.into_par_iter().filter_map(finish).collect();
        let mut out = Out::default();
        let mut meshes: HashMap<Id, usize> = HashMap::new();
        for o in objects.iter().filter(|o| !o.is_unseen) {
            let Some(mesh) = self.game_mesh(o).filter(|mesh| !meshes.contains_key(mesh)) else { continue };
            let primitives = bodies.get(&mesh).map(|body| self.primitives(body, skins, &mut out)).transpose()?.unwrap_or_default();
            // A mesh of only points or edges has nothing that a game can show.
            if !primitives.is_empty() {
                meshes.insert(mesh, out.meshes.len());
                out.meshes.push(json!({"name": o.name, "primitives": primitives}));
            }
        }
        let place: HashMap<Id, usize> = objects.iter().enumerate().map(|(i, o)| (o.id, i)).collect();
        let mut names = Names::default();
        let mut children: Vec<Vec<usize>> = vec![vec![]; objects.len()];
        let mut roots = vec![];
        for (i, o) in objects.iter().enumerate() {
            let mut node = json!({"name": names.free(&o.name)});
            // What stands under a reference picture goes to the next thing above that is in the file.
            let parent = self.above(o.id).find_map(|a| place.get(&a.id));
            let own = match parent {
                _ if o.parent.is_none_or(|p| place.contains_key(&p)) => o.place,
                Some(parent) => Place::from_matrix(self.world(objects[*parent].id).inverse() * self.world(o.id), o.place.turn),
                None => Place::from_matrix(self.world(o.id), o.place.turn),
            };
            // Not taken from the matrix, which does not know the turn of something squashed flat.
            if o.kind != Kind::Folder && own.is_finite() {
                put(&mut node, "translation", own.at, [0.0; 3]);
                put(&mut node, "rotation", own.rotation().to_array(), [0.0, 0.0, 0.0, 1.0]);
                put(&mut node, "scale", own.scale, [1.0; 3]);
            }
            let mesh = self.game_mesh(o);
            if let Some(mesh) = mesh.and_then(|mesh| meshes.get(&mesh)).filter(|_| !o.is_unseen) {
                node["mesh"] = json!(mesh);
            }
            out.nodes.push(node);
            match parent {
                Some(parent) => children[*parent].push(i),
                None => roots.push(i),
            }
        }
        for (i, o) in objects.iter().enumerate() {
            let Some(body) = self.game_mesh(o).and_then(|mesh| bodies.get(&mesh)) else { continue };
            let (scale, ..) = self.world(o.id).to_scale_rotation_translation();
            // Nothing can bump into what is squashed flat, and its scale cannot be taken back.
            if scale.abs().min_element() < FLAT {
                continue;
            }
            let Some(shape) = o.collision.shape(body, scale) else { continue };
            children[i].push(out.nodes.len());
            let name = names.free(&format!("{} collision", o.name));
            out.bumper(name, shape, body, scale);
        }
        for (node, children) in out.nodes.iter_mut().zip(children).filter(|(_, c)| !c.is_empty()) {
            node["children"] = json!(children);
        }
        Ok(out.pack(name, &roots)?)
    }

    /// The triangles of a mesh, one part for each material.
    fn primitives(&self, body: &Body, skins: &Skins, out: &mut Out) -> anyhow::Result<Vec<Value>> {
        let mesh = &body.mesh;
        let cut = mesh.triangles();
        let normals = mesh.corner_normals();
        let maps: Vec<&[[f32; 2]]> = uv_maps(mesh).into_iter().take(MOST_UV_MAPS).filter_map(|name| mesh.layer(UV, name)).collect();
        let colour = mesh.layers().iter().find(|l| l.role == Role::Colour).and_then(|l| mesh.layer(COLOUR, &l.name));
        let slots = mesh.layer(MATERIAL, "");
        let mut parts: BTreeMap<i32, Vec<u32>> = BTreeMap::new();
        for (corners, face) in cut.corners.iter().zip(&cut.face) {
            parts.entry(slots.map_or(MATERIAL.plain, |s| s[*face as usize])).or_default().extend(corners);
        }
        let point = |corner: u32| {
            let c = corner as usize;
            let mut uv = [[0; 2]; MOST_UV_MAPS];
            for (to, map) in uv.iter_mut().zip(&maps) {
                *to = map[c].map(f32::to_bits);
            }
            let colour = colour.map_or([0; 4], |colour| colour[c].map(f32::to_bits));
            Point { at: mesh.corner_point(corner), normal: normals[c].to_array().map(f32::to_bits), uv, colour }
        };
        let mut made = vec![];
        for (slot, corners) in parts {
            let mut known: HashMap<Point, u32> = HashMap::new();
            // A corner of the mesh for each point in the file.
            let mut points: Vec<u32> = vec![];
            let indices: Vec<u32> = corners
                .into_iter()
                .map(|corner| {
                    *known.entry(point(corner)).or_insert_with(|| {
                        points.push(corner);
                        points.len() as u32 - 1
                    })
                })
                .collect();
            let count = points.len();
            let places: Vec<Vec3> = points.iter().map(|c| mesh.point(mesh.corner_point(*c))).collect();
            let normals: Vec<f32> = points.iter().flat_map(|c| normals[*c as usize].to_array()).collect();
            let mut attributes = json!({"POSITION": out.places(&places), "NORMAL": out.bin.f32s(&normals, "VEC3", count, None)});
            for (k, map) in maps.iter().enumerate() {
                // Pictures count their rows from the top, UVs from the bottom.
                let uv: Vec<f32> = points.iter().map(|c| map[*c as usize]).flat_map(|[u, v]| [u, 1.0 - v]).collect();
                attributes[format!("TEXCOORD_{k}")] = json!(out.bin.f32s(&uv, "VEC2", count, None));
            }
            if let Some(colour) = colour {
                let colours: Vec<f32> = points.iter().flat_map(|c| colour[*c as usize]).collect();
                attributes["COLOR_0"] = json!(out.bin.f32s(&colours, "VEC4", count, None));
            }
            let id = usize::try_from(slot).ok().and_then(|slot| body.slots.get(slot)).copied().unwrap_or(NO_MATERIAL);
            let material = out.material(self.material(id), skins)?;
            made.push(json!({"attributes": attributes, "indices": out.bin.indices(&indices), "material": material}));
        }
        Ok(made)
    }
}

impl Out {
    /// Places of points, with the box around them that glTF asks for.
    fn places(&mut self, points: &[Vec3]) -> usize {
        let flat: Vec<[f32; 3]> = points.iter().map(|p| p.to_array()).collect();
        let low = points.iter().copied().fold(Vec3::INFINITY, Vec3::min);
        let high = points.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
        self.bin.f32s(bytemuck::cast_slice(&flat), "VEC3", points.len(), Some((low.to_array(), high.to_array())))
    }
    /// The place of a material in the file. None: the plain one of faces that have none, as it is on screen.
    fn material(&mut self, m: Option<&Material>, skins: &Skins) -> anyhow::Result<usize> {
        let plain = Material { id: NO_MATERIAL, name: "No material".into(), double_sided: true, ..Default::default() };
        let m = m.unwrap_or(&plain);
        if let Some(at) = self.material.get(&m.id) {
            return Ok(*at);
        }
        let skin = m.sheet.and_then(|id| Some((id, skins.get(&id)?)));
        let m = &skin.map_or_else(|| m.clone(), |(_, skin)| m.painted(skin));
        let painted = skin.map(|(id, skin)| self.skin(id, skin)).transpose()?;
        let [r, g, b] = lin3(m.colour);
        let mode = match m.alpha {
            AlphaMode::Opaque => "OPAQUE",
            AlphaMode::Cutout => "MASK",
            AlphaMode::Blend => "BLEND",
        };
        let mut made = json!({
            "name": m.name,
            "pbrMetallicRoughness": {"baseColorFactor": [r, g, b, 1.0], "metallicFactor": m.metal, "roughnessFactor": m.roughness},
            "alphaMode": mode,
            "doubleSided": m.double_sided,
        });
        if m.alpha == AlphaMode::Cutout {
            made["alphaCutoff"] = json!(m.cutoff);
        }
        if m.glow != [0.0; 3] && m.glow_strength > 0.0 {
            made["emissiveFactor"] = json!(lin3(m.glow));
            if m.glow_strength != 1.0 {
                made["extensions"][STRENGTH] = json!({"emissiveStrength": m.glow_strength});
                self.glows = true;
            }
        }
        if let Some(p) = painted {
            made["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": p.colour});
            if let Some(at) = p.surface {
                made["pbrMetallicRoughness"]["metallicRoughnessTexture"] = json!({"index": at});
            }
            if let Some(at) = p.normal {
                made["normalTexture"] = json!({"index": at});
            }
        }
        self.materials.push(made);
        self.material.insert(m.id, self.materials.len() - 1);
        Ok(self.materials.len() - 1)
    }
    fn skin(&mut self, id: Id, skin: &Skin) -> anyhow::Result<Painted> {
        if let Some(there) = self.skins.get(&id) {
            return Ok(*there);
        }
        let mut image = |px: &[u8]| -> anyhow::Result<usize> {
            let png = crate::imgfmt::png(skin.size[0], skin.size[1], px, image::ExtendedColorType::Rgba8)?;
            self.images.push(json!({"bufferView": self.bin.view(&png), "mimeType": "image/png"}));
            Ok(self.images.len() - 1)
        };
        let colour = image(&skin.colour)?;
        let surface = skin.surface.as_ref().map(|px| image(px)).transpose()?;
        let normal = skin.normal.as_ref().map(|px| image(px)).transpose()?;
        let painted = Painted { colour, surface, normal };
        self.skins.insert(id, painted);
        Ok(painted)
    }
    /// A node for what the game bumps into, under its object. The scale of the object is taken back there: a game does
    /// not stretch these shapes well.
    fn bumper(&mut self, name: String, shape: Bumper, body: &Body, scale: Vec3) {
        let (middle, shape) = match shape {
            Bumper::Box { middle, size } => (middle, json!({"type": "box", "box": {"size": size.to_array()}})),
            Bumper::Ball { middle, radius } => (middle, json!({"type": "sphere", "sphere": {"radius": radius}})),
            Bumper::Capsule { middle, radius, height } => {
                (middle, json!({"type": "capsule", "capsule": {"radius": radius, "height": height}}))
            }
            Bumper::Hull(sides) => (Vec3::ZERO, json!({"type": "convex", "convex": {"mesh": self.bare_mesh(&name, sides.as_flattened())}})),
            Bumper::Mesh => {
                let triangles = bare_triangles(&body.mesh, scale);
                (Vec3::ZERO, json!({"type": "trimesh", "trimesh": {"mesh": self.bare_mesh(&name, &triangles)}}))
            }
        };
        let mut node = json!({"name": name, "extensions": {BODIES: {"collider": {"shape": self.shapes.len()}}}});
        put(&mut node, "translation", (middle / scale).to_array(), [0.0; 3]);
        put(&mut node, "scale", scale.recip().to_array(), [1.0; 3]);
        self.shapes.push(shape);
        self.nodes.push(node);
    }
    /// A mesh of nothing but triangles.
    fn bare_mesh(&mut self, name: &str, corners: &[Vec3]) -> usize {
        let mut known: HashMap<[u32; 3], u32> = HashMap::new();
        let mut points = vec![];
        let index = |p: &Vec3| {
            *known.entry(p.to_array().map(f32::to_bits)).or_insert_with(|| {
                points.push(*p);
                points.len() as u32 - 1
            })
        };
        let indices: Vec<u32> = corners.iter().map(index).collect();
        let primitive = json!({"attributes": {"POSITION": self.places(&points)}, "indices": self.bin.indices(&indices)});
        self.meshes.push(json!({"name": name, "primitives": [primitive]}));
        self.meshes.len() - 1
    }
    fn pack(self, name: &str, roots: &[usize]) -> serde_json::Result<Vec<u8>> {
        let mut root = json!({
            "asset": {"version": "2.0", "generator": "Kiln"},
            "scene": 0,
            "scenes": [{"name": name}],
        });
        let mut used = vec![];
        if !self.shapes.is_empty() {
            used.extend([SHAPES, BODIES]);
            root["extensions"] = json!({SHAPES: {"shapes": self.shapes}});
        }
        if self.glows {
            used.push(STRENGTH);
        }
        // glTF allows no empty lists.
        if !roots.is_empty() {
            root["scenes"][0]["nodes"] = json!(roots);
        }
        // One texture for each picture, under the same number.
        let textures = (0..self.images.len()).map(|i| json!({"source": i})).collect();
        for (key, list) in
            [("nodes", self.nodes), ("meshes", self.meshes), ("materials", self.materials), ("textures", textures), ("images", self.images)]
        {
            if !list.is_empty() {
                root[key] = Value::Array(list);
            }
        }
        if !used.is_empty() {
            root["extensionsUsed"] = json!(used);
        }
        self.bin.pack(root)
    }
}

/// The corners of all triangles at a scale. One that turns the mesh inside out turns the triangles back.
fn bare_triangles(mesh: &Mesh, scale: Vec3) -> Vec<Vec3> {
    let is_mirrored = scale.element_product() < 0.0;
    let turned = |[a, b, c]: [u32; 3]| if is_mirrored { [a, c, b] } else { [a, b, c] };
    mesh.triangles().corners.into_iter().flat_map(|t| turned(t).map(|c| mesh.point(mesh.corner_point(c)) * scale)).collect()
}
/// Writes a part of a node's place, unless it is what glTF takes without it.
fn put<const N: usize>(node: &mut Value, key: &str, now: [f32; N], plain: [f32; N]) {
    if now != plain {
        node[key] = json!(now.as_slice());
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/game/tests.rs"]
mod tests;
