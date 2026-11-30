use super::emesh::{self, EMesh};
use glam::Vec3;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Blend {
    #[default]
    Mix,
    Add,
    Subtract,
    Multiply,
    Lighten,
    Darken,
    Screen,
    Overlay,
}
impl Blend {
    pub const ALL: [(Blend, &'static str); 8] = [
        (Blend::Mix, "Mix"),
        (Blend::Add, "Add"),
        (Blend::Subtract, "Subtract"),
        (Blend::Multiply, "Multiply"),
        (Blend::Lighten, "Lighten"),
        (Blend::Darken, "Darken"),
        (Blend::Screen, "Screen"),
        (Blend::Overlay, "Overlay"),
    ];
    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|b| b.0 == self).map_or("", |b| b.1)
    }
    pub fn apply(self, under: [f32; 3], over: [f32; 3], amount: f32) -> [f32; 3] {
        [0, 1, 2].map(|k| {
            let (a, b) = (under[k], over[k]);
            let mixed = match self {
                Blend::Mix => b,
                Blend::Add => a + b,
                Blend::Subtract => a - b,
                Blend::Multiply => a * b,
                Blend::Lighten => a.max(b),
                Blend::Darken => a.min(b),
                Blend::Screen => 1.0 - (1.0 - a) * (1.0 - b),
                Blend::Overlay => {
                    if a < 0.5 {
                        2.0 * a * b
                    } else {
                        1.0 - 2.0 * (1.0 - a) * (1.0 - b)
                    }
                }
            };
            (a + (mixed - a) * amount.clamp(0.0, 1.0)).clamp(0.0, 1.0)
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Brush {
    #[default]
    Paint,
    Blur,
    Average,
    Smear,
}
impl Brush {
    pub const ALL: [(Brush, &'static str, &'static str); 4] = [
        (Brush::Paint, "Paint", "Lay down the colour"),
        (Brush::Blur, "Blur", "Soften the edges between colours"),
        (Brush::Average, "Average", "Everything under the brush moves towards one colour"),
        (Brush::Smear, "Smear", "Drag colour along with the stroke"),
    ];
}

pub fn colours(m: &EMesh) -> Vec<[f32; 3]> {
    let mut sum = vec![[0.0f32; 3]; m.verts.len()];
    let mut n = vec![0u32; m.verts.len()];
    for f in &m.faces {
        for (k, &v) in f.v.iter().enumerate() {
            let c = f.c.as_ref().map_or([1.0; 3], |c| c[k]);
            for i in 0..3 {
                sum[v as usize][i] += c[i];
            }
            n[v as usize] += 1;
        }
    }
    sum.into_iter().zip(n).map(|(s, n)| if n == 0 { [1.0; 3] } else { s.map(|x| x / n as f32) }).collect()
}

fn change(m: &mut EMesh, only: Option<&HashSet<usize>>, new: impl Fn(u32, [f32; 3]) -> Option<[f32; 3]>) -> usize {
    let mut touched = 0;
    for (fi, f) in m.faces.iter_mut().enumerate() {
        if f.hidden || only.is_some_and(|o| !o.contains(&fi)) {
            continue;
        }
        let n = f.v.len();
        for k in 0..n {
            let old = f.c.as_ref().map_or([1.0; 3], |c| c[k]);
            let Some(next) = new(f.v[k], old) else { continue };
            if next != old {
                f.c.get_or_insert_with(|| vec![[1.0; 3]; n])[k] = next;
                touched += 1;
            }
        }
    }
    touched
}

pub struct Dab {
    pub centre: Vec3,
    pub radius: f32,
    pub strength: f32,
    pub colour: [f32; 3],
    pub travel: Vec3,
}

fn soft(d: f32, r: f32) -> f32 {
    let t = (1.0 - d / r.max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn dab(m: &mut EMesh, brush: Brush, blend: Blend, d: &Dab, only: Option<&HashSet<usize>>) -> usize {
    let weights: HashMap<u32, f32> = m
        .verts
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let far = Vec3::from(*p).distance(d.centre);
            (far < d.radius).then(|| (i as u32, soft(far, d.radius)))
        })
        .collect();
    if weights.is_empty() {
        return 0;
    }
    let now = colours(m);
    match brush {
        Brush::Paint => change(m, only, |v, old| weights.get(&v).map(|w| blend.apply(old, d.colour, w * d.strength))),
        Brush::Average => {
            let total: f32 = weights.values().sum::<f32>().max(1e-6);
            let mut keys: Vec<u32> = weights.keys().copied().collect();
            keys.sort_unstable();
            let mean = keys.iter().fold([0.0f32; 3], |a, v| [0, 1, 2].map(|k| a[k] + now[*v as usize][k] * weights[v] / total));
            change(m, only, |v, old| weights.get(&v).map(|w| Blend::Mix.apply(old, mean, w * d.strength)))
        }
        Brush::Blur => {
            let links = emesh::vert_links(m);
            let soft_colour: HashMap<u32, [f32; 3]> = weights
                .keys()
                .map(|&v| {
                    let l = &links[v as usize];
                    let mut sum = now[v as usize];
                    for &n in l {
                        for k in 0..3 {
                            sum[k] += now[n as usize][k];
                        }
                    }
                    (v, sum.map(|x| x / (l.len() + 1) as f32))
                })
                .collect();
            change(m, only, |v, old| soft_colour.get(&v).map(|c| Blend::Mix.apply(old, *c, weights[&v] * d.strength)))
        }
        Brush::Smear => {
            if d.travel.length_squared() < 1e-12 {
                return 0;
            }
            let links = emesh::vert_links(m);
            let from: HashMap<u32, [f32; 3]> = weights
                .keys()
                .map(|&v| {
                    let here = Vec3::from(m.verts[v as usize]);
                    let back = -d.travel.normalize();
                    let best = links[v as usize]
                        .iter()
                        .map(|&n| (n, (Vec3::from(m.verts[n as usize]) - here).normalize_or_zero().dot(back)))
                        .filter(|x| x.1 > 0.2)
                        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
                    (v, best.map_or(now[v as usize], |b| now[b.0 as usize]))
                })
                .collect();
            change(m, only, |v, old| from.get(&v).map(|c| Blend::Mix.apply(old, *c, weights[&v] * d.strength)))
        }
    }
}

pub fn fill(m: &mut EMesh, blend: Blend, colour: [f32; 3], strength: f32, only: Option<&HashSet<usize>>) -> usize {
    change(m, only, |_, old| Some(blend.apply(old, colour, strength)))
}

pub fn gradient(
    m: &mut EMesh,
    blend: Blend,
    ends: ([f32; 3], [f32; 3]),
    strength: f32,
    at: impl Fn(u32) -> f32,
    only: Option<&HashSet<usize>>,
) -> usize {
    change(m, only, |v, old| {
        let t = at(v).clamp(0.0, 1.0);
        let c = [0, 1, 2].map(|k| ends.0[k] + (ends.1[k] - ends.0[k]) * t);
        Some(blend.apply(old, c, strength))
    })
}

pub fn along_line(p: [f32; 2], from: [f32; 2], to: [f32; 2]) -> f32 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let l = dx * dx + dy * dy;
    if l < 1e-9 { 0.0 } else { (((p[0] - from[0]) * dx + (p[1] - from[1]) * dy) / l).clamp(0.0, 1.0) }
}

pub fn sample(m: &EMesh, at: Vec3) -> Option<[f32; 3]> {
    let now = colours(m);
    (0..m.verts.len())
        .min_by(|a, b| Vec3::from(m.verts[*a]).distance_squared(at).total_cmp(&Vec3::from(m.verts[*b]).distance_squared(at)))
        .map(|i| now[i])
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/vpaint/tests.rs"]
mod tests;
