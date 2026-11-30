use crate::tabs::{build::model::*, build::emesh::EMesh, Shared};
use glam::Mat4;
use std::{
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    sync::{atomic::{AtomicU64, Ordering}, Arc, Mutex},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Kind { Tex, Material, Model, Shader, Audio, Dialogue, Other }
impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Tex, Kind::Material, Kind::Model, Kind::Shader, Kind::Audio, Kind::Dialogue, Kind::Other];
    pub fn label(self) -> &'static str { match self { Kind::Tex => "Textures & tiles", Kind::Material => "Materials", Kind::Model => "Models", Kind::Shader => "Shaders", Kind::Audio => "Songs & sound", Kind::Dialogue => "Dialogues", Kind::Other => "Other files" } }
    pub fn tag(self) -> &'static str { match self { Kind::Tex => "TEX", Kind::Material => "MAT", Kind::Model => "3D", Kind::Shader => "SHD", Kind::Audio => "SND", Kind::Dialogue => "DLG", Kind::Other => "FILE" } }
    pub fn folder(self) -> &'static str { match self { Kind::Tex => "textures", Kind::Material => "materials", Kind::Model => "models", Kind::Shader => "shaders", Kind::Audio => "audio", Kind::Dialogue => "dialogue", Kind::Other => "files" } }
    pub fn idx(self) -> usize { Kind::ALL.iter().position(|k| *k == self).unwrap_or(0) }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key { Tex(u32), Mat(u32), Model(u32), File(u32), Prov(u32) }

#[derive(Clone)]
pub struct FileAsset { pub id: u32, pub name: String, pub ext: String, pub bytes: Arc<Vec<u8>> }

#[derive(Clone)]
pub struct Provided { pub source: String, pub kind: Kind, pub name: String, pub detail: String, pub files: Arc<dyn Fn() -> Vec<(String, Vec<u8>)> + Send + Sync> }
static PROVIDED: Mutex<Vec<Provided>> = Mutex::new(Vec::new());
static PGEN: AtomicU64 = AtomicU64::new(0);
pub fn provide(source: &str, list: Vec<Provided>) {
    if let Ok(mut p) = PROVIDED.lock() { p.retain(|x| x.source != source); p.extend(list); PGEN.fetch_add(1, Ordering::Relaxed); }
}
pub fn provided_snapshot() -> (u64, Vec<Provided>) { (PGEN.load(Ordering::Relaxed), PROVIDED.lock().map(|p| p.clone()).unwrap_or_default()) }
pub fn provided_gen() -> u64 { PGEN.load(Ordering::Relaxed) }

pub fn classify(ext: &str) -> Option<Kind> {
    match ext.to_ascii_lowercase().as_str() {
        e if crate::imgfmt::is_ext(e) => None,
        "wav" | "ogg" | "mp3" | "flac" | "mid" | "midi" | "sf2" => Some(Kind::Audio),
        "glb" | "gltf" | "obj" | "fbx" => Some(Kind::Model),
        "gdshader" | "shader" | "gdshaderinc" | "tres" | "material" => Some(Kind::Shader),
        "kdlg" | "dialogue" => Some(Kind::Dialogue),
        _ => Some(Kind::Other),
    }
}
pub fn is_image_ext(ext: &str) -> bool { classify(ext).is_none() }

pub type Parts = Arc<Vec<(Arc<EMesh>, Mat4)>>;

#[derive(Clone)]
pub struct Item {
    pub key: Key, pub kind: Kind, pub name: String, pub lname: String,
    pub w: u32, pub h: u32, pub rev: u32,
    pub tex: Option<u32>, pub animated: bool, pub color: [f32; 3],
    pub parts: Option<Parts>, pub sub: String, pub info: Vec<(String, String)>, pub order: u32,
    pub root: Option<ObjId>, pub prov: Option<Arc<Provided>>, pub bytes: usize,
    pub uid: String, pub origin: String, pub folder: String, pub category: String, pub tags: Vec<String>, pub starter: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default, PartialEq, Debug)] #[serde(default)]
pub struct Meta { pub folder: String, pub category: String, pub tags: Vec<String>, pub origin: String }
pub fn apply_meta(items: &mut [Item], meta: &mut HashMap<String, Meta>) {
    let bank: Vec<(String, String, Vec<String>, String)> = { let b = crate::sfx::bank(); b.sounds.iter().map(|s| (s.name.clone(), s.folder.clone(), s.tags.clone(), s.origin.clone())).collect() };
    for it in items.iter_mut() {
        it.uid = match &it.prov { Some(p) => format!("{}:{}:{}", it.kind.tag(), p.source, it.name), None => format!("{}:{}", it.kind.tag(), it.name) };
        let auto = match it.key { Key::Tex(id) => crate::tabs::texture_origin(id).unwrap_or_default(), Key::Mat(_) | Key::Model(_) => "model".into(), Key::File(_) => "import".into(), Key::Prov(_) => it.prov.as_ref().map(|p| p.source.clone()).unwrap_or_default() };
        let m = meta.entry(it.uid.clone()).or_insert_with(|| { let mut m = Meta::default(); if it.kind == Kind::Audio { if let Some(b) = bank.iter().find(|b| b.0 == it.name) { m.folder = b.1.clone(); m.tags = b.2.clone(); if !b.3.is_empty() { m.origin = b.3.clone(); } } } m });
        if m.origin.is_empty() && !auto.is_empty() { m.origin = auto.clone(); }
        it.origin = if m.origin.is_empty() { auto } else { m.origin.clone() }; it.folder = m.folder.clone(); it.category = m.category.clone(); it.tags = m.tags.clone();
    }
}

fn hash_u32<T: Hash>(t: &T) -> u32 { let mut h = std::collections::hash_map::DefaultHasher::new(); t.hash(&mut h); h.finish() as u32 }

pub fn signature(shared: &Shared, scene_gen: u64, files: &[FileAsset], pgen: u64, anim_ids: &[(u32, String)]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    shared.textures.len().hash(&mut h);
    for t in &shared.textures { t.id.hash(&mut h); t.rev.hash(&mut h); t.name.hash(&mut h); t.w.hash(&mut h); }
    scene_gen.hash(&mut h); pgen.hash(&mut h);
    for f in files { f.id.hash(&mut h); f.name.hash(&mut h); }
    anim_ids.hash(&mut h);
    h.finish()
}

fn fmt_bytes(n: usize) -> String { if n >= 1 << 20 { format!("{:.1} MB", n as f64 / 1048576.0) } else if n >= 1024 { format!("{:.0} KB", n as f64 / 1024.0) } else { format!("{n} B") } }

pub fn build_items(shared: &Shared, scene: &BuildScene, anims: &HashMap<u32, String>, files: &[FileAsset], provided: &[Provided]) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(shared.textures.len() + scene.materials.len() + scene.objects.len() / 4 + files.len() + provided.len());
    let mut mats_of: HashMap<u32, Vec<&str>> = HashMap::new();
    for m in &scene.materials { if let Some(t) = m.tex { mats_of.entry(t).or_default().push(&m.name); } }
    let mk = |key, kind, name: &str| Item { key, kind, name: name.to_string(), lname: name.to_lowercase(), w: 0, h: 0, rev: 0, tex: None, animated: false, color: [0.5; 3], parts: None, sub: String::new(), info: vec![], order: 0, root: None, prov: None, bytes: 0,
        uid: String::new(), origin: String::new(), folder: String::new(), category: String::new(), tags: vec![], starter: false };
    for t in &shared.textures {
        let mut it = mk(Key::Tex(t.id), Kind::Tex, &t.name); it.w = t.w; it.h = t.h; it.rev = t.rev; it.tex = Some(t.id); it.order = t.id; it.bytes = t.rgba.len();
        it.animated = anims.contains_key(&t.id);
        it.sub = format!("{}x{}{}", t.w, t.h, if it.animated { " anim" } else { "" });
        it.info.push(("size".into(), format!("{} x {} px, {}", t.w, t.h, fmt_bytes(t.rgba.len()))));
        it.info.push(("used by".into(), match mats_of.get(&t.id) { Some(v) => { let mut s = v.iter().take(6).copied().collect::<Vec<_>>().join(", "); if v.len() > 6 { s += &format!(" +{}", v.len() - 6); } s } None => "no material yet".into() }));
        it.info.push(("animation".into(), anims.get(&t.id).cloned().unwrap_or_else(|| "none".into())));
        it.starter = !it.animated && is_starter_texture(t);
        out.push(it);
    }
    for m in &scene.materials {
        let mut it = mk(Key::Mat(m.id), Kind::Material, &m.name); it.order = m.id; it.color = m.color; it.tex = m.tex.filter(|t| shared.texture(*t).is_some());
        it.animated = it.tex.is_some_and(|t| anims.contains_key(&t)); it.rev = it.tex.and_then(|t| shared.texture(t)).map_or(0, |t| t.rev);
        it.sub = if it.tex.is_some() { "textured".into() } else { "flat color".into() };
        it.info.push(("texture".into(), m.tex.and_then(|t| shared.texture(t)).map_or("none".into(), |t| t.name.clone())));
        it.info.push(("surface".into(), format!("{:?}, roughness {:.2}, metallic {:.2}{}", m.alpha, m.roughness, m.metallic, if m.unlit { ", unlit" } else { "" })));
        it.starter = m.name.starts_with("checker") && m.tex.and_then(|t| shared.texture(t)).is_some_and(is_starter_texture);
        out.push(it);
    }
    if !scene.objects.is_empty() {
        let world = scene.world_matrices();
        let mut kids: HashMap<ObjId, Vec<usize>> = HashMap::new(); let mut roots = vec![];
        for (i, o) in scene.objects.iter().enumerate() { match o.parent { Some(p) if scene.idx(p).is_some() => kids.entry(p).or_default().push(i), _ => roots.push(i) } }
        for r in roots {
            let ro = &scene.objects[r]; let mut stack = vec![r]; let mut parts = vec![]; let mut count = 0; let mut tris = 0; let mut mats: HashSet<u32> = HashSet::new();
            while let Some(i) = stack.pop() {
                count += 1; let o = &scene.objects[i];
                if o.is_mesh() && !o.mesh.faces.is_empty() { tris += o.mesh.tri_count(); parts.push((o.mesh.clone(), world[i])); for f in &o.mesh.faces { if let Some(m) = f.m { mats.insert(m); } } }
                if let Some(k) = kids.get(&o.id) { stack.extend(k.iter().copied()); }
            }
            if parts.is_empty() { continue; }
            let mut it = mk(Key::Model(ro.id), Kind::Model, &ro.name); it.order = ro.id; it.root = Some(ro.id); it.rev = (ro.rev & 0x7fff_ffff) as u32 ^ (count as u32);
            for (_, m) in &parts { it.rev = it.rev.wrapping_mul(31).wrapping_add(hash_u32(&m.to_cols_array().map(|f| f.to_bits()))); }
            it.sub = if count > 1 { format!("{count} parts, {tris} tris") } else { format!("{tris} tris") };
            it.info.push(("geometry".into(), crate::pl(format!("{count} object(s), {tris} triangles"))));
            it.info.push(("materials".into(), mats.iter().filter_map(|m| scene.mat(*m)).map(|m| m.name.clone()).collect::<Vec<_>>().join(", ")));
            it.starter = scene.objects.len() == 1 && (is_starter_box(ro, "Floor", [0.0, -0.25, 0.0], [4.0, 0.25, 4.0]) || is_starter_box(ro, "Cube", [0.0; 3], [1.0; 3])); it.parts = Some(Arc::new(parts)); out.push(it);
        }
    }
    for f in files {
        let kind = classify(&f.ext).unwrap_or(Kind::Other);
        let mut it = mk(Key::File(f.id), kind, &f.name); it.order = 1_000_000 + f.id; it.bytes = f.bytes.len(); it.sub = format!(".{} {}", f.ext, fmt_bytes(f.bytes.len()));
        it.info.push(("file".into(), format!("{}.{}, {}", f.name, f.ext, fmt_bytes(f.bytes.len())))); out.push(it);
    }
    for (i, p) in provided.iter().enumerate() {
        let mut it = mk(Key::Prov(hash_u32(&(&p.source, &p.name, p.kind))), p.kind, &p.name); it.order = 2_000_000 + i as u32; it.sub = p.detail.clone();
        it.info.push(("from".into(), format!("{} tab", p.source))); it.info.push(("info".into(), p.detail.clone())); it.starter = is_marked_starter(&p.source, &p.name); it.prov = Some(Arc::new(p.clone())); out.push(it);
    }
    out
}

static STARTERS: std::sync::Mutex<std::collections::BTreeSet<(String, String)>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
pub fn mark_starter(source: &str, name: &str, starter: bool) {
    if let Ok(mut set) = STARTERS.lock() { let key = (source.to_string(), name.to_string()); if starter { set.insert(key); } else { set.remove(&key); } }
}
fn is_marked_starter(source: &str, name: &str) -> bool { STARTERS.lock().is_ok_and(|set| set.contains(&(source.to_string(), name.to_string()))) }
fn is_starter_texture(t: &crate::tabs::SharedTex) -> bool {
    let named = t.name == "checker" || t.name.strip_prefix("checker_").is_some_and(|n| n.parse::<u32>().is_ok());
    named && t.w == 64 && t.h == 64 && *t.rgba == crate::tabs::build::starter_checker()
}
fn is_starter_box(o: &crate::tabs::build::model::Object, name: &str, at: [f32; 3], half: [f32; 3]) -> bool {
    o.name == name && o.parent.is_none() && o.pos == at && o.rot == [0.0; 3] && o.scl == [1.0; 3] && o.mesh.faces.len() == 6 && o.mesh.verts.len() == 8
        && o.mesh.verts.iter().all(|v| (0..3).all(|k| (v[k].abs() - half[k]).abs() < 1e-4))
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Sort { Name, Kind, Size, Newest }
#[derive(Clone)]
pub struct Filter { pub kind: Option<Kind>, pub q: String, pub anim_only: bool, pub sort: Sort, pub folder: Option<String>, pub category: Option<String>, pub origin: Option<String>, pub tag: Option<String>, pub starters: bool }
impl Default for Filter { fn default() -> Self { Filter { kind: None, q: String::new(), anim_only: false, sort: Sort::Name, folder: None, category: None, origin: None, tag: None, starters: false } } }
pub fn in_folder(item_folder: &str, f: &str) -> bool { if f.is_empty() { item_folder.is_empty() } else { item_folder == f || (item_folder.starts_with(f) && item_folder[f.len()..].starts_with('/')) } }

pub fn apply(items: &[Item], f: &Filter) -> Vec<usize> {
    let q = f.q.trim().to_lowercase();
    let mut v: Vec<usize> = (0..items.len()).filter(|&i| { let it = &items[i]; f.kind.is_none_or(|k| it.kind == k) && (!f.anim_only || it.animated) && (f.starters || !it.starter)
        && f.folder.as_ref().is_none_or(|x| in_folder(&it.folder, x)) && f.category.as_ref().is_none_or(|c| it.category == *c) && f.origin.as_ref().is_none_or(|o| it.origin == *o) && f.tag.as_ref().is_none_or(|t| it.tags.contains(t))
        && (q.is_empty() || it.lname.contains(&q) || it.kind.tag().to_lowercase() == q || it.tags.iter().any(|t| t.to_lowercase().contains(&q)) || it.category.to_lowercase().contains(&q) || it.folder.to_lowercase().contains(&q) || it.origin.to_lowercase() == q) }).collect();
    match f.sort {
        Sort::Name => v.sort_by(|&a, &b| items[a].lname.cmp(&items[b].lname)),
        Sort::Kind => v.sort_by(|&a, &b| (items[a].kind, &items[a].lname).cmp(&(items[b].kind, &items[b].lname))),
        Sort::Size => v.sort_by(|&a, &b| (items[b].w * items[b].h, items[b].bytes).cmp(&(items[a].w * items[a].h, items[a].bytes))),
        Sort::Newest => v.sort_by(|&a, &b| items[b].order.cmp(&items[a].order)),
    }
    v
}

pub fn count_by_kind(items: &[Item], starters: bool) -> ([usize; 7], usize) {
    let mut c = [0; 7]; let mut a = 0; for it in items.iter().filter(|i| starters || !i.starter) { c[it.kind.idx()] += 1; if it.animated { a += 1; } } (c, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shared(n: usize) -> Shared { let mut s = Shared::default(); for i in 0..n { s.add_texture(&format!("tex{i}"), 4, 4, vec![255; 64]); } s }
    #[test] fn classify_exts() {
        assert_eq!(classify("PNG"), None); assert_eq!(classify("wav"), Some(Kind::Audio)); assert_eq!(classify("glb"), Some(Kind::Model));
        assert_eq!(classify("gdshader"), Some(Kind::Shader)); assert_eq!(classify("zzz"), Some(Kind::Other));
    }
    #[test] fn items_filter_sort() {
        let s = shared(5); let mut anims = HashMap::new(); anims.insert(2u32, "scroll".to_string());
        let files = vec![FileAsset { id: 1, name: "boom".into(), ext: "wav".into(), bytes: Arc::new(vec![0; 10]) }];
        let items = build_items(&s, &BuildScene::default(), &anims, &files, &[]);
        assert_eq!(items.len(), 6); let (c, a) = count_by_kind(&items, false); assert_eq!(c[Kind::Tex.idx()], 5); assert_eq!(c[Kind::Audio.idx()], 1); assert_eq!(a, 1);
        assert_eq!(apply(&items, &Filter { anim_only: true, ..Default::default() }).len(), 1);
        assert_eq!(apply(&items, &Filter { kind: Some(Kind::Audio), ..Default::default() }).len(), 1);
        let v = apply(&items, &Filter { q: "tex3".into(), ..Default::default() }); assert_eq!(v.len(), 1); assert_eq!(items[v[0]].name, "tex3");
        let v = apply(&items, &Filter { sort: Sort::Newest, kind: Some(Kind::Tex), ..Default::default() }); assert_eq!(items[v[0]].name, "tex4");
    }
    #[test] fn signature_changes() {
        let mut s = shared(3); let a = signature(&s, 1, &[], 0, &[]); assert_eq!(a, signature(&s, 1, &[], 0, &[]));
        s.rename_texture(1, "zzz"); assert_ne!(a, signature(&s, 1, &[], 0, &[])); assert_ne!(a, signature(&shared(3), 2, &[], 0, &[]));
    }
    #[test] fn filter_20k_is_fast() {
        let s = shared(20000); let items = build_items(&s, &BuildScene::default(), &HashMap::new(), &[], &[]);
        let t = std::time::Instant::now(); let v = apply(&items, &Filter { q: "tex1".into(), ..Default::default() }); let dt = t.elapsed();
        assert!(!v.is_empty()); assert!(dt.as_millis() < 200, "{dt:?}");
    }
    #[test] fn provide_registry() { provide("unit-test", vec![Provided { source: "unit-test".into(), kind: Kind::Audio, name: "song".into(), detail: "d".into(), files: Arc::new(|| vec![("a.wav".into(), vec![1])]) }]);
        assert!(provided_snapshot().1.iter().any(|p| p.source == "unit-test")); provide("unit-test", vec![]); assert!(!provided_snapshot().1.iter().any(|p| p.source == "unit-test")); }
}

#[cfg(test)]
mod starter_tests {
    use super::*;
    #[test] fn untouched_samples_are_hidden_until_changed() {
        let mut shared = crate::tabs::Shared::default();
        let id = shared.add_texture("checker", 64, 64, crate::tabs::build::starter_checker()); shared.add_texture("brick", 8, 8, vec![9; 256]);
        let items = build_items(&shared, &BuildScene::default(), &HashMap::new(), &[], &[]);
        assert_eq!(apply(&items, &Filter::default()).len(), 1);
        assert_eq!(apply(&items, &Filter { starters: true, ..Default::default() }).len(), 2);
        assert_eq!(count_by_kind(&items, false).0[Kind::Tex.idx()], 1);
        shared.update_texture(id, 64, 64, vec![0; 64 * 64 * 4]);
        assert_eq!(apply(&build_items(&shared, &BuildScene::default(), &HashMap::new(), &[], &[]), &Filter::default()).len(), 2);
    }
}
