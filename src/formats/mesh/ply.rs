//! PLY files: points, colours and faces, as numbers or as text.
use super::{Face, Part, up_y, up_z};
use crate::util::color::{linear_to_srgb, srgb_to_linear};
use anyhow::{Context as _, Error};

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

pub fn read(bytes: &[u8]) -> anyhow::Result<Part> {
    let marker = b"end_header";
    let end = bytes.windows(marker.len()).position(|w| w == marker).context("This is not a PLY file")?;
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
        return Err(anyhow::anyhow!("This is not a PLY file"));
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
                    _ => return Err(anyhow::anyhow!("Unknown PLY format")),
                }
            }
            Some("element") => {
                let count: usize = w.get(2).and_then(|c| c.parse().ok()).context("A broken element line")?;
                if count > 20_000_000 {
                    return Err(anyhow::anyhow!("The file is too large"));
                }
                elements.push(Element { name: w.get(1).unwrap_or(&"").to_string(), count, properties: vec![] });
            }
            Some("property") => {
                let e = elements.last_mut().context("A property before any element")?;
                let (list, kind, name) = if w.get(1) == Some(&"list") {
                    (w.get(2).and_then(|s| Number::of(s)), w.get(3).and_then(|s| Number::of(s)), w.get(4))
                } else {
                    (None, w.get(1).and_then(|s| Number::of(s)), w.get(2))
                };
                if w.get(1) == Some(&"list") && list.is_none() {
                    return Err(anyhow::anyhow!("A broken list property"));
                }
                e.properties.push(Property {
                    name: name.context("A property has no name")?.to_string(),
                    list,
                    kind: kind.context("Unknown number type")?,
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
    let mut next = |kind: Number| -> anyhow::Result<f64> {
        if ascii {
            words.next().and_then(|w| w.parse().ok()).ok_or_else(|| "The file ends too soon".to_string()).map_err(Error::msg)
        } else {
            let b = bytes.get(at..at + kind.size()).context("The file ends too soon")?;
            at += kind.size();
            Ok(kind.read(b, big))
        }
    };
    let mut part = Part::default();
    let mut faces: Vec<Vec<u32>> = vec![];
    for e in &elements {
        for _ in 0..e.count {
            let (mut p, mut c, mut coloured) = ([0.0f32; 3], [1.0f32; 3], false);
            for prop in &e.properties {
                match prop.list {
                    Some(count_kind) => {
                        let n = next(count_kind)? as usize;
                        if n > 100_000 {
                            return Err(anyhow::anyhow!("A face has too many corners"));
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
                    return Err(anyhow::anyhow!("The file has broken numbers"));
                }
                part.points.push(up_y(p));
                if coloured {
                    part.colours.push(c.map(|v| srgb_to_linear(v.clamp(0.0, 1.0))));
                }
            }
        }
    }
    if part.points.is_empty() {
        return Err(anyhow::anyhow!("The file has no points"));
    }
    if part.colours.len() != part.points.len() {
        part.colours.clear();
    }
    let count = part.points.len() as u32;
    let whole = |points: &Vec<u32>| points.len() >= 3 && points.iter().all(|&i| i < count);
    part.faces = faces.into_iter().filter(whole).map(|points| Face { points, ..Default::default() }).collect();
    Ok(part)
}

/// The most corners that a face can have in the file.
const MOST_CORNERS: usize = u8::MAX as usize;
/// All parts as one mesh.
pub fn write(parts: &[Part]) -> Vec<u8> {
    let points: usize = parts.iter().map(|p| p.points.len()).sum();
    let faces: usize = parts.iter().map(|p| p.faces.len()).sum();
    let mut out = format!(
        "ply\nformat binary_little_endian 1.0\ncomment Exported by Kiln\nelement vertex {points}\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face {faces}\nproperty list uchar uint vertex_indices\nend_header\n"
    )
    .into_bytes();
    for part in parts {
        for (i, p) in part.points.iter().enumerate() {
            up_z(*p).iter().for_each(|v| out.extend(v.to_le_bytes()));
            let colour = part.colours.get(i).copied().unwrap_or([1.0; 3]);
            out.extend(colour.map(|v| (linear_to_srgb(v.clamp(0.0, 1.0)) * 255.0).round() as u8));
        }
    }
    let mut first = 0;
    for part in parts {
        for f in &part.faces {
            out.push(f.points.len().min(MOST_CORNERS) as u8);
            f.points.iter().take(MOST_CORNERS).for_each(|p| out.extend((first + p).to_le_bytes()));
        }
        first += part.points.len() as u32;
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/mesh/ply/tests.rs"]
mod tests;
