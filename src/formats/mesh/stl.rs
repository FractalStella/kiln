//! STL files: triangles for 3D printers, as numbers or as text.
use super::{Face, Part, up_y, up_z};
use anyhow::Error;
use glam::Vec3;
use std::collections::HashMap;

/// `scale`: how many metres one step in the file is.
pub fn read(bytes: &[u8], scale: f32) -> anyhow::Result<Part> {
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
        let text = std::str::from_utf8(bytes).map_err(|_| "This is not an STL file".to_string()).map_err(Error::msg)?;
        if !text.trim_start().starts_with("solid") {
            return Err(anyhow::anyhow!("This is not an STL file"));
        }
        for line in text.lines() {
            let mut words = line.split_whitespace();
            if words.next() != Some("vertex") {
                continue;
            }
            let v: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
            if v.len() != 3 {
                return Err(anyhow::anyhow!("A vertex line is broken"));
            }
            corners.push([v[0], v[1], v[2]]);
        }
        if corners.len() % 3 != 0 {
            return Err(anyhow::anyhow!("The triangles are incomplete"));
        }
    }
    if corners.is_empty() {
        return Err(anyhow::anyhow!("The file has no triangles"));
    }
    if corners.iter().flatten().any(|c| !c.is_finite()) {
        return Err(anyhow::anyhow!("The file has broken numbers"));
    }
    let mut part = Part::default();
    let mut seen: HashMap<[u32; 3], u32> = HashMap::new();
    for t in corners.chunks_exact(3) {
        let points = [t[0], t[1], t[2]].map(|c| up_y(c).map(|v| v * scale));
        // Nothing at one side of zero is the same place as nothing at the other.
        let keys = points.map(|p| p.map(|v| if v == 0.0 { 0 } else { v.to_bits() }));
        if keys[0] == keys[1] || keys[1] == keys[2] || keys[0] == keys[2] {
            continue;
        }
        let place = |(key, point)| {
            *seen.entry(key).or_insert_with(|| {
                part.points.push(point);
                part.points.len() as u32 - 1
            })
        };
        let points = keys.into_iter().zip(points).map(place).collect();
        part.faces.push(Face { points, ..Default::default() });
    }
    Ok(part)
}

/// `scale`: how many steps in the file one metre is.
pub fn write(triangles: &[[Vec3; 3]], scale: f32) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    let title = b"Exported by Kiln";
    out[..title.len()].copy_from_slice(title);
    out.extend((triangles.len() as u32).to_le_bytes());
    for [a, b, c] in triangles {
        let normal = (b - a).cross(c - a).normalize_or_zero();
        for p in [normal, *a * scale, *b * scale, *c * scale] {
            up_z(p.to_array()).iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        out.extend([0, 0]);
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/mesh/stl/tests.rs"]
mod tests;
