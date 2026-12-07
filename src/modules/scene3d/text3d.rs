use super::emesh::{EMesh, Face};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextShape {
    pub text: String,
    #[serde(default)]
    pub font: String,
    pub size: f32,
    pub extrude: f32,
    #[serde(default)]
    pub bevel: f32,
    pub resolution: u32,
    #[serde(default)]
    pub align: u8,
    #[serde(default)]
    pub spacing: f32,
    pub line: f32,
}
impl Default for TextShape {
    fn default() -> Self {
        TextShape {
            text: "Text".into(),
            font: String::new(),
            size: 1.0,
            extrude: 0.08,
            bevel: 0.0,
            resolution: 4,
            align: 0,
            spacing: 0.0,
            line: 1.2,
        }
    }
}

pub fn font_bytes(path: &str) -> anyhow::Result<Vec<u8>> {
    if path.is_empty() {
        let fonts = egui::FontDefinitions::default();
        return fonts
            .font_data
            .get("Ubuntu-Light")
            .or_else(|| fonts.font_data.values().next())
            .map(|f| {
                let data: &[u8] = (*f.font).as_ref();
                data.to_vec()
            })
            .ok_or_else(|| anyhow::anyhow!("No built-in font"));
    }
    std::fs::read(path).map_err(|e| anyhow::anyhow!("Could not read the font: {e}"))
}

fn font_folders(project: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = project.map(|p| p.to_path_buf()).into_iter().collect();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        out.extend([home.join(".local/share/fonts"), home.join(".fonts"), home.join("Library/Fonts")]);
    }
    out.extend(["/usr/share/fonts", "/usr/local/share/fonts", "/System/Library/Fonts", "/Library/Fonts"].map(PathBuf::from));
    if let Some(win) = std::env::var_os("WINDIR").map(PathBuf::from) {
        out.push(win.join("Fonts"));
    }
    out
}

pub fn find_fonts(project: Option<&Path>) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = vec![];
    let mut seen = 0usize;
    for (rank, root) in font_folders(project).into_iter().enumerate() {
        let mut stack = vec![(root, 0)];
        while let Some((dir, depth)) = stack.pop() {
            let Ok(list) = std::fs::read_dir(&dir) else { continue };
            for entry in list.flatten() {
                seen += 1;
                if seen > 30_000 || found.len() >= 1500 {
                    break;
                }
                let path = entry.path();
                if path.is_dir() {
                    if depth < 4 && !entry.file_name().to_string_lossy().starts_with('.') {
                        stack.push((path, depth + 1));
                    }
                    continue;
                }
                let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                if ext != "ttf" && ext != "otf" {
                    continue;
                }
                let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let label = if rank == 0 && project.is_some() { format!("This project: {stem}") } else { stem };
                found.push((label, path.to_string_lossy().into_owned()));
            }
        }
    }
    found.sort_by(|a, b| {
        b.0.starts_with("This project").cmp(&a.0.starts_with("This project")).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    found.dedup_by(|a, b| a.0 == b.0);
    found
}

struct Pen {
    contours: Vec<Vec<Vec2>>,
    at: Vec2,
    steps: u32,
    scale: f32,
    origin: Vec2,
}
impl Pen {
    fn place(&self, x: f32, y: f32) -> Vec2 {
        self.origin + Vec2::new(x, y) * self.scale
    }
    fn push(&mut self, p: Vec2) {
        if let Some(c) = self.contours.last_mut() {
            if c.last().is_none_or(|l| l.distance(p) > self.scale * 0.5) {
                c.push(p);
            }
        }
        self.at = p;
    }
}
impl ttf_parser::OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.place(x, y);
        self.contours.push(vec![p]);
        self.at = p;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.place(x, y);
        self.push(p);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.at, self.place(x1, y1), self.place(x, y));
        for k in 1..=self.steps {
            let t = k as f32 / self.steps as f32;
            self.push(a.lerp(b, t).lerp(b.lerp(c, t), t));
        }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.at, self.place(x1, y1), self.place(x2, y2), self.place(x, y));
        for k in 1..=self.steps {
            let t = k as f32 / self.steps as f32;
            let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
            self.push(ab.lerp(bc, t).lerp(bc.lerp(cd, t), t));
        }
    }
    fn close(&mut self) {
        if let Some(c) = self.contours.last_mut() {
            if c.len() > 1 && c[0].distance(c[c.len() - 1]) <= self.scale * 0.5 {
                c.pop();
            }
        }
    }
}

pub fn area(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() * 0.5
}
fn inside(p: Vec2, poly: &[Vec2]) -> bool {
    crate::geom::inside_polygon([p.x, p.y], poly.iter().map(|q| [q.x, q.y]))
}

fn crosses(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let (d1, d2) = ((b - a).perp_dot(c - a), (b - a).perp_dot(d - a));
    let (d3, d4) = ((d - c).perp_dot(a - c), (d - c).perp_dot(b - c));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

pub fn triangulate(points: &[Vec2], outer: &[usize], holes: &[Vec<usize>]) -> Vec<[usize; 3]> {
    let mut ring = outer.to_vec();
    let mut order: Vec<&Vec<usize>> = holes.iter().collect();
    order.sort_by(|a, b| {
        let far = |h: &Vec<usize>| h.iter().map(|&i| points[i].x).fold(f32::MIN, f32::max);
        far(b).total_cmp(&far(a))
    });
    for (n, hole) in order.iter().enumerate() {
        let Some(start) = (0..hole.len()).max_by(|a, b| points[hole[*a]].x.total_cmp(&points[hole[*b]].x)) else { continue };
        let from = points[hole[start]];
        let clear = |to: usize, ring: &[usize]| {
            let end = points[to];
            let edges = |r: &[usize]| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])).collect::<Vec<_>>();
            edges(ring).into_iter().chain(order[n..].iter().flat_map(|h| edges(h))).all(|(a, b)| !crosses(from, end, points[a], points[b]))
        };
        let mut near: Vec<usize> = (0..ring.len()).collect();
        near.sort_by(|a, b| points[ring[*a]].distance_squared(from).total_cmp(&points[ring[*b]].distance_squared(from)));
        let join = near
            .iter()
            .copied()
            .find(|&at| {
                if !clear(ring[at], &ring) {
                    return false;
                }
                let l = ring.len();
                let (before, here, after) = (points[ring[(at + l - 1) % l]], points[ring[at]], points[ring[(at + 1) % l]]);
                let toward = from - here;
                let (out, back) = (after - here, before - here);
                let left = |a: Vec2, b: Vec2| a.perp_dot(b) > 0.0;
                if left(out, back) { left(out, toward) && left(toward, back) } else { left(out, toward) || left(toward, back) }
            })
            .or_else(|| near.first().copied());
        let Some(at) = join else { continue };
        let mut spliced = ring[..=at].to_vec();
        spliced.extend((0..=hole.len()).map(|k| hole[(start + k) % hole.len()]));
        spliced.extend_from_slice(&ring[at..]);
        ring = spliced;
    }
    let mut out = vec![];
    let mut guard = 0;
    while ring.len() > 3 && guard < 4 {
        let l = ring.len();
        let mut clipped = false;
        for i in 0..l {
            let (a, b, c) = (ring[(i + l - 1) % l], ring[i], ring[(i + 1) % l]);
            let (pa, pb, pc) = (points[a], points[b], points[c]);
            let turn = (pb - pa).perp_dot(pc - pb);
            if turn <= 1e-12 {
                continue;
            }
            let blocked = ring.iter().any(|&j| {
                if j == a || j == b || j == c {
                    return false;
                }
                let p = points[j];
                if p == pa || p == pb || p == pc {
                    return false;
                }
                (pb - pa).perp_dot(p - pa) >= 0.0 && (pc - pb).perp_dot(p - pb) >= 0.0 && (pa - pc).perp_dot(p - pc) >= 0.0
            });
            if blocked {
                continue;
            }
            out.push([a, b, c]);
            ring.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            guard += 1;
            let flat = (0..ring.len())
                .min_by(|&x, &y| {
                    let bend = |i: usize| {
                        let l = ring.len();
                        let (a, b, c) = (points[ring[(i + l - 1) % l]], points[ring[i]], points[ring[(i + 1) % l]]);
                        (b - a).perp_dot(c - b).abs()
                    };
                    bend(x).total_cmp(&bend(y))
                })
                .unwrap_or(0);
            let l = ring.len();
            let tri = [ring[(flat + l - 1) % l], ring[flat], ring[(flat + 1) % l]];
            if tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
                out.push(tri);
            }
            ring.remove(flat);
        } else {
            guard = 0;
        }
    }
    if ring.len() == 3 && ring[0] != ring[1] && ring[1] != ring[2] && ring[0] != ring[2] {
        out.push([ring[0], ring[1], ring[2]]);
    }
    out
}

fn shrink(contour: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = contour.len();
    (0..n)
        .map(|i| {
            let (before, here, after) = (contour[(i + n - 1) % n], contour[i], contour[(i + 1) % n]);
            let a = (here - before).normalize_or_zero().perp();
            let b = (after - here).normalize_or_zero().perp();
            here + (a + b) / (1.0 + a.dot(b)).max(0.35) * by
        })
        .collect()
}

fn add_shape(m: &mut EMesh, outer: &[Vec2], holes: &[&Vec<Vec2>], extrude: f32, bevel: f32, material: Option<u32>) {
    let contours: Vec<&[Vec2]> = std::iter::once(outer).chain(holes.iter().map(|h| h.as_slice())).collect();
    let bevel = if extrude > 0.0 { bevel.clamp(0.0, extrude) } else { 0.0 };
    let caps: Vec<Vec<Vec2>> = contours.iter().map(|c| if bevel > 0.0 { shrink(c, bevel) } else { c.to_vec() }).collect();
    let mut flat: Vec<Vec2> = vec![];
    let mut loops: Vec<Vec<usize>> = vec![];
    for c in &caps {
        let start = flat.len();
        flat.extend_from_slice(c);
        loops.push((start..flat.len()).collect());
    }
    let triangles = triangulate(&flat, &loops[0], &loops[1..]);
    let put = |m: &mut EMesh, p: Vec2, z: f32| {
        m.verts.push(Vec3::new(p.x, p.y, z).to_array());
        m.verts.len() as u32 - 1
    };
    let front: Vec<u32> = flat.iter().map(|&p| put(m, p, extrude)).collect();
    let face = |m: &mut EMesh, v: Vec<u32>| {
        let mut f = Face::new(v, material);
        f.tx.auto = true;
        m.faces.push(f);
    };
    for t in &triangles {
        face(m, vec![front[t[0]], front[t[1]], front[t[2]]]);
    }
    if extrude <= 0.0 {
        return;
    }
    let back: Vec<u32> = flat.iter().map(|&p| put(m, p, -extrude)).collect();
    for t in &triangles {
        face(m, vec![back[t[2]], back[t[1]], back[t[0]]]);
    }
    for (c, contour) in contours.iter().enumerate() {
        let n = contour.len();
        let ids = &loops[c];
        let top: Vec<u32> = ids.iter().map(|&i| front[i]).collect();
        let bottom: Vec<u32> = ids.iter().map(|&i| back[i]).collect();
        let mut rings: Vec<Vec<u32>> = vec![bottom];
        if bevel > 0.0 {
            rings.push(contour.iter().map(|&p| put(m, p, -extrude + bevel)).collect());
            if extrude - bevel > 1e-5 {
                rings.push(contour.iter().map(|&p| put(m, p, extrude - bevel)).collect());
            }
        }
        rings.push(top);
        for pair in rings.windows(2) {
            for i in 0..n {
                let j = (i + 1) % n;
                face(m, vec![pair[0][i], pair[0][j], pair[1][j], pair[1][i]]);
            }
        }
    }
}

pub fn build(shape: &TextShape, font: &[u8], material: Option<u32>) -> anyhow::Result<EMesh> {
    let parsed = ttf_parser::Face::parse(font, 0).map_err(|e| anyhow::anyhow!("This font cannot be read: {e}"))?;
    let scale = shape.size.max(0.001) / f32::from(parsed.units_per_em()).max(1.0);
    let mut m = EMesh::default();
    let mut glyphs = 0usize;
    for (row, line) in shape.text.split('\n').enumerate() {
        let advance = |ch: char| {
            parsed.glyph_index(ch).and_then(|g| parsed.glyph_hor_advance(g)).map_or(f32::from(parsed.units_per_em()) * 0.4, f32::from)
                * scale
                + shape.spacing * shape.size
        };
        let width: f32 = line.chars().map(advance).sum();
        let mut x = match shape.align {
            1 => -width * 0.5,
            2 => -width,
            _ => 0.0,
        };
        let y = -(row as f32) * shape.size * shape.line;
        for ch in line.chars() {
            glyphs += 1;
            if glyphs > 600 {
                return Err(anyhow::anyhow!("That is too much text for one object: keep it under 600 letters"));
            }
            if let Some(glyph) = parsed.glyph_index(ch) {
                let mut pen =
                    Pen { contours: vec![], at: Vec2::ZERO, steps: shape.resolution.clamp(1, 16), scale, origin: Vec2::new(x, y) };
                parsed.outline_glyph(glyph, &mut pen);
                let contours: Vec<Vec<Vec2>> = pen.contours.into_iter().filter(|c| c.len() >= 3 && area(c).abs() > scale * scale).collect();
                let depth: Vec<usize> = (0..contours.len())
                    .map(|i| {
                        (0..contours.len())
                            .filter(|&j| {
                                j != i && area(&contours[j]).abs() > area(&contours[i]).abs() && inside(contours[i][0], &contours[j])
                            })
                            .count()
                    })
                    .collect();
                let turned: Vec<Vec<Vec2>> = contours
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let mut c = c.clone();
                        if (area(&c) > 0.0) != (depth[i] % 2 == 0) {
                            c.reverse();
                        }
                        c
                    })
                    .collect();
                for i in 0..turned.len() {
                    if depth[i] % 2 != 0 {
                        continue;
                    }
                    let holes: Vec<&Vec<Vec2>> = (0..turned.len())
                        .filter(|&j| depth[j] == depth[i] + 1 && inside(contours[j][0], &contours[i]))
                        .map(|j| &turned[j])
                        .collect();
                    add_shape(&mut m, &turned[i], &holes, shape.extrude.max(0.0), shape.bevel, material);
                }
            }
            x += advance(ch);
        }
    }
    Ok(m)
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/text3d/tests.rs"]
mod tests;
