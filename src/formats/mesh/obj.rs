//! Wavefront .obj files, with the .mtl files that say what their materials look like.
use super::{Face, Part};
use crate::util::{color::srgb_to_linear, uri::beside};
use anyhow::Error;
use std::{collections::HashMap, fmt::Write as _, path::Path};

/// A material as a .mtl file has it: only what it says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Material {
    pub name: String,
    pub colour: Option<[f32; 3]>,
    pub picture: Option<String>,
    pub normal: Option<String>,
    /// How strong the normal picture works; 1 as it is.
    pub normal_strength: Option<f32>,
    pub rough: Option<f32>,
    pub rough_picture: Option<String>,
    pub metal: Option<f32>,
    pub metal_picture: Option<String>,
    pub glow: Option<[f32; 3]>,
    pub alpha: Option<f32>,
    pub alpha_picture: Option<String>,
    /// How much light bends in it, as glass does.
    pub bend: Option<f32>,
}

/// The materials in the text of a .mtl file.
pub fn materials(text: &str) -> Vec<Material> {
    let mut out: Vec<Material> = vec![];
    for line in text.lines() {
        let line = line.trim();
        let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        if key == "newmtl" {
            out.push(Material { name: rest.to_string(), ..Default::default() });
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
            "Ni" => m.bend = numbers.first().copied(),
            "map_Kd" => m.picture = file(),
            "map_d" => m.alpha_picture = file(),
            "map_Pr" => m.rough_picture = file(),
            "map_Pm" => m.metal_picture = file(),
            "map_Bump" | "map_bump" | "bump" | "norm" => m.normal = file(),
            _ => {}
        }
    }
    out
}

/// An .obj file with what lies beside it.
pub struct File {
    pub parts: Vec<Part>,
    pub materials: Vec<Material>,
    /// The .mtl files that it names but that are not there.
    pub missing: Vec<String>,
}
/// `stem`: see [`read`].
pub fn open(path: &Path, stem: &str) -> anyhow::Result<File> {
    let (parts, libraries) = read(&String::from_utf8_lossy(&std::fs::read(path)?), stem)?;
    let mut file = File { parts, materials: vec![], missing: vec![] };
    for library in libraries {
        let folder = path.parent().unwrap_or(Path::new(""));
        match beside(folder, &library).and_then(|p| Ok(std::fs::read(p)?)) {
            Ok(text) => file.materials.extend(materials(&String::from_utf8_lossy(&text))),
            Err(_) => file.missing.push(library),
        }
    }
    Ok(file)
}

/// The parts in the text of an .obj file, and the names of its .mtl files. Something before the first name is called `stem`.
// Own reader, not tobj: tobj splits parts per material (tearing shared edges),
// reads polylines as faces and drops points no face uses.
pub fn read(text: &str, stem: &str) -> anyhow::Result<(Vec<Part>, Vec<String>)> {
    let mut points: Vec<[f32; 3]> = vec![];
    let mut colours: Vec<Option<[f32; 3]>> = vec![];
    let mut uvs: Vec<[f32; 2]> = vec![];
    let mut normals: Vec<[f32; 3]> = vec![];
    /// A point, and where it says so a UV and a normal.
    type Corner = (usize, Option<usize>, Option<usize>);
    let mut parts: Vec<(String, Vec<(Vec<Corner>, usize)>, Vec<[usize; 2]>, Vec<String>)> =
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
                    return Err(anyhow::anyhow!("A point line is broken"));
                }
                points.push([n[0], n[1], n[2]]);
                colours.push((n.len() >= 6).then(|| [n[3], n[4], n[5]]));
                if points.len() > 8_000_000 {
                    return Err(anyhow::anyhow!("The file is too large"));
                }
            }
            "vt" => {
                let n: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                uvs.push([n.first().copied().unwrap_or(0.0), n.get(1).copied().unwrap_or(0.0)]);
            }
            "vn" => {
                let n: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                normals.push([0, 1, 2].map(|k| n.get(k).copied().unwrap_or(0.0)));
            }
            "f" => {
                let corners: Vec<Corner> = rest
                    .split_whitespace()
                    .map(|word| {
                        let mut bits = word.split('/');
                        let v = bits.next().and_then(|b| index(b, points.len()));
                        (v, bits.next().and_then(|b| index(b, uvs.len())), bits.next().and_then(|b| index(b, normals.len())))
                    })
                    .map(|(v, t, n)| v.map(|v| (v, t, n)).ok_or_else(|| "A face points at something that is not there".to_string()))
                    .collect::<Result<_, _>>()
                    .map_err(Error::msg)?;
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
        let mut part = Part { name, materials, ..Default::default() };
        let mut seen: HashMap<usize, u32> = HashMap::new();
        // The points of the file that this part has.
        let mut own: Vec<usize> = vec![];
        let mut local = |v: usize| {
            *seen.entry(v).or_insert_with(|| {
                own.push(v);
                own.len() as u32 - 1
            })
        };
        for (corners, material) in faces {
            let points = corners.iter().map(|c| local(c.0)).collect();
            // Without one at every corner the face has none.
            let uvs = corners.iter().map(|c| Some(uvs[c.1?])).collect::<Option<_>>().unwrap_or_default();
            let normals = corners.iter().map(|c| Some(normals[c.2?])).collect::<Option<_>>().unwrap_or_default();
            part.faces.push(Face { points, uvs, normals, material });
        }
        part.edges = lines.into_iter().map(|line| line.map(&mut local)).collect();
        if own.iter().any(|v| colours[*v].is_some()) {
            part.colours = own.iter().map(|v| colours[*v].map_or([1.0; 3], |c| c.map(srgb_to_linear))).collect();
        }
        part.points = own.into_iter().map(|v| points[v]).collect();
        out.push(part);
    }
    if out.is_empty() {
        if points.is_empty() {
            return Err(anyhow::anyhow!("The file has no geometry"));
        }
        out.push(Part { name: stem.to_string(), points, ..Default::default() });
    }
    Ok((out, libraries))
}

/// A name without the spaces and signs that the format gives a meaning.
pub fn clean(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || "_-.".contains(c) { c } else { '_' }).collect();
    if s.is_empty() { "unnamed".into() } else { s }
}
/// The text of an .obj file. `library`: the name of the .mtl file beside it.
pub fn write(parts: &[Part], library: &str) -> String {
    let mut out = format!("# Exported by Kiln\nmtllib {library}\n");
    // Numbers go on from part to part, and count from one.
    let (mut points, mut uvs, mut normals) = (1, 1, 1);
    for part in parts {
        _ = writeln!(out, "o {}", clean(&part.name));
        for [x, y, z] in &part.points {
            _ = writeln!(out, "v {x:.6} {y:.6} {z:.6}");
        }
        for [u, v] in part.faces.iter().flat_map(|f| &f.uvs) {
            _ = writeln!(out, "vt {u:.6} {v:.6}");
        }
        for [x, y, z] in part.faces.iter().flat_map(|f| &f.normals) {
            _ = writeln!(out, "vn {x:.5} {y:.5} {z:.5}");
        }
        let mut material = None;
        for f in &part.faces {
            if material != Some(f.material)
                && let Some(name) = part.materials.get(f.material)
            {
                material = Some(f.material);
                _ = writeln!(out, "usemtl {}", clean(name));
            }
            out.push('f');
            for (k, point) in f.points.iter().enumerate() {
                let or_none = |has: bool, at: usize| if has { (at + k).to_string() } else { String::new() };
                let (uv, normal) = (or_none(!f.uvs.is_empty(), uvs), or_none(!f.normals.is_empty(), normals));
                _ = write!(out, " {}/{uv}/{normal}", points + *point as usize);
            }
            out.push('\n');
            uvs += f.uvs.len();
            normals += f.normals.len();
        }
        for [a, b] in &part.edges {
            _ = writeln!(out, "l {} {}", points + *a as usize, points + *b as usize);
        }
        points += part.points.len();
    }
    out
}
/// The text of a .mtl file.
pub fn write_materials(materials: &[Material]) -> String {
    let mut out = String::from("# Exported by Kiln\n");
    for m in materials {
        _ = writeln!(out, "newmtl {}", clean(&m.name));
        let numbers = |list: &[f32]| list.iter().map(|v| format!("{v:.4}")).collect::<Vec<_>>().join(" ");
        // Programs that do not know Pr read how sharp the shine is.
        let shine = m.rough.map(|r| (1.0 - r).powi(2) * 900.0 + 10.0);
        let one = |v: Option<f32>| v.map(|v| numbers(&[v]));
        let three = |v: Option<[f32; 3]>| v.map(|v| numbers(&v));
        let bump = m.normal.as_ref().map(|file| format!("-bm {:.3} {file}", m.normal_strength.unwrap_or(1.0)));
        for (key, value) in [
            ("Kd", three(m.colour)),
            ("Ns", one(shine)),
            ("Pr", one(m.rough)),
            ("Pm", one(m.metal)),
            ("Ke", three(m.glow)),
            ("d", one(m.alpha)),
            ("Ni", one(m.bend)),
            ("map_Kd", m.picture.clone()),
            ("map_d", m.alpha_picture.clone()),
            ("map_Bump", bump),
            ("map_Pr", m.rough_picture.clone()),
            ("map_Pm", m.metal_picture.clone()),
        ] {
            if let Some(value) = value {
                _ = writeln!(out, "{key} {value}");
            }
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/mesh/obj/tests.rs"]
mod tests;
