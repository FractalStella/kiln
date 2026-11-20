//! The Build data model: [`BuildScene`] is the 3D level / model scene that the World, Animate and Library tabs build on.
//!
//! * A scene is a flat list of [`Object`]s (meshes, lights, cameras, spawn markers, empties, bones) linked into a hierarchy by `parent`.
//! * Meshes live in `Arc<EMesh>` so undo snapshots / clones of the whole scene are O(objects), never O(vertices).
//!   Mutate with [`Object::mesh_mut`] (copy-on-write) which also bumps the object's `rev`.
//! * Two generation counters drive every cache (GPU buffers, BVHs, render bundles): `BuildScene::gen` changes on any *structural*
//!   change (objects added/removed/reparented, visibility, materials, mesh edits) and `xgen` on any transform change.
//!   Anything that mutates the public fields directly must call [`BuildScene::touch`] (structure) or [`BuildScene::touch_xf`].
//! * Materials point at textures of the shared library (`Shared::textures`, by id) - Build never owns pixels.
//! * Rotation is Euler XYZ in radians (three.js / glTF convention, Y up, -Z forward for cameras and lights).
use super::emesh::*;
use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, sync::{atomic::{AtomicU64, Ordering}, Arc}};

pub type ObjId = u32;
pub type MatId = u32;

static GEN: AtomicU64 = AtomicU64::new(1);
/// Process-wide monotonically increasing revision counter.
pub fn next_gen() -> u64 { GEN.fetch_add(1, Ordering::Relaxed) }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjKind { Mesh, Light, Spawn, Empty, Bone, Camera }
impl ObjKind { pub fn label(self) -> &'static str { match self { ObjKind::Mesh => "mesh", ObjKind::Light => "light", ObjKind::Spawn => "spawn", ObjKind::Empty => "marker", ObjKind::Bone => "bone", ObjKind::Camera => "camera" } } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightKind { Omni, Spot, Dir }
/// Light parameters. `color` is sRGB 0..1. `angle` is the spot half-angle in degrees.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Light { pub kind: LightKind, pub color: [f32; 3], pub energy: f32, pub range: f32, pub angle: f32 }
impl Default for Light { fn default() -> Self { Light { kind: LightKind::Omni, color: [1.0, 0.85, 0.63], energy: 1.5, range: 8.0, angle: 40.0 } } }
/// Camera parameters (vertical fov in degrees). Cameras look down their local -Z axis.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CameraData { pub fov: f32, pub near: f32, pub far: f32 }
impl Default for CameraData { fn default() -> Self { CameraData { fov: 50.0, near: 0.1, far: 100.0 } } }

/// Collision flag, exported as a node-name suffix that Godot's importer understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Collision { None, Trimesh, Convex, ColOnly, ConvColOnly }
impl Collision {
    pub const ALL: [Collision; 5] = [Collision::None, Collision::Trimesh, Collision::Convex, Collision::ColOnly, Collision::ConvColOnly];
    pub fn suffix(self) -> &'static str { match self { Collision::None => "", Collision::Trimesh => "-col", Collision::Convex => "-convcol", Collision::ColOnly => "-colonly", Collision::ConvColOnly => "-convcolonly" } }
    pub fn label(self) -> &'static str { match self { Collision::None => "No collider", Collision::Trimesh => "Mesh + collider (-col)", Collision::Convex => "Mesh + convex collider (-convcol)", Collision::ColOnly => "Collider only (-colonly)", Collision::ConvColOnly => "Convex collider only (-convcolonly)" } }
    /// 0 = no collider, 1 = visible mesh + collider, 2 = collider only (invisible in game).
    pub fn role(self) -> u8 { match self { Collision::None => 0, Collision::Trimesh | Collision::Convex => 1, Collision::ColOnly | Collision::ConvColOnly => 2 } }
    pub fn convex(self) -> bool { matches!(self, Collision::Convex | Collision::ConvColOnly) }
    fn parts(role: u8, convex: bool) -> Collision { match (role, convex) { (1, false) => Collision::Trimesh, (1, true) => Collision::Convex, (2, false) => Collision::ColOnly, (2, true) => Collision::ConvColOnly, _ => Collision::None } }
    pub fn with_role(self, role: u8) -> Collision { Self::parts(role, self.convex()) }
    /// No effect while there is no collider.
    pub fn with_convex(self, convex: bool) -> Collision { Self::parts(self.role(), convex) }
}

/// A shape key (morph target): absolute vertex positions, must match the mesh's vertex count.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Morph { pub name: String, pub weight: f32, #[serde(skip)] pub verts: Vec<P3> }

/// A mesh turned into a fog wall: exported to Godot as Area3D + FogVolume sized to the mesh's bounds, never as a model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FogVol { pub color: [f32; 3], pub density: f32, pub edge: f32, pub ellipsoid: bool, pub blocks: bool,
    #[serde(default)] pub emission: [f32; 3], #[serde(default)] pub height_falloff: f32,
    /// 0 box, 1 ellipsoid, 2 cylinder, 3 cone. Older projects only have `ellipsoid`.
    #[serde(default)] pub shape: u8,
    /// Godot's density texture, as a generated 3D noise: frequency, 0 = none.
    #[serde(default)] pub noise: f32 }
impl Default for FogVol { fn default() -> Self { FogVol { color: [0.8, 0.85, 0.9], density: 1.0, edge: 0.1, ellipsoid: false, blocks: false, emission: [0.0; 3], height_falloff: 0.0, shape: 0, noise: 0.0 } } }
impl FogVol { pub fn kind(&self) -> u8 { if self.ellipsoid { 1 } else { self.shape } } }

/// glTF-style skin of a mesh: per welded vertex up to four joints (indices into `joints`) with weights; `ibm[i]` = inverse bind matrix of `joints[i]` (column-major).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Skin { pub joints: Vec<ObjId>, pub ibm: Vec<[f32; 16]>, pub j: Vec<[u16; 4]>, pub w: Vec<[f32; 4]> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjId, pub name: String, pub kind: ObjKind,
    /// Local transform (relative to `parent`). `rot` = Euler XYZ radians.
    pub pos: [f32; 3], pub rot: [f32; 3], pub scl: [f32; 3],
    pub parent: Option<ObjId>, pub visible: bool, pub locked: bool, pub collision: Collision,
    /// Custom properties, exported as glTF `extras` (Godot reads them as node metadata).
    pub props: std::collections::BTreeMap<String, String>,
    #[serde(skip)] pub mesh: Arc<EMesh>,
    pub light: Option<Light>, pub cam: Option<CameraData>,
    /// Bone length along local +Y (children start at the tail).
    pub length: f32,
    /// Mirror-X editing for mesh vertex moves.
    pub sym_x: bool,
    /// Smooth shading: corner normals averaged across faces within 60 degrees (hard edges stay hard).
    #[serde(default)] pub smooth: bool,
    pub morphs: Vec<Morph>,
    /// Imported glTF skin (deformed on the GPU in the viewport by the joint objects' poses). Additive: absent in older projects.
    #[serde(default)] pub skin: Option<Skin>,
    #[serde(default)] pub fog: Option<FogVol>,
    /// Hole shape: drawn as a red cage and never exported; "Cut holes" subtracts it from the meshes it touches.
    #[serde(default)] pub cutter: bool,
    /// The only mesh this hole shape cuts. None = every visible, unlocked mesh it touches.
    #[serde(default)] pub cutter_target: Option<ObjId>,
    /// A reference image to model over: drawn in the view, never exported.
    #[serde(default)] pub reference: bool,
    /// Engine settings of this light, camera or mesh.
    #[serde(default)] pub engine: crate::unity::Opts,
    #[serde(default)] pub links: crate::unity::Links,
    /// Geometry revision (not serialised): changes whenever `mesh`, materials of faces, colours or morphs change.
    #[serde(skip, default = "next_gen")] pub rev: u64,
    /// Modifier stack (see `modifiers.rs`), applied for display and export; the mesh above stays the base. Additive: absent in older projects.
    #[serde(default)] pub mods: Vec<super::modifiers::Modifier>,
    /// Smooth-shading angle limit as a cosine (None = 60 degrees). Set by Smooth by Angle.
    #[serde(default)] pub smooth_cos: Option<f32>,
    /// A flat picture in the level: shown as a textured quad, exported as Sprite3D (image) or AnimatedSprite3D (Rig asset).
    #[serde(default)] pub sprite: Option<Sprite>,
    /// Level layer (0 = Default, k = `BuildScene::layers[k - 1]`).
    #[serde(default)] pub layer: u16,
    /// Library shape settings (Level), editable until Finish.
    #[serde(default)] pub shape: Option<super::shapes::ShapeParams>,
    /// Terrain grid (Level): the mesh is (n+1)^2 vertices over size x size metres, sculpted by the Terrain tool.
    #[serde(default)] pub terrain: Option<super::terrain::TerrainInfo>,
}
/// Sprite settings (Godot's SpriteBase3D). The quad mesh is the sprite's size at `pixel_size`, centred like Godot's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sprite { /** Rig asset name (AnimatedSprite3D); None = a still image */ pub rig: Option<String>, pub clip: String, pub autoplay: bool, pub speed: f32,
    pub w: u32, pub h: u32, pub pixel_size: f32, /** 0 off, 1 always faces the camera, 2 turns round Y only */ pub billboard: u8, pub shaded: bool, pub double_sided: bool, /** 0 blend, 1 discard (cutout), 2 hash */ pub alpha: u8, pub flip_h: bool, pub tint: [f32; 4] }
impl Default for Sprite { fn default() -> Self { Sprite { rig: None, clip: String::new(), autoplay: true, speed: 1.0, w: 1, h: 1, pixel_size: 0.01, billboard: 0, shaded: false, double_sided: true, alpha: 1, flip_h: false, tint: [1.0; 4] } } }
impl Object {
    pub fn new(id: ObjId, name: &str, kind: ObjKind) -> Self {
        Object { id, name: name.into(), kind, pos: [0.0; 3], rot: [0.0; 3], scl: [1.0; 3], parent: None, visible: true, locked: false, collision: Collision::None, fog: None, cutter: false, cutter_target: None, reference: false, engine: Default::default(), links: Default::default(), props: Default::default(),
            mesh: Arc::new(EMesh::default()), light: None, cam: None, length: 1.0, sym_x: false, smooth: false, morphs: vec![], skin: None, rev: next_gen(), mods: vec![], smooth_cos: None, sprite: None, layer: 0, shape: None, terrain: None }
    }
    pub fn is_mesh(&self) -> bool { self.kind == ObjKind::Mesh }
    /// A copy without the per-vertex data (shape keys, skin weights) or modifiers: for inspectors and display copies.
    pub fn clone_light(&self) -> Object {
        Object { id: self.id, name: self.name.clone(), kind: self.kind, pos: self.pos, rot: self.rot, scl: self.scl, parent: self.parent, visible: self.visible, locked: self.locked, collision: self.collision, props: self.props.clone(), mesh: self.mesh.clone(),
            light: self.light.clone(), cam: self.cam.clone(), length: self.length, sym_x: self.sym_x, smooth: self.smooth, morphs: vec![], skin: None, fog: self.fog.clone(), cutter: self.cutter, cutter_target: self.cutter_target, reference: self.reference,
            engine: self.engine.clone(), links: self.links.clone(), rev: self.rev, mods: vec![], smooth_cos: self.smooth_cos, sprite: self.sprite.clone(), layer: self.layer, shape: self.shape.clone(), terrain: self.terrain.clone() }
    }
    pub fn quat(&self) -> Quat { Quat::from_euler(EulerRot::XYZ, self.rot[0], self.rot[1], self.rot[2]) }
    pub fn local_matrix(&self) -> Mat4 { Mat4::from_scale_rotation_translation(Vec3::from(self.scl), self.quat(), Vec3::from(self.pos)) }
    /// Copy-on-write access to the mesh; bumps `rev` so GPU/BVH caches rebuild.
    pub fn mesh_mut(&mut self) -> &mut EMesh { self.rev = next_gen(); Arc::make_mut(&mut self.mesh) }
    pub fn set_local(&mut self, m: Mat4) {
        let (s, q, t) = m.to_scale_rotation_translation(); let (x, y, z) = q.to_euler(EulerRot::XYZ);
        self.pos = t.to_array(); self.rot = [x, y, z]; self.scl = s.to_array();
    }
    /// The mesh's skin when it matches the current vertex count (what the renderer / picker / exporter deform with).
    pub fn valid_skin(&self) -> Option<&Skin> { self.skin.as_ref().filter(|s| self.is_mesh() && !s.joints.is_empty() && s.j.len() == self.mesh.verts.len() && s.w.len() == s.j.len()) }
    /// Shape keys that are active and match the mesh.
    pub fn active_morphs(&self) -> impl Iterator<Item = &Morph> { let n = self.mesh.verts.len(); self.morphs.iter().filter(move |k| k.weight != 0.0 && k.verts.len() == n) }
    /// Drop shape keys whose vertex count no longer matches the mesh. Returns true if any were dropped.
    pub fn fix_morphs(&mut self) -> bool { let n = self.mesh.verts.len(); if self.morphs.iter().any(|m| m.verts.len() != n) { self.morphs.clear(); true } else { false } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlphaMode { Opaque, Cutout, Blend }
impl AlphaMode { pub fn label(self) -> &'static str { match self { AlphaMode::Opaque => "Opaque", AlphaMode::Cutout => "Cutout (alpha test)", AlphaMode::Blend => "Blend" } } }

/// Surface material. `tex` is a `Shared` texture id; `color` / `emissive` are sRGB 0..1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub id: MatId, pub name: String, pub tex: Option<u32>, pub color: [f32; 3], pub shader: Option<u32>, pub unlit: bool, pub alpha: AlphaMode, pub cutoff: f32,
    pub double_sided: bool, pub emissive: [f32; 3], pub emissive_strength: f32, pub roughness: f32, pub metallic: f32, pub foliage_tag: Option<String>,
    /// SHADERS tab shader (`ShaderDef::id`) rendered live and exported as `.gdshader` + `ShaderMaterial`. Additive: absent in older projects.
    #[serde(default)] pub shader_id: Option<String>,
    #[serde(default)] pub engine: crate::unity::Opts,
    #[serde(default)] pub links: crate::unity::Links,
    /// Starred in the Level texture browser.
    #[serde(default)] pub fav: bool,
}
impl Material {
    pub fn new(id: MatId, name: &str, tex: Option<u32>) -> Self {
        Material { fav: false, engine: Default::default(), links: Default::default(), id, name: name.into(), tex, color: [1.0; 3], shader: None, unlit: false, alpha: AlphaMode::Opaque, cutoff: 0.5, double_sided: false, emissive: [0.0; 3], emissive_strength: 1.0, roughness: 1.0, metallic: 0.0, foliage_tag: None, shader_id: None }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fog { pub on: bool, pub color: [f32; 3], pub exp: bool, pub near: f32, pub far: f32, pub density: f32,
    /// Unity's Exponential Squared (with `exp`). Godot has no such mode and gets plain exponential.
    #[serde(default)] pub exp2: bool,
    #[serde(default = "one")] pub light_energy: f32, #[serde(default)] pub sun_scatter: f32, #[serde(default)] pub aerial: f32, #[serde(default = "one")] pub sky_affect: f32,
    #[serde(default)] pub height: f32, #[serde(default)] pub height_density: f32, #[serde(default = "one")] pub curve: f32,
    /// Strength reached at `far` in depth mode (Godot's fog_density there).
    #[serde(default = "one")] pub strength: f32 }
fn one() -> f32 { 1.0 }
impl Default for Fog { fn default() -> Self { Fog { on: false, color: [0.5; 3], exp: false, near: 10.0, far: 100.0, density: 0.01, exp2: false, light_energy: 1.0, sun_scatter: 0.0, aerial: 0.0, sky_affect: 1.0, height: 0.0, height_density: 0.0, curve: 1.0, strength: 1.0 } } }
/// Godot's volumetric fog, with Godot's defaults. Fills the view up to `length`; fog walls need it on, which bundles do by themselves.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vol { pub on: bool, pub density: f32, pub albedo: [f32; 3], pub emission: [f32; 3], pub emission_energy: f32, pub gi_inject: f32, pub anisotropy: f32, pub length: f32, pub detail_spread: f32, pub ambient_inject: f32, pub sky_affect: f32, pub temporal: bool, pub temporal_amount: f32 }
impl Default for Vol { fn default() -> Self { Vol { on: false, density: 0.05, albedo: [1.0; 3], emission: [0.0; 3], emission_energy: 1.0, gi_inject: 1.0, anisotropy: 0.2, length: 64.0, detail_spread: 2.0, ambient_inject: 0.0, sky_affect: 1.0, temporal: true, temporal_amount: 0.9 } } }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sky { pub top: [f32; 3], pub horizon: [f32; 3], pub ground: [f32; 3] }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sun { pub on: bool, pub color: [f32; 3], pub energy: f32, pub yaw: f32, pub pitch: f32 }
/// Level environment (sky, fog, ambient, sun) - exported to Godot as an Environment resource + DirectionalLight3D.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Env { /// Every other engine setting (see unity/mod.rs).
    #[serde(default)] pub extra: crate::unity::Opts, #[serde(default)] pub sky_physical: bool, #[serde(default)] pub sky_panorama: bool, #[serde(default)] pub links: crate::unity::Links, #[serde(default)] pub vol: Vol, pub fog: Fog, pub sky: Sky, pub ambient: [f32; 3], pub ambient_energy: f32, pub sun: Sun, pub tonemap: String, pub glow: bool, pub glow_intensity: f32 }
fn hex(h: u32) -> [f32; 3] { [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0] }
impl Default for Env {
    fn default() -> Self {
        Env { extra: Default::default(), sky_physical: false, sky_panorama: false, links: Default::default(), vol: Vol::default(), fog: Fog { on: true, color: hex(0x2a2622), exp: false, near: 6.0, far: 40.0, density: 0.04, ..Default::default() }, sky: Sky { top: hex(0x1b1d24), horizon: hex(0x4a3b30), ground: hex(0x14110e) },
            ambient: hex(0x8a7f70), ambient_energy: 0.6, sun: Sun { on: true, color: hex(0xffe2b8), energy: 0.9, yaw: 35.0, pitch: -50.0 }, tonemap: "filmic".into(), glow: false, glow_intensity: 0.6 }
    }
}
impl Env { /// Unit vector pointing *from the scene towards the sun*... negated: direction the light travels.
    /// What Unity's single fog setting shows for this environment: (on, mode 0 linear 1 exponential 2 exponential squared, colour, density). Volumetric fog has no Unity equivalent:
    /// with normal fog off it becomes exponential fog of the same density and colour.
    pub fn unity_fog(&self) -> (bool, u8, [f32; 3], f32) {
        if self.fog.on { return (true, if !self.fog.exp { 0 } else if self.fog.exp2 { 2 } else { 1 }, self.fog.color, self.fog.density); }
        if self.vol.on { let v = &self.vol; let e = v.emission.map(|x| x * v.emission_energy); let c = [0, 1, 2].map(|k| (v.albedo[k] * self.ambient[k] * self.ambient_energy + e[k]).min(1.0)); return (true, 1, c, v.density); }
        (false, 0, self.fog.color, self.fog.density)
    }
    pub fn sun_dir(&self) -> Vec3 { let (y, p) = (self.sun.yaw.to_radians(), self.sun.pitch.to_radians()); Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos()) } }

/// The Build scene. See the module docs for the invariants.
#[derive(Clone, Serialize, Deserialize)]
pub struct BuildScene {
    pub name: String,
    /// Snap grid in metres.
    pub grid: f32,
    /// Texture density: texels per metre for the automatic box-UV projection.
    pub texel: f32,
    pub materials: Vec<Material>,
    pub objects: Vec<Object>,
    pub env: Env,
    /// ANIMATE tab: animation clips (object / bone / shape-key tracks). Additive: absent in older projects.
    #[serde(default)] pub anims: Vec<crate::tabs::animate::clip::Anim>,
    /// Folder of the last Godot bundle export, and whether saving the project re-exports into it. Not undoable (see `BuildTab::restore`).
    #[serde(default)] pub godot_dir: Option<std::path::PathBuf>,
    #[serde(default)] pub godot_sync: bool,
    /// Whether bundles carry the sky, fog, ambient light and sun.
    #[serde(default = "yes")] pub export_env: bool,
    /// Level texture lock: moving a brush carries its world-aligned textures along (off: object-aligned textures stay put in the world).
    #[serde(default = "yes")] pub tex_lock: bool,
    /// Level layer names (layer 0 is "Default" and has no entry).
    #[serde(default)] pub layers: Vec<String>,
    /// Level navigation mesh for AI (Godot NavigationRegion3D baked when the level starts).
    #[serde(default)] pub nav: Option<super::terrain::NavOpts>,
    /// Baked lighting: Godot LightmapGI + lightmap UVs on import; Unity marks the level static for its lightmapper.
    #[serde(default)] pub bake_gi: bool,
    pub next_obj: ObjId, pub next_mat: MatId,
    #[serde(skip, default = "next_gen")] pub sgen: u64,
    #[serde(skip, default = "next_gen")] pub xgen: u64,
    #[serde(skip)] index: HashMap<ObjId, usize>,
    #[serde(skip)] names: HashSet<String>,
    #[serde(skip)] name_next: HashMap<String, u32>,
}
fn yes() -> bool { true }
impl Default for BuildScene {
    fn default() -> Self { BuildScene { name: "untitled".into(), grid: 0.5, texel: 32.0, materials: vec![], objects: vec![], env: Env::default(), anims: vec![], godot_dir: None, godot_sync: false, export_env: true, tex_lock: true, layers: vec![], nav: None, bake_gi: false, next_obj: 1, next_mat: 1, sgen: next_gen(), xgen: next_gen(), index: HashMap::new(), names: HashSet::new(), name_next: HashMap::new() } }
}

impl BuildScene {
    /// Mark a structural change (add/remove/visibility/material/mesh...). Invalidates GPU buffers & bundles.
    pub fn touch(&mut self) { self.sgen = next_gen(); self.xgen = self.sgen; }
    /// Mark a pure transform change (cheap: only the instance matrices are re-uploaded).
    pub fn touch_xf(&mut self) { self.xgen = next_gen(); }
    pub fn reindex(&mut self) { self.index = self.objects.iter().enumerate().map(|(i, o)| (o.id, i)).collect(); self.names = self.objects.iter().map(|o| o.name.clone()).collect(); self.name_next.clear(); self.next_obj = self.next_obj.max(self.objects.iter().map(|o| o.id + 1).max().unwrap_or(1)); }
    pub fn idx(&self, id: ObjId) -> Option<usize> {
        if let Some(&i) = self.index.get(&id) { if self.objects.get(i).is_some_and(|o| o.id == id) { return Some(i); } }
        self.objects.iter().position(|o| o.id == id)
    }
    pub fn obj(&self, id: ObjId) -> Option<&Object> { self.idx(id).map(|i| &self.objects[i]) }
    pub fn obj_mut(&mut self, id: ObjId) -> Option<&mut Object> { self.idx(id).map(move |i| &mut self.objects[i]) }
    pub fn mat(&self, id: MatId) -> Option<&Material> { self.materials.iter().find(|m| m.id == id) }
    pub fn mat_mut(&mut self, id: MatId) -> Option<&mut Material> { self.materials.iter_mut().find(|m| m.id == id) }

    pub fn alloc_obj_id(&mut self) -> ObjId { let i = self.next_obj.max(1); self.next_obj = i + 1; i }
    pub fn new_material(&mut self, name: &str, tex: Option<u32>) -> MatId {
        let id = self.next_mat.max(self.materials.iter().map(|m| m.id + 1).max().unwrap_or(1)); self.next_mat = id + 1;
        self.materials.push(Material::new(id, name, tex)); self.touch(); id
    }
    /// Add a new object (name made unique). Returns its id.
    pub fn add_object(&mut self, name: &str, kind: ObjKind) -> ObjId {
        let id = self.alloc_obj_id(); let name = self.unique_name_fast(name);
        self.objects.push(Object::new(id, &name, kind)); self.index.insert(id, self.objects.len() - 1); self.touch(); id
    }
    pub fn add_mesh_object(&mut self, name: &str, mesh: EMesh) -> ObjId { let id = self.add_object(name, ObjKind::Mesh); self.obj_mut(id).unwrap().mesh = Arc::new(mesh); id }
    /// O(1) amortised unique name using a cached name set (call `reindex()` after renaming objects directly).
    fn unique_name_fast(&mut self, base: &str) -> String {
        if self.names.len() != self.objects.len() { self.names = self.objects.iter().map(|o| o.name.clone()).collect(); self.name_next.clear(); }
        let n = if !self.names.contains(base) { base.to_string() } else {
            let stem = { let t = base.trim_end_matches(|c: char| c.is_ascii_digit()); let t = t.trim_end_matches(['.', '_']); if t.is_empty() { base } else { t } }.to_string();
            let mut i = self.name_next.get(&stem).copied().unwrap_or(1); loop { let c = format!("{stem}.{i:03}"); i += 1; if !self.names.contains(&c) { self.name_next.insert(stem, i); break c; } } };
        self.names.insert(n.clone()); n
    }
    pub fn unique_name(&self, base: &str, skip: Option<ObjId>) -> String {
        let names: HashSet<&str> = self.objects.iter().filter(|o| Some(o.id) != skip).map(|o| o.name.as_str()).collect();
        if !names.contains(base) { return base.to_string(); }
        let stem = { let t = base.trim_end_matches(|c: char| c.is_ascii_digit()); let t = t.trim_end_matches(['.', '_']); if t.is_empty() { base } else { t } };
        for i in 1.. { let n = format!("{stem}.{i:03}"); if !names.contains(n.as_str()) { return n; } }
        unreachable!()
    }
    pub fn is_descendant(&self, o: &Object, anc: ObjId) -> bool {
        let (mut p, mut n) = (o.parent.and_then(|p| self.obj(p)), 0);
        while let Some(q) = p { if q.id == anc { return true; } n += 1; if n > 64 { break; } p = q.parent.and_then(|p| self.obj(p)); } false
    }
    pub fn depth_of(&self, o: &Object) -> usize { let (mut d, mut p) = (0, o.parent.and_then(|p| self.obj(p))); while let Some(q) = p { d += 1; if d > 64 { break; } p = q.parent.and_then(|p| self.obj(p)); } d }
    /// Object indices in outliner order (parents before children, DFS) with their depth. Cycles/orphans are appended at depth 0.
    pub fn ordered(&self) -> Vec<(usize, usize)> {
        let mut kids: HashMap<Option<ObjId>, Vec<usize>> = HashMap::new();
        for (i, o) in self.objects.iter().enumerate() { let k = o.parent.filter(|p| self.idx(*p).is_some()); kids.entry(k).or_default().push(i); }
        let mut out = vec![]; let mut seen = HashSet::new();
        fn walk(s: &BuildScene, k: Option<ObjId>, d: usize, kids: &HashMap<Option<ObjId>, Vec<usize>>, out: &mut Vec<(usize, usize)>, seen: &mut HashSet<usize>) {
            for &i in kids.get(&k).map(|v| v.as_slice()).unwrap_or(&[]) { if !seen.insert(i) { continue; } out.push((i, d)); walk(s, Some(s.objects[i].id), d + 1, kids, out, seen); }
        }
        walk(self, None, 0, &kids, &mut out, &mut seen);
        for i in 0..self.objects.len() { if seen.insert(i) { out.push((i, 0)); } }
        out
    }
    /// World matrices aligned with `objects` (cycle-safe, memoised, O(n)).
    pub fn world_matrices(&self) -> Vec<Mat4> {
        let n = self.objects.len(); let mut w: Vec<Option<Mat4>> = vec![None; n];
        let par: Vec<Option<usize>> = self.objects.iter().map(|o| o.parent.and_then(|p| self.idx(p))).collect();
        for i in 0..n {
            if w[i].is_some() { continue; }
            let mut chain = vec![i]; let mut c = i; let mut guard = 0;
            while let Some(p) = par[c] { if w[p].is_some() || chain.contains(&p) || guard > 4096 { break; } chain.push(p); c = p; guard += 1; }
            for &k in chain.iter().rev() {
                let base = match par[k] { Some(p) if w[p].is_some() => w[p].unwrap(), _ => Mat4::IDENTITY };
                w[k] = Some(base * self.objects[k].local_matrix());
            }
        }
        w.into_iter().map(|m| m.unwrap_or(Mat4::IDENTITY)).collect()
    }
    /// Local-space bounding box of a mesh object.
    pub fn local_bounds(o: &Object) -> (glam::Vec3, glam::Vec3) {
        o.mesh.verts.iter().map(|p| glam::Vec3::from(*p)).fold((glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)), |(a, b), p| (a.min(p), b.max(p)))
    }
    pub fn world_of(&self, id: ObjId) -> Mat4 {
        let mut m = Mat4::IDENTITY; let mut cur = self.obj(id); let mut n = 0;
        while let Some(o) = cur { m = o.local_matrix() * m; n += 1; if n > 64 { break; } cur = o.parent.and_then(|p| self.obj(p)); } m
    }
    /// Visibility including ancestors, aligned with `objects`.
    pub fn effective_visible(&self) -> Vec<bool> {
        self.objects.iter().map(|o| { if !o.visible { return false; } let (mut p, mut n) = (o.parent.and_then(|p| self.obj(p)), 0); while let Some(q) = p { if !q.visible { return false; } n += 1; if n > 64 { break; } p = q.parent.and_then(|p| self.obj(p)); } true }).collect()
    }
    /// Delete objects; their children keep their world transform and are re-parented to the deleted object's parent.
    pub fn delete_objects(&mut self, ids: &HashSet<ObjId>) {
        let world: HashMap<ObjId, Mat4> = self.objects.iter().filter(|o| o.parent.is_some_and(|p| ids.contains(&p)) && !ids.contains(&o.id)).map(|o| (o.id, self.world_of(o.id))).collect();
        let parents: HashMap<ObjId, Option<ObjId>> = self.objects.iter().map(|o| (o.id, o.parent)).collect();
        for (cid, wm) in world {
            let mut p = parents[&cid]; let mut g = 0; while let Some(q) = p { if !ids.contains(&q) || g > 64 { break; } p = parents.get(&q).copied().flatten(); g += 1; }
            let pm = p.map(|p| self.world_of(p)).unwrap_or(Mat4::IDENTITY);
            if let Some(o) = self.obj_mut(cid) { o.set_local(pm.inverse() * wm); o.parent = p; }
        }
        self.objects.retain(|o| !ids.contains(&o.id)); self.reindex(); self.touch();
    }
    /// Re-parent keeping the world transform. Returns false if it would create a cycle.
    pub fn set_parent(&mut self, child: ObjId, parent: Option<ObjId>) -> bool {
        if let Some(p) = parent { if p == child { return false; } if let Some(po) = self.obj(p) { if self.is_descendant(po, child) { return false; } } }
        let w = self.world_of(child); let pm = parent.map(|p| self.world_of(p)).unwrap_or(Mat4::IDENTITY);
        if let Some(o) = self.obj_mut(child) { o.set_local(pm.inverse() * w); o.parent = parent; } self.touch(); true
    }
    /// World-space bounding box of an object (mesh bounds transformed; markers get a small box).
    pub fn world_bounds(&self, i: usize, w: &Mat4) -> (Vec3, Vec3) {
        let o = &self.objects[i];
        let (mn, mx) = if o.is_mesh() && !o.mesh.verts.is_empty() { let b = o.mesh.bounds(); (b.min, b.max) } else if o.kind == ObjKind::Bone { (Vec3::new(-0.1, 0.0, -0.1) * o.length, Vec3::new(0.1, o.length, 0.1)) } else { (Vec3::splat(-0.3), Vec3::splat(0.3)) };
        let (mut a, mut b) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for k in 0..8 { let c = Vec3::new(if k & 1 == 0 { mn.x } else { mx.x }, if k & 2 == 0 { mn.y } else { mx.y }, if k & 4 == 0 { mn.z } else { mx.z }); let p = w.transform_point3(c); a = a.min(p); b = b.max(p); }
        (a, b)
    }
    /// Joint matrices of a skinned mesh (index into `objects`): `inverse(mesh world) * joint world * inverse bind`, i.e. mesh-local skinning
    /// (the mesh's own transform is then applied as usual). `world` is aligned with `objects`. `None` when the object has no valid skin.
    pub fn skin_matrices(&self, i: usize, world: &[Mat4]) -> Option<Vec<Mat4>> {
        let o = self.objects.get(i)?; let sk = o.valid_skin()?; let inv = world.get(i)?.inverse();
        Some(sk.joints.iter().enumerate().map(|(k, id)| { let jw = self.idx(*id).and_then(|ji| world.get(ji).copied()).unwrap_or(Mat4::IDENTITY); inv * jw * sk.ibm.get(k).map_or(Mat4::IDENTITY, Mat4::from_cols_array) }).collect())
    }
    /// One-line skin health for the inspector: `None` for unskinned objects.
    pub fn skin_status(&self, o: &Object) -> Option<String> {
        let sk = o.skin.as_ref()?; let missing = sk.joints.iter().filter(|j| self.idx(**j).is_none()).count();
        Some(if o.valid_skin().is_none() { format!("Skin: invalid ({} weights for {} vertices) - shown unskinned", sk.j.len(), o.mesh.verts.len()) }
            else if missing > 0 { format!("Skin: {} joints, {missing} missing", sk.joints.len()) } else { format!("Skin: {} joints OK", sk.joints.len()) })
    }
    pub fn tri_count(&self) -> usize { self.objects.iter().map(|o| o.mesh.tri_count()).sum() }
    /// Keep skins valid after an edit, using the previous undo state: joints that were deleted hand their vertices to the nearest
    /// surviving ancestor (or the mesh itself) with an inverse bind chosen so nothing moves, and a mesh whose vertex count changed
    /// gets its weights transferred by position (exact copies for untouched vertices, blended neighbours for new ones).
    pub fn fix_skins(&mut self, prev: &BuildScene) -> bool {
        if !self.objects.iter().any(|o| o.skin.is_some()) { return false; }
        let (pw, nw) = (prev.world_matrices(), self.world_matrices()); let mut changed = false;
        for i in 0..self.objects.len() {
            let (oid, nverts) = { let o = &self.objects[i]; if o.skin.is_none() || !o.is_mesh() { continue; } (o.id, o.mesh.verts.len()) };
            let mut sk = self.objects[i].skin.clone().unwrap(); let mut dirty = false;
            for k in 0..sk.joints.len() {
                let jid = sk.joints[k]; if jid == oid || self.idx(jid).is_some() { continue; }
                let Some(pi) = prev.idx(jid) else { continue };
                let mut a = prev.objects[pi].parent; let mut g = 0; while let Some(q) = a { if self.idx(q).is_some() || g > 64 { break; } a = prev.obj(q).and_then(|o| o.parent); g += 1; }
                let tgt = a.filter(|q| self.idx(*q).is_some()).unwrap_or(oid); let tw = nw[self.idx(tgt).unwrap()];
                let ibm = sk.ibm.get(k).map_or(Mat4::IDENTITY, Mat4::from_cols_array);
                let nb = tw.inverse() * pw[pi] * ibm; if k < sk.ibm.len() { sk.ibm[k] = nb.to_cols_array(); }
                sk.joints[k] = tgt; dirty = true;
            }
            // weights follow the vertices: a new vertex count transfers by position; the same count re-maps vertices that were reordered
            // (moved vertices keep their own weights, a plain move must not re-skin them)
            let po = prev.obj(oid).filter(|po| !Arc::ptr_eq(&po.mesh, &self.objects[i].mesh) && po.skin.as_ref().is_some_and(|s| s.j.len() == po.mesh.verts.len() && s.w.len() == s.j.len()));
            if let Some(po) = po.filter(|q| sk.j.len() == nverts || sk.j.len() == q.mesh.verts.len()) {
                let ps = po.skin.as_ref().unwrap(); let nv = &self.objects[i].mesh.verts;
                let (j, w) = transfer_weights_ex(&po.mesh.verts, &ps.j, &ps.w, nv, po.mesh.verts.len() == nv.len());
                if j != sk.j || w != sk.w { sk.j = j; sk.w = w; dirty = true; }
            }
            if dirty { let o = &mut self.objects[i]; o.skin = Some(sk); o.rev = next_gen(); changed = true; }
        }
        if changed { self.touch(); } changed
    }
}

/// Per new vertex: the weights of the old vertex at the same place, else an inverse-distance blend of the 4 nearest old vertices.
/// Never leaves a vertex unweighted while any old vertex is weighted (falls back to the nearest weighted old vertex, no search cap).
#[cfg(test)] pub fn transfer_weights(old: &[[f32; 3]], oj: &[[u16; 4]], ow: &[[f32; 4]], new: &[[f32; 3]]) -> (Vec<[u16; 4]>, Vec<[f32; 4]>) { transfer_weights_ex(old, oj, ow, new, false) }
/// `keep_index` (same vertex count): vertex `i` keeps old vertex `i`'s weights unless it now sits exactly on another old vertex (reordered).
pub fn transfer_weights_ex(old: &[[f32; 3]], oj: &[[u16; 4]], ow: &[[f32; 4]], new: &[[f32; 3]], keep_index: bool) -> (Vec<[u16; 4]>, Vec<[f32; 4]>) {
    use rayon::prelude::*;
    if old.is_empty() { return (vec![[0; 4]; new.len()], vec![[0.0; 4]; new.len()]); }
    let weighted = |i: usize| ow[i].iter().any(|w| *w > 0.0);
    let nearest_weighted = |p: Vec3| -> Option<usize> { (0..old.len()).filter(|&i| weighted(i)).min_by(|&a, &b| Vec3::from(old[a]).distance_squared(p).total_cmp(&Vec3::from(old[b]).distance_squared(p))) };
    let (mut mn, mut mx) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)); for p in old { mn = mn.min(Vec3::from(*p)); mx = mx.max(Vec3::from(*p)); }
    let ext = (mx - mn).max_element().max(1e-4); let cell = (ext / (old.len() as f32).cbrt().max(1.0)).max(1e-4); let eps = ext * 1e-5;
    let key = |p: Vec3| { let q = ((p - mn) / cell).floor(); (q.x as i32, q.y as i32, q.z as i32) };
    let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new(); for (i, p) in old.iter().enumerate() { grid.entry(key(Vec3::from(*p))).or_default().push(i as u32); }
    let res: Vec<([u16; 4], [f32; 4])> = new.par_iter().enumerate().map(|(vi, p)| {
        let p = Vec3::from(*p); let c = key(p); let mut best: Vec<(f32, u32)> = vec![];
        let own = keep_index && vi < old.len() && weighted(vi); if own && Vec3::from(old[vi]).distance(p) <= eps { return (oj[vi], ow[vi]); }
        for r in 0..48i32 {
            for x in -r..=r { for y in -r..=r { for z in -r..=r { if x.abs().max(y.abs()).max(z.abs()) != r { continue; }
                if let Some(v) = grid.get(&(c.0 + x, c.1 + y, c.2 + z)) { for &i in v { best.push((Vec3::from(old[i as usize]).distance_squared(p), i)); } } } } }
            // a ring of radius r only guarantees neighbours closer than (r) cells
            if best.len() >= 4 { best.sort_by(|a, b| a.0.total_cmp(&b.0)); if best[3].0.sqrt() <= r as f32 * cell { break; } }
        }
        let fallback = || nearest_weighted(p).map(|i| (oj[i], ow[i])).unwrap_or(([0; 4], [0.0; 4]));
        best.sort_by(|a, b| a.0.total_cmp(&b.0)); best.truncate(4);
        if let Some(&(d, i)) = best.first() { if d.sqrt() <= eps && weighted(i as usize) { return (oj[i as usize], ow[i as usize]); } }
        if own { return (oj[vi], ow[vi]); } // same vertex count, moved: keep its own weights
        if best.is_empty() { return fallback(); }
        let mut acc: Vec<(u16, f32)> = vec![];
        for (d, i) in &best { let f = 1.0 / d.max(1e-12); for k in 0..4 { let (jj, ww) = (oj[*i as usize][k], ow[*i as usize][k]); if ww <= 0.0 { continue; } match acc.iter_mut().find(|e| e.0 == jj) { Some(e) => e.1 += ww * f, None => acc.push((jj, ww * f)) } } }
        acc.sort_by(|a, b| b.1.total_cmp(&a.1)); acc.truncate(4); let t: f32 = acc.iter().map(|e| e.1).sum(); let (mut j, mut w) = ([0u16; 4], [0f32; 4]);
        if t > 0.0 { for (k, e) in acc.iter().enumerate() { j[k] = e.0; w[k] = e.1 / t; } (j, w) } else { fallback() }
    }).collect();
    res.into_iter().unzip()
}

/// Displayed vertex positions (mesh-local) of a mesh: shape keys blended, then linear-blend skinned with `mats` (from `skin_matrices`).
/// `None` when neither applies (the rest positions are the displayed ones). Same maths as the renderer's GPU path.
pub fn deformed_verts(o: &Object, mats: Option<&[Mat4]>) -> Option<Vec<P3>> {
    use rayon::prelude::*;
    let act: Vec<&Morph> = o.active_morphs().collect(); let sk = mats.and(o.valid_skin()); if act.is_empty() && sk.is_none() { return None; }
    let m = &*o.mesh;
    Some(m.verts.par_iter().enumerate().map(|(i, b)| {
        let mut p = *b; for k in &act { for c in 0..3 { p[c] += k.weight * (k.verts[i][c] - b[c]); } }
        if let (Some(sk), Some(mats)) = (sk, mats) { let (j, w) = (sk.j[i], sk.w[i]); let mut acc = Vec3::ZERO; let mut ws = 0.0;
            for k in 0..4 { if w[k] > 0.0 { if let Some(mm) = mats.get(j[k] as usize) { acc += mm.transform_point3(Vec3::from(p)) * w[k]; ws += w[k]; } } }
            if ws > 1e-6 { p = (acc / ws).to_array(); } }
        p
    }).collect())
}

// ---------------------------------------------------------------- persistence
fn put_u32(o: &mut Vec<u8>, v: u32) { o.extend_from_slice(&v.to_le_bytes()); }
fn put_f32s(o: &mut Vec<u8>, v: &[f32]) { o.extend_from_slice(bytemuck::cast_slice(v)); }
/// Binary + zlib encoding of an object's mesh and shape keys (the JSON scene file keeps everything else).
pub fn encode_mesh(m: &EMesh, morphs: &[Morph]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(m.verts.len() * 12 + m.faces.len() * 64);
    put_u32(&mut raw, 0x4b4d4531); put_u32(&mut raw, m.verts.len() as u32); put_u32(&mut raw, m.faces.len() as u32);
    for p in &m.verts { put_f32s(&mut raw, p); }
    for f in &m.faces {
        put_u32(&mut raw, f.v.len() as u32); for &i in &f.v { put_u32(&mut raw, i); }
        put_u32(&mut raw, f.m.map(|x| x + 1).unwrap_or(0)); raw.push(f.tag); raw.push(f.c.is_some() as u8 | (f.tx.auto as u8) << 1 | (f.tx.world as u8) << 2); raw.extend_from_slice(&[0, 0]);
        put_f32s(&mut raw, &[f.tx.ox, f.tx.oy, f.tx.sx, f.tx.sy, f.tx.rot]);
        for u in &f.uv { put_f32s(&mut raw, u); }
        if let Some(c) = &f.c { for k in c { put_f32s(&mut raw, k); } }
    }
    put_u32(&mut raw, morphs.len() as u32);
    for mo in morphs { for p in &mo.verts { put_f32s(&mut raw, p); } }
    use std::io::Write; let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast()); let _ = z.write_all(&raw); z.finish().unwrap_or_default()
}
pub fn decode_mesh(bytes: &[u8], morphs: &mut [Morph]) -> Option<EMesh> {
    use std::io::Read; let mut raw = vec![]; flate2::read::ZlibDecoder::new(bytes).read_to_end(&mut raw).ok()?;
    let mut pos = 0usize;
    let u32r = |pos: &mut usize| -> Option<u32> { let b = raw.get(*pos..*pos + 4)?; *pos += 4; Some(u32::from_le_bytes(b.try_into().ok()?)) };
    let f32r = |raw: &[u8], pos: &mut usize| -> Option<f32> { let b = raw.get(*pos..*pos + 4)?; *pos += 4; Some(f32::from_le_bytes(b.try_into().ok()?)) };
    if u32r(&mut pos)? != 0x4b4d4531 { return None; }
    let (nv, nf) = (u32r(&mut pos)? as usize, u32r(&mut pos)? as usize);
    let mut m = EMesh { verts: Vec::with_capacity(nv), faces: Vec::with_capacity(nf) };
    for _ in 0..nv { m.verts.push([f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?]); }
    for _ in 0..nf {
        let n = u32r(&mut pos)? as usize; let mut v = Vec::with_capacity(n); for _ in 0..n { v.push(u32r(&mut pos)?); }
        let mt = u32r(&mut pos)?; let tag = *raw.get(pos)?; let fl = *raw.get(pos + 1)?; pos += 4;
        let tx = Tx { ox: f32r(&raw, &mut pos)?, oy: f32r(&raw, &mut pos)?, sx: f32r(&raw, &mut pos)?, sy: f32r(&raw, &mut pos)?, rot: f32r(&raw, &mut pos)?, auto: fl & 2 != 0, world: fl & 4 != 0 };
        let mut uv = Vec::with_capacity(n); for _ in 0..n { uv.push([f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?]); }
        let c = if fl & 1 != 0 { let mut c = Vec::with_capacity(n); for _ in 0..n { c.push([f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?]); } Some(c) } else { None };
        m.faces.push(Face { v, m: if mt == 0 { None } else { Some(mt - 1) }, uv, c, tx, tag });
    }
    if let Some(nm) = u32r(&mut pos) { for mo in morphs.iter_mut().take(nm as usize) { mo.verts.clear(); for _ in 0..nv { match (f32r(&raw, &mut pos), f32r(&raw, &mut pos), f32r(&raw, &mut pos)) { (Some(a), Some(b), Some(c)) => mo.verts.push([a, b, c]), _ => break } } } }
    Some(m)
}

impl BuildScene {
    /// Serialise to namespaced entries: `scene.json` plus one `mesh/<id>.bin` per mesh object (encoded in parallel).
    pub fn to_entries(&self) -> Vec<(String, Vec<u8>)> {
        use rayon::prelude::*;
        let mut out = vec![("scene.json".to_string(), serde_json::to_vec(self).unwrap_or_default())];
        let blobs: Vec<(String, Vec<u8>)> = self.objects.par_iter().filter(|o| o.is_mesh()).map(|o| (format!("mesh/{}.bin", o.id), encode_mesh(&o.mesh, &o.morphs))).collect();
        out.extend(blobs); out
    }
    pub fn from_entries(e: &HashMap<String, Vec<u8>>) -> Option<BuildScene> {
        use rayon::prelude::*;
        let mut s: BuildScene = crate::project::parse(e.get("scene.json")?)?;
        let meshes: Vec<(ObjId, Option<(EMesh, Vec<Morph>)>)> = s.objects.par_iter().map(|o| { let mut mo = o.morphs.clone(); let m = e.get(&format!("mesh/{}.bin", o.id)).and_then(|b| { let r = decode_mesh(b, &mut mo); if r.is_none() { crate::project::note_damage(format!("mesh {}", o.name)); } r }); (o.id, m.map(|m| (m, mo))) }).collect();
        for (id, m) in meshes { if let (Some((m, mo)), Some(o)) = (m, s.objects.iter_mut().find(|o| o.id == id)) { o.mesh = Arc::new(m); o.morphs = mo; } }
        s.reindex(); s.touch(); Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn hierarchy_and_delete_keep_world() {
        let mut s = BuildScene::default(); let a = s.add_object("A", ObjKind::Empty); let b = s.add_object("B", ObjKind::Empty); let c = s.add_object("C", ObjKind::Empty);
        s.obj_mut(a).unwrap().pos = [1.0, 0.0, 0.0]; s.obj_mut(b).unwrap().pos = [0.0, 2.0, 0.0]; s.obj_mut(c).unwrap().pos = [0.0, 0.0, 3.0];
        assert!(s.set_parent(b, Some(a))); assert!(s.set_parent(c, Some(b))); assert!(!s.set_parent(a, Some(c)));
        let w = s.world_of(c).transform_point3(Vec3::ZERO); assert!((w - Vec3::new(0.0, 0.0, 3.0)).length() < 1e-5);
        s.delete_objects(&[b].into()); let w2 = s.world_of(c).transform_point3(Vec3::ZERO); assert!((w2 - w).length() < 1e-5); assert_eq!(s.obj(c).unwrap().parent, Some(a));
        assert_eq!(s.world_matrices()[s.idx(c).unwrap()].transform_point3(Vec3::ZERO), w);
    }
    #[test] fn unique_names() { let mut s = BuildScene::default(); s.add_object("Box", ObjKind::Mesh); s.add_object("Box", ObjKind::Mesh); s.add_object("Box", ObjKind::Mesh); let n: Vec<_> = s.objects.iter().map(|o| o.name.clone()).collect(); assert_eq!(n, ["Box", "Box.001", "Box.002"]); }
    #[test] fn entries_roundtrip() {
        let mut s = BuildScene::default(); let m = s.new_material("m", Some(3)); let id = s.add_mesh_object("Floor", make_box(2.0, 1.0, 2.0)); s.obj_mut(id).unwrap().mesh_mut().faces[0].m = Some(m);
        s.obj_mut(id).unwrap().mesh_mut().faces[1].c = Some(vec![[0.5, 0.25, 1.0]; 4]);
        let e: HashMap<String, Vec<u8>> = s.to_entries().into_iter().collect(); let r = BuildScene::from_entries(&e).unwrap();
        let o = r.obj(id).unwrap(); assert_eq!(o.mesh.faces.len(), 6); assert_eq!(o.mesh.faces[0].m, Some(m)); assert_eq!(o.mesh.faces[1].c.as_ref().unwrap()[2], [0.5, 0.25, 1.0]); assert_eq!(r.materials[0].tex, Some(3));
    }
    #[test] fn clone_shares_meshes() { let mut s = BuildScene::default(); let id = s.add_mesh_object("a", make_box(1.0, 1.0, 1.0)); let c = s.clone(); assert!(Arc::ptr_eq(&s.obj(id).unwrap().mesh, &c.obj(id).unwrap().mesh)); s.obj_mut(id).unwrap().mesh_mut(); assert!(!Arc::ptr_eq(&s.obj(id).unwrap().mesh, &c.obj(id).unwrap().mesh)); }
}
