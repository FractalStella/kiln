use super::{Kind, emesh::*};
use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

pub type ObjId = u32;
pub type MatId = u32;

static GEN: AtomicU64 = AtomicU64::new(1);
pub fn next_gen() -> u64 {
    GEN.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjKind {
    Mesh,
    Light,
    Spawn,
    Empty,
    Bone,
    Camera,
}
impl ObjKind {
    pub fn label(self) -> &'static str {
        match self {
            ObjKind::Mesh => "mesh",
            ObjKind::Light => "light",
            ObjKind::Spawn => "spawn",
            ObjKind::Empty => "marker",
            ObjKind::Bone => "bone",
            ObjKind::Camera => "camera",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightKind {
    Omni,
    Spot,
    Dir,
    Area,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Light {
    pub kind: LightKind,
    pub color: [f32; 3],
    pub energy: f32,
    pub range: f32,
    pub angle: f32,
    #[serde(default = "soft_size")]
    pub size: f32,
}
fn soft_size() -> f32 {
    0.25
}
impl Default for Light {
    fn default() -> Self {
        Light { kind: LightKind::Omni, color: [1.0, 0.85, 0.63], energy: 1.5, range: 8.0, angle: 40.0, size: 0.25 }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CameraData {
    pub fov: f32,
    pub near: f32,
    pub far: f32,
}
impl Default for CameraData {
    fn default() -> Self {
        CameraData { fov: 50.0, near: 0.1, far: 100.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Collision {
    None,
    Trimesh,
    Convex,
    ColOnly,
    ConvColOnly,
}
impl Collision {
    pub const ALL: [Collision; 5] = [Collision::None, Collision::Trimesh, Collision::Convex, Collision::ColOnly, Collision::ConvColOnly];
    pub fn suffix(self) -> &'static str {
        match self {
            Collision::None => "",
            Collision::Trimesh => "-col",
            Collision::Convex => "-convcol",
            Collision::ColOnly => "-colonly",
            Collision::ConvColOnly => "-convcolonly",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Collision::None => "No collider",
            Collision::Trimesh => "Mesh + collider (-col)",
            Collision::Convex => "Mesh + convex collider (-convcol)",
            Collision::ColOnly => "Collider only (-colonly)",
            Collision::ConvColOnly => "Convex collider only (-convcolonly)",
        }
    }
    pub fn role(self) -> u8 {
        match self {
            Collision::None => 0,
            Collision::Trimesh | Collision::Convex => 1,
            Collision::ColOnly | Collision::ConvColOnly => 2,
        }
    }
    pub fn convex(self) -> bool {
        matches!(self, Collision::Convex | Collision::ConvColOnly)
    }
    fn parts(role: u8, convex: bool) -> Collision {
        match (role, convex) {
            (1, false) => Collision::Trimesh,
            (1, true) => Collision::Convex,
            (2, false) => Collision::ColOnly,
            (2, true) => Collision::ConvColOnly,
            _ => Collision::None,
        }
    }
    pub fn with_role(self, role: u8) -> Collision {
        Self::parts(role, self.convex())
    }
    pub fn with_convex(self, convex: bool) -> Collision {
        Self::parts(self.role(), convex)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Morph {
    pub name: String,
    pub weight: f32,
    #[serde(skip)]
    pub verts: Vec<P3>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FogVol {
    pub color: [f32; 3],
    pub density: f32,
    pub edge: f32,
    pub ellipsoid: bool,
    pub blocks: bool,
    #[serde(default)]
    pub emission: [f32; 3],
    #[serde(default)]
    pub height_falloff: f32,
    #[serde(default)]
    pub shape: u8,
    #[serde(default)]
    pub noise: f32,
}
impl Default for FogVol {
    fn default() -> Self {
        FogVol {
            color: [0.8, 0.85, 0.9],
            density: 1.0,
            edge: 0.1,
            ellipsoid: false,
            blocks: false,
            emission: [0.0; 3],
            height_falloff: 0.0,
            shape: 0,
            noise: 0.0,
        }
    }
}
impl FogVol {
    pub fn kind(&self) -> u8 {
        if self.ellipsoid { 1 } else { self.shape }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Skin {
    pub joints: Vec<ObjId>,
    pub ibm: Vec<[f32; 16]>,
    pub j: Vec<[u16; 4]>,
    pub w: Vec<[f32; 4]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Object {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lattice: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phys: Option<Box<super::physics::Phys>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rig: Option<Box<super::rig::RigData>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multires: Option<Box<super::multires::Multires>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<super::curves::Curve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instanced_from: Option<ObjId>,
    #[serde(default)]
    pub instance_state: u64,
    #[serde(default)]
    pub empty_shape: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<super::text3d::TextShape>,
    pub id: ObjId,
    pub name: String,
    pub kind: ObjKind,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scl: [f32; 3],
    pub parent: Option<ObjId>,
    pub visible: bool,
    pub locked: bool,
    pub collision: Collision,
    pub props: std::collections::BTreeMap<String, String>,
    #[serde(skip)]
    pub mesh: Arc<EMesh>,
    pub light: Option<Light>,
    pub cam: Option<CameraData>,
    pub length: f32,
    pub sym_x: bool,
    #[serde(default)]
    pub smooth: bool,
    pub morphs: Vec<Morph>,
    #[serde(default)]
    pub skin: Option<Skin>,
    #[serde(default)]
    pub fog: Option<FogVol>,
    #[serde(default)]
    pub cutter: bool,
    #[serde(default)]
    pub cutter_target: Option<ObjId>,
    #[serde(default)]
    pub reference: bool,
    #[serde(default)]
    pub engine: crate::godot_props::Opts,
    #[serde(default)]
    pub links: crate::godot_props::Links,
    #[serde(skip, default = "next_gen")]
    pub rev: u64,
    #[serde(default)]
    pub mods: Vec<super::modifiers::Modifier>,
    #[serde(default)]
    pub smooth_cos: Option<f32>,
    #[serde(default)]
    pub sprite: Option<Sprite>,
    #[serde(default)]
    pub layer: u16,
    #[serde(default)]
    pub shape: Option<super::shapes::ShapeParams>,
    #[serde(default)]
    pub terrain: Option<super::terrain::TerrainInfo>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sprite {
    pub rig: Option<String>,
    pub clip: String,
    pub autoplay: bool,
    pub speed: f32,
    pub w: u32,
    pub h: u32,
    pub pixel_size: f32,
    pub billboard: u8,
    pub shaded: bool,
    pub double_sided: bool,
    pub alpha: u8,
    pub flip_h: bool,
    pub tint: [f32; 4],
}
impl Default for Sprite {
    fn default() -> Self {
        Sprite {
            rig: None,
            clip: String::new(),
            autoplay: true,
            speed: 1.0,
            w: 1,
            h: 1,
            pixel_size: 0.01,
            billboard: 0,
            shaded: false,
            double_sided: true,
            alpha: 1,
            flip_h: false,
            tint: [1.0; 4],
        }
    }
}
impl Object {
    /// Lets go of the other objects of its scene, for a copy that goes to another one, where their numbers mean other objects.
    /// Only the parent and the skeleton that are in `along` stay.
    pub fn leave_scene(&mut self, along: &HashSet<ObjId>) {
        self.parent = self.parent.filter(|p| along.contains(p));
        self.skin.take_if(|skin| !skin.joints.iter().all(|j| along.contains(j)));
        self.cutter_target = None;
        (self.collection, self.instance, self.instanced_from) = (None, None, None);
        if let Some(phys) = &mut self.phys {
            phys.hair = None;
        }
        if let Some(rig) = &mut self.rig {
            (rig.group, rig.custom) = (None, None);
            for c in &mut rig.constraints {
                (c.target, c.pole) = (None, None);
            }
        }
    }
    pub fn new(id: ObjId, name: &str, kind: ObjKind) -> Self {
        Object {
            multires: None,
            rig: None,
            phys: None,
            lattice: None,
            curve: None,
            collection: None,
            instance: None,
            instanced_from: None,
            instance_state: 0,
            empty_shape: 0,
            text: None,
            id,
            name: name.into(),
            kind,
            pos: [0.0; 3],
            rot: [0.0; 3],
            scl: [1.0; 3],
            parent: None,
            visible: true,
            locked: false,
            collision: Collision::None,
            fog: None,
            cutter: false,
            cutter_target: None,
            reference: false,
            engine: Default::default(),
            links: Default::default(),
            props: Default::default(),
            mesh: Arc::new(EMesh::default()),
            light: None,
            cam: None,
            length: 1.0,
            sym_x: false,
            smooth: false,
            morphs: vec![],
            skin: None,
            rev: next_gen(),
            mods: vec![],
            smooth_cos: None,
            sprite: None,
            layer: 0,
            shape: None,
            terrain: None,
        }
    }
    pub fn is_mesh(&self) -> bool {
        self.kind == ObjKind::Mesh
    }
    pub fn clone_light(&self) -> Object {
        Object {
            multires: self.multires.clone(),
            rig: self.rig.clone(),
            phys: self.phys.clone(),
            lattice: self.lattice,
            curve: self.curve.clone(),
            collection: self.collection,
            instance: self.instance,
            instanced_from: self.instanced_from,
            instance_state: self.instance_state,
            empty_shape: self.empty_shape,
            text: self.text.clone(),
            id: self.id,
            name: self.name.clone(),
            kind: self.kind,
            pos: self.pos,
            rot: self.rot,
            scl: self.scl,
            parent: self.parent,
            visible: self.visible,
            locked: self.locked,
            collision: self.collision,
            props: self.props.clone(),
            mesh: self.mesh.clone(),
            light: self.light.clone(),
            cam: self.cam.clone(),
            length: self.length,
            sym_x: self.sym_x,
            smooth: self.smooth,
            morphs: vec![],
            skin: None,
            fog: self.fog.clone(),
            cutter: self.cutter,
            cutter_target: self.cutter_target,
            reference: self.reference,
            engine: self.engine.clone(),
            links: self.links.clone(),
            rev: self.rev,
            mods: vec![],
            smooth_cos: self.smooth_cos,
            sprite: self.sprite.clone(),
            layer: self.layer,
            shape: self.shape.clone(),
            terrain: self.terrain.clone(),
        }
    }
    pub fn quat(&self) -> Quat {
        Quat::from_euler(EulerRot::XYZ, self.rot[0], self.rot[1], self.rot[2])
    }
    pub fn local_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(Vec3::from(self.scl), self.quat(), Vec3::from(self.pos))
    }
    pub fn mesh_mut(&mut self) -> &mut EMesh {
        self.rev = next_gen();
        Arc::make_mut(&mut self.mesh)
    }
    pub fn set_local(&mut self, m: Mat4) {
        let (s, q, t) = m.to_scale_rotation_translation();
        let (x, y, z) = q.to_euler(EulerRot::XYZ);
        self.pos = t.to_array();
        self.rot = [x, y, z];
        self.scl = s.to_array();
    }
    pub fn valid_skin(&self) -> Option<&Skin> {
        self.skin
            .as_ref()
            .filter(|s| self.is_mesh() && !s.joints.is_empty() && s.j.len() == self.mesh.verts.len() && s.w.len() == s.j.len())
    }
    /// The shape keys that have a place for every point of the mesh.
    pub fn fitting_morphs(&self) -> impl Iterator<Item = &Morph> {
        let n = self.mesh.verts.len();
        self.morphs.iter().filter(move |k| k.verts.len() == n)
    }
    pub fn active_morphs(&self) -> impl Iterator<Item = &Morph> {
        self.fitting_morphs().filter(|k| k.weight != 0.0)
    }
    pub fn fix_morphs(&mut self) -> bool {
        let n = self.mesh.verts.len();
        if self.morphs.iter().any(|m| m.verts.len() != n) {
            self.morphs.clear();
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlphaMode {
    Opaque,
    Cutout,
    Blend,
}
impl AlphaMode {
    pub fn label(self) -> &'static str {
        match self {
            AlphaMode::Opaque => "Opaque",
            AlphaMode::Cutout => "Cutout (alpha test)",
            AlphaMode::Blend => "Blend",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub id: MatId,
    pub name: String,
    pub tex: Option<u32>,
    pub color: [f32; 3],
    pub shader: Option<u32>,
    pub unlit: bool,
    pub alpha: AlphaMode,
    pub cutoff: f32,
    pub double_sided: bool,
    pub emissive: [f32; 3],
    pub emissive_strength: f32,
    pub roughness: f32,
    pub metallic: f32,
    pub foliage_tag: Option<String>,
    #[serde(default)]
    pub shader_id: Option<String>,
    #[serde(default)]
    pub engine: crate::godot_props::Opts,
    #[serde(default)]
    pub links: crate::godot_props::Links,
    #[serde(default)]
    pub fav: bool,
    #[serde(default, skip_serializing_if = "super::matmore::Coat::plain")]
    pub coat: super::matmore::Coat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nodes: Option<super::graph::Graph>,
}
impl Material {
    pub const NORMAL_LINKS: [&'static str; 2] = ["BaseMaterial3D.normal_texture", "Material._BumpMap"];
    pub fn normal_map(&self) -> Option<u32> {
        Self::NORMAL_LINKS.iter().find_map(|k| self.links.get(*k)?.parse().ok())
    }
    pub fn normal_strength(&self) -> f32 {
        self.engine.get("BaseMaterial3D.normal_scale").or_else(|| self.engine.get("Material._BumpScale")).map_or(1.0, |v| v[0])
    }
    pub fn set_normal_map(&mut self, texture: Option<u32>) {
        for k in Self::NORMAL_LINKS {
            match texture {
                Some(t) => {
                    self.links.insert(k.to_string(), t.to_string());
                }
                None => {
                    self.links.remove(k);
                }
            }
        }
        match texture {
            Some(_) => {
                self.engine.insert("BaseMaterial3D.normal_enabled".into(), [1.0, 0.0, 0.0, 0.0]);
            }
            None => {
                for k in ["BaseMaterial3D.normal_enabled", "BaseMaterial3D.normal_scale", "Material._BumpScale"] {
                    self.engine.remove(k);
                }
            }
        }
    }
    pub fn set_normal_strength(&mut self, strength: f32) {
        for k in ["BaseMaterial3D.normal_scale", "Material._BumpScale"] {
            self.engine.insert(k.into(), [strength, 0.0, 0.0, 0.0]);
        }
    }
    pub fn new(id: MatId, name: &str, tex: Option<u32>) -> Self {
        Material {
            nodes: None,
            coat: Default::default(),
            fav: false,
            engine: Default::default(),
            links: Default::default(),
            id,
            name: name.into(),
            tex,
            color: [1.0; 3],
            shader: None,
            unlit: false,
            alpha: AlphaMode::Opaque,
            cutoff: 0.5,
            double_sided: false,
            emissive: [0.0; 3],
            emissive_strength: 1.0,
            roughness: 1.0,
            metallic: 0.0,
            foliage_tag: None,
            shader_id: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fog {
    pub on: bool,
    pub color: [f32; 3],
    pub exp: bool,
    pub near: f32,
    pub far: f32,
    pub density: f32,
    #[serde(default)]
    pub exp2: bool,
    #[serde(default = "one")]
    pub light_energy: f32,
    #[serde(default)]
    pub sun_scatter: f32,
    #[serde(default)]
    pub aerial: f32,
    #[serde(default = "one")]
    pub sky_affect: f32,
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub height_density: f32,
    #[serde(default = "one")]
    pub curve: f32,
    #[serde(default = "one")]
    pub strength: f32,
}
fn one() -> f32 {
    1.0
}
impl Default for Fog {
    fn default() -> Self {
        Fog {
            on: false,
            color: [0.5; 3],
            exp: false,
            near: 10.0,
            far: 100.0,
            density: 0.01,
            exp2: false,
            light_energy: 1.0,
            sun_scatter: 0.0,
            aerial: 0.0,
            sky_affect: 1.0,
            height: 0.0,
            height_density: 0.0,
            curve: 1.0,
            strength: 1.0,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vol {
    pub on: bool,
    pub density: f32,
    pub albedo: [f32; 3],
    pub emission: [f32; 3],
    pub emission_energy: f32,
    pub gi_inject: f32,
    pub anisotropy: f32,
    pub length: f32,
    pub detail_spread: f32,
    pub ambient_inject: f32,
    pub sky_affect: f32,
    pub temporal: bool,
    pub temporal_amount: f32,
}
impl Default for Vol {
    fn default() -> Self {
        Vol {
            on: false,
            density: 0.05,
            albedo: [1.0; 3],
            emission: [0.0; 3],
            emission_energy: 1.0,
            gi_inject: 1.0,
            anisotropy: 0.2,
            length: 64.0,
            detail_spread: 2.0,
            ambient_inject: 0.0,
            sky_affect: 1.0,
            temporal: true,
            temporal_amount: 0.9,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sky {
    pub top: [f32; 3],
    pub horizon: [f32; 3],
    pub ground: [f32; 3],
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sun {
    pub on: bool,
    pub color: [f32; 3],
    pub energy: f32,
    pub yaw: f32,
    pub pitch: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Env {
    #[serde(default)]
    pub extra: crate::godot_props::Opts,
    #[serde(default)]
    pub sky_physical: bool,
    #[serde(default)]
    pub sky_panorama: bool,
    #[serde(default)]
    pub links: crate::godot_props::Links,
    #[serde(default)]
    pub vol: Vol,
    pub fog: Fog,
    pub sky: Sky,
    pub ambient: [f32; 3],
    pub ambient_energy: f32,
    pub sun: Sun,
    pub tonemap: String,
    pub glow: bool,
    pub glow_intensity: f32,
}
use crate::util::color::hex_to_f32 as hex;
impl Default for Env {
    fn default() -> Self {
        Env {
            extra: Default::default(),
            sky_physical: false,
            sky_panorama: false,
            links: Default::default(),
            vol: Vol::default(),
            fog: Fog { on: true, color: hex(0x2a2622), exp: false, near: 6.0, far: 40.0, density: 0.04, ..Default::default() },
            sky: Sky { top: hex(0x1b1d24), horizon: hex(0x4a3b30), ground: hex(0x14110e) },
            ambient: hex(0x8a7f70),
            ambient_energy: 0.6,
            sun: Sun { on: true, color: hex(0xffe2b8), energy: 0.9, yaw: 35.0, pitch: -50.0 },
            tonemap: "filmic".into(),
            glow: false,
            glow_intensity: 0.6,
        }
    }
}
impl Env {
    pub fn sun_dir(&self) -> Vec3 {
        let (y, p) = (self.sun.yaw.to_radians(), self.sun.pitch.to_radians());
        Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct BuildScene {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<super::viewtools::Note>,
    #[serde(default, skip_serializing_if = "super::physics::World::plain")]
    pub sim_world: super::physics::World,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bone_groups: Vec<super::rig::BoneGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drivers: Vec<crate::gfx::scene3d::animate::layers::Driver>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<super::collections::Collection>,
    pub name: String,
    pub grid: f32,
    pub texel: f32,
    pub materials: Vec<Material>,
    pub objects: Vec<Object>,
    pub env: Env,
    #[serde(default)]
    pub anims: Vec<crate::gfx::scene3d::animate::clip::Anim>,
    #[serde(default)]
    pub godot_dir: Option<std::path::PathBuf>,
    #[serde(default)]
    pub godot_sync: bool,
    #[serde(default = "yes")]
    pub export_env: bool,
    #[serde(default = "yes")]
    pub tex_lock: bool,
    #[serde(default)]
    pub layers: Vec<String>,
    #[serde(default)]
    pub nav: Option<super::terrain::NavOpts>,
    #[serde(default)]
    pub bake_gi: bool,
    pub next_obj: ObjId,
    pub next_mat: MatId,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub linked: std::collections::BTreeMap<ObjId, u32>,
    /// The name of the file it was last saved to, without the extension. Never saved: a copy under another name would
    /// keep the old one.
    #[serde(skip)]
    pub file: String,
    #[serde(skip, default = "next_gen")]
    pub sgen: u64,
    #[serde(skip, default = "next_gen")]
    pub xgen: u64,
    #[serde(skip)]
    index: HashMap<ObjId, usize>,
    #[serde(skip)]
    names: HashSet<String>,
    #[serde(skip)]
    name_next: HashMap<String, u32>,
}
fn yes() -> bool {
    true
}
/// What a scene is called that has neither a name nor a file.
pub const UNNAMED: &str = "scene";
impl Default for BuildScene {
    fn default() -> Self {
        BuildScene {
            drivers: vec![],
            bone_groups: vec![],
            sim_world: Default::default(),
            notes: vec![],
            collections: vec![],
            name: String::new(),
            grid: 0.5,
            texel: 32.0,
            materials: vec![],
            objects: vec![],
            env: Env::default(),
            anims: vec![],
            godot_dir: None,
            godot_sync: false,
            export_env: true,
            tex_lock: true,
            layers: vec![],
            nav: None,
            bake_gi: false,
            next_obj: 1,
            next_mat: 1,
            linked: Default::default(),
            file: String::new(),
            sgen: next_gen(),
            xgen: next_gen(),
            index: HashMap::new(),
            names: HashSet::new(),
            name_next: HashMap::new(),
        }
    }
}

/// `name` without the number at its end: "Box" for "Box 2", and for "Box.001" as other programs count.
fn name_stem(name: &str) -> &str {
    let t = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches(['.', '_', ' ']);
    if t.is_empty() { name } else { t }
}

/// The box around the box `mn`..`mx` once `w` has moved, turned and sized it.
pub fn box_through(w: &Mat4, mn: Vec3, mx: Vec3) -> (Vec3, Vec3) {
    (0..8)
        .map(|k| {
            let pick = |bit: usize, a: f32, b: f32| if k & bit == 0 { a } else { b };
            w.transform_point3(Vec3::new(pick(1, mn.x, mx.x), pick(2, mn.y, mx.y), pick(4, mn.z, mx.z)))
        })
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(p), b.max(p)))
}

impl BuildScene {
    /// An empty scene for Model. Models are put into scenes of the game that have their own sun and sky, so these
    /// don't go along unless the user asks for them; a level brings its own.
    pub fn new_model() -> Self {
        Self { export_env: false, ..Self::default() }
    }
    pub fn new_for(kind: Kind) -> Self {
        match kind {
            Kind::Model => Self::new_model(),
            Kind::Level => Self::default(),
        }
    }
    /// The name of the files an export makes: the one the user typed, else that of the scene's own file, so that two
    /// files never export over each other.
    pub fn file_name(&self) -> String {
        let named = |s: &str| !s.trim().is_empty();
        super::glb::slug([self.name.as_str(), &self.file].into_iter().find(|s| named(s)).unwrap_or(UNNAMED))
    }
    pub fn sharers(&self, id: ObjId) -> Vec<ObjId> {
        let Some(group) = self.linked.get(&id) else { return vec![] };
        self.linked
            .iter()
            .filter(|(other, g)| *g == group && **other != id && self.obj(**other).is_some_and(|o| o.is_mesh()))
            .map(|(other, _)| *other)
            .collect()
    }
    pub fn link_shape(&mut self, from: ObjId, to: ObjId) {
        let Some(mesh) = self.obj(from).filter(|o| o.is_mesh()).map(|o| (o.mesh.clone(), o.morphs.clone())) else { return };
        let group = match self.linked.get(&from) {
            Some(g) => *g,
            None => {
                let g = self.linked.values().copied().max().unwrap_or(0) + 1;
                self.linked.insert(from, g);
                g
            }
        };
        let Some(o) = self.obj_mut(to).filter(|o| o.is_mesh()) else { return };
        o.mesh = mesh.0;
        o.morphs = mesh.1;
        self.linked.insert(to, group);
    }
    pub fn make_single_user(&mut self, id: ObjId) -> bool {
        if self.sharers(id).is_empty() {
            return false;
        }
        self.linked.remove(&id);
        if let Some(o) = self.obj_mut(id) {
            o.mesh = std::sync::Arc::new((*o.mesh).clone());
            o.rev = next_gen();
        }
        true
    }
    pub fn sync_linked(&mut self) -> bool {
        if self.linked.is_empty() {
            return false;
        }
        let mut groups: std::collections::BTreeMap<u32, Vec<usize>> = Default::default();
        for (i, o) in self.objects.iter().enumerate() {
            if o.is_mesh() {
                if let Some(g) = self.linked.get(&o.id) {
                    groups.entry(*g).or_default().push(i);
                }
            }
        }
        let mut changed = false;
        for members in groups.values() {
            let Some(newest) = members.iter().copied().max_by_key(|i| self.objects[*i].rev) else { continue };
            let (mesh, morphs, rev) = (self.objects[newest].mesh.clone(), self.objects[newest].morphs.clone(), self.objects[newest].rev);
            for &i in members {
                if !std::sync::Arc::ptr_eq(&self.objects[i].mesh, &mesh) {
                    let o = &mut self.objects[i];
                    o.mesh = mesh.clone();
                    o.morphs = morphs.clone();
                    o.rev = rev;
                    changed = true;
                }
            }
        }
        changed
    }
    pub fn touch(&mut self) {
        self.sgen = next_gen();
        self.xgen = self.sgen;
    }
    pub fn touch_xf(&mut self) {
        self.xgen = next_gen();
    }
    pub fn reindex(&mut self) {
        self.index = self.objects.iter().enumerate().map(|(i, o)| (o.id, i)).collect();
        self.names = self.objects.iter().map(|o| o.name.clone()).collect();
        self.name_next.clear();
        self.next_obj = self.next_obj.max(self.objects.iter().map(|o| o.id + 1).max().unwrap_or(1));
    }
    pub fn idx(&self, id: ObjId) -> Option<usize> {
        if let Some(&i) = self.index.get(&id) {
            if self.objects.get(i).is_some_and(|o| o.id == id) {
                return Some(i);
            }
        }
        self.objects.iter().position(|o| o.id == id)
    }
    pub fn obj(&self, id: ObjId) -> Option<&Object> {
        self.idx(id).map(|i| &self.objects[i])
    }
    pub fn obj_mut(&mut self, id: ObjId) -> Option<&mut Object> {
        self.idx(id).map(move |i| &mut self.objects[i])
    }
    pub fn mat(&self, id: MatId) -> Option<&Material> {
        self.materials.iter().find(|m| m.id == id)
    }
    pub fn mat_mut(&mut self, id: MatId) -> Option<&mut Material> {
        self.materials.iter_mut().find(|m| m.id == id)
    }

    pub fn alloc_obj_id(&mut self) -> ObjId {
        let i = self.next_obj.max(1);
        self.next_obj = i + 1;
        i
    }
    pub fn new_material(&mut self, name: &str, tex: Option<u32>) -> MatId {
        let id = self.next_mat.max(self.materials.iter().map(|m| m.id + 1).max().unwrap_or(1));
        self.next_mat = id + 1;
        self.materials.push(Material::new(id, name, tex));
        self.touch();
        id
    }
    pub fn add_object(&mut self, name: &str, kind: ObjKind) -> ObjId {
        let id = self.alloc_obj_id();
        let name = self.unique_name_fast(name);
        self.objects.push(Object::new(id, &name, kind));
        self.index.insert(id, self.objects.len() - 1);
        self.touch();
        id
    }
    pub fn add_mesh_object(&mut self, name: &str, mesh: EMesh) -> ObjId {
        let id = self.add_object(name, ObjKind::Mesh);
        self.obj_mut(id).unwrap().mesh = Arc::new(mesh);
        id
    }
    fn unique_name_fast(&mut self, base: &str) -> String {
        if self.names.len() != self.objects.len() {
            self.names = self.objects.iter().map(|o| o.name.clone()).collect();
            self.name_next.clear();
        }
        let n = if !self.names.contains(base) {
            base.to_string()
        } else {
            let stem = name_stem(base).to_string();
            let mut i = self.name_next.get(&stem).copied().unwrap_or(2);
            loop {
                let c = format!("{stem} {i}");
                i += 1;
                if !self.names.contains(&c) {
                    self.name_next.insert(stem, i);
                    break c;
                }
            }
        };
        self.names.insert(n.clone());
        n
    }
    pub fn unique_name(&self, base: &str, skip: Option<ObjId>) -> String {
        let names: HashSet<&str> = self.objects.iter().filter(|o| Some(o.id) != skip).map(|o| o.name.as_str()).collect();
        if !names.contains(base) {
            return base.to_string();
        }
        let stem = name_stem(base);
        for i in 2.. {
            let n = format!("{stem} {i}");
            if !names.contains(n.as_str()) {
                return n;
            }
        }
        unreachable!()
    }
    pub fn is_descendant(&self, o: &Object, anc: ObjId) -> bool {
        let (mut p, mut n) = (o.parent.and_then(|p| self.obj(p)), 0);
        while let Some(q) = p {
            if q.id == anc {
                return true;
            }
            n += 1;
            if n > 64 {
                break;
            }
            p = q.parent.and_then(|p| self.obj(p));
        }
        false
    }
    /// The parent of this object, the parent of that one and so on. Ends after 64: a damaged file can hold a loop.
    pub fn ancestors(&self, id: ObjId) -> impl Iterator<Item = &Object> {
        std::iter::successors(self.obj(id), |o| o.parent.and_then(|p| self.obj(p))).skip(1).take(64)
    }
    pub fn depth_of(&self, id: ObjId) -> usize {
        self.ancestors(id).count()
    }
    pub fn ordered(&self) -> Vec<(usize, usize)> {
        let mut kids: HashMap<Option<ObjId>, Vec<usize>> = HashMap::new();
        for (i, o) in self.objects.iter().enumerate() {
            let k = o.parent.filter(|p| self.idx(*p).is_some());
            kids.entry(k).or_default().push(i);
        }
        let mut out = vec![];
        let mut seen = HashSet::new();
        fn walk(
            s: &BuildScene,
            k: Option<ObjId>,
            d: usize,
            kids: &HashMap<Option<ObjId>, Vec<usize>>,
            out: &mut Vec<(usize, usize)>,
            seen: &mut HashSet<usize>,
        ) {
            for &i in kids.get(&k).map(|v| v.as_slice()).unwrap_or(&[]) {
                if !seen.insert(i) {
                    continue;
                }
                out.push((i, d));
                walk(s, Some(s.objects[i].id), d + 1, kids, out, seen);
            }
        }
        walk(self, None, 0, &kids, &mut out, &mut seen);
        for i in 0..self.objects.len() {
            if seen.insert(i) {
                out.push((i, 0));
            }
        }
        out
    }
    pub fn world_matrices(&self) -> Vec<Mat4> {
        let n = self.objects.len();
        let mut w: Vec<Option<Mat4>> = vec![None; n];
        let par: Vec<Option<usize>> = self.objects.iter().map(|o| o.parent.and_then(|p| self.idx(p))).collect();
        for i in 0..n {
            if w[i].is_some() {
                continue;
            }
            let mut chain = vec![i];
            let mut c = i;
            let mut guard = 0;
            while let Some(p) = par[c] {
                if w[p].is_some() || chain.contains(&p) || guard > 4096 {
                    break;
                }
                chain.push(p);
                c = p;
                guard += 1;
            }
            for &k in chain.iter().rev() {
                let base = match par[k] {
                    Some(p) if w[p].is_some() => w[p].unwrap(),
                    _ => Mat4::IDENTITY,
                };
                w[k] = Some(base * self.objects[k].local_matrix());
            }
        }
        w.into_iter().map(|m| m.unwrap_or(Mat4::IDENTITY)).collect()
    }
    pub fn local_bounds(o: &Object) -> (glam::Vec3, glam::Vec3) {
        o.mesh
            .verts
            .iter()
            .map(|p| glam::Vec3::from(*p))
            .fold((glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)), |(a, b), p| (a.min(p), b.max(p)))
    }
    pub fn world_of(&self, id: ObjId) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        let mut cur = self.obj(id);
        let mut n = 0;
        while let Some(o) = cur {
            m = o.local_matrix() * m;
            n += 1;
            if n > 64 {
                break;
            }
            cur = o.parent.and_then(|p| self.obj(p));
        }
        m
    }
    pub fn effective_visible(&self) -> Vec<bool> {
        self.objects.iter().map(|o| o.visible && self.ancestors(o.id).all(|p| p.visible)).collect()
    }
    /// What a view draws and picks: the visible objects without those it puts aside (Isolate).
    pub fn visible_except(&self, aside: Option<&HashSet<ObjId>>) -> Vec<bool> {
        let mut shown = self.effective_visible();
        if let Some(aside) = aside {
            for (shown, o) in shown.iter_mut().zip(&self.objects) {
                *shown &= !aside.contains(&o.id);
            }
        }
        shown
    }
    pub fn delete_objects(&mut self, ids: &HashSet<ObjId>) {
        let world: HashMap<ObjId, Mat4> = self
            .objects
            .iter()
            .filter(|o| o.parent.is_some_and(|p| ids.contains(&p)) && !ids.contains(&o.id))
            .map(|o| (o.id, self.world_of(o.id)))
            .collect();
        let parents: HashMap<ObjId, Option<ObjId>> = self.objects.iter().map(|o| (o.id, o.parent)).collect();
        for (cid, wm) in world {
            let mut p = parents[&cid];
            let mut g = 0;
            while let Some(q) = p {
                if !ids.contains(&q) || g > 64 {
                    break;
                }
                p = parents.get(&q).copied().flatten();
                g += 1;
            }
            let pm = p.map(|p| self.world_of(p)).unwrap_or(Mat4::IDENTITY);
            if let Some(o) = self.obj_mut(cid) {
                o.set_local(pm.inverse() * wm);
                o.parent = p;
            }
        }
        self.objects.retain(|o| !ids.contains(&o.id));
        self.reindex();
        self.touch();
    }
    pub fn set_parent(&mut self, child: ObjId, parent: Option<ObjId>) -> bool {
        if let Some(p) = parent {
            if p == child {
                return false;
            }
            if let Some(po) = self.obj(p) {
                if self.is_descendant(po, child) {
                    return false;
                }
            }
        }
        let w = self.world_of(child);
        let pm = parent.map(|p| self.world_of(p)).unwrap_or(Mat4::IDENTITY);
        if let Some(o) = self.obj_mut(child) {
            o.set_local(pm.inverse() * w);
            o.parent = parent;
        }
        self.touch();
        true
    }
    pub fn world_bounds(&self, i: usize, w: &Mat4) -> (Vec3, Vec3) {
        let o = &self.objects[i];
        let (mn, mx) = if o.is_mesh() && !o.mesh.verts.is_empty() {
            let b = o.mesh.bounds();
            (b.min, b.max)
        } else if o.kind == ObjKind::Bone {
            (Vec3::new(-0.1, 0.0, -0.1) * o.length, Vec3::new(0.1, o.length, 0.1))
        } else {
            (Vec3::splat(-0.3), Vec3::splat(0.3))
        };
        box_through(w, mn, mx)
    }
    pub fn skin_matrices(&self, i: usize, world: &[Mat4]) -> Option<Vec<Mat4>> {
        let o = self.objects.get(i)?;
        let sk = o.valid_skin()?;
        let inv = world.get(i)?.inverse();
        Some(
            sk.joints
                .iter()
                .enumerate()
                .map(|(k, id)| {
                    let jw = self.idx(*id).and_then(|ji| world.get(ji).copied()).unwrap_or(Mat4::IDENTITY);
                    inv * jw * sk.ibm.get(k).map_or(Mat4::IDENTITY, Mat4::from_cols_array)
                })
                .collect(),
        )
    }
    pub fn skin_status(&self, o: &Object) -> Option<String> {
        let sk = o.skin.as_ref()?;
        let missing = sk.joints.iter().filter(|j| self.idx(**j).is_none()).count();
        Some(if o.valid_skin().is_none() {
            format!("Skin: invalid ({} weights for {} vertices) - shown unskinned", sk.j.len(), o.mesh.verts.len())
        } else if missing > 0 {
            format!("Skin: {} joints, {missing} missing", sk.joints.len())
        } else {
            format!("Skin: {} joints OK", sk.joints.len())
        })
    }
    pub fn tri_count(&self) -> usize {
        self.objects.iter().map(|o| o.mesh.tri_count()).sum()
    }
    fn carry_bind(&self, prev: &BuildScene, pw: &[Mat4], nw: &[Mat4], pi: usize, i: usize, sk: &mut Skin) -> bool {
        let Some(was) = prev.objects[pi].skin.as_ref().filter(|s| s.joints == sk.joints && s.ibm.len() == sk.ibm.len()) else {
            return false;
        };
        if pw[pi].determinant().abs() < 1e-9 {
            return false;
        }
        let carry = pw[pi].inverse() * nw[i];
        let mut changed = false;
        for k in 0..sk.joints.len() {
            let still = matches!((prev.idx(sk.joints[k]), self.idx(sk.joints[k])), (Some(a), Some(b)) if pw[a].abs_diff_eq(nw[b], 1e-5));
            if !still || k >= sk.ibm.len() {
                continue;
            }
            let want = Mat4::from_cols_array(&was.ibm[k]) * carry;
            if !Mat4::from_cols_array(&sk.ibm[k]).abs_diff_eq(want, 1e-6) {
                sk.ibm[k] = want.to_cols_array();
                changed = true;
            }
        }
        changed
    }
    pub fn follow_skins(&mut self, prev: &BuildScene, moved: &[ObjId]) {
        if moved.iter().all(|id| self.obj(*id).is_none_or(|o| o.skin.is_none())) {
            return;
        }
        let (pw, nw) = (prev.world_matrices(), self.world_matrices());
        for id in moved {
            let (Some(pi), Some(i)) = (prev.idx(*id), self.idx(*id)) else { continue };
            let Some(mut sk) = self.objects[i].skin.clone() else { continue };
            if self.carry_bind(prev, &pw, &nw, pi, i, &mut sk) {
                self.objects[i].skin = Some(sk);
                self.objects[i].rev = next_gen();
            }
        }
    }
    pub fn fix_skins(&mut self, prev: &BuildScene) -> bool {
        if !self.objects.iter().any(|o| o.skin.is_some()) {
            return false;
        }
        let (pw, nw) = (prev.world_matrices(), self.world_matrices());
        let mut changed = false;
        for i in 0..self.objects.len() {
            let (oid, nverts) = {
                let o = &self.objects[i];
                if o.skin.is_none() || !o.is_mesh() {
                    continue;
                }
                (o.id, o.mesh.verts.len())
            };
            let mut sk = self.objects[i].skin.clone().unwrap();
            let mut dirty = false;
            for k in 0..sk.joints.len() {
                let jid = sk.joints[k];
                if jid == oid || self.idx(jid).is_some() {
                    continue;
                }
                let Some(pi) = prev.idx(jid) else { continue };
                let mut a = prev.objects[pi].parent;
                let mut g = 0;
                while let Some(q) = a {
                    if self.idx(q).is_some() || g > 64 {
                        break;
                    }
                    a = prev.obj(q).and_then(|o| o.parent);
                    g += 1;
                }
                let tgt = a.filter(|q| self.idx(*q).is_some()).unwrap_or(oid);
                let tw = nw[self.idx(tgt).unwrap()];
                let ibm = sk.ibm.get(k).map_or(Mat4::IDENTITY, Mat4::from_cols_array);
                let nb = tw.inverse() * pw[pi] * ibm;
                if k < sk.ibm.len() {
                    sk.ibm[k] = nb.to_cols_array();
                }
                sk.joints[k] = tgt;
                dirty = true;
            }
            if let Some(pi) = prev.idx(oid) {
                if !pw[pi].abs_diff_eq(nw[i], 1e-5) {
                    dirty |= self.carry_bind(prev, &pw, &nw, pi, i, &mut sk);
                }
            }
            let po = prev.obj(oid).filter(|po| {
                !Arc::ptr_eq(&po.mesh, &self.objects[i].mesh)
                    && po.skin.as_ref().is_some_and(|s| s.j.len() == po.mesh.verts.len() && s.w.len() == s.j.len())
            });
            if let Some(po) = po.filter(|q| sk.j.len() == nverts || sk.j.len() == q.mesh.verts.len()) {
                let ps = po.skin.as_ref().unwrap();
                let nv = &self.objects[i].mesh.verts;
                // An edit that gave the new points weights of their own (Apply, a change of level, an import) keeps them.
                let own = sk.j.len() == nverts && (sk.j != ps.j || sk.w != ps.w);
                if !own {
                    let (j, w) = transfer_weights_ex(&po.mesh.verts, &ps.j, &ps.w, nv, po.mesh.verts.len() == nv.len());
                    if j != sk.j || w != sk.w {
                        sk.j = j;
                        sk.w = w;
                        dirty = true;
                    }
                }
            }
            if dirty {
                let o = &mut self.objects[i];
                o.skin = Some(sk);
                o.rev = next_gen();
                changed = true;
            }
        }
        if changed {
            self.touch();
        }
        changed
    }
}

#[cfg(test)]
pub fn transfer_weights(old: &[[f32; 3]], oj: &[[u16; 4]], ow: &[[f32; 4]], new: &[[f32; 3]]) -> (Vec<[u16; 4]>, Vec<[f32; 4]>) {
    transfer_weights_ex(old, oj, ow, new, false)
}
pub fn transfer_weights_ex(
    old: &[[f32; 3]],
    oj: &[[u16; 4]],
    ow: &[[f32; 4]],
    new: &[[f32; 3]],
    keep_index: bool,
) -> (Vec<[u16; 4]>, Vec<[f32; 4]>) {
    use rayon::prelude::*;
    if old.is_empty() {
        return (vec![[0; 4]; new.len()], vec![[0.0; 4]; new.len()]);
    }
    let weighted = |i: usize| ow[i].iter().any(|w| *w > 0.0);
    let nearest_weighted = |p: Vec3| -> Option<usize> {
        (0..old.len())
            .filter(|&i| weighted(i))
            .min_by(|&a, &b| Vec3::from(old[a]).distance_squared(p).total_cmp(&Vec3::from(old[b]).distance_squared(p)))
    };
    let (mut mn, mut mx) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in old {
        mn = mn.min(Vec3::from(*p));
        mx = mx.max(Vec3::from(*p));
    }
    let ext = (mx - mn).max_element().max(1e-4);
    let cell = (ext / (old.len() as f32).cbrt().max(1.0)).max(1e-4);
    let eps = ext * 1e-5;
    let key = |p: Vec3| {
        let q = ((p - mn) / cell).floor();
        (q.x as i32, q.y as i32, q.z as i32)
    };
    let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
    for (i, p) in old.iter().enumerate() {
        grid.entry(key(Vec3::from(*p))).or_default().push(i as u32);
    }
    let res: Vec<([u16; 4], [f32; 4])> = new
        .par_iter()
        .enumerate()
        .map(|(vi, p)| {
            let p = Vec3::from(*p);
            let c = key(p);
            let mut best: Vec<(f32, u32)> = vec![];
            let own = keep_index && vi < old.len() && weighted(vi);
            if own && Vec3::from(old[vi]).distance(p) <= eps {
                return (oj[vi], ow[vi]);
            }
            for r in 0..48i32 {
                for x in -r..=r {
                    for y in -r..=r {
                        for z in -r..=r {
                            if x.abs().max(y.abs()).max(z.abs()) != r {
                                continue;
                            }
                            if let Some(v) = grid.get(&(c.0 + x, c.1 + y, c.2 + z)) {
                                for &i in v {
                                    best.push((Vec3::from(old[i as usize]).distance_squared(p), i));
                                }
                            }
                        }
                    }
                }
                if best.len() >= 4 {
                    best.sort_by(|a, b| a.0.total_cmp(&b.0));
                    if best[3].0.sqrt() <= r as f32 * cell {
                        break;
                    }
                }
            }
            let fallback = || nearest_weighted(p).map(|i| (oj[i], ow[i])).unwrap_or(([0; 4], [0.0; 4]));
            best.sort_by(|a, b| a.0.total_cmp(&b.0));
            best.truncate(4);
            if let Some(&(d, i)) = best.first() {
                if d.sqrt() <= eps && weighted(i as usize) {
                    return (oj[i as usize], ow[i as usize]);
                }
            }
            if own {
                return (oj[vi], ow[vi]);
            }
            if best.is_empty() {
                return fallback();
            }
            let mut acc: Vec<(u16, f32)> = vec![];
            for (d, i) in &best {
                let f = 1.0 / d.max(1e-12);
                for k in 0..4 {
                    let (jj, ww) = (oj[*i as usize][k], ow[*i as usize][k]);
                    if ww <= 0.0 {
                        continue;
                    }
                    match acc.iter_mut().find(|e| e.0 == jj) {
                        Some(e) => e.1 += ww * f,
                        None => acc.push((jj, ww * f)),
                    }
                }
            }
            acc.sort_by(|a, b| b.1.total_cmp(&a.1));
            acc.truncate(4);
            let t: f32 = acc.iter().map(|e| e.1).sum();
            let (mut j, mut w) = ([0u16; 4], [0f32; 4]);
            if t > 0.0 {
                for (k, e) in acc.iter().enumerate() {
                    j[k] = e.0;
                    w[k] = e.1 / t;
                }
                (j, w)
            } else {
                fallback()
            }
        })
        .collect();
    res.into_iter().unzip()
}

pub fn deformed_verts(o: &Object, mats: Option<&[Mat4]>) -> Option<Vec<P3>> {
    use rayon::prelude::*;
    let act: Vec<&Morph> = o.active_morphs().collect();
    let sk = mats.and(o.valid_skin());
    if act.is_empty() && sk.is_none() {
        return None;
    }
    let m = &*o.mesh;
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
                if let (Some(sk), Some(mats)) = (sk, mats) {
                    let (j, w) = (sk.j[i], sk.w[i]);
                    let mut acc = Vec3::ZERO;
                    let mut ws = 0.0;
                    for k in 0..4 {
                        if w[k] > 0.0 {
                            if let Some(mm) = mats.get(j[k] as usize) {
                                acc += mm.transform_point3(Vec3::from(p)) * w[k];
                                ws += w[k];
                            }
                        }
                    }
                    if ws > 1e-6 {
                        p = (acc / ws).to_array();
                    }
                }
                p
            })
            .collect(),
    )
}

fn put_u32(o: &mut Vec<u8>, v: u32) {
    o.extend_from_slice(&v.to_le_bytes());
}
fn put_f32s(o: &mut Vec<u8>, v: &[f32]) {
    o.extend_from_slice(bytemuck::cast_slice(v));
}
pub fn normal_from_height(w: u32, h: u32, rgba: &[u8], depth: f32) -> Vec<u8> {
    let (w, h) = (w.max(1) as i64, h.max(1) as i64);
    let height = |x: i64, y: i64| {
        let i = ((y.rem_euclid(h) * w + x.rem_euclid(w)) * 4) as usize;
        rgba.get(i..i + 3).map_or(0.0, |p| (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0)
    };
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let across = (height(x + 1, y - 1) + 2.0 * height(x + 1, y) + height(x + 1, y + 1)
                - height(x - 1, y - 1)
                - 2.0 * height(x - 1, y)
                - height(x - 1, y + 1))
                * 0.25;
            let down = (height(x - 1, y + 1) + 2.0 * height(x, y + 1) + height(x + 1, y + 1)
                - height(x - 1, y - 1)
                - 2.0 * height(x, y - 1)
                - height(x + 1, y - 1))
                * 0.25;
            let n = Vec3::new(-across * depth, down * depth, 1.0).normalize();
            out.extend([n.x, n.y, n.z].map(|v| ((v * 0.5 + 0.5) * 255.0).round() as u8));
            out.push(255);
        }
    }
    out
}
#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/model/normal_tests.rs"]
mod normal_tests;

pub fn encode_mesh(m: &EMesh, morphs: &[Morph]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(m.verts.len() * 12 + m.faces.len() * 64);
    put_u32(&mut raw, 0x4b4d4531);
    put_u32(&mut raw, m.verts.len() as u32);
    put_u32(&mut raw, m.faces.len() as u32);
    for p in &m.verts {
        put_f32s(&mut raw, p);
    }
    for f in &m.faces {
        put_u32(&mut raw, f.v.len() as u32);
        for &i in &f.v {
            put_u32(&mut raw, i);
        }
        put_u32(&mut raw, f.m.map(|x| x + 1).unwrap_or(0));
        raw.push(f.tag);
        raw.push(f.c.is_some() as u8 | (f.tx.auto as u8) << 1 | (f.tx.world as u8) << 2);
        raw.extend_from_slice(&f.pins.to_le_bytes());
        put_f32s(&mut raw, &[f.tx.ox, f.tx.oy, f.tx.sx, f.tx.sy, f.tx.rot]);
        for u in &f.uv {
            put_f32s(&mut raw, u);
        }
        if let Some(c) = &f.c {
            for k in c {
                put_f32s(&mut raw, k);
            }
        }
    }
    put_u32(&mut raw, morphs.len() as u32);
    for mo in morphs {
        for p in &mo.verts {
            put_f32s(&mut raw, p);
        }
    }
    if !m.seams.is_empty() || !m.wires.is_empty() || !m.marks.is_empty() || !m.groups.is_empty() {
        for list in [&m.seams, &m.wires] {
            put_u32(&mut raw, list.len() as u32);
            for s in list {
                put_u32(&mut raw, s[0]);
                put_u32(&mut raw, s[1]);
            }
        }
        put_u32(&mut raw, m.marks.len() as u32);
        for k in &m.marks {
            put_u32(&mut raw, k.a);
            put_u32(&mut raw, k.b);
            put_f32s(&mut raw, &[k.crease, k.weight]);
            put_u32(&mut raw, k.sharp as u32);
        }
        put_u32(&mut raw, m.groups.len() as u32);
        for g in &m.groups {
            put_u32(&mut raw, g.name.len() as u32);
            raw.extend_from_slice(g.name.as_bytes());
            put_u32(&mut raw, g.w.len() as u32);
            for &(v, w) in &g.w {
                put_u32(&mut raw, v);
                put_f32s(&mut raw, &[w]);
            }
        }
    }
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let _ = z.write_all(&raw);
    z.finish().unwrap_or_default()
}
pub fn decode_mesh(bytes: &[u8], morphs: &mut [Morph]) -> Option<EMesh> {
    use std::io::Read;
    let mut raw = vec![];
    flate2::read::ZlibDecoder::new(bytes).read_to_end(&mut raw).ok()?;
    let mut pos = 0usize;
    let u32r = |pos: &mut usize| -> Option<u32> {
        let b = raw.get(*pos..*pos + 4)?;
        *pos += 4;
        Some(u32::from_le_bytes(b.try_into().ok()?))
    };
    let f32r = |raw: &[u8], pos: &mut usize| -> Option<f32> {
        let b = raw.get(*pos..*pos + 4)?;
        *pos += 4;
        Some(f32::from_le_bytes(b.try_into().ok()?))
    };
    if u32r(&mut pos)? != 0x4b4d4531 {
        return None;
    }
    let (nv, nf) = (u32r(&mut pos)? as usize, u32r(&mut pos)? as usize);
    let mut m = EMesh { verts: Vec::with_capacity(nv), faces: Vec::with_capacity(nf), ..Default::default() };
    for _ in 0..nv {
        m.verts.push([f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?]);
    }
    for _ in 0..nf {
        let n = u32r(&mut pos)? as usize;
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(u32r(&mut pos)?);
        }
        let mt = u32r(&mut pos)?;
        let tag = *raw.get(pos)?;
        let fl = *raw.get(pos + 1)?;
        let pins = u16::from_le_bytes([*raw.get(pos + 2)?, *raw.get(pos + 3)?]);
        pos += 4;
        let tx = Tx {
            ox: f32r(&raw, &mut pos)?,
            oy: f32r(&raw, &mut pos)?,
            sx: f32r(&raw, &mut pos)?,
            sy: f32r(&raw, &mut pos)?,
            rot: f32r(&raw, &mut pos)?,
            auto: fl & 2 != 0,
            world: fl & 4 != 0,
        };
        let mut uv = Vec::with_capacity(n);
        for _ in 0..n {
            uv.push([f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?]);
        }
        let c = if fl & 1 != 0 {
            let mut c = Vec::with_capacity(n);
            for _ in 0..n {
                c.push([f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?, f32r(&raw, &mut pos)?]);
            }
            Some(c)
        } else {
            None
        };
        m.faces.push(Face { v, m: if mt == 0 { None } else { Some(mt - 1) }, uv, c, tx, tag, hidden: false, pins });
    }
    if let Some(nm) = u32r(&mut pos) {
        for mo in morphs.iter_mut().take(nm as usize) {
            mo.verts.clear();
            for _ in 0..nv {
                match (f32r(&raw, &mut pos), f32r(&raw, &mut pos), f32r(&raw, &mut pos)) {
                    (Some(a), Some(b), Some(c)) => mo.verts.push([a, b, c]),
                    _ => break,
                }
            }
        }
    }
    for list in [&mut m.seams, &mut m.wires] {
        if let Some(ns) = u32r(&mut pos) {
            for _ in 0..ns {
                let (Some(a), Some(b)) = (u32r(&mut pos), u32r(&mut pos)) else { break };
                if (a as usize) < nv && (b as usize) < nv {
                    list.push([a, b]);
                }
            }
        }
    }
    if let Some(n) = u32r(&mut pos) {
        for _ in 0..n {
            let (Some(a), Some(b), Some(crease), Some(weight), Some(sharp)) =
                (u32r(&mut pos), u32r(&mut pos), f32r(&raw, &mut pos), f32r(&raw, &mut pos), u32r(&mut pos))
            else {
                break;
            };
            if (a as usize) < nv && (b as usize) < nv {
                m.marks.push(Mark { a, b, crease, weight, sharp: sharp != 0 });
            }
        }
    }
    if let Some(n) = u32r(&mut pos) {
        for _ in 0..n {
            let Some(len) = u32r(&mut pos).map(|l| l as usize).filter(|l| *l <= 4096) else { break };
            let Some(name) = raw.get(pos..pos + len).map(|b| String::from_utf8_lossy(b).into_owned()) else { break };
            pos += len;
            let Some(count) = u32r(&mut pos) else { break };
            let mut g = VGroup { name, w: vec![] };
            for _ in 0..count {
                let (Some(v), Some(w)) = (u32r(&mut pos), f32r(&raw, &mut pos)) else { break };
                if (v as usize) < nv {
                    g.w.push((v, w));
                }
            }
            m.groups.push(g);
        }
    }
    Some(m)
}

impl BuildScene {
    pub fn to_entries(&self) -> Vec<(String, Vec<u8>)> {
        use rayon::prelude::*;
        let mut out = vec![("scene.json".to_string(), serde_json::to_vec(self).unwrap_or_default())];
        let blobs: Vec<(String, Vec<u8>)> = self
            .objects
            .par_iter()
            .filter(|o| o.is_mesh())
            .map(|o| (format!("mesh/{}.bin", o.id), encode_mesh(&o.mesh, &o.morphs)))
            .collect();
        out.extend(blobs);
        out
    }
    pub fn from_entries(e: &HashMap<String, Vec<u8>>) -> Option<BuildScene> {
        use rayon::prelude::*;
        let mut s: BuildScene = crate::project::parse(e.get("scene.json")?)?;
        let meshes: Vec<(ObjId, Option<(EMesh, Vec<Morph>)>)> = s
            .objects
            .par_iter()
            .map(|o| {
                let mut mo = o.morphs.clone();
                let m = e.get(&format!("mesh/{}.bin", o.id)).and_then(|b| {
                    let r = decode_mesh(b, &mut mo);
                    if r.is_none() {
                        crate::project::note_damage(format!("mesh {}", o.name));
                    }
                    r
                });
                (o.id, m.map(|m| (m, mo)))
            })
            .collect();
        for (id, m) in meshes {
            if let (Some((mut m, mo)), Some(o)) = (m, s.objects.iter_mut().find(|o| o.id == id)) {
                if ["Corridor", "Wall", "Stairs"].iter().any(|n| o.name.starts_with(n)) {
                    super::journey::flip_inverted_pieces(&mut m);
                }
                o.mesh = Arc::new(m);
                o.morphs = mo;
            }
        }
        s.reindex();
        s.link_modifiers();
        s.touch();
        Some(s)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/model/tests.rs"]
mod tests;
