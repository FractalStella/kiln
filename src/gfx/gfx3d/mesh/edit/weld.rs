//! Tools that bring parts together: merge, bridge, fill.
use crate::gfx::gfx3d::mesh::{
    Mesh,
    draft::{Corner, Draft, Finished, Made, Origin},
    edit::MOST_CUTS,
};
use glam::{IVec3, Vec3};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MergeAt {
    /// All in their middle.
    Middle,
    /// Those that hang together by chosen edges in the middle of each.
    Pieces,
    /// All at one of them.
    Point(u32),
    Place(Vec3),
}

/// A row of points joined by edges.
pub struct Chain {
    pub points: Vec<u32>,
    pub closed: bool,
}

impl Mesh {
    /// Makes one point of each group, at a place. Faces and edges that shrink to nothing go, and a
    /// face whose outline then touches itself is cut there.
    pub(in crate::gfx::gfx3d::mesh) fn weld(&self, groups: &[(Vec<u32>, Vec3)]) -> Finished {
        let mut draft = Draft::new(self);
        let mut into: HashMap<u32, u32> = HashMap::new();
        for (points, at) in groups {
            let from = Origin::middle(&points.iter().map(|p| Origin::Same(*p)).collect::<Vec<_>>());
            // Edges to the merged point are made again below, and say themselves what they are like.
            let new = draft.add_point(*at, from);
            draft.keep_point(new);
            into.extend(points.iter().map(|p| (*p, new)));
        }
        let to = |p: u32| into.get(&p).copied().unwrap_or(p);
        let touched: BTreeSet<u32> = into.keys().flat_map(|p| self.topology().point_edges.row(*p)).copied().collect();
        for e in touched {
            let (a, b) = self.edges()[e as usize];
            let (new_a, new_b) = (to(a), to(b));
            if new_a == new_b {
                continue;
            }
            draft.edge_like(new_a, new_b, e);
            if self.topology().edge_corners.row(e).is_empty() {
                draft.add_edge(new_a, new_b);
            }
        }
        let faces: BTreeSet<u32> = into.keys().flat_map(|p| self.point_faces(*p)).collect();
        // Two faces that have come to lie on each other are one.
        let mut seen: HashSet<Vec<u32>> = HashSet::new();
        for f in faces {
            let mut corners = draft.face(f);
            corners.iter_mut().for_each(|c| c.point = to(c.point));
            draft.remove_face(f);
            let mut is_kept = false;
            for part in without_repeats(corners, |c| c.point) {
                if let [a, b] = &part[..] {
                    draft.add_edge(a.point, b.point);
                }
                let mut points: Vec<u32> = part.iter().map(|c| c.point).collect();
                points.sort_unstable();
                if part.len() < 3 || !seen.insert(points) {
                    continue;
                }
                if is_kept {
                    draft.add_face(part, Origin::Same(f));
                } else {
                    draft.set_face(f, part);
                    is_kept = true;
                }
            }
        }
        into.keys().for_each(|p| draft.remove_point(*p));
        draft.finish()
    }
    fn middle(&self, points: &[u32]) -> Vec3 {
        points.iter().map(|p| self.point(*p)).sum::<Vec3>() / points.len().max(1) as f32
    }
    /// Merges points. None when there are not two to merge. The merged points are chosen.
    pub fn merge(&self, chosen: &BTreeSet<u32>, at: MergeAt) -> Option<Made> {
        let all: Vec<u32> = chosen.iter().copied().collect();
        let groups: Vec<(Vec<u32>, Vec3)> = match at {
            MergeAt::Middle => vec![(all.clone(), self.middle(&all))],
            MergeAt::Point(p) => vec![(all, self.point(p))],
            MergeAt::Place(place) => vec![(all, place)],
            MergeAt::Pieces => {
                let mut left = chosen.clone();
                let mut out = vec![];
                while let Some(first) = left.pop_first() {
                    let mut piece = vec![first];
                    let mut next = 0;
                    while let Some(&p) = piece.get(next) {
                        piece.extend(self.neighbours(p).filter(|n| left.remove(n)));
                        next += 1;
                    }
                    let middle = self.middle(&piece);
                    out.push((piece, middle));
                }
                out
            }
        };
        self.merged(groups)
    }
    /// Merges chosen points that are no further apart than this, each group where its first point is.
    pub fn merge_near(&self, chosen: &BTreeSet<u32>, distance: f32) -> Option<Made> {
        let size = distance.max(f32::MIN_POSITIVE);
        let cell = |p: Vec3| (p / size).floor().as_ivec3();
        let mut cells: HashMap<IVec3, Vec<usize>> = HashMap::new();
        let mut groups: Vec<(Vec<u32>, Vec3)> = vec![];
        for &p in chosen {
            let at = self.point(p);
            let here = cell(at);
            let around = (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| IVec3::new(x, y, z))));
            let near = around.filter_map(|d| cells.get(&here.saturating_add(d))).flatten().copied();
            let nearest = near.map(|g| (g, groups[g].1.distance(at))).filter(|(_, d)| *d <= distance).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((group, _)) = nearest {
                groups[group].0.push(p);
            } else {
                cells.entry(here).or_default().push(groups.len());
                groups.push((vec![p], at));
            }
        }
        self.merged(groups)
    }
    fn merged(&self, mut groups: Vec<(Vec<u32>, Vec3)>) -> Option<Made> {
        groups.retain(|g| g.0.len() > 1);
        if groups.is_empty() {
            return None;
        }
        let first = self.points().len() as u32;
        let done = self.weld(&groups);
        Some(done.choose_points(first..first + groups.len() as u32))
    }

    /// The rows that these edges make, longest way through. None where more than two of them meet.
    pub fn chains(&self, edges: &BTreeSet<u32>) -> Option<Vec<Chain>> {
        let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for e in edges {
            let (a, b) = self.edges()[*e as usize];
            next.entry(a).or_default().push(b);
            next.entry(b).or_default().push(a);
        }
        if next.values().any(|n| n.len() > 2) {
            return None;
        }
        let mut seen: HashSet<u32> = HashSet::new();
        let mut out = vec![];
        // The open ones first, from an end.
        let ends = next.iter().filter(|(_, n)| n.len() == 1).chain(next.iter().filter(|(_, n)| n.len() == 2));
        for (&start, around) in ends {
            if !seen.insert(start) {
                continue;
            }
            let mut points = vec![start];
            while let Some(&p) = next[&points[points.len() - 1]].iter().find(|p| !seen.contains(p)) {
                seen.insert(p);
                points.push(p);
            }
            out.push(Chain { closed: around.len() == 2, points });
        }
        Some(out)
    }
    /// Whether a face runs along the edge from `a` to `b`, and which corner of it begins there.
    fn corner_along(&self, a: u32, b: u32) -> Option<u32> {
        let e = self.edge_between(a, b)?;
        self.topology().edge_corners.row(e).iter().copied().find(|c| self.corner_point(*c) == a)
    }

    /// Joins two rows of edges with faces, in `cuts` + 1 rows. The rows may have different numbers of edges; triangles
    /// make up for it. Faces given are taken away first and their outlines bridged. None when there are no two such
    /// rows.
    pub fn bridge(&self, edges: &BTreeSet<u32>, faces: &BTreeSet<u32>, cuts: u32) -> Option<Made> {
        let outline: BTreeSet<u32> = if faces.is_empty() {
            edges.clone()
        } else {
            let sides = faces.iter().flat_map(|f| self.face_edges(*f)).copied();
            sides.filter(|e| self.edge_faces(*e).filter(|f| faces.contains(f)).count() == 1).collect()
        };
        let [one, two] = <[Chain; 2]>::try_from(self.chains(&outline)?).ok()?;
        if one.closed != two.closed {
            return None;
        }
        // The one with more points goes along the other.
        let (few, many) = if one.points.len() <= two.points.len() { (one, two) } else { (two, one) };
        let mut few_points = few.points;
        let closed = few.closed;
        // A face that is there already runs the other way along the same edge.
        let stays = |a: u32, b: u32| self.corner_along(a, b).filter(|c| !faces.contains(&self.topology().corner_face[*c as usize]));
        if stays(few_points[0], few_points[1]).is_some() {
            few_points.reverse();
        }
        let mut many_points = self.line_up(&few_points, &many.points, closed);
        if stays(few_points[1], few_points[0]).is_none() && stays(many_points[1], many_points[0]).is_some() {
            for row in [&mut few_points, &mut many_points] {
                row.reverse();
                // A closed row still begins at the same point.
                row.rotate_right(usize::from(closed));
            }
        }

        let mut draft = Draft::new(self);
        faces.iter().for_each(|f| draft.remove_face(*f));
        let near = |a: u32, b: u32| self.corner_along(a, b).or_else(|| self.corner_along(b, a));
        let like = near(few_points[0], few_points[1]).map(|c| self.topology().corner_face[c as usize]);
        let from = like.map_or(Origin::New, Origin::Same);
        // Every step goes on along the longer row, and along the other one as often as it has edges.
        let (n, m) = (few_points.len() - usize::from(!closed), many_points.len() - usize::from(!closed));
        let pairs: Vec<(usize, usize)> = (0..=m).map(|j| ((2 * j * n + m) / (2 * m), j)).collect();
        let rows = cuts.min(MOST_CUTS) as usize + 1;
        let mut known: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        let mut line = |draft: &mut Draft, (i, j): (usize, usize)| {
            let (a, b) = (few_points[i % few_points.len()], many_points[j % many_points.len()]);
            known
                .entry((a, b))
                .or_insert_with(|| {
                    let between = (1..rows).map(|r| {
                        let t = r as f32 / rows as f32;
                        draft.add_point(self.point(a).lerp(self.point(b), t), Origin::Same(a).toward(&Origin::Same(b), t))
                    });
                    std::iter::once(a).chain(between.collect::<Vec<_>>()).chain([b]).collect()
                })
                .clone()
        };
        let mut made = vec![];
        for step in pairs.windows(2) {
            let (here, next) = (line(&mut draft, step[0]), line(&mut draft, step[1]));
            for r in 0..rows {
                let mut points = vec![here[r], next[r], next[r + 1], here[r + 1]];
                points.dedup();
                if points[0] == points[points.len() - 1] {
                    points.pop();
                }
                let corners = points.into_iter().map(|point| Corner { point, from: Origin::New }).collect();
                made.push(draft.add_face(corners, from.clone()));
            }
        }
        Some(draft.finish().choose_faces(made))
    }
    /// Turns the second row around and along so that it lies best beside the first.
    fn line_up(&self, first: &[u32], second: &[u32], closed: bool) -> Vec<u32> {
        let at = |row: &[u32], part: f32| {
            let count = if closed { row.len() } else { row.len() - 1 };
            let place = part * count as f32;
            let k = (place as usize).min(row.len() - 1);
            self.point(row[k]).lerp(self.point(row[(k + 1) % row.len()]), place - k as f32)
        };
        let middles = [first, second].map(|r| if closed { self.middle(r) } else { Vec3::ZERO });
        let mut best = (f32::INFINITY, second.to_vec());
        for turned in [false, true] {
            let mut row = second.to_vec();
            if turned {
                row.reverse();
            }
            for _ in 0..if closed { row.len() } else { 1 } {
                // Loops are compared as if they had one middle, or a loop to the side would always start at its near end.
                let apart = |k: usize| {
                    let part = k as f32 / first.len() as f32;
                    ((at(first, part) - middles[0]) - (at(&row, part) - middles[1])).length_squared()
                };
                let apart: f32 = (0..first.len()).map(apart).sum();
                if apart < best.0 {
                    best = (apart, row.clone());
                }
                row.rotate_left(1);
            }
        }
        best.1
    }

    /// Makes an edge of two points, or a face of more: along the chosen edges when they make one row, else around the
    /// middle of the points. None when there is nothing to make.
    pub fn fill(&self, points: &BTreeSet<u32>, edges: &BTreeSet<u32>) -> Option<Made> {
        let all: Vec<u32> = points.iter().copied().collect();
        let mut draft = Draft::new(self);
        if let [a, b] = all[..] {
            if self.edge_between(a, b).is_some() {
                return None;
            }
            draft.add_edge(a, b);
            return Some(draft.finish().choose_edges([(a, b)]));
        }
        let row = self.chains(edges).and_then(|c| <[Chain; 1]>::try_from(c).ok()).filter(|[c]| c.points.len() == all.len());
        let mut row = match row {
            Some([chain]) => chain.points,
            None => self.in_a_circle(&all)?,
        };
        let count = row.len();
        let along = |row: &[u32]| (0..count).filter(|k| self.corner_along(row[*k], row[(*k + 1) % count]).is_some()).count();
        // The other way than the faces beside it; alone, away from the middle of the mesh.
        let (same, other) = (along(&row), along(&row.iter().rev().copied().collect::<Vec<u32>>()));
        let middle = self.middle(&row);
        let looks: Vec3 = (0..count).map(|k| (self.point(row[k]) - middle).cross(self.point(row[(k + 1) % count]) - middle)).sum();
        let whole = self.points().iter().sum::<Vec3>() / self.points().len() as f32;
        if same > other || (same == other && looks.dot(middle - whole) < 0.0) {
            row.reverse();
        }
        let mut sorted = row.clone();
        sorted.sort_unstable();
        let is_there = |f: u32| {
            let mut face = self.face(f).to_vec();
            face.sort_unstable();
            face == sorted
        };
        if self.point_faces(row[0]).any(is_there) {
            return None;
        }
        // UVs and the material go on from a face beside it.
        let beside =
            (0..count).find_map(|k| self.corner_along(row[(k + 1) % count], row[k])).map(|c| self.topology().corner_face[c as usize]);
        let from = |p: u32| {
            let corner = beside.and_then(|f| self.corners(f).find(|c| self.corner_point(*c as u32) == p));
            corner.map_or_else(|| beside.map_or(Origin::New, |f| self.corner_at(f, self.point(p))), |c| Origin::Same(c as u32))
        };
        let corners = row.iter().map(|p| Corner { point: *p, from: from(*p) }).collect();
        let made = draft.add_face(corners, beside.map_or(Origin::New, Origin::Same));
        Some(draft.finish().choose_faces([made]))
    }
    /// Points in the order in which they lie around their middle. None for points in one line.
    fn in_a_circle(&self, points: &[u32]) -> Option<Vec<u32>> {
        let middle = self.middle(points);
        let to = |p: u32| self.point(p) - middle;
        let far = points.iter().copied().max_by(|a, b| to(*a).length_squared().total_cmp(&to(*b).length_squared()))?;
        let normal = points.iter().map(|p| to(far).cross(to(*p))).max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))?;
        let normal = normal.try_normalize()?;
        let across = to(far).normalize();
        let up = normal.cross(across);
        let mut out: Vec<(f32, u32)> = points.iter().map(|p| (to(*p).dot(up).atan2(to(*p).dot(across)), *p)).collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        (out.len() > 2).then(|| out.into_iter().map(|p| p.1).collect())
    }
}

/// The outline of a face as outlines that have each point once: where it comes back to a point, a part is cut off.
pub(in crate::gfx::gfx3d::mesh) fn without_repeats<C>(corners: Vec<C>, point: impl Fn(&C) -> u32) -> Vec<Vec<C>> {
    let (mut out, mut open): (Vec<Vec<C>>, Vec<C>) = (vec![], vec![]);
    for c in corners {
        if let Some(k) = open.iter().position(|o| point(o) == point(&c)) {
            out.push(open.split_off(k));
        }
        open.push(c);
    }
    out.push(open);
    out
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/edit/weld/tests.rs"]
mod tests;
