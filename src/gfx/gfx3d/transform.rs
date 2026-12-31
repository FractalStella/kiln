//! Moving, turning and scaling in a 3D view: numbers typed while something moves, falloff, axes.
use eframe::egui;
use glam::{Mat4, Quat, Vec3};
use std::collections::{BinaryHeap, HashSet};

/// The value of a sum typed so far ("2*1.5", "(1+2"): of its longest part that makes sense.
pub fn typed_value(text: &str) -> Option<f32> {
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    for end in (1..=chars.len()).rev() {
        let mut at = 0;
        if let Some(v) = sum(&chars[..end], &mut at, 0) {
            if at == end {
                return v.is_finite().then_some(v as f32);
            }
        }
    }
    None
}
fn sum(s: &[char], at: &mut usize, depth: u32) -> Option<f64> {
    let mut v = product(s, at, depth)?;
    while let Some(&op) = s.get(*at).filter(|c| matches!(c, '+' | '-')) {
        *at += 1;
        let next = product(s, at, depth)?;
        if op == '+' {
            v += next;
        } else {
            v -= next;
        }
    }
    Some(v)
}
fn product(s: &[char], at: &mut usize, depth: u32) -> Option<f64> {
    let mut v = factor(s, at, depth)?;
    while let Some(&op) = s.get(*at).filter(|c| matches!(c, '*' | '/')) {
        *at += 1;
        let next = factor(s, at, depth)?;
        if op == '*' {
            v *= next;
        } else {
            v /= next;
        }
    }
    Some(v)
}
fn factor(s: &[char], at: &mut usize, depth: u32) -> Option<f64> {
    if depth > 32 {
        return None;
    }
    match s.get(*at)? {
        '-' => {
            *at += 1;
            Some(-factor(s, at, depth + 1)?)
        }
        '+' => {
            *at += 1;
            factor(s, at, depth + 1)
        }
        '(' => {
            *at += 1;
            let v = sum(s, at, depth + 1)?;
            if s.get(*at) == Some(&')') {
                *at += 1;
            } else if *at != s.len() {
                return None;
            }
            Some(v)
        }
        _ => {
            let start = *at;
            while s.get(*at).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
                *at += 1;
            }
            s[start..*at].iter().collect::<String>().parse().ok()
        }
    }
}

pub fn push_operator(typed: &mut String, text: &str) {
    for c in text.chars() {
        let after_number = typed.chars().last().is_some_and(|l| l.is_ascii_digit() || l == '.' || l == ')');
        match c {
            '*' | '/' | '+' if after_number => typed.push(c),
            '(' if !after_number => typed.push(c),
            ')' if after_number && typed.matches('(').count() > typed.matches(')').count() => typed.push(c),
            _ => {}
        }
    }
}

fn push_dot(typed: &mut String) {
    if !typed.rsplit(|c: char| !c.is_ascii_digit() && c != '.').next().unwrap_or("").contains('.') {
        typed.push('.');
    }
}

/// What a key does to a number typed while something moves. The other signs of a sum come as text (`push_operator`).
pub fn type_number(typed: &mut String, key: egui::Key) {
    match key {
        egui::Key::Period => push_dot(typed),
        egui::Key::Minus if typed.starts_with('-') => {
            typed.remove(0);
        }
        egui::Key::Minus => typed.insert(0, '-'),
        egui::Key::Backspace => {
            typed.pop();
        }
        _ => typed.extend(key.name().parse::<u8>().ok().filter(|n| *n < 10).map(|n| char::from(b'0' + n))),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PropShape {
    #[default]
    Smooth,
    Sphere,
    Root,
    InverseSquare,
    Sharp,
    Linear,
    Constant,
    Random,
}
impl PropShape {
    pub const ALL: [(PropShape, &'static str); 8] = [
        (PropShape::Smooth, "Smooth"),
        (PropShape::Sphere, "Sphere"),
        (PropShape::Root, "Root"),
        (PropShape::InverseSquare, "Inverse Square"),
        (PropShape::Sharp, "Sharp"),
        (PropShape::Linear, "Linear"),
        (PropShape::Constant, "Constant"),
        (PropShape::Random, "Random"),
    ];
    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|s| s.0 == self).map_or("", |s| s.1)
    }
    pub fn weight(self, distance: f32, radius: f32, index: u32) -> f32 {
        if distance >= radius {
            return 0.0;
        }
        let t = (1.0 - distance / radius.max(1e-6)).clamp(0.0, 1.0);
        match self {
            PropShape::Smooth => t * t * (3.0 - 2.0 * t),
            PropShape::Sphere => (t * (2.0 - t)).max(0.0).sqrt(),
            PropShape::Root => t.sqrt(),
            PropShape::InverseSquare => t * (2.0 - t),
            PropShape::Sharp => t * t,
            PropShape::Linear => t,
            PropShape::Constant => 1.0,
            PropShape::Random => noise(7, index, 3) * t,
        }
    }
}

/// A number from 0 to 1 that is always the same for the same three.
pub fn noise(seed: u32, i: u32, k: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E3779B1) ^ i.wrapping_mul(0x85EBCA77) ^ k.wrapping_mul(0xC2B2AE3D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / 16_777_216.0
}

#[derive(PartialEq)]
pub(super) struct Reach(pub f32, pub u32);
impl Eq for Reach {}
impl PartialOrd for Reach {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Reach {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.0.total_cmp(&self.0).then_with(|| other.1.cmp(&self.1))
    }
}

/// The points nearer than `radius` to a chosen one along the edges, with that distance, without the chosen ones.
pub fn reach_along<L: Iterator<Item = u32>>(
    count: usize,
    at: impl Fn(u32) -> Vec3,
    links: impl Fn(u32) -> L,
    chosen: &HashSet<u32>,
    radius: f32,
) -> Vec<(u32, f32)> {
    let mut best = vec![f32::MAX; count];
    let mut queue = BinaryHeap::new();
    for &v in chosen {
        if (v as usize) < count {
            best[v as usize] = 0.0;
            queue.push(Reach(0.0, v));
        }
    }
    while let Some(Reach(d, v)) = queue.pop() {
        if d > best[v as usize] {
            continue;
        }
        for n in links(v) {
            let next = d + at(v).distance(at(n));
            if next < radius && next < best[n as usize] {
                best[n as usize] = next;
                queue.push(Reach(next, n));
            }
        }
    }
    (0u32..).zip(best).filter(|(i, d)| *d < radius && !chosen.contains(i)).collect()
}
/// The same through the air, whether or not the points are connected.
pub fn reach_through(count: usize, at: impl Fn(u32) -> Vec3, chosen: &HashSet<u32>, radius: f32) -> Vec<(u32, f32)> {
    let from: Vec<Vec3> = chosen.iter().filter(|v| (**v as usize) < count).map(|v| at(*v)).collect();
    (0..count as u32)
        .filter(|i| !chosen.contains(i))
        .filter_map(|i| {
            let p = at(i);
            let d = from.iter().map(|q| q.distance(p)).fold(f32::MAX, f32::min);
            (d < radius).then_some((i, d))
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Orient {
    #[default]
    Global,
    Local,
    Normal,
    View,
    Cursor,
}
impl Orient {
    pub const ALL: [(Orient, &'static str); 5] = [
        (Orient::Global, "Global"),
        (Orient::Local, "Local"),
        (Orient::Normal, "Normal"),
        (Orient::View, "View"),
        (Orient::Cursor, "Cursor"),
    ];
    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|s| s.0 == self).map_or("", |s| s.1)
    }
}

pub fn basis_from_up(up: Vec3, hint: Vec3) -> [Vec3; 3] {
    let up = up.try_normalize().unwrap_or(Vec3::Y);
    let flat = hint - up * hint.dot(up);
    let side = flat.try_normalize().filter(|_| flat.length() > hint.length() * 1e-4).unwrap_or_else(|| {
        let other = if up.x.abs() < 0.9 { Vec3::X } else { Vec3::Z };
        (other - up * other.dot(up)).normalize()
    });
    [side, up, side.cross(up)]
}

/// The share `amount` of the change `m`, made about a point, on something that stands at `world`.
pub fn part_way(m: Mat4, amount: f32, about: Vec3, world: Mat4) -> Mat4 {
    let (scale, turn, _) = m.to_scale_rotation_translation();
    let scale = Vec3::ONE.lerp(scale, amount);
    let turn = Quat::IDENTITY.slerp(turn, amount);
    let moved = m.transform_point3(about) - about;
    let around =
        Mat4::from_translation(about) * Mat4::from_scale_rotation_translation(scale, turn, Vec3::ZERO) * Mat4::from_translation(-about);
    Mat4::from_translation(moved * amount) * around * world
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/transform/tests.rs"]
mod tests;
