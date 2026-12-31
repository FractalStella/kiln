//! Taking edges and points away while the surface stays: the faces around them become one.
use crate::gfx::gfx3d::mesh::{
    Mesh,
    choice::{Choice, Element, Join},
    draft::{Corner, Draft, Made, Origin},
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

impl Mesh {
    /// Joins the faces on both sides of each of these edges. Their ends go too when only two
    /// edges are left on them. The faces that were joined are chosen.
    pub fn dissolve_edges(&self, chosen: &BTreeSet<u32>) -> Made {
        let between = chosen.iter().filter(|e| self.edge_faces(**e).count() == 2);
        let ends = between.map(|e| self.edges()[*e as usize]).flat_map(|e| [e.0, e.1]).collect();
        self.dissolve(chosen, &ends)
    }
    /// Joins faces side by side into one.
    pub fn dissolve_faces(&self, chosen: &BTreeSet<u32>) -> Made {
        let edges = chosen.iter().flat_map(|f| self.face_edges(*f)).copied();
        let inside = edges.filter(|e| self.edge_faces(*e).filter(|f| chosen.contains(f)).count() == 2).collect();
        self.dissolve_edges(&inside)
    }
    /// Takes points away and joins the faces around each; on a border or a line, the edges on both sides become one.
    pub fn dissolve_points(&self, chosen: &BTreeSet<u32>) -> Made {
        let edges = chosen.iter().flat_map(|p| self.topology().point_edges.row(*p)).copied().collect();
        self.dissolve(&edges, chosen)
    }
    fn dissolve(&self, edges: &BTreeSet<u32>, points: &BTreeSet<u32>) -> Made {
        // Faces that belong together, by the first of them.
        let mut first: BTreeMap<u32, u32> = BTreeMap::new();
        fn find(first: &BTreeMap<u32, u32>, mut f: u32) -> u32 {
            while let Some(&up) = first.get(&f).filter(|up| **up != f) {
                f = up;
            }
            f
        }
        for &e in edges {
            let [a, b] = self.edge_faces(e).collect::<Vec<u32>>()[..] else { continue };
            let (a, b) = (find(&first, a), find(&first, b));
            first.insert(a.max(b), a.min(b));
            first.insert(a.min(b), a.min(b));
        }
        let mut groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &f in first.keys() {
            groups.entry(find(&first, f)).or_default().push(f);
        }
        let mut draft = Draft::new(self);
        let mut made = vec![];
        for (kept, faces) in groups {
            let Some(outline) = self.outline(&faces) else { continue };
            faces.iter().for_each(|f| draft.remove_face(*f));
            draft.set_face(kept, outline);
            made.push(kept);
        }
        self.drop_points(&mut draft, points);
        draft.finish().choose_faces(made)
    }
    /// The corners around a group of faces. None when it has a hole or touches itself, which one face cannot have.
    fn outline(&self, faces: &[u32]) -> Option<Vec<Corner>> {
        let inside: HashSet<u32> = faces.iter().copied().collect();
        let mut next: BTreeMap<u32, u32> = BTreeMap::new();
        for c in faces.iter().flat_map(|f| self.corners(*f)).map(|c| c as u32) {
            let on_rim = self.edge_faces(self.corner_edge(c)).filter(|f| inside.contains(f)).count() == 1;
            if on_rim && next.insert(self.corner_point(c), c).is_some() {
                return None;
            }
        }
        let start = *next.keys().next()?;
        let mut out = vec![];
        let mut at = start;
        loop {
            let c = *next.get(&at)?;
            out.push(Corner { point: at, from: Origin::Same(c) });
            at = self.other_end(self.corner_edge(c), at);
            if at == start {
                break;
            }
            if out.len() > next.len() {
                return None;
            }
        }
        (out.len() == next.len()).then_some(out)
    }
    /// Takes points out that have only two edges left.
    fn drop_points(&self, draft: &mut Draft, points: &BTreeSet<u32>) {
        let around: BTreeSet<u32> = points.iter().flat_map(|p| self.point_faces(*p)).collect();
        let mut neighbours: HashMap<u32, BTreeSet<u32>> = HashMap::new();
        for &f in &around {
            let corners = draft.face(f);
            for (k, c) in corners.iter().enumerate() {
                let (before, after) = (corners[(k + corners.len() - 1) % corners.len()].point, corners[(k + 1) % corners.len()].point);
                neighbours.entry(c.point).or_default().extend([before, after]);
            }
        }
        // The same for edges without a face, each with the old edge it is like.
        let mut wires: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
        for (e, &(a, b)) in (0u32..).zip(self.edges()).filter(|(e, _)| self.topology().edge_corners.row(*e).is_empty()) {
            wires.entry(a).or_default().push((b, e));
            wires.entry(b).or_default().push((a, e));
        }
        for &p in points {
            if let Some(&[(a, like), (b, _)]) = wires.get(&p).map(Vec::as_slice) {
                let is_joined = wires[&a].iter().any(|n| n.0 == b);
                if self.point_faces(p).next().is_none() && !is_joined {
                    for (here, other) in [(a, b), (b, a)] {
                        draft.remove_loose_edge(here, p);
                        for n in wires.get_mut(&here).into_iter().flatten().filter(|n| n.0 == p) {
                            *n = (other, like);
                        }
                    }
                    draft.add_edge(a, b);
                    draft.edge_like(a, b, like);
                    draft.remove_point(p);
                }
                continue;
            }
            let Some(ends) = neighbours.get(&p).filter(|n| n.len() == 2 && !wires.contains_key(&p)).cloned() else { continue };
            let holding: Vec<u32> = around.iter().copied().filter(|f| draft.face(*f).iter().any(|c| c.point == p)).collect();
            if holding.iter().any(|f| draft.face(*f).len() < 4) {
                continue;
            }
            for f in holding {
                let mut corners = draft.face(f);
                corners.retain(|c| c.point != p);
                draft.set_face(f, corners);
            }
            let [a, b] = [0, 1].map(|k| ends.iter().nth(k).copied().unwrap_or(p));
            for (here, other) in [(a, b), (b, a)] {
                // The next point on the line may go too: it now has the one behind this as its neighbour.
                if let Some(n) = neighbours.get_mut(&here) {
                    n.remove(&p);
                    n.insert(other);
                }
            }
            if let Some(like) = self.topology().point_edges.row(p).iter().find(|e| ends.contains(&self.other_end(**e, p))) {
                draft.edge_like(a, b, *like);
            }
        }
    }

    /// Joins pairs of triangles into four-sided faces, the best pairs first. `flat` is how far the two may be bent, in
    /// radians.
    pub fn triangles_to_quads(&self, chosen: &BTreeSet<u32>, flat: f32) -> Made {
        let edges: BTreeSet<u32> = chosen.iter().filter(|f| self.face(**f).len() == 3).flat_map(|f| self.face_edges(*f)).copied().collect();
        let mut pairs: Vec<(f32, u32, [u32; 2])> = vec![];
        for e in edges {
            let [f, g] = self.edge_faces(e).collect::<Vec<u32>>()[..] else { continue };
            let fits = [f, g].iter().all(|f| chosen.contains(f) && self.face(*f).len() == 3);
            if !fits || self.face_normal(f).angle_between(self.face_normal(g)) > flat {
                continue;
            }
            let Some(corners) = self.outline(&[f, g]) else { continue };
            // How far the worst corner is from a right angle. Straight and hollow ones make no good face.
            let count = corners.len();
            let normal = self.face_normal(f) + self.face_normal(g);
            let worst = (0..count).map(|k| {
                let at = |k: usize| self.point(corners[k % count].point);
                let (next, before) = ((at(k + 1) - at(k)).normalize_or_zero(), (at(k + count - 1) - at(k)).normalize_or_zero());
                if next.cross(before).dot(normal) <= 0.0 { f32::INFINITY } else { next.dot(before).abs() }
            });
            let worst = worst.fold(0.0, f32::max);
            if count == 4 && worst < CROOKED {
                pairs.push((worst, e, [f, g]));
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut used: HashSet<u32> = HashSet::new();
        let good = pairs.into_iter().filter(|(_, _, f)| !f.iter().any(|f| used.contains(f)) && used.insert(f[0]) && used.insert(f[1]));
        let edges: BTreeSet<u32> = good.map(|p| p.1).collect();
        let Made { done, choice } = self.dissolve(&edges, &BTreeSet::new());
        // Faces that found no partner stay chosen.
        let mut all = Choice::new(Element::Face, chosen.iter().copied()).follow(self, &done);
        all.join(choice.pieces().iter().copied(), Join::Add);
        Made { done, choice: all }
    }
}
/// The cosine of the sharpest or bluntest corner that a face made of two triangles may have.
const CROOKED: f32 = 0.94;

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/edit/dissolve/tests.rs"]
mod tests;
