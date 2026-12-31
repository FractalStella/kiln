//! Who touches whom in a mesh, and what follows from it: loops, rings, borders and connected parts.
use super::Mesh;
use std::collections::HashSet;

/// For each number a list of numbers, in one block of memory.
#[derive(Clone, Debug)]
pub struct Rows {
    start: Vec<u32>,
    items: Vec<u32>,
}
impl Rows {
    fn new(count: usize, pairs: impl Iterator<Item = (u32, u32)> + Clone) -> Rows {
        let mut start = vec![0u32; count + 1];
        for (row, _) in pairs.clone() {
            start[row as usize + 1] += 1;
        }
        for i in 0..count {
            start[i + 1] += start[i];
        }
        let mut next = start.clone();
        let mut items = vec![0; start[count] as usize];
        for (row, item) in pairs {
            let at = &mut next[row as usize];
            items[*at as usize] = item;
            *at += 1;
        }
        Rows { start, items }
    }
    pub fn row(&self, i: u32) -> &[u32] {
        &self.items[self.start[i as usize] as usize..self.start[i as usize + 1] as usize]
    }
}

#[derive(Clone, Debug)]
pub struct Topology {
    /// The face of each corner.
    pub corner_face: Vec<u32>,
    pub point_edges: Rows,
    pub point_corners: Rows,
    /// The corners whose edge this is: one for each face that uses it.
    pub edge_corners: Rows,
}
impl Topology {
    /// The memory it takes.
    pub(super) fn bytes(&self) -> usize {
        let rows = [&self.point_edges, &self.point_corners, &self.edge_corners];
        let numbers = self.corner_face.len() + rows.iter().map(|r| r.start.len() + r.items.len()).sum::<usize>();
        numbers * size_of::<u32>()
    }
    pub(super) fn of(m: &Mesh) -> Topology {
        let corners = |of: &[u32]| (0u32..).zip(of.to_vec()).map(|(c, i)| (i, c)).collect::<Vec<_>>();
        Topology {
            corner_face: (0..m.face_count() as u32).flat_map(|f| m.corners(f).map(move |_| f)).collect(),
            point_edges: Rows::new(m.points.len(), (0u32..).zip(m.edges.iter()).flat_map(|(i, e)| [(e.0, i), (e.1, i)])),
            point_corners: Rows::new(m.points.len(), corners(&m.corner_point).into_iter()),
            edge_corners: Rows::new(m.edges.len(), corners(&m.corner_edge).into_iter()),
        }
    }
}

/// The corners at a point in order. Corner `i` lies between edge `i` and the one after it.
pub struct Fan {
    pub edges: Vec<u32>,
    pub corners: Vec<u32>,
    /// Whether the last corner is next to the first. An open fan has an edge more than corners.
    pub closed: bool,
}

impl Mesh {
    pub fn edge_between(&self, a: u32, b: u32) -> Option<u32> {
        let wanted = super::edge(a, b);
        self.topology().point_edges.row(a).iter().copied().find(|e| self.edges[*e as usize] == wanted)
    }
    /// The point at the other end of an edge.
    pub fn other_end(&self, edge: u32, point: u32) -> u32 {
        let (a, b) = self.edges[edge as usize];
        if a == point { b } else { a }
    }
    /// The points one edge away.
    pub fn neighbours(&self, point: u32) -> impl Iterator<Item = u32> + '_ {
        self.topology().point_edges.row(point).iter().map(move |e| self.other_end(*e, point))
    }
    pub fn edge_faces(&self, edge: u32) -> impl Iterator<Item = u32> + '_ {
        let t = self.topology();
        t.edge_corners.row(edge).iter().map(|c| t.corner_face[*c as usize])
    }
    pub fn point_faces(&self, point: u32) -> impl Iterator<Item = u32> + '_ {
        let t = self.topology();
        t.point_corners.row(point).iter().map(|c| t.corner_face[*c as usize])
    }
    /// Whether the surface ends at this edge.
    pub fn is_border(&self, edge: u32) -> bool {
        self.topology().edge_corners.row(edge).len() == 1
    }

    /// The faces around a point, one after the other. None when they do not make one fan: the surface touches itself
    /// there, or has nothing.
    pub fn fan(&self, point: u32) -> Option<Fan> {
        let t = self.topology();
        let corners = t.point_corners.row(point);
        let before = |c: u32| {
            let around = self.corners(t.corner_face[c as usize]);
            let last = around.end as u32 - 1;
            if c as usize == around.start { last } else { c - 1 }
        };
        // Each corner has an edge into the point and one out of it. The next corner comes in where this one goes out.
        let into = |c: u32| self.corner_edge(before(c));
        let after = |c: u32| corners.iter().copied().find(|n| into(*n) == self.corner_edge(c));
        let first = corners.iter().copied().find(|c| !corners.iter().any(|b| self.corner_edge(*b) == into(*c)));
        let start = first.or(corners.first().copied())?;
        let mut fan = Fan { edges: vec![into(start)], corners: vec![start], closed: false };
        while let Some(next) = after(fan.corners[fan.corners.len() - 1]) {
            if next == start {
                fan.closed = true;
                break;
            }
            if fan.corners.len() == corners.len() {
                return None;
            }
            fan.edges.push(into(next));
            fan.corners.push(next);
        }
        if !fan.closed {
            fan.edges.push(self.corner_edge(fan.corners[fan.corners.len() - 1]));
        }
        (fan.corners.len() == corners.len() && fan.edges.len() == t.point_edges.row(point).len()).then_some(fan)
    }

    /// The edges in line with this one: straight on where four edges meet, and along the border on a border.
    pub fn edge_loop(&self, edge: u32) -> Vec<u32> {
        let (a, b) = self.edges[edge as usize];
        let mut seen = HashSet::from([edge]);
        let mut out = vec![edge];
        for start in [b, a] {
            let (mut at, mut point) = (edge, start);
            while let Some(next) = self.straight_on(at, point) {
                if !seen.insert(next) {
                    break;
                }
                out.push(next);
                point = self.other_end(next, point);
                at = next;
            }
        }
        out
    }
    fn straight_on(&self, edge: u32, point: u32) -> Option<u32> {
        let around = self.topology().point_edges.row(point);
        let mut next = if self.is_border(edge) {
            around.iter().copied().filter(|e| *e != edge && self.is_border(*e)).collect::<Vec<_>>()
        } else if around.len() == 4 && around.iter().all(|e| self.topology().edge_corners.row(*e).len() == 2) {
            let beside: Vec<u32> = self.edge_faces(edge).collect();
            around.iter().copied().filter(|e| *e != edge && !self.edge_faces(*e).any(|f| beside.contains(&f))).collect()
        } else {
            return None;
        };
        // Two ways on, where borders cross at a point, is no line.
        if next.len() == 1 { next.pop() } else { None }
    }
    /// The edges side by side with this one, across four-sided faces: where a loop cut goes.
    pub fn edge_ring(&self, edge: u32) -> Vec<u32> {
        let mut seen = HashSet::from([edge]);
        let mut out = vec![edge];
        let mut next = 0;
        while let Some(&at) = out.get(next) {
            next += 1;
            for f in self.edge_faces(at) {
                let around = self.face_edges(f);
                let Some(k) = around.iter().position(|e| *e == at).filter(|_| around.len() == 4) else { continue };
                let across = around[(k + 2) % 4];
                if seen.insert(across) {
                    out.push(across);
                }
            }
        }
        out
    }
    /// The faces one after the other on both sides of an edge ring's edges: a loop of faces.
    pub fn face_loop(&self, edge: u32) -> Vec<u32> {
        let mut seen = HashSet::new();
        let ring = self.edge_ring(edge);
        ring.iter().flat_map(|e| self.edge_faces(*e)).filter(|f| self.face(*f).len() == 4 && seen.insert(*f)).collect()
    }
    /// Every point connected to these by edges, these included, in order.
    pub fn linked(&self, points: impl IntoIterator<Item = u32>) -> Vec<u32> {
        let mut inside = vec![false; self.points.len()];
        let mut open: Vec<u32> = points.into_iter().filter(|p| !std::mem::replace(&mut inside[*p as usize], true)).collect();
        while let Some(p) = open.pop() {
            open.extend(self.neighbours(p).filter(|n| !std::mem::replace(&mut inside[*n as usize], true)));
        }
        (0u32..).zip(inside).filter(|(_, is)| *is).map(|(p, _)| p).collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/topology/tests.rs"]
mod tests;
