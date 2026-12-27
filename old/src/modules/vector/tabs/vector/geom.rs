use eframe::egui::{Vec2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Combine,
    Cut,
    Overlap,
    Exclude,
}

impl Op {
    fn keeps(self, a: bool, b: bool) -> bool {
        match self {
            Op::Combine => a || b,
            Op::Cut => a && !b,
            Op::Overlap => a && b,
            Op::Exclude => a != b,
        }
    }
}

pub type Loops = Vec<Vec<Vec2>>;

pub fn inside(loops: &[Vec<Vec2>], q: Vec2) -> bool {
    let mut odd = false;
    for ring in loops {
        for i in 0..ring.len() {
            let (x, y) = (ring[i], ring[(i + 1) % ring.len()]);
            if (x.y > q.y) != (y.y > q.y) && q.x < x.x + (q.y - x.y) / (y.y - x.y) * (y.x - x.x) {
                odd = !odd;
            }
        }
    }
    odd
}

fn edges(loops: &[Vec<Vec2>]) -> Vec<(Vec2, Vec2)> {
    loops
        .iter()
        .filter(|r| r.len() > 2)
        .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
        .filter(|(a, b)| (*a - *b).length() > 1e-4)
        .collect()
}

fn cuts(all: &[(Vec2, Vec2)]) -> Vec<(Vec2, Vec2)> {
    let mut out = vec![];
    for &(p, q) in all {
        let d = q - p;
        let long = d.length_sq();
        let mut at = vec![0.0f32, 1.0];
        for &(r, s) in all {
            let e = s - r;
            let cross = d.x * e.y - d.y * e.x;
            if cross.abs() > 1e-7 * d.length() * e.length() {
                let w = r - p;
                let t = (w.x * e.y - w.y * e.x) / cross;
                let u = (w.x * d.y - w.y * d.x) / cross;
                if (-1e-5..=1.0 + 1e-5).contains(&u) && t > 1e-5 && t < 1.0 - 1e-5 {
                    at.push(t);
                }
            }
            for end in [r, s] {
                let t = (end - p).dot(d) / long;
                if t > 1e-5 && t < 1.0 - 1e-5 && (p + d * t - end).length() < 1e-3 {
                    at.push(t);
                }
            }
        }
        at.sort_by(f32::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        for w in at.windows(2) {
            out.push((p + d * w[0], p + d * w[1]));
        }
    }
    out
}

fn key(p: Vec2) -> (i64, i64) {
    ((p.x as f64 * 256.0).round() as i64, (p.y as f64 * 256.0).round() as i64)
}

pub fn boolean(a: &[Vec<Vec2>], b: &[Vec<Vec2>], op: Op) -> Loops {
    let mut all = edges(a);
    all.extend(edges(b));
    let mut seen = std::collections::HashSet::new();
    let mut border: Vec<(Vec2, Vec2)> = vec![];
    for (p, q) in cuts(&all) {
        let (k, m) = (key(p), key(q));
        if k == m || !seen.insert(if k < m { (k, m) } else { (m, k) }) {
            continue;
        }
        let d = q - p;
        let side = vec2(-d.y, d.x).normalized() * 0.004;
        let mid = p + d * 0.5;
        let filled = |at: Vec2| op.keeps(inside(a, at), inside(b, at));
        match (filled(mid + side), filled(mid - side)) {
            (true, false) => border.push((p, q)),
            (false, true) => border.push((q, p)),
            _ => {}
        }
    }
    let mut from: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
    for (i, e) in border.iter().enumerate() {
        from.entry(key(e.0)).or_default().push(i);
    }
    let mut used = vec![false; border.len()];
    let mut out = vec![];
    for first in 0..border.len() {
        if used[first] {
            continue;
        }
        let mut ring = vec![];
        let mut at = first;
        loop {
            used[at] = true;
            ring.push(border[at].0);
            let end = border[at].1;
            if key(end) == key(border[first].0) {
                break;
            }
            let (ex, ey) = key(end);
            let heading = border[at].1 - border[at].0;
            let next = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dy| (ex + dx, ey + dy)))
                .filter_map(|k| from.get(&k))
                .flatten()
                .copied()
                .filter(|i| !used[*i])
                .max_by(|x, y| {
                    let turn = |i: usize| {
                        let h = border[i].1 - border[i].0;
                        (heading.x * h.y - heading.y * h.x).atan2(heading.dot(h))
                    };
                    turn(*x).total_cmp(&turn(*y))
                });
            match next {
                Some(i) => at = i,
                None => break,
            }
        }
        let ring = straightened(ring);
        if ring.len() > 2 {
            out.push(ring);
        }
    }
    out
}

fn straightened(ring: Vec<Vec2>) -> Vec<Vec2> {
    let n = ring.len();
    (0..n)
        .filter(|&i| {
            let (p, q, r) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (d, e) = (q - p, r - q);
            (d.x * e.y - d.y * e.x).abs() > 1e-4 * d.length() * e.length() || d.dot(e) < 0.0
        })
        .map(|i| ring[i])
        .collect()
}

pub fn triangles(loops: &[Vec<Vec2>], finest: f32) -> Vec<[Vec2; 3]> {
    let all = edges(loops);
    let mut heights: Vec<f32> = cuts(&all).iter().flat_map(|(a, b)| [a.y, b.y]).collect();
    heights.sort_by(f32::total_cmp);
    heights.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let mut out = vec![];
    for band in heights.windows(2) {
        let (top, bottom) = (band[0], band[1]);
        let mid = (top + bottom) * 0.5;
        let mut spans: Vec<(f32, f32, f32)> = all
            .iter()
            .filter(|(a, b)| (a.y > mid) != (b.y > mid))
            .map(|(a, b)| {
                let x = |y: f32| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
                (x(mid), x(top), x(bottom))
            })
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let rows = if finest > 0.0 { (((bottom - top) / finest).ceil() as usize).clamp(1, 64) } else { 1 };
        for pair in spans.chunks_exact(2) {
            let (left, right) = (pair[0], pair[1]);
            let wide = (right.1 - left.1).max(right.2 - left.2);
            let columns = if finest > 0.0 { ((wide / finest).ceil() as usize).clamp(1, 64) } else { 1 };
            let at = |column: usize, row: usize| {
                let (u, v) = (column as f32 / columns as f32, row as f32 / rows as f32);
                let l = left.1 + (left.2 - left.1) * v;
                let r = right.1 + (right.2 - right.1) * v;
                vec2(l + (r - l) * u, top + (bottom - top) * v)
            };
            for row in 0..rows {
                for column in 0..columns {
                    let (a, b, c, d) = (at(column, row), at(column + 1, row), at(column + 1, row + 1), at(column, row + 1));
                    out.push([a, b, c]);
                    out.push([a, c, d]);
                }
            }
        }
    }
    out
}

pub fn along(line: &[Vec2], distance: f32) -> Option<(Vec2, f32)> {
    let mut left = distance;
    if left < 0.0 {
        return None;
    }
    for w in line.windows(2) {
        let d = w[1] - w[0];
        let long = d.length();
        if long > 1e-5 && left <= long {
            return Some((w[0] + d * (left / long), d.y.atan2(d.x)));
        }
        left -= long;
    }
    None
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/vector/tabs/vector/geom/tests.rs"]
mod tests;
