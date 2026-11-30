use super::emesh::{self, EMesh};
use glam::Vec3;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Blend { #[default] Mix, Add, Subtract, Multiply, Lighten, Darken, Screen, Overlay }
impl Blend {
    pub const ALL: [(Blend, &'static str); 8] = [(Blend::Mix, "Mix"), (Blend::Add, "Add"), (Blend::Subtract, "Subtract"), (Blend::Multiply, "Multiply"), (Blend::Lighten, "Lighten"), (Blend::Darken, "Darken"), (Blend::Screen, "Screen"), (Blend::Overlay, "Overlay")];
    pub fn label(self) -> &'static str { Self::ALL.iter().find(|b| b.0 == self).map_or("", |b| b.1) }
    pub fn apply(self, under: [f32; 3], over: [f32; 3], amount: f32) -> [f32; 3] {
        [0, 1, 2].map(|k| {
            let (a, b) = (under[k], over[k]);
            let mixed = match self { Blend::Mix => b, Blend::Add => a + b, Blend::Subtract => a - b, Blend::Multiply => a * b, Blend::Lighten => a.max(b), Blend::Darken => a.min(b), Blend::Screen => 1.0 - (1.0 - a) * (1.0 - b), Blend::Overlay => if a < 0.5 { 2.0 * a * b } else { 1.0 - 2.0 * (1.0 - a) * (1.0 - b) } };
            (a + (mixed - a) * amount.clamp(0.0, 1.0)).clamp(0.0, 1.0)
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Brush { #[default] Paint, Blur, Average, Smear }
impl Brush { pub const ALL: [(Brush, &'static str, &'static str); 4] = [(Brush::Paint, "Paint", "Lay down the colour"), (Brush::Blur, "Blur", "Soften the edges between colours"), (Brush::Average, "Average", "Everything under the brush moves towards one colour"), (Brush::Smear, "Smear", "Drag colour along with the stroke")]; }

pub fn colours(m: &EMesh) -> Vec<[f32; 3]> {
    let mut sum = vec![[0.0f32; 3]; m.verts.len()]; let mut n = vec![0u32; m.verts.len()];
    for f in &m.faces { for (k, &v) in f.v.iter().enumerate() { let c = f.c.as_ref().map_or([1.0; 3], |c| c[k]); for i in 0..3 { sum[v as usize][i] += c[i]; } n[v as usize] += 1; } }
    sum.into_iter().zip(n).map(|(s, n)| if n == 0 { [1.0; 3] } else { s.map(|x| x / n as f32) }).collect()
}

fn change(m: &mut EMesh, only: Option<&HashSet<usize>>, new: impl Fn(u32, [f32; 3]) -> Option<[f32; 3]>) -> usize {
    let mut touched = 0;
    for (fi, f) in m.faces.iter_mut().enumerate() {
        if f.hidden || only.is_some_and(|o| !o.contains(&fi)) { continue; }
        let n = f.v.len();
        for k in 0..n {
            let old = f.c.as_ref().map_or([1.0; 3], |c| c[k]);
            let Some(next) = new(f.v[k], old) else { continue };
            if next != old { f.c.get_or_insert_with(|| vec![[1.0; 3]; n])[k] = next; touched += 1; }
        }
    }
    touched
}

pub struct Dab { pub centre: Vec3, pub radius: f32, pub strength: f32, pub colour: [f32; 3], pub travel: Vec3 }

fn soft(d: f32, r: f32) -> f32 { let t = (1.0 - d / r.max(1e-6)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

pub fn dab(m: &mut EMesh, brush: Brush, blend: Blend, d: &Dab, only: Option<&HashSet<usize>>) -> usize {
    let weights: HashMap<u32, f32> = m.verts.iter().enumerate().filter_map(|(i, p)| { let far = Vec3::from(*p).distance(d.centre); (far < d.radius).then(|| (i as u32, soft(far, d.radius))) }).collect();
    if weights.is_empty() { return 0; }
    let now = colours(m);
    match brush {
        Brush::Paint => change(m, only, |v, old| weights.get(&v).map(|w| blend.apply(old, d.colour, w * d.strength))),
        Brush::Average => {
            let total: f32 = weights.values().sum::<f32>().max(1e-6);
            let mut keys: Vec<u32> = weights.keys().copied().collect(); keys.sort_unstable();
            let mean = keys.iter().fold([0.0f32; 3], |a, v| [0, 1, 2].map(|k| a[k] + now[*v as usize][k] * weights[v] / total));
            change(m, only, |v, old| weights.get(&v).map(|w| Blend::Mix.apply(old, mean, w * d.strength)))
        }
        Brush::Blur => {
            let links = emesh::vert_links(m);
            let soft_colour: HashMap<u32, [f32; 3]> = weights.keys().map(|&v| { let l = &links[v as usize]; let mut sum = now[v as usize]; for &n in l { for k in 0..3 { sum[k] += now[n as usize][k]; } } (v, sum.map(|x| x / (l.len() + 1) as f32)) }).collect();
            change(m, only, |v, old| soft_colour.get(&v).map(|c| Blend::Mix.apply(old, *c, weights[&v] * d.strength)))
        }
        Brush::Smear => {
            if d.travel.length_squared() < 1e-12 { return 0; }
            let links = emesh::vert_links(m);
            let from: HashMap<u32, [f32; 3]> = weights.keys().map(|&v| {
                let here = Vec3::from(m.verts[v as usize]); let back = -d.travel.normalize();
                let best = links[v as usize].iter().map(|&n| (n, (Vec3::from(m.verts[n as usize]) - here).normalize_or_zero().dot(back))).filter(|x| x.1 > 0.2).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
                (v, best.map_or(now[v as usize], |b| now[b.0 as usize]))
            }).collect();
            change(m, only, |v, old| from.get(&v).map(|c| Blend::Mix.apply(old, *c, weights[&v] * d.strength)))
        }
    }
}

pub fn fill(m: &mut EMesh, blend: Blend, colour: [f32; 3], strength: f32, only: Option<&HashSet<usize>>) -> usize { change(m, only, |_, old| Some(blend.apply(old, colour, strength))) }

pub fn gradient(m: &mut EMesh, blend: Blend, ends: ([f32; 3], [f32; 3]), strength: f32, at: impl Fn(u32) -> f32, only: Option<&HashSet<usize>>) -> usize {
    change(m, only, |v, old| { let t = at(v).clamp(0.0, 1.0); let c = [0, 1, 2].map(|k| ends.0[k] + (ends.1[k] - ends.0[k]) * t); Some(blend.apply(old, c, strength)) })
}

pub fn along_line(p: [f32; 2], from: [f32; 2], to: [f32; 2]) -> f32 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]); let l = dx * dx + dy * dy;
    if l < 1e-9 { 0.0 } else { (((p[0] - from[0]) * dx + (p[1] - from[1]) * dy) / l).clamp(0.0, 1.0) }
}

pub fn sample(m: &EMesh, at: Vec3) -> Option<[f32; 3]> {
    let now = colours(m);
    (0..m.verts.len()).min_by(|a, b| Vec3::from(m.verts[*a]).distance_squared(at).total_cmp(&Vec3::from(m.verts[*b]).distance_squared(at))).map(|i| now[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn grid() -> EMesh { emesh::make_plane(2.0, 2.0, 8, 8) }
    #[test] fn blend_modes_do_what_their_names_say() {
        let a = [0.5, 0.25, 1.0];
        assert_eq!(Blend::Multiply.apply(a, [0.5; 3], 1.0), [0.25, 0.125, 0.5]); assert_eq!(Blend::Add.apply(a, [0.5; 3], 1.0), [1.0, 0.75, 1.0]); assert_eq!(Blend::Subtract.apply(a, [0.5; 3], 1.0), [0.0, 0.0, 0.5]);
        assert_eq!(Blend::Mix.apply(a, [0.0; 3], 0.0), a); for (b, name) in Blend::ALL { assert!(b.apply(a, [0.7, 0.2, 0.9], 0.6).iter().all(|c| (0.0..=1.0).contains(c)), "{name}"); }
    }
    #[test] fn paint_blur_smear_fill_and_gradient() {
        let mut m = grid(); let dot = Dab { centre: Vec3::ZERO, radius: 0.4, strength: 1.0, colour: [1.0, 0.0, 0.0], travel: Vec3::X * 0.2 };
        assert!(dab(&mut m, Brush::Paint, Blend::Mix, &dot, None) > 0); let middle = sample(&m, Vec3::ZERO).unwrap(); assert!(middle[1] < 0.05);
        let mut blurred = m.clone(); for _ in 0..3 { dab(&mut blurred, Brush::Blur, Blend::Mix, &dot, None); } assert!(sample(&blurred, Vec3::ZERO).unwrap()[1] > middle[1]);
        let mut smeared = m.clone(); let right = Vec3::new(0.25, 0.0, 0.0); let before = sample(&smeared, right).unwrap()[1]; for _ in 0..3 { dab(&mut smeared, Brush::Smear, Blend::Mix, &dot, None); } assert!(sample(&smeared, right).unwrap()[1] < before);
        let mut even = m.clone(); dab(&mut even, Brush::Average, Blend::Mix, &dot, None); assert!(sample(&even, Vec3::ZERO).unwrap()[1] > 0.1);
        let only: HashSet<usize> = [0].into(); let mut one = grid(); assert_eq!(fill(&mut one, Blend::Mix, [0.0; 3], 1.0, Some(&only)), 4);
        let mut ramp = grid(); let xs: Vec<f32> = ramp.verts.iter().map(|p| (p[0] + 1.0) / 2.0).collect(); gradient(&mut ramp, Blend::Mix, ([0.0; 3], [1.0; 3]), 1.0, |v| xs[v as usize], None);
        assert!(sample(&ramp, Vec3::new(-1.0, 0.0, 0.0)).unwrap()[0] < 0.01 && sample(&ramp, Vec3::new(1.0, 0.0, 0.0)).unwrap()[0] > 0.99);
        assert_eq!(along_line([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]), 0.5);
    }
}
