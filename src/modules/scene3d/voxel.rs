use super::emesh::*;
use anyhow::Context as _;
use glam::Vec3;
use rayon::prelude::*;
use std::collections::HashMap;

const MOST: usize = 6_000_000;

pub struct Field {
    pub origin: Vec3,
    pub step: f32,
    pub size: [usize; 3],
    pub value: Vec<f32>,
}

impl Field {
    pub fn new(min: Vec3, max: Vec3, step: f32, pad: f32) -> anyhow::Result<Field> {
        let step = step.max(1e-4);
        let origin = min - Vec3::splat(pad + step * 1.5) - Vec3::splat(step * 0.137);
        let span = max + Vec3::splat(pad + step * 2.5) - origin;
        let size = [0, 1, 2].map(|k| (span[k] / step).ceil() as usize + 1);
        let total = size[0].checked_mul(size[1]).and_then(|n| n.checked_mul(size[2])).unwrap_or(usize::MAX);
        if total > MOST {
            return Err(anyhow::anyhow!("A voxel size of {step:.3} m is too fine for this shape. Use a larger one"));
        }
        Ok(Field { origin, step, size, value: vec![step * 3.0; total] })
    }
    pub fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.size[1] + y) * self.size[0] + x
    }
    pub fn point(&self, x: usize, y: usize, z: usize) -> Vec3 {
        self.origin + Vec3::new(x as f32, y as f32, z as f32) * self.step
    }
    fn range(&self, lo: f32, hi: f32, k: usize) -> std::ops::Range<usize> {
        let a = ((lo - self.origin[k]) / self.step).floor().max(0.0) as usize;
        let b = (((hi - self.origin[k]) / self.step).ceil().max(0.0) as usize + 1).min(self.size[k]);
        a.min(b)..b
    }
    fn lower_near(&mut self, lo: Vec3, hi: Vec3, distance: impl Fn(Vec3) -> f32) {
        for z in self.range(lo.z, hi.z, 2) {
            for y in self.range(lo.y, hi.y, 1) {
                for x in self.range(lo.x, hi.x, 0) {
                    let i = self.at(x, y, z);
                    let d = distance(self.point(x, y, z));
                    if d < self.value[i] {
                        self.value[i] = d;
                    }
                }
            }
        }
    }

    pub fn of_segments(segments: &[(Vec3, Vec3, f32, f32)], step: f32) -> anyhow::Result<Field> {
        let widest = segments.iter().map(|s| s.2.max(s.3)).fold(0.0, f32::max);
        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for s in segments {
            min = min.min(s.0).min(s.1);
            max = max.max(s.0).max(s.1);
        }
        if segments.is_empty() {
            return Err(anyhow::anyhow!("There are no edges to build around"));
        }
        let mut field = Field::new(min, max, step, widest)?;
        for &(a, b, ra, rb) in segments {
            let reach = Vec3::splat(ra.max(rb) + field.step * 2.0);
            field.lower_near(a.min(b) - reach, a.max(b) + reach, |p| {
                let d = b - a;
                let t = ((p - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
                (p - (a + d * t)).length() - (ra + (rb - ra) * t)
            });
        }
        Ok(field)
    }

    pub fn of_mesh(m: &EMesh, step: f32) -> anyhow::Result<Field> {
        let tris: Vec<[Vec3; 3]> =
            m.triangles().iter().map(|t| [v3(m.verts[t.1 as usize]), v3(m.verts[t.2 as usize]), v3(m.verts[t.3 as usize])]).collect();
        if tris.is_empty() {
            return Err(anyhow::anyhow!("There are no faces to remesh"));
        }
        let b = m.bounds();
        let mut field = Field::new(b.min, b.max, step, 0.0)?;
        let step = field.step;
        for t in &tris {
            let lo = t[0].min(t[1]).min(t[2]) - Vec3::splat(step * 2.0);
            let hi = t[0].max(t[1]).max(t[2]) + Vec3::splat(step * 2.0);
            field.lower_near(lo, hi, |p| p.distance(nearest_on_triangle(p, t[0], t[1], t[2])));
        }
        let mut columns: Vec<Vec<f32>> = vec![vec![]; field.size[1] * field.size[2]];
        for t in &tris {
            let lo = t[0].min(t[1]).min(t[2]);
            let hi = t[0].max(t[1]).max(t[2]);
            for z in field.range(lo.z, hi.z, 2) {
                for y in field.range(lo.y, hi.y, 1) {
                    let q = field.point(0, y, z);
                    let (py, pz) = (q.y + step * 0.000_31, q.z + step * 0.000_73);
                    let area = (t[1].y - t[0].y) * (t[2].z - t[0].z) - (t[2].y - t[0].y) * (t[1].z - t[0].z);
                    if area.abs() < 1e-14 {
                        continue;
                    }
                    let u = ((py - t[0].y) * (t[2].z - t[0].z) - (t[2].y - t[0].y) * (pz - t[0].z)) / area;
                    let v = ((t[1].y - t[0].y) * (pz - t[0].z) - (py - t[0].y) * (t[1].z - t[0].z)) / area;
                    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                        columns[z * field.size[1] + y].push(t[0].x + (t[1].x - t[0].x) * u + (t[2].x - t[0].x) * v);
                    }
                }
            }
        }
        let (nx, ox) = (field.size[0], field.origin.x);
        field.value.par_chunks_mut(nx).zip(columns.par_iter_mut()).for_each(|(row, hits)| {
            hits.sort_by(f32::total_cmp);
            let mut passed = 0;
            for (x, value) in row.iter_mut().enumerate() {
                let px = ox + x as f32 * step;
                while passed < hits.len() && hits[passed] < px {
                    passed += 1;
                }
                if passed % 2 == 1 && passed < hits.len() {
                    *value = -*value;
                }
            }
        });
        Ok(field)
    }

    pub fn surface(&self) -> EMesh {
        let [nx, ny, nz] = self.size;
        let mut out = EMesh::default();
        let mut cell: HashMap<(usize, usize, usize), u32> = HashMap::new();
        const CORNERS: [[usize; 3]; 8] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];
        const EDGES: [(usize, usize); 12] =
            [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
        for z in 0..nz.saturating_sub(1) {
            for y in 0..ny.saturating_sub(1) {
                for x in 0..nx.saturating_sub(1) {
                    let v = CORNERS.map(|c| self.value[self.at(x + c[0], y + c[1], z + c[2])]);
                    let inside = v.iter().filter(|a| **a < 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    let (mut sum, mut n) = (Vec3::ZERO, 0);
                    for (a, b) in EDGES {
                        if (v[a] < 0.0) == (v[b] < 0.0) {
                            continue;
                        }
                        let t = v[a] / (v[a] - v[b]);
                        let p = |c: [usize; 3]| self.point(x + c[0], y + c[1], z + c[2]);
                        sum += p(CORNERS[a]).lerp(p(CORNERS[b]), t);
                        n += 1;
                    }
                    out.verts.push((sum / n.max(1) as f32).to_array());
                    cell.insert((x, y, z), out.verts.len() as u32 - 1);
                }
            }
        }
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let here = self.value[self.at(x, y, z)] < 0.0;
                    for axis in 0..3 {
                        let mut next = [x, y, z];
                        next[axis] += 1;
                        if next[axis] >= self.size[axis] {
                            continue;
                        }
                        if (self.value[self.at(next[0], next[1], next[2])] < 0.0) == here {
                            continue;
                        }
                        let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                        let at = [x, y, z];
                        if at[u] == 0 || at[w] == 0 {
                            continue;
                        }
                        let around = [(1, 1), (0, 1), (0, 0), (1, 0)].map(|(du, dw)| {
                            let mut c = at;
                            c[u] -= du;
                            c[w] -= dw;
                            cell.get(&(c[0], c[1], c[2])).copied()
                        });
                        let [Some(a), Some(b), Some(c), Some(d)] = around else { continue };
                        let ring = if here { vec![a, b, c, d] } else { vec![d, c, b, a] };
                        let mut face = Face::new(ring, None);
                        face.tx.auto = true;
                        out.faces.push(face);
                    }
                }
            }
        }
        compact(&mut out);
        out
    }
}

pub fn retopology(m: &EMesh, target_faces: usize) -> anyhow::Result<EMesh> {
    let area: f32 = m
        .faces
        .iter()
        .map(|f| {
            let p: Vec<Vec3> = f.v.iter().map(|v| Vec3::from(m.verts[*v as usize])).collect();
            (1..p.len().saturating_sub(1)).map(|k| (p[k] - p[0]).cross(p[k + 1] - p[0]).length() * 0.5).sum::<f32>()
        })
        .sum();
    let wanted = target_faces.clamp(24, 200_000);
    let mut step = (area / wanted as f32).sqrt().max(1e-4);
    let mut made = Field::of_mesh(m, step)?.surface();
    for _ in 0..3 {
        if made.faces.is_empty() {
            break;
        }
        let ratio = made.faces.len() as f32 / wanted as f32;
        if (0.85..1.18).contains(&ratio) {
            break;
        }
        step *= ratio.sqrt();
        made = Field::of_mesh(m, step)?.surface();
    }
    if made.faces.is_empty() {
        return Err(anyhow::anyhow!("Nothing came out: the mesh needs to be closed, with more faces asked for than it is thin"));
    }
    let onto = Nearest::new(m).context("The mesh has no faces")?;
    let links = super::emesh::vert_links(&made);
    for round in 0..4 {
        if round > 0 {
            let old: Vec<Vec3> = made.verts.iter().map(|p| Vec3::from(*p)).collect();
            for (i, p) in made.verts.iter_mut().enumerate() {
                if !links[i].is_empty() {
                    let mean = links[i].iter().map(|j| old[*j as usize]).sum::<Vec3>() / links[i].len() as f32;
                    *p = old[i].lerp(mean, 0.5).to_array();
                }
            }
        }
        for p in &mut made.verts {
            *p = onto.find(Vec3::from(*p)).0.to_array();
        }
    }
    Ok(made)
}

pub fn nearest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3).max(1e-20));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6).max(1e-20));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)).max(1e-20));
    }
    let denom = 1.0 / (va + vb + vc).max(1e-20);
    a + ab * (vb * denom) + ac * (vc * denom)
}

pub struct Nearest {
    tris: Vec<[Vec3; 3]>,
    cell: f32,
    grid: HashMap<(i32, i32, i32), Vec<u32>>,
    low: [i32; 3],
    high: [i32; 3],
}

impl Nearest {
    pub fn new(m: &EMesh) -> Option<Nearest> {
        let tris: Vec<[Vec3; 3]> =
            m.triangles().iter().map(|t| [v3(m.verts[t.1 as usize]), v3(m.verts[t.2 as usize]), v3(m.verts[t.3 as usize])]).collect();
        if tris.is_empty() {
            return None;
        }
        let b = m.bounds();
        let cell = ((b.max - b.min).max_element() / (tris.len() as f32).cbrt().clamp(1.0, 48.0)).max(1e-4);
        let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
        let (mut low, mut high) = ([i32::MAX; 3], [i32::MIN; 3]);
        let key = |p: Vec3| [(p.x / cell).floor() as i32, (p.y / cell).floor() as i32, (p.z / cell).floor() as i32];
        for (i, t) in tris.iter().enumerate() {
            let a = key(t[0].min(t[1]).min(t[2]));
            let z = key(t[0].max(t[1]).max(t[2]));
            for k in 0..3 {
                low[k] = low[k].min(a[k]);
                high[k] = high[k].max(z[k]);
            }
            for x in a[0]..=z[0] {
                for y in a[1]..=z[1] {
                    for w in a[2]..=z[2] {
                        grid.entry((x, y, w)).or_default().push(i as u32);
                    }
                }
            }
        }
        Some(Nearest { tris, cell, grid, low, high })
    }
    pub fn find(&self, p: Vec3) -> (Vec3, Vec3) {
        let at = [(p.x / self.cell).floor() as i32, (p.y / self.cell).floor() as i32, (p.z / self.cell).floor() as i32];
        let outside = (0..3).map(|k| (self.low[k] - at[k]).max(at[k] - self.high[k]).max(0)).max().unwrap_or(0);
        let mut best: Option<(f32, Vec3, u32)> = None;
        let consider = |best: &mut Option<(f32, Vec3, u32)>, i: u32| {
            let t = &self.tris[i as usize];
            let q = nearest_on_triangle(p, t[0], t[1], t[2]);
            let d = q.distance_squared(p);
            if best.is_none_or(|b| d < b.0) {
                *best = Some((d, q, i));
            }
        };
        if outside > 24 {
            for i in 0..self.tris.len() as u32 {
                consider(&mut best, i);
            }
        } else {
            let furthest = (0..3).map(|k| (at[k] - self.low[k]).abs().max((self.high[k] - at[k]).abs())).max().unwrap_or(0);
            for ring in outside..=furthest {
                for x in -ring..=ring {
                    for y in -ring..=ring {
                        for z in -ring..=ring {
                            if x.abs().max(y.abs()).max(z.abs()) != ring {
                                continue;
                            }
                            if let Some(list) = self.grid.get(&(at[0] + x, at[1] + y, at[2] + z)) {
                                for &i in list {
                                    consider(&mut best, i);
                                }
                            }
                        }
                    }
                }
                if best.is_some_and(|b| b.0.sqrt() <= ring as f32 * self.cell) {
                    break;
                }
            }
        }
        let (_, q, i) = best.unwrap_or((0.0, p, 0));
        let t = &self.tris[i as usize];
        (q, (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero())
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/voxel/tests.rs"]
mod tests;
