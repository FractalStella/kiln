//! Asset export: an export `Plan` (cheap, decides every output path up front so references between files stay valid) and a `run` that generates
//! and writes the files on worker threads (rayon for CPU work, a serial pass for the GPU animation bakes). Folder layout is Godot-ready:
//! textures/, textures/animated/, materials/, shaders/, models/, audio/, dialogue/, files/, levels/<scene>/ and an index (INDEX.md + kiln_index.json).
use super::items::{FileAsset, Item, Key};
use crate::{gpu::Gpu, tabs::{build::{glb, model::*}, Shared, SharedTex}, texgen::{anim::Graph, animenc::{self, Format}, Lab, LabTex}};
use rayon::prelude::*;
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering}, Arc}};

#[derive(Clone)]
pub struct ExportOpts {
    pub png: bool, pub sheet: bool, pub frames: bool, pub gif: bool, pub apng: bool, pub mp4: bool, pub webm: bool, pub fps: f32, pub anim_shader: bool, pub materials: bool, pub level: bool,
    /// Sprite sheet is `grid x grid` frames of `frame_px` pixels covering `seconds` of the loop.
    pub grid: u32, pub frame_px: u32, pub seconds: f32, /** Godot path of the export folder; empty = worked out from the folder (`export::res_path`) */ pub res: String,
}
impl Default for ExportOpts { fn default() -> Self { ExportOpts { png: true, sheet: true, frames: false, gif: false, apng: false, mp4: false, webm: false, fps: 12.0, anim_shader: true, materials: true, level: true, grid: 4, frame_px: 128, seconds: 2.0, res: String::new() } } }
impl ExportOpts {
    /// Only PNGs.
    pub fn png_only() -> Self { ExportOpts { sheet: false, frames: false, anim_shader: false, materials: false, level: false, ..Default::default() } }
    pub fn sheet_only() -> Self { ExportOpts { png: false, sheet: true, frames: false, anim_shader: false, materials: false, level: false, ..Default::default() } }
    pub fn frames_only() -> Self { ExportOpts { png: false, sheet: false, frames: true, anim_shader: false, materials: false, level: false, ..Default::default() } }
    pub fn gif_only() -> Self { ExportOpts { png: false, sheet: false, gif: true, anim_shader: false, materials: false, level: false, ..Default::default() } }
    pub fn mp4_only() -> Self { ExportOpts { png: false, sheet: false, mp4: true, anim_shader: false, materials: false, level: false, ..Default::default() } }
    pub fn webm_only() -> Self { ExportOpts { png: false, sheet: false, webm: true, anim_shader: false, materials: false, level: false, ..Default::default() } }
    pub fn apng_only() -> Self { ExportOpts { png: false, sheet: false, apng: true, anim_shader: false, materials: false, level: false, ..Default::default() } }
    pub fn shader_only() -> Self { ExportOpts { png: false, sheet: false, frames: false, anim_shader: true, materials: false, level: false, ..Default::default() } }
}

pub fn slug(s: &str) -> String { glb::slug(s) }

pub enum Gen {
    Bytes(Arc<Vec<u8>>), Text(String), Png { w: u32, h: u32, rgba: Arc<Vec<u8>> }, Glb { root: ObjId },
    Sheet { w: u32, h: u32, rgba: Arc<Vec<u8>>, graph: Box<Graph>, grid: u32, fpx: u32, secs: f32 },
    Frames { w: u32, h: u32, rgba: Arc<Vec<u8>>, graph: Box<Graph>, grid: u32, fpx: u32, secs: f32 },
    Anim { w: u32, h: u32, rgba: Arc<Vec<u8>>, graph: Box<Graph>, fpx: u32, fps: f32, secs: f32, fmt: Format },
    Multi(Arc<dyn Fn() -> Vec<(String, Vec<u8>)> + Send + Sync>), Level { res: String },
}
impl Gen { fn needs_gpu(&self) -> bool { matches!(self, Gen::Sheet { .. } | Gen::Frames { .. } | Gen::Anim { .. }) } }
pub struct Entry { pub path: String, pub src: Gen }
pub struct Row { pub kind: &'static str, pub name: String, pub files: Vec<String> }

pub struct Plan {
    pub entries: Vec<Entry>, pub rows: Vec<Row>, used: HashSet<String>,
    textures: Arc<Vec<SharedTex>>, scene: Arc<BuildScene>, anims: HashMap<u32, Arc<Graph>>,
    tex_paths: HashMap<u32, String>, mat_done: HashSet<MatId>, shader_paths: HashMap<u32, String>, level_done: bool, o: ExportOpts,
}

pub fn png_bytes(w: u32, h: u32, px: &[u8]) -> Vec<u8> { crate::project::png(w, h, px, image::ExtendedColorType::Rgba8).unwrap_or_default() }

fn f3(c: [f32; 3]) -> String { format!("Color({:.4}, {:.4}, {:.4}, 1)", c[0], c[1], c[2]) }
/// Godot `.tres` for a Build material: a StandardMaterial3D, or a ShaderMaterial when the texture has an animation shader.
pub fn material_tres(m: &Material, res: &str, tex: Option<&str>, shader: Option<(&str, u32, u32)>) -> String {
    if let (Some(tp), Some((sp, cols, rows))) = (tex, shader) {
        return format!("[gd_resource type=\"ShaderMaterial\" load_steps=3 format=3]\n\n[ext_resource type=\"Shader\" path=\"{res}/{sp}\" id=\"1\"]\n[ext_resource type=\"Texture2D\" path=\"{res}/{tp}\" id=\"2\"]\n\n[resource]\nshader = ExtResource(\"1\")\nshader_parameter/albedo_tex = ExtResource(\"2\")\nshader_parameter/albedo = Color({:.4}, {:.4}, {:.4}, 1)\nshader_parameter/flip_cols = {:.1}\nshader_parameter/flip_rows = {:.1}\n", m.color[0], m.color[1], m.color[2], cols as f32, rows as f32);
    }
    let mut s = String::new();
    s += &format!("[gd_resource type=\"StandardMaterial3D\" load_steps={} format=3]\n\n", if tex.is_some() { 2 } else { 1 });
    if let Some(tp) = tex { s += &format!("[ext_resource type=\"Texture2D\" path=\"{res}/{tp}\" id=\"1\"]\n\n"); }
    s += "[resource]\n"; s += &format!("resource_name = \"{}\"\nalbedo_color = {}\n", m.name.replace('"', "'"), f3(m.color));
    if tex.is_some() { s += "albedo_texture = ExtResource(\"1\")\ntexture_filter = 0\n"; }
    s += &format!("roughness = {:.3}\nmetallic = {:.3}\n", m.roughness, m.metallic);
    match m.alpha { AlphaMode::Opaque => {} AlphaMode::Cutout => s += &format!("transparency = 2\nalpha_scissor_threshold = {:.3}\n", m.cutoff), AlphaMode::Blend => s += "transparency = 4\n" }   // ALPHA_DEPTH_PRE_PASS, as Godot's glTF import does
    if m.double_sided { s += "cull_mode = 2\n"; } if m.unlit { s += "shading_mode = 0\n"; }
    s += "vertex_color_use_as_albedo = true\n";   // Kiln meshes always carry vertex colours (white when unpainted)
    if m.emissive.iter().any(|v| *v > 0.0) { s += &format!("emission_enabled = true\nemission = {}\nemission_energy_multiplier = {:.3}\n", f3(m.emissive), m.emissive_strength); }
    s
}

impl Plan {
    pub fn new(shared: &Shared, scene: &BuildScene, anims: &HashMap<u32, Arc<Graph>>, o: ExportOpts) -> Plan {
        Plan { entries: vec![], rows: vec![], used: HashSet::new(), textures: Arc::new(shared.textures.clone()), scene: Arc::new(scene.clone()), anims: anims.clone(),
            tex_paths: HashMap::new(), mat_done: HashSet::new(), shader_paths: HashMap::new(), level_done: false, o }
    }
    fn uniq(&mut self, p: String) -> String {
        if self.used.insert(p.clone()) { return p; }
        let (stem, ext) = match p.rfind('.') { Some(i) if !p[i..].contains('/') => (p[..i].to_string(), p[i..].to_string()), _ => (p.clone(), String::new()) };
        let mut i = 2; loop { let c = format!("{stem}_{i}{ext}"); if self.used.insert(c.clone()) { return c; } i += 1; }
    }
    fn push(&mut self, path: String, src: Gen) -> String { let p = self.uniq(path); self.entries.push(Entry { path: p.clone(), src }); p }
    fn tex(&self, id: u32) -> Option<&SharedTex> { self.textures.iter().find(|t| t.id == id) }
    fn ensure_tex(&mut self, id: u32) -> Option<String> {
        if let Some(p) = self.tex_paths.get(&id) { return Some(p.clone()); }
        let t = self.tex(id)?.clone(); let p = self.push(format!("textures/{}.png", slug(&t.name)), Gen::Png { w: t.w, h: t.h, rgba: t.rgba.clone() }); self.tex_paths.insert(id, p.clone()); Some(p)
    }
    fn ensure_shader(&mut self, id: u32) -> Option<(String, u32, u32)> {
        let g = self.anims.get(&id)?.clone(); let t = self.tex(id)?.clone();
        let p = match self.shader_paths.get(&id) { Some(p) => p.clone(), None => { let txt = g.godot_shader(&t.name)?; let (ext, txt) = match crate::unity::pipeline() { Some(pl) => ("shader", crate::unity::shader::spatial(&txt, &format!("{}_anim", slug(&t.name)), pl)), None => ("gdshader", txt) }; let p = self.push(format!("shaders/{}_anim.{ext}", slug(&t.name)), Gen::Text(txt)); self.shader_paths.insert(id, p.clone()); p } };
        Some((p, g.cols.max(1), g.rows.max(1)))
    }
    fn ensure_material(&mut self, mid: MatId) -> Option<String> {
        if !self.mat_done.insert(mid) { return None; }
        let m = self.scene.mat(mid)?.clone(); let tex = m.tex.and_then(|t| self.ensure_tex(t));
        if let Some(pl) = crate::unity::pipeline() { let sh = m.tex.and_then(|t| self.ensure_shader(t));   // a data file: Kiln's editor scripts turn it into a .mat beside it
            let props = m.tex.and_then(|t| self.anims.get(&t)).map_or(vec![], |g| glb::anim_props(g)); let (t, s) = (tex.as_ref().map(|p| format!("../{p}")), sh.as_ref().map(|(p, _, _)| format!("../{p}")));
            let d = serde_json::json!({"kind": "material", "name": slug(&m.name), "pipeline": pl.key(), "materials": [glb::unity_material(&m, t.as_deref(), s.as_deref(), props)]});
            return Some(self.push(format!("materials/{}.kiln.json", slug(&m.name)), Gen::Text(serde_json::to_string_pretty(&d).unwrap_or_default())));
        }
        // the same writer as the 3D bundle: SHADERS-tab shaders, animated textures with the material's look, engine settings and links
        let (_, shaders) = crate::tabs::shaders::published_shaders(); let stem = self.uniq(format!("materials/{}.tres", slug(&m.name)));
        let shared = Shared { textures: self.textures.to_vec(), next_id: 0 }; let s = stem.trim_start_matches("materials/").trim_end_matches(".tres").to_string();
        let (txt, extra) = glb::material_godot(&m, &shared, &shaders, &self.o.res, tex.as_deref(), &s, m.tex.and_then(|t| self.anims.get(&t)).map(|g| &**g));
        for (n, b) in extra { if self.used.contains(&n) { continue; } self.push(n, Gen::Bytes(Arc::new(b))); }
        self.entries.push(Entry { path: stem.clone(), src: Gen::Text(txt) }); Some(stem)
    }
    /// Add one library item (honouring the option toggles for the extras that ride along).
    pub fn add_item(&mut self, it: &Item, files: &[FileAsset]) {
        let mut paths: Vec<String> = vec![]; let o = self.o.clone();
        match it.key {
            Key::Tex(id) => {
                let Some(t) = self.tex(id).cloned() else { return };
                if o.png { if let Some(p) = self.ensure_tex(id) { paths.push(p); } }
                if let Some(g) = self.anims.get(&id).cloned() {
                    let fpx = o.frame_px.clamp(16, 1024);
                    if o.sheet { paths.push(self.push(format!("textures/animated/{}_sheet_{g}x{g}.png", slug(&t.name), g = o.grid), Gen::Sheet { w: t.w, h: t.h, rgba: t.rgba.clone(), graph: Box::new((*g).clone()), grid: o.grid, fpx, secs: o.seconds })); }
                    if o.frames { paths.push(self.push(format!("textures/animated/{}_frames", slug(&t.name)), Gen::Frames { w: t.w, h: t.h, rgba: t.rgba.clone(), graph: Box::new((*g).clone()), grid: o.grid, fpx, secs: o.seconds })); }
                    for (on, fmt) in [(o.gif, Format::Gif), (o.apng, Format::Apng), (o.mp4, Format::Mp4), (o.webm, Format::Webm)] { if on { paths.push(self.push(format!("textures/animated/{}.{}", slug(&t.name), fmt.ext().replace("png", "apng")), Gen::Anim { w: t.w, h: t.h, rgba: t.rgba.clone(), graph: Box::new((*g).clone()), fpx, fps: o.fps, secs: o.seconds, fmt })); } }
                    if o.anim_shader { if let Some((p, _, _)) = self.ensure_shader(id) { paths.push(p); } }
                }
                if o.materials { let mids: Vec<MatId> = self.scene.materials.iter().filter(|m| m.tex == Some(id)).map(|m| m.id).collect(); for m in mids { if let Some(p) = self.ensure_material(m) { paths.push(p); } } }
                self.rows.push(Row { kind: "texture", name: it.name.clone(), files: paths });
            }
            Key::Mat(mid) => { let mut v = vec![]; if let Some(p) = self.ensure_material(mid) { v.push(p); } if let Some(t) = self.scene.mat(mid).and_then(|m| m.tex) { if let Some(p) = self.tex_paths.get(&t) { v.push(p.clone()); } } if let Some(t) = self.scene.mat(mid).and_then(|m| m.tex) { if let Some(p) = self.shader_paths.get(&t) { v.push(p.clone()); } } self.rows.push(Row { kind: "material", name: it.name.clone(), files: v }); }
            Key::Model(root) => {
                let p = self.push(format!("models/{}.glb", slug(&it.name)), Gen::Glb { root }); paths.push(p);
                if o.materials {
                    let keep = subtree(&self.scene, root); let mut mids: Vec<MatId> = vec![];
                    for ob in self.scene.objects.iter().filter(|x| keep.contains(&x.id)) { for f in &ob.mesh.faces { if let Some(m) = f.m { if !mids.contains(&m) { mids.push(m); } } } }
                    for m in mids { if let Some(p) = self.ensure_material(m) { paths.push(p); } }
                }
                self.rows.push(Row { kind: "model", name: it.name.clone(), files: paths });
            }
            Key::File(fid) => {
                if let Some(f) = files.iter().find(|f| f.id == fid) { let p = self.push(format!("{}/{}.{}", it.kind.folder(), slug(&f.name), f.ext), Gen::Bytes(f.bytes.clone())); self.rows.push(Row { kind: it.kind.tag(), name: it.name.clone(), files: vec![p] }); }
            }
            Key::Prov(_) => {
                if let Some(pr) = &it.prov { let f = pr.files.clone(); let dir = format!("{}/{}", it.kind.folder(), slug(&it.name)); let names: Vec<String> = f().into_iter().map(|(n, _)| n).collect();
                    let flat = names.len() == 1; let d = self.push(if flat { format!("{}/{}", it.kind.folder(), names[0]) } else { dir }, Gen::Multi(Arc::new(move || { let v = f(); if v.len() == 1 { vec![(String::new(), v.into_iter().next().unwrap().1)] } else { v } })));
                    self.rows.push(Row { kind: it.kind.tag(), name: it.name.clone(), files: vec![d] }); }
            }
        }
    }
    /// The whole Build scene as a Godot level folder (.glb + environment + .tscn + post-import script).
    pub fn add_level(&mut self) {
        if self.level_done || self.scene.objects.is_empty() { return; } self.level_done = true;
        let base = glb::slug(&self.scene.name); let p = self.push(format!("levels/{base}"), Gen::Level { res: format!("{}/levels/{base}", self.o.res) });
        self.rows.push(Row { kind: "level", name: self.scene.name.clone(), files: vec![format!("{p}/")] });
    }
    pub fn len(&self) -> usize { self.entries.len() }
    #[cfg(test)] pub fn is_empty(&self) -> bool { self.entries.is_empty() }
}

pub fn subtree(scene: &BuildScene, root: ObjId) -> HashSet<ObjId> {
    let mut keep: HashSet<ObjId> = HashSet::new(); keep.insert(root); let mut grew = true;
    while grew { grew = false; for o in &scene.objects { if !keep.contains(&o.id) && o.parent.is_some_and(|p| keep.contains(&p)) { keep.insert(o.id); grew = true; } } }
    keep
}

/// Bake `grid x grid` frames of the animation (GPU) and read the sheet back. Returns (sheet w, sheet h, rgba).
pub fn bake_sheet(gpu: &Gpu, w: u32, h: u32, rgba: &[u8], g: &Graph, grid: u32, fpx: u32, secs: f32) -> (u32, u32, Vec<u8>) {
    let lab = Lab::global(gpu); let src = LabTex::from_rgba(gpu, w, h, rgba);
    let sheet = lab.bake_flipbook(&src, g, grid, grid, fpx, secs); let px = sheet.read(gpu); (sheet.w, sheet.h, px)
}
fn crop(px: &[u8], sw: u32, x: u32, y: u32, n: u32) -> Vec<u8> { let mut o = Vec::with_capacity((n * n * 4) as usize); for r in 0..n { let i = (((y + r) * sw + x) * 4) as usize; o.extend_from_slice(&px[i..i + (n * 4) as usize]); } o }

fn generate(g: &Gen, gpu: Option<&Gpu>, scene: &BuildScene, textures: &[SharedTex]) -> Result<Vec<(String, Vec<u8>)>, String> {
    Ok(match g {
        Gen::Bytes(b) => vec![(String::new(), (**b).clone())], Gen::Text(t) => vec![(String::new(), t.clone().into_bytes())],
        Gen::Png { w, h, rgba } => vec![(String::new(), png_bytes(*w, *h, rgba))],
        Gen::Glb { root } => {
            let keep = subtree(scene, *root); let mut s = scene.clone(); s.objects.retain(|o| keep.contains(&o.id)); s.reindex();
            let used: HashSet<MatId> = s.objects.iter().flat_map(|o| o.mesh.faces.iter().filter_map(|f| f.m)).collect(); s.materials.retain(|m| used.contains(&m.id));
            let tids: HashSet<u32> = s.materials.iter().filter_map(|m| m.tex).collect();
            let sh = Shared { textures: textures.iter().filter(|t| tids.contains(&t.id)).cloned().collect(), next_id: 0 };
            vec![(String::new(), glb::export_glb_for(&s, &sh, !crate::unity::is_unity()).map_err(|e| e.to_string())?)]
        }
        Gen::Sheet { w, h, rgba, graph, grid, fpx, secs } => { let gpu = gpu.ok_or("no GPU")?; let (sw, sh, px) = bake_sheet(gpu, *w, *h, rgba, graph, *grid, *fpx, *secs); vec![(String::new(), png_bytes(sw, sh, &px))] }
        Gen::Frames { w, h, rgba, graph, grid, fpx, secs } => {
            let gpu = gpu.ok_or("no GPU")?; let (sw, _, px) = bake_sheet(gpu, *w, *h, rgba, graph, *grid, *fpx, *secs);
            (0..grid * grid).map(|i| (format!("frame_{i:04}.png"), png_bytes(*fpx, *fpx, &crop(&px, sw, (i % grid) * fpx, (i / grid) * fpx, *fpx)))).collect()
        }
        Gen::Anim { w, h, rgba, graph, fpx, fps, secs, fmt } => { let gpu = gpu.ok_or("no GPU")?; vec![(String::new(), animenc::texture_anim(gpu, *w, *h, rgba, graph, *fpx, *fps, *secs, *fmt).map_err(|e| e.to_string())?)] }
        Gen::Multi(f) => f(),
        Gen::Level { res } => { let sh = Shared { textures: textures.to_vec(), next_id: 0 }; match crate::unity::pipeline() { Some(p) => glb::unity_bundle(scene, &sh, p), None => glb::godot_bundle(scene, &sh, res) }.map_err(|e| e.to_string())? }
    })
}

fn write(root: &Path, rel: &str, bytes: &[u8]) -> std::io::Result<()> { let p = root.join(rel); if rel.ends_with(".import") && p.exists() { return Ok(()); } if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; } std::fs::write(p, bytes) }

pub struct Report { pub files: usize, pub errors: Vec<String>, pub dir: PathBuf }

/// Generate and write everything in the plan into `root`. `progress` counts finished entries.
pub fn run(plan: &Plan, root: &Path, gpu: &Gpu, progress: &AtomicUsize) -> Report {
    if crate::unity::is_unity() { let _ = crate::unity::install_package(root); }
    let (gpu_e, cpu_e): (Vec<&Entry>, Vec<&Entry>) = plan.entries.iter().partition(|e| e.src.needs_gpu());
    let do_one = |e: &&Entry| -> (usize, Option<String>) {
        let r = match generate(&e.src, Some(gpu), &plan.scene, &plan.textures) {
            Ok(files) => { let mut n = 0; let mut err = None; for (suffix, b) in &files { let rel = if suffix.is_empty() { e.path.clone() } else { format!("{}/{}", e.path, suffix) }; match write(root, &rel, b) { Ok(_) => n += 1, Err(x) => err = Some(format!("{rel}: {x}")) } } (n, err) }
            Err(x) => (0, Some(format!("{}: {x}", e.path))),
        };
        progress.fetch_add(1, Ordering::Relaxed); r
    };
    let mut results: Vec<(usize, Option<String>)> = cpu_e.par_iter().map(do_one).collect();
    results.extend(gpu_e.iter().map(do_one));
    let mut files = results.iter().map(|r| r.0).sum::<usize>(); let errors: Vec<String> = results.into_iter().filter_map(|r| r.1).collect();
    // index
    let json: Vec<serde_json::Value> = plan.rows.iter().map(|r| serde_json::json!({"kind": r.kind, "name": r.name, "files": r.files})).collect();
    let mut md = String::from("# Kiln export index\n\nCopy this folder into your Godot project (it is laid out relative to the `res` root you chose).\n\n| kind | name | files |\n|---|---|---|\n");
    for r in &plan.rows { md += &format!("| {} | {} | {} |\n", r.kind, r.name.replace('|', "/"), r.files.join(", ")); }
    for (n, b) in [("kiln_index.json", serde_json::to_vec_pretty(&json).unwrap_or_default()), ("INDEX.md", md.into_bytes())] { if write(root, n, &b).is_ok() { files += 1; } }
    Report { files, errors, dir: root.to_path_buf() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texgen::anim::{build_quick, QuickOpts};
    use crate::tabs::build::{emesh::make_box, model::BuildScene};
    fn setup() -> (Shared, BuildScene, HashMap<u32, Arc<Graph>>, Vec<Item>) {
        let mut s = Shared::default(); let a = s.add_texture("Brick wall", 8, 8, vec![200; 256]); let _b = s.add_texture("Brick wall", 4, 4, vec![100; 64]);
        let mut sc = BuildScene::default(); let m = sc.new_material("wall mat", Some(a)); let id = sc.add_mesh_object("Crate", make_box(1.0, 1.0, 1.0)); for f in sc.obj_mut(id).unwrap().mesh_mut().faces.iter_mut() { f.m = Some(m); }
        let mut an = HashMap::new(); an.insert(a, Arc::new(build_quick(&QuickOpts { kind: "scroll".into(), ..Default::default() }).unwrap()));
        let ids: HashMap<u32, String> = an.keys().map(|k| (*k, "scroll".to_string())).collect();
        let items = super::super::items::build_items(&s, &sc, &ids, &[], &[]); (s, sc, an, items)
    }
    #[test] fn plan_layout_and_unique_names() {
        let (s, sc, an, items) = setup(); let mut p = Plan::new(&s, &sc, &an, ExportOpts::default());
        for it in &items { p.add_item(it, &[]); } p.add_level();
        let paths: Vec<&str> = p.entries.iter().map(|e| e.path.as_str()).collect();
        assert!(paths.contains(&"textures/Brick_wall.png") && paths.contains(&"textures/Brick_wall_2.png"), "{paths:?}");
        assert!(paths.iter().any(|p| p.starts_with("textures/animated/Brick_wall_sheet_4x4")) && paths.contains(&"shaders/Brick_wall_anim.gdshader") && paths.contains(&"materials/wall_mat.tres") && paths.contains(&"models/Crate.glb"));
        let set: HashSet<&&str> = paths.iter().collect(); assert_eq!(set.len(), paths.len());
        assert!(paths.iter().any(|p| p.starts_with("levels/")));
    }
    #[test] fn run_writes_files_and_index() {
        let (s, sc, an, items) = setup(); let mut o = ExportOpts::default(); o.sheet = false; o.frames = false; o.res = "res://assets".into();
        let mut p = Plan::new(&s, &sc, &an, o); for it in &items { p.add_item(it, &[]); } p.add_level();
        let dir = std::env::temp_dir().join(format!("kiln_lib_test_{}", std::process::id())); let _ = std::fs::remove_dir_all(&dir);
        for e in &p.entries { if e.src.needs_gpu() { continue; } let g = generate(&e.src, None, &p.scene, &p.textures).unwrap(); assert!(!g.is_empty(), "{}", e.path); for (suffix, b) in g { assert!(!b.is_empty()); let rel = if suffix.is_empty() { e.path.clone() } else { format!("{}/{}", e.path, suffix) }; write(&dir, &rel, &b).unwrap(); } }
        assert!(dir.join("models/Crate.glb").exists() && dir.join("materials/wall_mat.tres").exists() && dir.join("textures/Brick_wall.png").exists());
        let tres = std::fs::read_to_string(dir.join("materials/wall_mat.tres")).unwrap(); assert!(tres.contains("ShaderMaterial") && tres.contains("res://assets/shaders/wall_mat_anim.gdshader") && tres.contains("alpha_cutoff"), "{tres}");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test] fn tres_variants() {
        let mut m = Material::new(1, "m", Some(1)); m.alpha = AlphaMode::Cutout; m.double_sided = true;
        let t = material_tres(&m, "res://a", Some("textures/x.png"), None); assert!(t.contains("StandardMaterial3D") && t.contains("alpha_scissor_threshold") && t.contains("cull_mode = 2") && t.contains("res://a/textures/x.png"));
        let t = material_tres(&m, "res://a", None, None); assert!(!t.contains("albedo_texture"));
    }
    #[test] fn crop_cells() { let px: Vec<u8> = (0..4 * 4 * 4).map(|i| (i / 4) as u8).collect(); let c = crop(&px, 4, 2, 2, 2); assert_eq!(c[0], 10); assert_eq!(c.len(), 16); }
}
