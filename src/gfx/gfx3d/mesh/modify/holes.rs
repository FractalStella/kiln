//! A flat shape with holes as a few outlines without, cut only between points it already has: a face cannot have a hole.
use glam::DVec2;

/// Closer than this counts as touching, in metres.
const TOUCH: f64 = 1e-6;

/// `loops` hold numbers of points, `at` says where those are. The first loop is the outside and turns left, the others
/// are holes and turn right. None when no way was found, which takes a shape that touches itself.
pub fn without_holes(loops: &[Vec<u32>], at: impl Fn(u32) -> DVec2) -> Option<Vec<Vec<u32>>> {
    let mut outline = loops.first()?.clone();
    let mut holes: Vec<&Vec<u32>> = loops[1..].iter().collect();
    while !holes.is_empty() {
        // The shortest way from the outside to any hole makes the hole a bay of the outside.
        let mut ways: Vec<(f64, usize, usize, usize)> = vec![];
        for (n, hole) in holes.iter().enumerate() {
            for (j, h) in hole.iter().enumerate() {
                ways.extend(outline.iter().enumerate().map(|(i, p)| (at(*p).distance_squared(at(*h)), i, n, j)));
            }
        }
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        let is_free = |&(_, i, n, j): &(f64, usize, usize, usize)| {
            let (p, h) = (at(outline[i]), at(holes[n][j]));
            opens_to(&outline, i, h, &at)
                && opens_to(holes[n], j, p, &at)
                && std::iter::once(&outline).chain(holes.iter().copied()).all(|l| !crosses(l, p, h, &at))
        };
        let (_, i, n, j) = ways.into_iter().find(is_free)?;
        let hole = holes.remove(n);
        let bay = (0..=hole.len()).map(|k| hole[(j + k) % hole.len()]).chain([outline[i]]);
        outline.splice(i + 1..i + 1, bay.collect::<Vec<u32>>());
    }
    let (mut open, mut out) = (vec![outline], vec![]);
    while let Some(outline) = open.pop() {
        match halves(&outline, &at) {
            Halves::Whole => out.push(outline),
            Halves::Two(a, b) => open.extend([a, b]),
            Halves::Stuck => return None,
        }
    }
    Some(out)
}

enum Halves {
    /// No point is in it twice.
    Whole,
    Two(Vec<u32>, Vec<u32>),
    Stuck,
}
/// Cuts an outline that has a point twice so that each half has it once.
fn halves(outline: &[u32], at: &impl Fn(u32) -> DVec2) -> Halves {
    let count = outline.len();
    let twice = (0..count).find_map(|i| (i + 1..count).find(|j| outline[i] == outline[*j]).map(|j| (i, j)));
    let Some((first, second)) = twice else { return Halves::Whole };
    let mut ways: Vec<(f64, usize, usize)> = vec![];
    for i in first + 1..second {
        for j in (second + 1..count).chain(0..first) {
            if outline[i] != outline[j] {
                ways.push((at(outline[i]).distance_squared(at(outline[j])), i.min(j), i.max(j)));
            }
        }
    }
    ways.sort_by(|a, b| a.0.total_cmp(&b.0));
    let is_free = |&(_, i, j): &(f64, usize, usize)| {
        let (a, b) = (at(outline[i]), at(outline[j]));
        opens_to(outline, i, b, at) && opens_to(outline, j, a, at) && !crosses(outline, a, b, at)
    };
    match ways.into_iter().find(is_free) {
        Some((_, i, j)) => Halves::Two(outline[i..=j].to_vec(), outline[j..].iter().chain(&outline[..=i]).copied().collect()),
        None => Halves::Stuck,
    }
}

/// Whether the way from a corner to a place starts inside the shape, which lies on the left of its outline.
fn opens_to(outline: &[u32], k: usize, to: DVec2, at: &impl Fn(u32) -> DVec2) -> bool {
    let count = outline.len();
    let here = at(outline[k]);
    let side = |i: usize| at(outline[i % count]) - here;
    let (next, before, way) = (side(k + 1), side(k + count - 1), to - here);
    let left_of = |line: DVec2, d: DVec2| line.perp_dot(d) > TOUCH * line.length();
    if next.perp_dot(before) > 0.0 { left_of(next, way) && left_of(way, before) } else { left_of(next, way) || left_of(way, before) }
}
/// Whether a line crosses the outline, or runs through one of its points.
fn crosses(outline: &[u32], a: DVec2, b: DVec2, at: &impl Fn(u32) -> DVec2) -> bool {
    let line = b - a;
    let long = line.length();
    let far = |p: DVec2| line.perp_dot(p - a) / long;
    (0..outline.len()).any(|k| {
        let (p, q) = (at(outline[k]), at(outline[(k + 1) % outline.len()]));
        let between = (p - a).dot(line) > TOUCH * long && (p - b).dot(line) < -TOUCH * long;
        if between && far(p).abs() <= TOUCH {
            return true;
        }
        let (fp, fq) = (far(p), far(q));
        let side = q - p;
        fp * fq < 0.0 && fp.abs() > TOUCH && fq.abs() > TOUCH && side.perp_dot(a - p) * side.perp_dot(b - p) < 0.0
    })
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/modify/holes/tests.rs"]
mod tests;
