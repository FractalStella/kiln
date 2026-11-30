use super::{emesh::*, model::*};
use crate::tabs::Shared;
use glam::Vec3;
use std::{collections::HashMap, fmt::Write as _};

fn exported(scene: &BuildScene) -> Vec<(String, EMesh, glam::Mat4)> {
    let full = scene.with_modifiers(true);
    let scene = full.as_ref().unwrap_or(scene);
    let world = scene.world_matrices();
    let shown = scene.effective_visible();
    scene
        .objects
        .iter()
        .enumerate()
        .filter(|(i, o)| shown[*i] && o.is_mesh() && !o.mesh.faces.is_empty() && !o.reference && !o.cutter && o.fog.is_none())
        .map(|(i, o)| (o.name.clone(), (*o.mesh).clone(), world[i]))
        .collect()
}

fn clean(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '-' || c == '.' { c } else { '_' }).collect();
    if s.is_empty() { "unnamed".into() } else { s }
}

pub struct ObjOut {
    pub obj: String,
    pub mtl: String,
    pub pictures: Vec<(String, Vec<u8>)>,
}

pub fn obj_out(scene: &BuildScene, shared: &Shared, library: &str) -> ObjOut {
    let mut obj = format!("# Exported by Kiln\nmtllib {library}\n");
    let mut mtl = String::from("# Exported by Kiln\n");
    let mut pictures: Vec<(String, Vec<u8>)> = vec![];
    let mut named: HashMap<u32, String> = HashMap::new();
    let mut picture = |id: u32, pictures: &mut Vec<(String, Vec<u8>)>| -> Option<String> {
        if let Some(n) = named.get(&id) {
            return Some(n.clone());
        }
        let t = shared.texture(id)?;
        let mut file = format!("{}.png", clean(&t.name));
        let mut k = 2;
        while pictures.iter().any(|p| p.0 == file) {
            file = format!("{}_{k}.png", clean(&t.name));
            k += 1;
        }
        pictures.push((file.clone(), crate::tabs::library::export::png_bytes(t.w, t.h, &t.rgba)));
        named.insert(id, file.clone());
        Some(file)
    };
    let mut materials: HashMap<Option<MatId>, String> = HashMap::new();
    let (mut v_base, mut t_base, mut n_base) = (1usize, 1usize, 1usize);
    let dims: HashMap<MatId, (u32, u32)> =
        scene.materials.iter().filter_map(|m| m.tex.and_then(|t| shared.texture(t)).map(|t| (m.id, (t.w, t.h)))).collect();
    for (name, mesh, world) in exported(scene) {
        let _ = writeln!(obj, "o {}", clean(&name));
        let flipped = world.determinant() < 0.0;
        let turn = world.inverse().transpose();
        for p in &mesh.verts {
            let q = world.transform_point3(Vec3::from(*p));
            let _ = writeln!(obj, "v {:.6} {:.6} {:.6}", q.x, q.y, q.z);
        }
        let mut order: Vec<usize> = (0..mesh.faces.len()).collect();
        order.sort_by_key(|&i| (mesh.faces[i].m.map_or(0, |m| m + 1), i));
        let mut current: Option<Option<MatId>> = None;
        let mut body = String::new();
        let (mut uv_count, mut normal_count) = (0usize, 0usize);
        for i in order {
            let f = &mesh.faces[i];
            if current != Some(f.m) {
                current = Some(f.m);
                let label = materials
                    .entry(f.m)
                    .or_insert_with(|| {
                        let m = f.m.and_then(|id| scene.mat(id));
                        let label = m.map_or_else(|| "default".to_string(), |m| format!("{}_{}", clean(&m.name), m.id));
                        let colour = m.map_or([0.8; 3], |m| m.color);
                        let rough = m.map_or(1.0, |m| m.roughness);
                        let metal = m.map_or(0.0, |m| m.metallic);
                        let _ = writeln!(
                            mtl,
                            "newmtl {label}\nKd {:.4} {:.4} {:.4}\nNs {:.1}\nPm {metal:.4}\nPr {rough:.4}",
                            colour[0],
                            colour[1],
                            colour[2],
                            (1.0 - rough).powi(2) * 900.0 + 10.0
                        );
                        if let Some(m) = m {
                            if m.emissive.iter().any(|c| *c > 0.0) {
                                let _ = writeln!(
                                    mtl,
                                    "Ke {:.4} {:.4} {:.4}",
                                    m.emissive[0] * m.emissive_strength,
                                    m.emissive[1] * m.emissive_strength,
                                    m.emissive[2] * m.emissive_strength
                                );
                            }
                            if m.coat.transmission > 0.0 {
                                let _ = writeln!(mtl, "d {:.4}\nNi {:.4}", 1.0 - m.coat.transmission, m.coat.ior);
                            }
                            if let Some(file) = m.tex.and_then(|t| picture(t, &mut pictures)) {
                                let _ = writeln!(mtl, "map_Kd {file}");
                                if m.alpha != AlphaMode::Opaque {
                                    let _ = writeln!(mtl, "map_d {file}");
                                }
                            }
                            if let Some(file) = m.normal_map().and_then(|t| picture(t, &mut pictures)) {
                                let _ = writeln!(mtl, "map_Bump -bm {:.3} {file}", m.normal_strength());
                            }
                            for (kind, key) in [(super::matmore::MapKind::Roughness, "map_Pr"), (super::matmore::MapKind::Metal, "map_Pm")]
                            {
                                if let Some(file) = m.map(kind).and_then(|t| picture(t, &mut pictures)) {
                                    let _ = writeln!(mtl, "{key} {file}");
                                }
                            }
                        }
                        mtl.push('\n');
                        label
                    })
                    .clone();
                let _ = writeln!(body, "usemtl {label}");
            }
            let uv = if f.tx.auto {
                let (w, h) = f.m.and_then(|m| dims.get(&m).copied()).unwrap_or((64, 64));
                let o_scale = world.to_scale_rotation_translation().0.to_array();
                project_face(&mesh, f, o_scale, w, h, scene.texel)
            } else {
                f.uv.clone()
            };
            let normal = turn.transform_vector3(mesh.face_normal(f)).normalize_or_zero() * if flipped { -1.0 } else { 1.0 };
            let _ = writeln!(obj, "vn {:.5} {:.5} {:.5}", normal.x, normal.y, normal.z);
            normal_count += 1;
            for u in &uv {
                let _ = writeln!(obj, "vt {:.6} {:.6}", u[0], u[1]);
            }
            body.push('f');
            let mut corners: Vec<usize> = (0..f.v.len()).collect();
            if flipped {
                corners.reverse();
            }
            for k in corners {
                let _ = write!(body, " {}/{}/{}", v_base + f.v[k] as usize, t_base + uv_count + k, n_base + normal_count - 1);
            }
            body.push('\n');
            uv_count += uv.len();
        }
        obj.push_str(&body);
        for e in mesh.wire_edges() {
            let _ = writeln!(obj, "l {} {}", v_base + e.0 as usize, v_base + e.1 as usize);
        }
        v_base += mesh.verts.len();
        t_base += uv_count;
        n_base += normal_count;
    }
    ObjOut { obj, mtl, pictures }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjMaterial {
    pub name: String,
    pub colour: Option<[f32; 3]>,
    pub picture: Option<String>,
    pub normal: Option<String>,
    pub rough: Option<f32>,
    pub metal: Option<f32>,
    pub glow: Option<[f32; 3]>,
    pub alpha: Option<f32>,
}

pub struct ObjPart {
    pub name: String,
    pub mesh: EMesh,
    pub materials: Vec<String>,
}

pub fn mtl_in(text: &str) -> Vec<ObjMaterial> {
    let mut out: Vec<ObjMaterial> = vec![];
    for line in text.lines() {
        let line = line.trim();
        let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        if key == "newmtl" {
            out.push(ObjMaterial { name: rest.to_string(), ..Default::default() });
            continue;
        }
        let Some(m) = out.last_mut() else { continue };
        let numbers: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        let triple = || (numbers.len() >= 3).then(|| [numbers[0], numbers[1], numbers[2]]);
        let file = || {
            let mut words: Vec<&str> = rest.split_whitespace().collect();
            while words.len() > 1 && words[0].starts_with('-') {
                let take = match words[0] {
                    "-o" | "-s" | "-t" => 4,
                    "-mm" => 3,
                    _ => 2,
                };
                words.drain(..take.min(words.len() - 1));
            }
            (!words.is_empty()).then(|| words.join(" ").replace('\\', "/"))
        };
        match key {
            "Kd" => m.colour = triple(),
            "Ke" => m.glow = triple(),
            "Pr" => m.rough = numbers.first().copied(),
            "Pm" => m.metal = numbers.first().copied(),
            "d" => m.alpha = numbers.first().copied(),
            "map_Kd" => m.picture = file(),
            "map_Bump" | "map_bump" | "bump" | "norm" => m.normal = file(),
            _ => {}
        }
    }
    out
}

pub fn obj_in(text: &str, stem: &str) -> Result<(Vec<ObjPart>, Vec<String>), String> {
    let mut points: Vec<[f32; 3]> = vec![];
    let mut colours: Vec<Option<[f32; 3]>> = vec![];
    let mut uvs: Vec<[f32; 2]> = vec![];
    let mut parts: Vec<(String, Vec<(Vec<(usize, Option<usize>)>, usize)>, Vec<[usize; 2]>, Vec<String>)> =
        vec![(stem.to_string(), vec![], vec![], vec![])];
    let mut libraries = vec![];
    let mut using = String::new();
    let index = |word: &str, count: usize| -> Option<usize> {
        let v: i64 = word.parse().ok()?;
        let i = if v < 0 { count as i64 + v } else { v - 1 };
        (i >= 0 && (i as usize) < count).then_some(i as usize)
    };
    for line in text.lines() {
        let line = line.trim();
        let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        match key {
            "v" => {
                let n: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                if n.len() < 3 || n.iter().any(|v| !v.is_finite()) {
                    return Err("A point line is broken".into());
                }
                points.push([n[0], n[1], n[2]]);
                colours.push((n.len() >= 6).then(|| [n[3], n[4], n[5]]));
                if points.len() > 8_000_000 {
                    return Err("The file is too large".into());
                }
            }
            "vt" => {
                let n: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                uvs.push([n.first().copied().unwrap_or(0.0), n.get(1).copied().unwrap_or(0.0)]);
            }
            "f" => {
                let corners: Vec<(usize, Option<usize>)> = rest
                    .split_whitespace()
                    .map(|word| {
                        let mut bits = word.split('/');
                        let v = bits.next().and_then(|b| index(b, points.len()));
                        (v, bits.next().and_then(|b| index(b, uvs.len())))
                    })
                    .map(|(v, t)| v.map(|v| (v, t)).ok_or_else(|| "A face points at something that is not there".to_string()))
                    .collect::<Result<_, _>>()?;
                if corners.len() < 3 {
                    continue;
                }
                let Some(part) = parts.last_mut() else { continue };
                let slot = match part.3.iter().position(|n| n == &using) {
                    Some(i) => i,
                    None => {
                        part.3.push(using.clone());
                        part.3.len() - 1
                    }
                };
                part.1.push((corners, slot));
            }
            "l" => {
                let ids: Vec<usize> =
                    rest.split_whitespace().filter_map(|w| index(w.split('/').next().unwrap_or(""), points.len())).collect();
                if let Some(part) = parts.last_mut() {
                    for w in ids.windows(2) {
                        part.2.push([w[0], w[1]]);
                    }
                }
            }
            "o" | "g" => {
                let name = if rest.is_empty() { stem.to_string() } else { rest.to_string() };
                match parts.last_mut() {
                    Some(p) if p.1.is_empty() && p.2.is_empty() => p.0 = name,
                    _ => parts.push((name, vec![], vec![], vec![])),
                }
            }
            "usemtl" => using = rest.to_string(),
            "mtllib" => libraries.push(rest.to_string()),
            _ => {}
        }
    }
    let mut out = vec![];
    for (name, faces, lines, materials) in parts {
        if faces.is_empty() && lines.is_empty() {
            continue;
        }
        let mut m = EMesh::default();
        let mut seen: HashMap<usize, u32> = HashMap::new();
        let mut local = |m: &mut EMesh, v: usize| {
            *seen.entry(v).or_insert_with(|| {
                m.verts.push(points[v]);
                m.verts.len() as u32 - 1
            })
        };
        for (corners, slot) in faces {
            let ids: Vec<u32> = corners.iter().map(|c| local(&mut m, c.0)).collect();
            let mut f = Face::new(ids, Some(slot as u32));
            if corners.iter().all(|c| c.1.is_some()) {
                f.uv = corners.iter().map(|c| uvs[c.1.unwrap_or(0)]).collect();
                f.tx.auto = false;
            } else {
                f.tx.auto = true;
            }
            if corners.iter().any(|c| colours[c.0].is_some()) {
                f.c = Some(corners.iter().map(|c| colours[c.0].map_or([1.0; 3], |v| v.map(super::render::srgb_to_lin))).collect());
            }
            m.faces.push(f);
        }
        for w in lines {
            let (a, b) = (local(&mut m, w[0]), local(&mut m, w[1]));
            m.add_wire(a, b);
        }
        tidy_wires(&mut m);
        out.push(ObjPart { name, mesh: m, materials });
    }
    if out.is_empty() {
        if points.is_empty() {
            return Err("The file has no geometry".into());
        }
        let mut m = EMesh::default();
        for p in points {
            m.add_vert(p);
        }
        out.push(ObjPart { name: stem.to_string(), mesh: m, materials: vec![] });
    }
    Ok((out, libraries))
}

fn up_z(p: Vec3) -> [f32; 3] {
    [p.x, -p.z, p.y]
}
fn up_y(p: [f32; 3]) -> [f32; 3] {
    [p[0], p[2], -p[1]]
}

pub fn triangles_of(scene: &BuildScene) -> Vec<[Vec3; 3]> {
    let mut out = vec![];
    for (_, mesh, world) in exported(scene) {
        let flipped = world.determinant() < 0.0;
        for t in mesh.triangles() {
            let mut p = [t.1, t.2, t.3].map(|v| world.transform_point3(Vec3::from(mesh.verts[v as usize])));
            if flipped {
                p.swap(1, 2);
            }
            out.push(p);
        }
    }
    out
}

pub fn stl_out(scene: &BuildScene, scale: f32) -> Vec<u8> {
    let tris = triangles_of(scene);
    let mut out = vec![0u8; 80];
    out[..16].copy_from_slice(b"Exported by Kiln");
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in tris {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        for p in [up_z(n), up_z(t[0] * scale), up_z(t[1] * scale), up_z(t[2] * scale)] {
            for c in p {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        out.extend_from_slice(&[0, 0]);
    }
    out
}

pub fn stl_in(bytes: &[u8], scale: f32) -> Result<EMesh, String> {
    let mut corners: Vec<[f32; 3]> = vec![];
    let count = bytes.get(80..84).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if count.is_some_and(|n| bytes.len() == 84 + n * 50) {
        for t in bytes[84..].chunks_exact(50) {
            for k in 1..4 {
                let at = k * 12;
                let f = |i: usize| f32::from_le_bytes([t[at + i * 4], t[at + i * 4 + 1], t[at + i * 4 + 2], t[at + i * 4 + 3]]);
                corners.push([f(0), f(1), f(2)]);
            }
        }
    } else {
        let text = std::str::from_utf8(bytes).map_err(|_| "This is not an STL file".to_string())?;
        if !text.trim_start().starts_with("solid") {
            return Err("This is not an STL file".into());
        }
        for line in text.lines() {
            let mut words = line.split_whitespace();
            if words.next() != Some("vertex") {
                continue;
            }
            let v: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
            if v.len() != 3 {
                return Err("A vertex line is broken".into());
            }
            corners.push([v[0], v[1], v[2]]);
        }
        if corners.len() % 3 != 0 {
            return Err("The triangles are incomplete".into());
        }
    }
    if corners.is_empty() {
        return Err("The file has no triangles".into());
    }
    if corners.iter().flatten().any(|c| !c.is_finite()) {
        return Err("The file has broken numbers".into());
    }
    let mut m = EMesh::default();
    let mut seen: HashMap<[u32; 3], u32> = HashMap::new();
    let mut ids = vec![];
    for c in corners {
        let p = up_y(c).map(|v| v * scale);
        let key = p.map(|v| if v == 0.0 { 0 } else { v.to_bits() });
        ids.push(*seen.entry(key).or_insert_with(|| {
            m.verts.push(p);
            m.verts.len() as u32 - 1
        }));
    }
    for t in ids.chunks_exact(3) {
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            let mut f = Face::new(t.to_vec(), None);
            f.tx.auto = true;
            m.faces.push(f);
        }
    }
    compact(&mut m);
    Ok(m)
}

pub fn ply_out(scene: &BuildScene) -> Vec<u8> {
    let mut points: Vec<([f32; 3], [u8; 3])> = vec![];
    let mut faces: Vec<Vec<u32>> = vec![];
    for (_, mesh, world) in exported(scene) {
        let base = points.len() as u32;
        let colours = super::vpaint::colours(&mesh);
        for (i, p) in mesh.verts.iter().enumerate() {
            let c = colours[i].map(|v| (super::render::srgb_of(v.clamp(0.0, 1.0)) * 255.0).round() as u8);
            points.push((up_z(world.transform_point3(Vec3::from(*p))), c));
        }
        let flipped = world.determinant() < 0.0;
        for f in &mesh.faces {
            let mut v: Vec<u32> = f.v.iter().map(|&i| base + i).collect();
            if flipped {
                v.reverse();
            }
            faces.push(v);
        }
    }
    let mut out = format!("ply\nformat binary_little_endian 1.0\ncomment Exported by Kiln\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face {}\nproperty list uchar uint vertex_indices\nend_header\n", points.len(), faces.len()).into_bytes();
    for (p, c) in points {
        for v in p {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&c);
    }
    for f in faces {
        out.push(f.len().min(255) as u8);
        for v in f.iter().take(255) {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Number {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}
impl Number {
    fn of(s: &str) -> Option<Number> {
        Some(match s {
            "char" | "int8" => Number::I8,
            "uchar" | "uint8" => Number::U8,
            "short" | "int16" => Number::I16,
            "ushort" | "uint16" => Number::U16,
            "int" | "int32" => Number::I32,
            "uint" | "uint32" => Number::U32,
            "float" | "float32" => Number::F32,
            "double" | "float64" => Number::F64,
            _ => return None,
        })
    }
    fn size(self) -> usize {
        match self {
            Number::I8 | Number::U8 => 1,
            Number::I16 | Number::U16 => 2,
            Number::I32 | Number::U32 | Number::F32 => 4,
            Number::F64 => 8,
        }
    }
    fn read(self, b: &[u8], big: bool) -> f64 {
        let mut a = [0u8; 8];
        a[..self.size()].copy_from_slice(&b[..self.size()]);
        if big {
            a[..self.size()].reverse();
        }
        match self {
            Number::I8 => f64::from(a[0] as i8),
            Number::U8 => f64::from(a[0]),
            Number::I16 => f64::from(i16::from_le_bytes([a[0], a[1]])),
            Number::U16 => f64::from(u16::from_le_bytes([a[0], a[1]])),
            Number::I32 => f64::from(i32::from_le_bytes([a[0], a[1], a[2], a[3]])),
            Number::U32 => f64::from(u32::from_le_bytes([a[0], a[1], a[2], a[3]])),
            Number::F32 => f64::from(f32::from_le_bytes([a[0], a[1], a[2], a[3]])),
            Number::F64 => f64::from_le_bytes(a),
        }
    }
}
struct Property {
    name: String,
    list: Option<Number>,
    kind: Number,
}
struct Element {
    name: String,
    count: usize,
    properties: Vec<Property>,
}

pub fn ply_in(bytes: &[u8]) -> Result<EMesh, String> {
    let marker = b"end_header";
    let end = bytes.windows(marker.len()).position(|w| w == marker).ok_or("This is not a PLY file")?;
    let mut body_at = end + marker.len();
    while bytes.get(body_at).is_some_and(|b| *b == b'\r') {
        body_at += 1;
    }
    if bytes.get(body_at) == Some(&b'\n') {
        body_at += 1;
    }
    let header = String::from_utf8_lossy(&bytes[..end]);
    let mut lines = header.lines();
    if lines.next().map(str::trim) != Some("ply") {
        return Err("This is not a PLY file".into());
    }
    let mut format = "";
    let mut elements: Vec<Element> = vec![];
    for line in lines {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.first().copied() {
            Some("format") => {
                format = match w.get(1).copied() {
                    Some("ascii") => "ascii",
                    Some("binary_little_endian") => "little",
                    Some("binary_big_endian") => "big",
                    _ => return Err("Unknown PLY format".into()),
                }
            }
            Some("element") => {
                let count: usize = w.get(2).and_then(|c| c.parse().ok()).ok_or("A broken element line")?;
                if count > 20_000_000 {
                    return Err("The file is too large".into());
                }
                elements.push(Element { name: w.get(1).unwrap_or(&"").to_string(), count, properties: vec![] });
            }
            Some("property") => {
                let e = elements.last_mut().ok_or("A property before any element")?;
                let (list, kind, name) = if w.get(1) == Some(&"list") {
                    (w.get(2).and_then(|s| Number::of(s)), w.get(3).and_then(|s| Number::of(s)), w.get(4))
                } else {
                    (None, w.get(1).and_then(|s| Number::of(s)), w.get(2))
                };
                if w.get(1) == Some(&"list") && list.is_none() {
                    return Err("A broken list property".into());
                }
                e.properties.push(Property {
                    name: name.ok_or("A property has no name")?.to_string(),
                    list,
                    kind: kind.ok_or("Unknown number type")?,
                });
            }
            _ => {}
        }
    }
    let ascii = format == "ascii";
    let big = format == "big";
    let text = if ascii { String::from_utf8_lossy(&bytes[body_at..]).into_owned() } else { String::new() };
    let mut words = text.split_ascii_whitespace();
    let mut at = body_at;
    let mut next = |kind: Number| -> Result<f64, String> {
        if ascii {
            words.next().and_then(|w| w.parse().ok()).ok_or_else(|| "The file ends too soon".to_string())
        } else {
            let b = bytes.get(at..at + kind.size()).ok_or("The file ends too soon")?;
            at += kind.size();
            Ok(kind.read(b, big))
        }
    };
    let mut m = EMesh::default();
    let mut colours: Vec<[f32; 3]> = vec![];
    let mut faces: Vec<Vec<u32>> = vec![];
    for e in &elements {
        for _ in 0..e.count {
            let (mut p, mut c, mut coloured) = ([0.0f32; 3], [1.0f32; 3], false);
            for prop in &e.properties {
                match prop.list {
                    Some(count_kind) => {
                        let n = next(count_kind)? as usize;
                        if n > 100_000 {
                            return Err("A face has too many corners".into());
                        }
                        let mut values = Vec::with_capacity(n);
                        for _ in 0..n {
                            values.push(next(prop.kind)? as u32);
                        }
                        if e.name == "face" && prop.name.starts_with("vertex_ind") {
                            faces.push(values);
                        }
                    }
                    None => {
                        let v = next(prop.kind)?;
                        if e.name == "vertex" {
                            let full = if matches!(prop.kind, Number::F32 | Number::F64) {
                                1.0
                            } else if matches!(prop.kind, Number::U16) {
                                65535.0
                            } else {
                                255.0
                            };
                            match prop.name.as_str() {
                                "x" => p[0] = v as f32,
                                "y" => p[1] = v as f32,
                                "z" => p[2] = v as f32,
                                "red" | "r" => {
                                    c[0] = (v / full) as f32;
                                    coloured = true;
                                }
                                "green" | "g" => c[1] = (v / full) as f32,
                                "blue" | "b" => c[2] = (v / full) as f32,
                                _ => {}
                            }
                        }
                    }
                }
            }
            if e.name == "vertex" {
                if p.iter().any(|v| !v.is_finite()) {
                    return Err("The file has broken numbers".into());
                }
                m.verts.push(up_y(p));
                if coloured {
                    colours.push(c.map(|v| super::render::srgb_to_lin(v.clamp(0.0, 1.0))));
                }
            }
        }
    }
    if m.verts.is_empty() {
        return Err("The file has no points".into());
    }
    let n = m.verts.len() as u32;
    for v in faces {
        if v.len() >= 3 && v.iter().all(|&i| i < n) {
            let mut f = Face::new(v.clone(), None);
            f.tx.auto = true;
            if colours.len() == m.verts.len() {
                f.c = Some(v.iter().map(|&i| colours[i as usize]).collect());
            }
            m.faces.push(f);
        }
    }
    if m.faces.is_empty() {
        m.wires = (0..n).map(|i| [i, i]).collect();
    }
    Ok(m)
}

pub const CONVERTED: [&str; 6] = ["dae", "usd", "usda", "usdc", "usdz", "abc"];

const TO_GLB: &str = "import bpy, sys\nsrc, out = sys.argv[sys.argv.index('--') + 1:][:2]\next = src.lower().rsplit('.', 1)[-1]\nbpy.ops.wm.read_factory_settings(use_empty=True)\nif ext == 'dae': bpy.ops.wm.collada_import(filepath=src)\nelif ext == 'abc': bpy.ops.wm.alembic_import(filepath=src)\nelif ext == 'blend': bpy.ops.wm.open_mainfile(filepath=src)\nelse: bpy.ops.wm.usd_import(filepath=src)\nbpy.ops.export_scene.gltf(filepath=out, export_format='GLB')\n";
const FROM_GLB: &str = "import bpy, sys\nsrc, out = sys.argv[sys.argv.index('--') + 1:][:2]\next = out.lower().rsplit('.', 1)[-1]\nbpy.ops.wm.read_factory_settings(use_empty=True)\nbpy.ops.import_scene.gltf(filepath=src)\nif ext == 'dae': bpy.ops.wm.collada_export(filepath=out)\nelif ext == 'abc': bpy.ops.wm.alembic_export(filepath=out)\nelse: bpy.ops.wm.usd_export(filepath=out)\n";

fn run_converter(script: &str, from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    let mut command = crate::engine_command::engine_command(crate::blender::program());
    command.arg("-b").args(["--python-exit-code", "1", "--python-expr", script, "--"]).arg(from).arg(to);
    let ran = command.output().map_err(|_| "This format is read and written through the free program Blender, which is not installed. Use glTF (.glb) instead, or install it".to_string())?;
    if to.is_file() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&ran.stderr);
    let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no message");
    Err(format!("The converter could not do it: {last}"))
}

pub fn convert_in(source: &std::path::Path) -> Result<Vec<u8>, String> {
    let out = std::env::temp_dir().join(format!("kiln_convert_in_{}_{}.glb", std::process::id(), super::model::next_gen()));
    let done = run_converter(TO_GLB, source, &out).and_then(|()| std::fs::read(&out).map_err(|e| e.to_string()));
    let _ = std::fs::remove_file(&out);
    done
}

pub fn convert_out(glb: &[u8], to: &std::path::Path) -> Result<(), String> {
    let from = std::env::temp_dir().join(format!("kiln_convert_out_{}_{}.glb", std::process::id(), super::model::next_gen()));
    std::fs::write(&from, glb).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(to);
    let done = run_converter(FROM_GLB, &from, to);
    let _ = std::fs::remove_file(&from);
    done
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/formats/tests.rs"]
mod tests;
