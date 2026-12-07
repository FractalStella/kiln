use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- scene text model
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Section {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub body: Vec<String>,
}

impl Section {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == key).map(|a| a.1.as_str())
    }
    pub fn unquoted(&self, key: &str) -> Option<String> {
        self.attr(key).map(unquote)
    }
    fn set_attr(&mut self, key: &str, value: &str) {
        if let Some(a) = self.attrs.iter_mut().find(|a| a.0 == key) {
            a.1 = value.to_string();
        } else {
            self.attrs.push((key.to_string(), value.to_string()));
        }
    }
    fn remove_attr(&mut self, key: &str) {
        self.attrs.retain(|a| a.0 != key);
    }
}

pub(super) fn unquote(v: &str) -> String {
    let t = v.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t[1..t.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\")
    } else {
        t.to_string()
    }
}

fn is_header(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('[') else { return false };
    ["gd_scene", "gd_resource", "ext_resource", "sub_resource", "node", "connection", "editable", "resource"]
        .iter()
        .any(|t| rest.starts_with(t) && rest[t.len()..].starts_with([' ', ']']))
}

fn parse_header(line: &str) -> Option<(String, Vec<(String, String)>)> {
    let inner = line.trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut chars = inner.chars().peekable();
    let mut tag = String::new();
    while let Some(&c) = chars.peek() {
        if c == ' ' {
            break;
        }
        tag.push(c);
        chars.next();
    }
    let mut attrs = vec![];
    loop {
        while chars.peek() == Some(&' ') {
            chars.next();
        }
        if chars.peek().is_none() {
            break;
        }
        let mut key = String::new();
        while let Some(&c) = chars.peek() {
            if c == '=' {
                break;
            }
            key.push(c);
            chars.next();
        }
        if chars.next() != Some('=') {
            break;
        }
        let mut val = String::new();
        let (mut depth, mut inq) = (0i32, false);
        while let Some(&c) = chars.peek() {
            if inq {
                val.push(c);
                chars.next();
                if c == '\\' {
                    if let Some(n) = chars.next() {
                        val.push(n);
                    }
                } else if c == '"' {
                    inq = false;
                }
                continue;
            }
            if c == '"' {
                inq = true;
            } else if c == '(' || c == '[' || c == '{' {
                depth += 1;
            } else if c == ')' || c == ']' || c == '}' {
                depth -= 1;
            } else if c == ' ' && depth <= 0 {
                break;
            }
            val.push(c);
            chars.next();
        }
        attrs.push((key, val));
    }
    Some((tag, attrs))
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Doc {
    pub sections: Vec<Section>,
    pub preamble: Vec<String>,
}

pub(super) fn parse_tscn(text: &str) -> Doc {
    let (doc, balanced) = parse_tscn_with(text, true);
    if balanced { doc } else { parse_tscn_with(text, false).0 }
}

fn parse_tscn_with(text: &str, track_strings: bool) -> (Doc, bool) {
    let mut doc = Doc { sections: vec![], preamble: vec![] };
    let mut in_string = false;
    for line in text.lines() {
        let was_in_string = in_string;
        let mut escaped = false;
        for c in line.chars() {
            if escaped {
                escaped = false;
            } else if c == '\\' && in_string {
                escaped = true;
            } else if c == '"' {
                in_string = !in_string;
            }
        }
        if !(track_strings && was_in_string) && is_header(line) {
            if let Some((tag, attrs)) = parse_header(line) {
                doc.sections.push(Section { tag, attrs, body: vec![] });
                continue;
            }
        }
        match doc.sections.last_mut() {
            Some(s) => s.body.push(line.to_string()),
            None => doc.preamble.push(line.to_string()),
        }
    }
    (doc, !in_string)
}

pub(super) fn to_text(doc: &Doc) -> String {
    let mut out = String::new();
    for l in &doc.preamble {
        out.push_str(l);
        out.push('\n');
    }
    for s in &doc.sections {
        out.push('[');
        out.push_str(&s.tag);
        for (k, v) in &s.attrs {
            out.push(' ');
            out.push_str(k);
            out.push('=');
            out.push_str(v);
        }
        out.push_str("]\n");
        let mut body = s.body.clone();
        while body.last().is_some_and(|l| l.trim().is_empty()) {
            body.pop();
        }
        for l in &body {
            out.push_str(l);
            out.push('\n');
        }
        out.push('\n');
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct NodeInfo {
    pub path: String,
    pub name: String,
    pub class: String,
    pub depth: usize,
    pub script: Option<String>,
    pub instance: Option<String>,
    pub visual: bool,
}

fn ext_paths(doc: &Doc) -> HashMap<String, String> {
    doc.sections
        .iter()
        .filter(|s| s.tag == "ext_resource")
        .filter_map(|s| Some((unquote(s.attr("id")?), unquote(s.attr("path")?))))
        .collect()
}
fn ext_id_in(v: &str) -> Option<String> {
    let a = v.find("ExtResource(")?;
    let rest = &v[a + 12..];
    let q1 = rest.find('"')?;
    let q2 = rest[q1 + 1..].find('"')?;
    Some(rest[q1 + 1..q1 + 1 + q2].to_string())
}

fn node_path(parent: Option<&str>, name: &str) -> String {
    match parent {
        None => ".".into(),
        Some(".") => name.to_string(),
        Some(p) => format!("{p}/{name}"),
    }
}

const VISUAL: &[&str] = &[
    "MeshInstance3D",
    "Sprite2D",
    "Sprite3D",
    "AnimatedSprite2D",
    "AnimatedSprite3D",
    "Skeleton3D",
    "GPUParticles2D",
    "GPUParticles3D",
    "CPUParticles2D",
    "CPUParticles3D",
    "TextureRect",
    "MultiMeshInstance3D",
    "CSGBox3D",
    "CSGMesh3D",
    "TileMapLayer",
    "Polygon2D",
];

pub(super) fn nodes(doc: &Doc) -> Vec<NodeInfo> {
    let ext = ext_paths(doc);
    let mut out = vec![];
    for s in doc.sections.iter().filter(|s| s.tag == "node") {
        let name = s.unquoted("name").unwrap_or_default();
        let parent = s.unquoted("parent");
        let path = node_path(parent.as_deref(), &name);
        let script =
            s.body.iter().find(|l| l.trim_start().starts_with("script =")).and_then(|l| ext_id_in(l)).and_then(|id| ext.get(&id).cloned());
        let instance = s.attr("instance").and_then(ext_id_in).and_then(|id| ext.get(&id).cloned());
        let class = s.unquoted("type").unwrap_or_else(|| if instance.is_some() { "Scene".into() } else { "Node".into() });
        let visual = VISUAL.contains(&class.as_str())
            || instance.as_deref().is_some_and(|i| {
                let l = i.to_lowercase();
                l.ends_with(".glb") || l.ends_with(".gltf") || l.ends_with(".fbx") || l.ends_with(".obj") || l.ends_with(".vrm")
            });
        let depth = if path == "." { 0 } else { path.matches('/').count() + 1 };
        out.push(NodeInfo { path, name, class, depth, script, instance, visual });
    }
    out
}

fn base_type(class: &str, body: &[String]) -> &'static str {
    const CONTROLS: &[&str] = &[
        "Control",
        "Container",
        "Label",
        "Button",
        "Panel",
        "TextureRect",
        "ColorRect",
        "RichTextLabel",
        "LineEdit",
        "ProgressBar",
        "HBoxContainer",
        "VBoxContainer",
        "MarginContainer",
        "CenterContainer",
        "GridContainer",
        "PanelContainer",
        "ScrollContainer",
        "TextureButton",
        "CheckBox",
        "OptionButton",
        "TabContainer",
        "NinePatchRect",
    ];
    if class.ends_with("3D") {
        return "Node3D";
    }
    if class.ends_with("2D") {
        return "Node2D";
    }
    if CONTROLS.contains(&class) {
        return "Control";
    }
    if body.iter().any(|l| l.trim_start().starts_with("transform = Transform3D")) {
        return "Node3D";
    }
    if body.iter().any(|l| {
        let t = l.trim_start();
        t.starts_with("transform = Transform2D") || t.starts_with("position = Vector2")
    }) {
        return "Node2D";
    }
    "Node"
}

fn is_within(path: &str, ancestor: &str) -> bool {
    path == ancestor || (ancestor != "." && path.starts_with(&format!("{ancestor}/")))
}

fn used_ids(doc: &Doc) -> HashSet<String> {
    let mut used: HashSet<String> = HashSet::new();
    let scan = |text: &str, used: &mut HashSet<String>| {
        for key in ["ExtResource(\"", "SubResource(\""] {
            let mut rest = text;
            while let Some(a) = rest.find(key) {
                let after = &rest[a + key.len()..];
                if let Some(e) = after.find('"') {
                    used.insert(after[..e].to_string());
                }
                rest = after;
            }
        }
    };
    for s in doc.sections.iter().filter(|s| s.tag == "node" || s.tag == "resource" || s.tag == "connection") {
        for (_, v) in &s.attrs {
            scan(v, &mut used);
        }
        for l in &s.body {
            scan(l, &mut used);
        }
    }
    loop {
        let before = used.len();
        for s in doc.sections.iter().filter(|s| s.tag == "sub_resource") {
            if s.unquoted("id").is_some_and(|id| used.contains(&id)) {
                for l in &s.body {
                    scan(l, &mut used);
                }
            }
        }
        if used.len() == before {
            break;
        }
    }
    used
}

fn collect_garbage(doc: &mut Doc) {
    let used = used_ids(doc);
    doc.sections.retain(|s| match s.tag.as_str() {
        "ext_resource" | "sub_resource" => s.unquoted("id").is_some_and(|id| used.contains(&id)),
        _ => true,
    });
    let steps = doc.sections.iter().filter(|s| s.tag == "ext_resource" || s.tag == "sub_resource").count() + 1;
    if let Some(h) = doc.sections.iter_mut().find(|s| s.tag == "gd_scene") {
        if h.attr("load_steps").is_some() {
            h.set_attr("load_steps", &steps.to_string());
        }
    }
}

pub(super) fn strip_uids(doc: &mut Doc) {
    for s in doc.sections.iter_mut() {
        if s.tag == "gd_scene" || s.tag == "ext_resource" || s.tag == "gd_resource" {
            s.remove_attr("uid");
        }
    }
}

fn instance_hint(project: Option<&Path>, path: Option<&str>) -> String {
    let Some(path) = path else { return String::new() };
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    if matches!(ext.as_str(), "glb" | "gltf" | "fbx" | "obj" | "dae" | "vrm") {
        return "Node3D".into();
    }
    if ext == "tscn" {
        if let Some(p) = project {
            if let Ok(t) = std::fs::read_to_string(res_file(p, path)) {
                if let Some(root) = nodes(&parse_tscn(&t)).first() {
                    return root.class.clone();
                }
            }
        }
    }
    String::new()
}

fn placeholder(s: &mut Section, hint: &str) {
    let class = s.unquoted("type").unwrap_or_else(|| hint.to_string());
    let t = base_type(&class, &s.body);
    s.remove_attr("instance");
    s.remove_attr("instance_placeholder");
    s.remove_attr("groups");
    s.remove_attr("index");
    if let Some(a) = s.attrs.iter_mut().find(|a| a.0 == "type") {
        a.1 = format!("\"{t}\"");
    } else {
        s.attrs.insert(1.min(s.attrs.len()), ("type".into(), format!("\"{t}\"")));
    }
    s.body.retain(|l| {
        let k = l.split('=').next().unwrap_or("").trim();
        ["transform", "position", "rotation", "scale", "rotation_degrees", "visible"].contains(&k)
    });
}

#[cfg(test)]
pub(super) fn strip_nodes(doc: &mut Doc, excluded: &BTreeSet<String>, keep_placeholders: bool) {
    strip_nodes_in(doc, excluded, keep_placeholders, None)
}

pub(super) fn strip_nodes_in(doc: &mut Doc, excluded: &BTreeSet<String>, keep_placeholders: bool, project: Option<&Path>) {
    let ext = ext_paths(doc);
    let mut remove_paths: Vec<String> = vec![];
    let mut index = 0usize;
    let paths: Vec<String> = nodes(doc).into_iter().map(|n| n.path).collect();
    let mut keep: Vec<bool> = vec![true; doc.sections.len()];
    for (i, s) in doc.sections.iter().enumerate() {
        if s.tag != "node" {
            continue;
        }
        let path = paths[index].clone();
        index += 1;
        if path == "." {
            continue;
        }
        let inside = excluded.iter().find(|e| *e != "." && is_within(&path, e)).cloned();
        if let Some(root) = inside {
            if path != root || !keep_placeholders {
                keep[i] = false;
            }
            remove_paths.push(path.clone());
        }
    }
    let mut index2 = 0usize;
    for (i, s) in doc.sections.iter_mut().enumerate() {
        if s.tag == "node" {
            let path = paths[index2].clone();
            index2 += 1;
            if keep[i] && excluded.contains(&path) && path != "." && keep_placeholders {
                let inst = s.attr("instance").and_then(ext_id_in).and_then(|id| ext.get(&id).cloned());
                let hint = instance_hint(project, inst.as_deref());
                placeholder(s, &hint);
            }
        }
    }
    let mut flags = keep.iter();
    doc.sections.retain(|_| *flags.next().unwrap_or(&true));
    doc.sections.retain(|s| match s.tag.as_str() {
        "connection" => {
            let f = s.unquoted("from").unwrap_or_default();
            let t = s.unquoted("to").unwrap_or_default();
            !remove_paths.iter().any(|r| is_within(&f, r) || is_within(&t, r))
        }
        "editable" => {
            let p = s.unquoted("path").unwrap_or_default();
            !remove_paths.iter().any(|r| is_within(&p, r))
        }
        _ => true,
    });
    collect_garbage(doc);
}

pub(super) fn drop_resources(doc: &mut Doc, excluded_paths: &BTreeSet<String>) {
    drop_resources_in(doc, excluded_paths, None)
}

pub(super) fn drop_resources_in(doc: &mut Doc, excluded_paths: &BTreeSet<String>, project: Option<&Path>) {
    let paths_by_id = ext_paths(doc);
    let ids: HashSet<String> = ext_paths(doc).into_iter().filter(|(_, p)| excluded_paths.contains(p)).map(|(id, _)| id).collect();
    if ids.is_empty() {
        return;
    }
    let refs = |v: &str| ids.iter().any(|id| v.contains(&format!("ExtResource(\"{id}\")")));
    for s in doc.sections.iter_mut() {
        if s.tag == "node" && s.attrs.iter().any(|a| a.0 == "instance" && refs(&a.1)) {
            let inst = s.attr("instance").and_then(ext_id_in).and_then(|id| paths_by_id.get(&id).cloned());
            let hint = instance_hint(project, inst.as_deref());
            placeholder(s, &hint);
        }
        s.body.retain(|l| !refs(l));
    }
    doc.sections.retain(|s| !(s.tag == "ext_resource" && s.unquoted("id").is_some_and(|id| ids.contains(&id))));
    collect_garbage(doc);
}

// ---------------------------------------------------------------- dependencies
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Dep {
    pub res: String,
    pub kind: &'static str,
}

pub(super) fn kind_of(res: &str) -> &'static str {
    match res.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "tscn" | "scn" => "scene",
        "gd" | "kn" | "cs" => "script",
        "gdshader" | "gdshaderinc" | "shader" => "shader",
        "tres" | "res" => "resource",
        "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" | "tga" | "exr" | "hdr" => "picture",
        "glb" | "gltf" | "fbx" | "obj" | "dae" | "vrm" => "model",
        "ogg" | "wav" | "mp3" => "sound",
        "json" | "kdlg" | "cfg" | "txt" | "csv" => "data",
        _ => "other",
    }
}

fn is_text(res: &str) -> bool {
    matches!(kind_of(res), "scene" | "script" | "shader" | "resource")
        || matches!(res.rsplit('.').next().unwrap_or(""), "json" | "kdlg" | "cfg" | "txt" | "csv")
}

pub(super) fn res_strings(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = text;
    while let Some(a) = rest.find("res://") {
        let after = &rest[a..];
        let end = after
            .find(|c: char| c == '"' || c == '\'' || c == ')' || c == ',' || c == ']' || c == '}' || c.is_whitespace())
            .unwrap_or(after.len());
        let s = &after[..end];
        if s.len() > 6 {
            out.push(s.to_string());
        }
        rest = &after[end.max(6)..];
    }
    out
}

pub(super) fn res_file(project: &Path, res: &str) -> PathBuf {
    project.join(res.trim_start_matches("res://"))
}

#[cfg(test)]
pub(super) fn dependencies(project: &Path, roots: &[String]) -> (Vec<Dep>, Vec<String>) {
    dependencies_with(project, roots, &HashMap::new(), &BTreeSet::new())
}

pub(super) fn dependencies_with(
    project: &Path,
    roots: &[String],
    overrides: &HashMap<String, String>,
    excluded: &BTreeSet<String>,
) -> (Vec<Dep>, Vec<String>) {
    let mut seen: BTreeMap<String, &'static str> = BTreeMap::new();
    let mut queue: Vec<String> = roots.to_vec();
    let mut kits: BTreeSet<String> = BTreeSet::new();
    while let Some(r) = queue.pop() {
        if seen.contains_key(&r) || excluded.contains(&r) {
            continue;
        }
        if r.starts_with("res://addons/kiln_kit/") {
            if let Some(k) = super::hub::KIT_FILES.iter().find(|f| r.ends_with(&format!("/{}", f.name))) {
                kits.insert(k.kit.to_string());
            }
            continue;
        }
        if r.starts_with("res://.godot") || r.starts_with("res://addons/") {
            continue;
        }
        let f = res_file(project, &r);
        if !f.is_file() && !overrides.contains_key(&r) {
            continue;
        }
        seen.insert(r.clone(), kind_of(&r));
        if is_text(&r) {
            let text = overrides.get(&r).cloned().or_else(|| std::fs::read_to_string(&f).ok());
            if let Some(t) = text {
                for dep in res_strings(&t) {
                    if !seen.contains_key(&dep) {
                        queue.push(dep);
                    }
                }
                for (name, kit) in kit_autoloads() {
                    if t.contains(name) {
                        kits.insert(kit.to_string());
                    }
                }
            }
        }
    }
    let mut deps: Vec<Dep> = seen.into_iter().map(|(res, kind)| Dep { res, kind }).collect();
    deps.sort_by(|a, b| (a.kind, &a.res).cmp(&(b.kind, &b.res)));
    let sel: HashSet<&'static str> = super::hub::KITS.iter().map(|k| k.0).filter(|id| kits.contains(*id)).collect();
    for d in super::hub::with_deps(&sel) {
        kits.insert(d.to_string());
    }
    (deps, kits.into_iter().collect())
}

fn kit_autoloads() -> Vec<(&'static str, &'static str)> {
    super::hub::KITS.iter().filter_map(|k| k.4.map(|(n, _)| (n, k.0))).collect()
}

// ---------------------------------------------------------------- warnings
pub(super) fn node_warnings(project: &Path, doc: &Doc, excluded: &BTreeSet<String>) -> Vec<String> {
    let mut out = vec![];
    if excluded.is_empty() {
        return out;
    }
    let all = nodes(doc);
    let names: Vec<(String, String)> =
        all.iter().filter(|n| excluded.iter().any(|e| is_within(&n.path, e))).map(|n| (n.name.clone(), n.path.clone())).collect();
    for n in all.iter().filter(|n| !excluded.iter().any(|e| is_within(&n.path, e))) {
        let Some(script) = &n.script else { continue };
        let Ok(text) = std::fs::read_to_string(res_file(project, script)) else { continue };
        for (name, path) in &names {
            if text.contains(&format!("${name}"))
                || text.contains(&format!("\"{name}\""))
                || text.contains(&format!("%{name}"))
                || text.contains(&format!("\"{path}\""))
            {
                out.push(format!(
                    "{} uses {}, which is left out (a placeholder keeps the name so the script still runs)",
                    script.trim_start_matches("res://"),
                    name
                ));
                break;
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub(super) fn file_warnings(project: &Path, included: &[String], excluded: &BTreeSet<String>) -> Vec<String> {
    let mut out = vec![];
    for r in included {
        if !is_text(r) || kind_of(r) == "scene" {
            continue;
        }
        let Ok(t) = std::fs::read_to_string(res_file(project, r)) else { continue };
        for e in excluded {
            if t.contains(e.as_str()) {
                out.push(format!("{} refers to {}, which is left out", r.trim_start_matches("res://"), e.trim_start_matches("res://")));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

// ---------------------------------------------------------------- the store
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", md5::compute(bytes))
}
fn now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{s}")
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct PartFile {
    pub rel: String,
    pub kind: String,
    pub hash: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct HistoryEntry {
    pub version: u32,
    pub date: String,
    pub note: String,
    pub project: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Part {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub version: u32,
    pub created: String,
    pub updated: String,
    pub kind: String,
    pub scene: String,
    pub files: Vec<PartFile>,
    pub requires: Vec<String>,
    pub excluded_nodes: Vec<String>,
    pub excluded_files: Vec<String>,
    pub placeholders: bool,
    pub history: Vec<HistoryEntry>,
    pub source: String,
    pub needs_assets: Vec<String>,
}

pub(super) fn store_dir() -> Option<PathBuf> {
    let shared = crate::shell::data_dir(cfg!(test) && std::env::var_os("KILN_DATA_DIR").is_none()).map(|d| d.join("engine").join("parts"));
    crate::workspace::library_dir(shared, "parts")
}

pub(super) fn list(store: &Path) -> Vec<Part> {
    let mut v: Vec<Part> = std::fs::read_dir(store)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("part.json")).ok().and_then(|t| serde_json::from_str(&t).ok()))
        .collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}
pub(super) fn get(store: &Path, id: &str) -> Option<Part> {
    std::fs::read_to_string(store.join(id).join("part.json")).ok().and_then(|t| serde_json::from_str(&t).ok())
}
fn write_part(store: &Path, p: &Part) -> Result<(), String> {
    std::fs::create_dir_all(store.join(&p.id)).map_err(|e| e.to_string())?;
    std::fs::write(store.join(&p.id).join("part.json"), serde_json::to_string_pretty(p).map_err(|e| e.to_string())? + "\n")
        .map_err(|e| e.to_string())
}

pub(super) fn slug(s: &str) -> String {
    let r: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let mut out = String::new();
    for c in r.chars() {
        if c == '-' && out.ends_with('-') {
            continue;
        }
        out.push(c);
    }
    let t = out.trim_matches('-').to_string();
    if t.is_empty() { "part".into() } else { t }
}

#[derive(Clone, Debug, Default)]
pub(super) struct SaveSpec {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub scene: Option<String>,
    pub scripts: Vec<String>,
    pub excluded_nodes: BTreeSet<String>,
    pub excluded_files: BTreeSet<String>,
    pub placeholders: bool,
    pub update_of: Option<String>,
    pub note: String,
    pub project_name: String,
}

fn rewrite_prefix(text: &str, from: &str, to: &str) -> String {
    text.replace(from, to)
}

fn rewrite_paths(text: &str, map: &[(String, String)]) -> String {
    let mut order: Vec<&(String, String)> = map.iter().collect();
    order.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let bytes = text.as_bytes();
    while i < text.len() {
        if text[i..].starts_with("res://") {
            if let Some((from, to)) = order.iter().find(|(f, _)| {
                text[i..].starts_with(f.as_str()) && !text[i + f.len()..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_')
            }) {
                out.push_str(to);
                i += from.len();
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8().max(1);
        let _ = bytes;
    }
    out
}

pub(super) fn stripped_scene(
    project: &Path,
    scene: &str,
    excluded_nodes: &BTreeSet<String>,
    excluded_files: &BTreeSet<String>,
    placeholders: bool,
) -> Result<Doc, String> {
    let text = std::fs::read_to_string(res_file(project, scene)).map_err(|e| format!("{scene}: {e}"))?;
    let mut doc = parse_tscn(&text);
    strip_nodes_in(&mut doc, excluded_nodes, placeholders, Some(project));
    drop_resources_in(&mut doc, excluded_files, Some(project));
    Ok(doc)
}

pub(super) fn plan_files(project: &Path, spec: &SaveSpec) -> Result<(Vec<Dep>, Vec<String>, Option<Doc>), String> {
    let roots: Vec<String> = spec.scene.iter().cloned().chain(spec.scripts.iter().cloned()).collect();
    let mut overrides = HashMap::new();
    let mut doc = None;
    if let Some(sc) = &spec.scene {
        let d = stripped_scene(project, sc, &spec.excluded_nodes, &spec.excluded_files, spec.placeholders)?;
        overrides.insert(sc.clone(), to_text(&d));
        doc = Some(d);
    }
    let (deps, kits) = dependencies_with(project, &roots, &overrides, &spec.excluded_files);
    Ok((deps, kits, doc))
}

pub(super) fn save_part(project: &Path, store: &Path, spec: &SaveSpec) -> Result<Part, String> {
    if spec.name.trim().is_empty() {
        return Err("Give the asset a name".into());
    }
    if spec.scene.is_none() && spec.scripts.is_empty() {
        return Err("Nothing to save".into());
    }
    let (deps, requires, doc) = plan_files(project, spec)?;
    let mut files: Vec<(String, Vec<u8>, &'static str)> = vec![];
    for d in &deps {
        let bytes = if Some(&d.res) == spec.scene.as_ref() {
            let mut dd = doc.clone().ok_or("No scene")?;
            strip_uids(&mut dd);
            to_text(&dd).into_bytes()
        } else {
            let raw = std::fs::read(res_file(project, &d.res)).map_err(|e| format!("{}: {e}", d.res))?;
            if d.kind == "resource" || d.kind == "scene" {
                match String::from_utf8(raw.clone()) {
                    Ok(t) => {
                        let mut dd = parse_tscn(&t);
                        drop_resources(&mut dd, &spec.excluded_files);
                        strip_uids(&mut dd);
                        to_text(&dd).into_bytes()
                    }
                    Err(_) => raw,
                }
            } else {
                raw
            }
        };
        files.push((d.res.clone(), bytes, d.kind));
    }
    let mut id = spec.update_of.clone().unwrap_or_else(|| slug(&spec.name));
    let prior = spec.update_of.as_ref().and_then(|i| get(store, i));
    if prior.is_none() {
        let base = id.clone();
        let mut n = 2;
        while store.join(&id).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
    }
    let version = prior.as_ref().map_or(1, |p| p.version + 1);
    if let Some(p) = &prior {
        snapshot(store, p)?;
        let _ = std::fs::remove_dir_all(store.join(&id).join("files"));
    }
    let mut meta_files = vec![];
    for (res, bytes, kind) in &files {
        let rel = res.trim_start_matches("res://").to_string();
        let dest = store.join(&id).join("files").join(&rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
        meta_files.push(PartFile { rel, kind: (*kind).into(), hash: hash(bytes) });
    }
    let mut history = prior.as_ref().map(|p| p.history.clone()).unwrap_or_default();
    history.push(HistoryEntry {
        version,
        date: now(),
        note: if spec.note.trim().is_empty() {
            if prior.is_some() { "Updated".into() } else { "First version".into() }
        } else {
            spec.note.trim().into()
        },
        project: spec.project_name.clone(),
    });
    let part = Part {
        id: id.clone(),
        name: spec.name.trim().into(),
        description: spec.description.trim().into(),
        tags: spec.tags.clone(),
        version,
        created: prior.as_ref().map(|p| p.created.clone()).unwrap_or_else(now),
        updated: now(),
        kind: if spec.scene.is_some() { "scene".into() } else { "scripts".into() },
        scene: spec.scene.clone().map(|s| s.trim_start_matches("res://").to_string()).unwrap_or_default(),
        files: meta_files,
        requires,
        excluded_nodes: spec.excluded_nodes.iter().cloned().collect(),
        excluded_files: spec.excluded_files.iter().cloned().collect(),
        placeholders: spec.placeholders,
        history,
        source: spec.project_name.clone(),
        needs_assets: asset_dependencies(project, &deps.iter().map(|d| d.res.clone()).collect::<Vec<_>>()),
    };
    write_part(store, &part)?;
    let _ = make_preview(store, &part.id);
    Ok(part)
}

fn snapshot(store: &Path, p: &Part) -> Result<(), String> {
    let dir = store.join(&p.id).join("history");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = std::fs::File::create(dir.join(format!("v{}.zip", p.version))).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(file);
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for f in &p.files {
        if let Ok(b) = std::fs::read(store.join(&p.id).join("files").join(&f.rel)) {
            z.start_file(f.rel.clone(), o).map_err(|e| e.to_string())?;
            z.write_all(&b).map_err(|e| e.to_string())?;
        }
    }
    let _ = std::fs::copy(store.join(&p.id).join("part.json"), dir.join(format!("v{}.json", p.version)));
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn delete_part(store: &Path, id: &str) -> Result<(), String> {
    if id.is_empty() || id.contains(['/', '\\', '.']) {
        return Err("Bad asset id".into());
    }
    std::fs::remove_dir_all(store.join(id)).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- the project side
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Installed {
    pub id: String,
    pub version: u32,
    pub root: String,
    pub scene: String,
    pub files: BTreeMap<String, String>,
    pub date: String,
}

pub(super) fn registry_path(project: &Path) -> PathBuf {
    project.join("kiln").join("parts.json")
}
pub(super) fn registry(project: &Path) -> BTreeMap<String, Installed> {
    std::fs::read_to_string(registry_path(project)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
fn save_registry(project: &Path, r: &BTreeMap<String, Installed>) -> Result<(), String> {
    let _ = std::fs::create_dir_all(project.join("kiln"));
    crate::util::files::save_file(registry_path(project), serde_json::to_string_pretty(r).map_err(|e| e.to_string())? + "\n")
        .map_err(|e| e.to_string())
}

pub(super) fn installed_for(project: &Path, id: &str) -> Option<(String, Installed)> {
    registry(project).into_iter().find(|(_, i)| i.id == id)
}
pub(super) fn part_of_path(project: &Path, res: &str) -> Option<(String, Installed)> {
    registry(project).into_iter().find(|(_, i)| res.trim_start_matches("res://").starts_with(&format!("{}/", i.root)))
}

fn path_map(part: &Part, root: &str) -> Vec<(String, String)> {
    part.files.iter().map(|f| (format!("res://{}", f.rel), format!("res://{root}/{}", f.rel))).collect()
}

fn incoming(store: &Path, part: &Part, root: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let map = path_map(part, root);
    let mut out = vec![];
    for f in &part.files {
        let bytes = std::fs::read(store.join(&part.id).join("files").join(&f.rel)).map_err(|e| format!("{}: {e}", f.rel))?;
        let bytes = if is_text(&f.rel) && kind_of(&f.rel) != "model" {
            match String::from_utf8(bytes.clone()) {
                Ok(t) => rewrite_paths(&t, &map).into_bytes(),
                Err(_) => bytes,
            }
        } else {
            bytes
        };
        out.push((f.rel.clone(), bytes));
    }
    Ok(out)
}

pub(super) fn install(project: &Path, store: &Path, id: &str) -> Result<Installed, String> {
    let part = get(store, id).ok_or("That asset is not in the library")?;
    for needed in &part.needs_assets {
        if needed != id && !registry(project).values().any(|i| &i.id == needed) {
            install(project, store, needed).map_err(|e| format!("It needs another saved asset that could not be added: {e}"))?;
        }
    }
    let mut reg = registry(project);
    if reg.values().any(|i| i.id == id) {
        return Err("This game already has that asset: use Update instead".into());
    }
    let mut root_slug = slug(&part.name);
    let mut n = 2;
    while project.join("shared").join(&root_slug).exists() || reg.contains_key(&root_slug) {
        root_slug = format!("{}-{n}", slug(&part.name));
        n += 1;
    }
    let root = format!("shared/{root_slug}");
    let mut files = BTreeMap::new();
    for (rel, bytes) in incoming(store, &part, &root)? {
        let dest = project.join(&root).join(&rel);
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
        files.insert(rel, hash(&bytes));
    }
    if !part.requires.is_empty() {
        let set: HashSet<&'static str> = super::hub::KITS.iter().filter(|k| part.requires.iter().any(|r| r == k.0)).map(|k| k.0).collect();
        if project.join("project.godot").is_file() && !set.is_empty() {
            super::hub::install_kits(project, &set)?;
        }
    }
    let inst = Installed {
        id: id.to_string(),
        version: part.version,
        root: root.clone(),
        scene: if part.scene.is_empty() { String::new() } else { format!("res://{root}/{}", part.scene) },
        files,
        date: now(),
    };
    reg.insert(root_slug, inst.clone());
    save_registry(project, &reg)?;
    Ok(inst)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PullStatus {
    Same,
    Update,
    KeepMine,
    Merge,
    Conflict,
    New,
    Gone,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PullItem {
    pub rel: String,
    pub status: PullStatus,
    pub note: String,
}

fn base_bytes(store: &Path, part: &Part, inst: &Installed, rel: &str) -> Option<Vec<u8>> {
    if inst.version == part.version {
        return incoming(store, part, &inst.root).ok()?.into_iter().find(|(r, _)| r == rel).map(|(_, b)| b);
    }
    let dir = store.join(&part.id).join("history");
    let old: Part = serde_json::from_str(&std::fs::read_to_string(dir.join(format!("v{}.json", inst.version))).ok()?).ok()?;
    let mut z = zip::ZipArchive::new(std::fs::File::open(dir.join(format!("v{}.zip", inst.version))).ok()?).ok()?;
    let mut f = z.by_name(rel).ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut f, &mut bytes).ok()?;
    if is_text(rel) && kind_of(rel) != "model" {
        if let Ok(t) = String::from_utf8(bytes.clone()) {
            return Some(rewrite_paths(&t, &path_map(&old, &inst.root)).into_bytes());
        }
    }
    Some(bytes)
}

fn try_merge(project: &Path, store: &Path, part: &Part, inst: &Installed, rel: &str, incoming_bytes: &[u8]) -> Option<(Vec<u8>, String)> {
    if !is_text(rel) || kind_of(rel) == "model" {
        let local = std::fs::read(project.join(&inst.root).join(rel)).ok()?;
        let base = base_bytes(store, part, inst, rel)?;
        let (bytes, report) = crate::tabs::projects::kiln_merge::merge_file(rel, Some(&base), &local, incoming_bytes).ok()?;
        if report.both_changed.iter().any(|x| x == rel) {
            return None;
        }
        let note = report.summary();
        return Some((bytes, if note.is_empty() { "combined".into() } else { note }));
    }
    let local = String::from_utf8(std::fs::read(project.join(&inst.root).join(rel)).ok()?).ok()?;
    let theirs = String::from_utf8(incoming_bytes.to_vec()).ok()?;
    let base = String::from_utf8(base_bytes(store, part, inst, rel)?).ok()?;
    let sectioned = rel.ends_with(".tscn") || rel.ends_with(".tres");
    if let Some(m) = sectioned.then(|| super::merge::merge_scene(&base, &local, &theirs).ok()).flatten() {
        let mut bits = vec![];
        if m.added > 0 {
            bits.push(format!("{} node(s) added", m.added));
        }
        if m.updated > 0 {
            bits.push(format!("{} node(s) updated", m.updated));
        }
        if m.removed > 0 {
            bits.push(format!("{} removed", m.removed));
        }
        if !m.notes.is_empty() {
            bits.push(format!("{} setting(s) kept yours", m.notes.len()));
        }
        return Some((m.text.into_bytes(), if bits.is_empty() { "combined".into() } else { bits.join(", ") }));
    }
    super::merge::merge_text(&base, &local, &theirs).map(|t| (t.into_bytes(), "combined line by line".into())).or_else(|| {
        let (bytes, report) =
            crate::tabs::projects::kiln_merge::merge_file(rel, Some(base.as_bytes()), local.as_bytes(), theirs.as_bytes()).ok()?;
        (!report.both_changed.iter().any(|x| x == rel)).then(|| {
            let note = report.summary();
            (bytes, if note.is_empty() { "combined".to_string() } else { note })
        })
    })
}

pub(super) fn plan_pull(project: &Path, store: &Path, slug_key: &str) -> Result<(Vec<PullItem>, Part), String> {
    let reg = registry(project);
    let inst = reg.get(slug_key).ok_or("Not an installed asset")?;
    let part = get(store, &inst.id).ok_or("The saved asset is gone from the library")?;
    let mut items = vec![];
    let inc = incoming(store, &part, &inst.root)?;
    let mut seen = BTreeSet::new();
    for (rel, bytes) in &inc {
        seen.insert(rel.clone());
        let incoming_hash = hash(bytes);
        let base = inst.files.get(rel);
        let local = std::fs::read(project.join(&inst.root).join(rel)).ok().map(|b| hash(&b));
        let mut note = String::new();
        let mut status = match (base, &local) {
            (None, None) => PullStatus::New,
            (None, Some(l)) => {
                if *l == incoming_hash {
                    PullStatus::Same
                } else {
                    PullStatus::Conflict
                }
            }
            (Some(_), None) => PullStatus::New,
            (Some(b), Some(l)) => {
                if *l == incoming_hash {
                    PullStatus::Same
                } else if l == b {
                    PullStatus::Update
                } else if incoming_hash == *b {
                    PullStatus::KeepMine
                } else {
                    PullStatus::Conflict
                }
            }
        };
        if status == PullStatus::Conflict {
            if let Some((_, n)) = try_merge(project, store, &part, inst, rel, bytes) {
                status = PullStatus::Merge;
                note = n;
            }
        }
        items.push(PullItem { rel: rel.clone(), status, note });
    }
    for rel in inst.files.keys() {
        if !seen.contains(rel) {
            items.push(PullItem { rel: rel.clone(), status: PullStatus::Gone, note: String::new() });
        }
    }
    Ok((items, part))
}

pub(super) fn apply_pull(project: &Path, store: &Path, slug_key: &str, take_theirs: &BTreeSet<String>) -> Result<usize, String> {
    let (items, part) = plan_pull(project, store, slug_key)?;
    let mut reg = registry(project);
    let installed = reg.get(slug_key).cloned().ok_or("Not installed")?;
    let root = installed.root.clone();
    let inc: HashMap<String, Vec<u8>> = incoming(store, &part, &root)?.into_iter().collect();
    let mut changed = 0;
    let inst = reg.get_mut(slug_key).unwrap();
    for it in &items {
        let dest = project.join(&root).join(&it.rel);
        match it.status {
            PullStatus::Update | PullStatus::New => {
                if let Some(p) = dest.parent() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                std::fs::write(&dest, &inc[&it.rel]).map_err(|e| e.to_string())?;
                inst.files.insert(it.rel.clone(), hash(&inc[&it.rel]));
                changed += 1;
            }
            PullStatus::Merge if !take_theirs.contains(&it.rel) => {
                if let Some((bytes, _)) = try_merge(project, store, &part, &installed, &it.rel, &inc[&it.rel]) {
                    let _ = std::fs::copy(
                        &dest,
                        dest.with_extension(format!("{}.mine", dest.extension().and_then(|e| e.to_str()).unwrap_or("bak"))),
                    );
                    std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
                    inst.files.insert(it.rel.clone(), hash(&inc[&it.rel]));
                    changed += 1;
                }
            }
            PullStatus::Conflict | PullStatus::Merge if take_theirs.contains(&it.rel) => {
                if dest.is_file() {
                    let _ = std::fs::copy(
                        &dest,
                        dest.with_extension(format!("{}.mine", dest.extension().and_then(|e| e.to_str()).unwrap_or("bak"))),
                    );
                }
                std::fs::write(&dest, &inc[&it.rel]).map_err(|e| e.to_string())?;
                inst.files.insert(it.rel.clone(), hash(&inc[&it.rel]));
                changed += 1;
            }
            PullStatus::Same => {
                inst.files.insert(it.rel.clone(), hash(&inc[&it.rel]));
            }
            PullStatus::Gone => {
                if let Some(b) = inst.files.get(&it.rel).cloned() {
                    if std::fs::read(&dest).ok().map(|x| hash(&x)) == Some(b) {
                        let _ = std::fs::remove_file(&dest);
                        inst.files.remove(&it.rel);
                        changed += 1;
                    }
                }
            }
            _ => {}
        }
    }
    inst.version = part.version;
    inst.scene = if part.scene.is_empty() { String::new() } else { format!("res://{root}/{}", part.scene) };
    save_registry(project, &reg)?;
    Ok(changed)
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PushItem {
    pub rel: String,
    pub change: &'static str,
}

pub(super) fn local_files(project: &Path, root: &str) -> Vec<String> {
    let base = project.join(root);
    let mut out = vec![];
    fn walk(base: &Path, d: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            let n = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                walk(base, &p, out);
            } else if !n.ends_with(".import") && !n.ends_with(".uid") && !n.ends_with(".mine") {
                out.push(p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/"));
            }
        }
    }
    walk(&base, &base, &mut out);
    out.sort();
    out
}

fn outgoing(project: &Path, inst: &Installed, part: &Part, rel: &str) -> Result<Vec<u8>, String> {
    let mut bytes = std::fs::read(project.join(&inst.root).join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    if is_text(rel) && kind_of(rel) != "model" {
        if let Ok(t) = String::from_utf8(bytes.clone()) {
            let mut t = rewrite_prefix(&t, &format!("res://{}/", inst.root), "res://");
            if !part.scene.is_empty() && rel == part.scene {
                let mut doc = parse_tscn(&t);
                let ex: BTreeSet<String> = part.excluded_nodes.iter().cloned().collect();
                strip_nodes_in(&mut doc, &ex, part.placeholders, Some(project));
                strip_uids(&mut doc);
                t = to_text(&doc);
            } else if kind_of(rel) == "resource" || kind_of(rel) == "scene" {
                let mut doc = parse_tscn(&t);
                strip_uids(&mut doc);
                t = to_text(&doc);
            }
            bytes = t.into_bytes();
        }
    }
    Ok(bytes)
}

fn newer_in_library(inst: &Installed, part: &Part) -> Result<(), String> {
    if part.version > inst.version {
        Err(format!(
            "The library has a newer version (v{}) than this game (v{}). Use \"Update this game's copy\" first, then send your improvements back.",
            part.version, inst.version
        ))
    } else {
        Ok(())
    }
}

pub(super) fn plan_push(project: &Path, store: &Path, slug_key: &str) -> Result<Vec<PushItem>, String> {
    let reg = registry(project);
    let inst = reg.get(slug_key).ok_or("Not an installed asset")?;
    let part = get(store, &inst.id).ok_or("The saved asset is gone from the library")?;
    newer_in_library(inst, &part)?;
    let mut out = vec![];
    let local = local_files(project, &inst.root);
    let stored: HashMap<&str, &str> = part.files.iter().map(|f| (f.rel.as_str(), f.hash.as_str())).collect();
    for rel in &local {
        match stored.get(rel.as_str()) {
            None => out.push(PushItem { rel: rel.clone(), change: "new" }),
            Some(h) => {
                if outgoing(project, inst, &part, rel).map(|b| hash(&b)).ok().as_deref() != Some(*h) {
                    out.push(PushItem { rel: rel.clone(), change: "changed" });
                }
            }
        }
    }
    for f in &part.files {
        if !local.contains(&f.rel) {
            out.push(PushItem { rel: f.rel.clone(), change: "removed" });
        }
    }
    Ok(out)
}

pub(super) fn push(
    project: &Path,
    store: &Path,
    slug_key: &str,
    skip: &BTreeSet<String>,
    note: &str,
    project_name: &str,
) -> Result<Part, String> {
    let reg = registry(project);
    let inst = reg.get(slug_key).ok_or("Not an installed asset")?.clone();
    let part = get(store, &inst.id).ok_or("The saved asset is gone from the library")?;
    newer_in_library(&inst, &part)?;
    let mut files: Vec<(String, Vec<u8>, &'static str)> = vec![];
    for rel in local_files(project, &inst.root) {
        if skip.contains(&rel) {
            continue;
        }
        files.push((rel.clone(), outgoing(project, &inst, &part, &rel)?, kind_of(&rel)));
    }
    let id = part.id.clone();
    snapshot(store, &part)?;
    let _ = std::fs::remove_dir_all(store.join(&id).join("files"));
    let mut meta_files = vec![];
    for (rel, bytes, kind) in &files {
        let dest = store.join(&id).join("files").join(rel);
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
        meta_files.push(PartFile { rel: rel.clone(), kind: (*kind).into(), hash: hash(bytes) });
    }
    let mut updated = part.clone();
    updated.version = part.version + 1;
    updated.updated = now();
    updated.files = meta_files;
    updated.history.push(HistoryEntry {
        version: updated.version,
        date: now(),
        note: if note.trim().is_empty() { "Updated from a game".into() } else { note.trim().into() },
        project: project_name.into(),
    });
    let (_, kits) = dependencies_of_store(store, &updated);
    let mut all: BTreeSet<String> = updated.requires.iter().cloned().collect();
    all.extend(kits);
    updated.requires = all.into_iter().collect();
    write_part(store, &updated)?;
    let mut reg2 = registry(project);
    if let Some(i) = reg2.get_mut(slug_key) {
        i.version = updated.version;
        i.files = BTreeMap::new();
        for (rel, b) in incoming(store, &updated, &i.root)? {
            i.files.insert(rel, hash(&b));
        }
    }
    save_registry(project, &reg2)?;
    Ok(updated)
}

fn dependencies_of_store(store: &Path, p: &Part) -> (Vec<String>, Vec<String>) {
    let mut kits = BTreeSet::new();
    for f in &p.files {
        if !is_text(&f.rel) {
            continue;
        }
        if let Ok(t) = std::fs::read_to_string(store.join(&p.id).join("files").join(&f.rel)) {
            for (name, kit) in kit_autoloads() {
                if t.contains(name) {
                    kits.insert(kit.to_string());
                }
            }
        }
    }
    (vec![], kits.into_iter().collect())
}

/// Puts an older version back as the newest one: the current files are kept in history first, the old files and
/// description come back, the version number goes up and the history says which version was restored.
pub(super) fn restore_version(store: &Path, id: &str, version: u32) -> Result<Part, String> {
    let mut current = get(store, id).ok_or("No such saved asset")?;
    let zip_path = history_zip(store, id, version);
    let file = std::fs::File::open(&zip_path).map_err(|_| format!("Version {version} is not in the history"))?;
    let mut old = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    snapshot(store, &current)?;
    let files_dir = store.join(id).join("files");
    let _ = std::fs::remove_dir_all(&files_dir);
    for i in 0..old.len() {
        let mut f = old.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = f.enclosed_name() else { continue };
        let target = files_dir.join(name);
        std::fs::create_dir_all(target.parent().unwrap_or(&files_dir)).map_err(|e| e.to_string())?;
        let mut bytes = vec![];
        std::io::Read::read_to_end(&mut f, &mut bytes).map_err(|e| e.to_string())?;
        std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
    }
    let old_meta: Option<Part> = std::fs::read_to_string(store.join(id).join("history").join(format!("v{version}.json")))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    if let Some(meta) = old_meta {
        current.files = meta.files;
        current.scene = meta.scene;
        current.requires = meta.requires;
        current.excluded_nodes = meta.excluded_nodes;
        current.excluded_files = meta.excluded_files;
    }
    current.version += 1;
    current.history.push(HistoryEntry {
        version: current.version,
        date: now(),
        note: format!("Restored version {version}"),
        project: String::new(),
    });
    write_part(store, &current)?;
    Ok(current)
}

/// The versions kept in an asset's history (oldest first).
pub(super) fn history_versions(store: &Path, id: &str) -> Vec<u32> {
    let mut out: Vec<u32> = std::fs::read_dir(store.join(id).join("history"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_prefix('v')?.strip_suffix(".zip")?.parse().ok())
        .collect();
    out.sort();
    out
}

/// Packs a saved asset (its files, description, history and preview) into one .kasset file to take to another computer.
pub(super) fn export_kasset(store: &Path, id: &str, target: &Path) -> Result<(), String> {
    let root = store.join(id);
    if !root.join("part.json").is_file() {
        return Err("No such saved asset".into());
    }
    let mut z = zip::ZipWriter::new(std::fs::File::create(target).map_err(|e| e.to_string())?);
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    fn add(z: &mut zip::ZipWriter<std::fs::File>, root: &Path, dir: &Path, o: zip::write::SimpleFileOptions) -> Result<(), String> {
        for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let p = e.path();
            if p.is_dir() {
                add(z, root, &p, o)?;
            } else {
                let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                z.start_file(rel, o).map_err(|e| e.to_string())?;
                z.write_all(&std::fs::read(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
    add(&mut z, &root, &root, o)?;
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Unpacks a .kasset file into the library. An asset with the same id is replaced only when the file is newer.
pub(super) fn import_kasset(store: &Path, file: &Path) -> Result<Part, String> {
    let mut z =
        zip::ZipArchive::new(std::fs::File::open(file).map_err(|e| e.to_string())?).map_err(|_| "Not a .kasset file".to_string())?;
    let meta: Part = {
        let mut f = z.by_name("part.json").map_err(|_| "This .kasset has no part.json".to_string())?;
        let mut t = String::new();
        std::io::Read::read_to_string(&mut f, &mut t).map_err(|e| e.to_string())?;
        serde_json::from_str(&t).map_err(|e| e.to_string())?
    };
    if meta.id.is_empty() || meta.id.contains(['/', '\\', '.']) {
        return Err("The asset id in this file is not usable".into());
    }
    if let Some(have) = get(store, &meta.id) {
        if have.version >= meta.version {
            return Err(format!(
                "Your library already has {} version {} (this file has version {})",
                have.name, have.version, meta.version
            ));
        }
    }
    let root = store.join(&meta.id);
    let _ = std::fs::remove_dir_all(&root);
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = f.enclosed_name() else { continue };
        if f.is_dir() {
            continue;
        }
        let target = root.join(name);
        std::fs::create_dir_all(target.parent().unwrap_or(&root)).map_err(|e| e.to_string())?;
        let mut bytes = vec![];
        std::io::Read::read_to_end(&mut f, &mut bytes).map_err(|e| e.to_string())?;
        std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
    }
    Ok(meta)
}

/// Makes preview.png for an asset from the first picture among its files (or an icon.png beside its scene).
pub(super) fn make_preview(store: &Path, id: &str) -> Option<PathBuf> {
    let part = get(store, id)?;
    let files = store.join(id).join("files");
    let picture = part.files.iter().find(|f| {
        let r = f.rel.to_lowercase();
        r.ends_with(".png") || r.ends_with(".jpg") || r.ends_with(".jpeg") || r.ends_with(".webp")
    })?;
    let img = crate::imgfmt::open(&files.join(&picture.rel)).ok()?;
    let out = store.join(id).join("preview.png");
    img.thumbnail(256, 256).save(&out).ok()?;
    Some(out)
}

/// Saved assets this one needs (files under another installed asset's shared folder), by id.
pub(super) fn asset_dependencies(project: &Path, files: &[String]) -> Vec<String> {
    let reg = registry(project);
    let mut out: Vec<String> = vec![];
    for f in files {
        for (slug, inst) in &reg {
            let root = format!("res://shared/{slug}/");
            if f.starts_with(&root) && !out.contains(&inst.id) {
                out.push(inst.id.clone());
            }
        }
    }
    out
}

pub(super) fn history_zip(store: &Path, id: &str, version: u32) -> PathBuf {
    store.join(id).join("history").join(format!("v{version}.zip"))
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/parts/tests.rs"]
mod tests;
