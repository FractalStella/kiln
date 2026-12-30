//! Tools that move corners on the sheet by what they belong to.
use super::{Mesh, Spots, bounds};
use crate::gfx::gfx3d::mesh::layers::PINNED;
use glam::Vec2;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Where corners line up, along one axis of the sheet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineUp {
    Low,
    Middle,
    High,
}

/// Puts corners in line. `axis`: 0 for one U, 1 for one V.
pub fn align(places: &mut [Vec2], corners: &BTreeSet<u32>, axis: usize, to: LineUp) {
    let Some((low, high)) = bounds(corners.iter().map(|c| places[*c as usize])) else { return };
    let at = match to {
        LineUp::Low => low,
        LineUp::Middle => (low + high) / 2.0,
        LineUp::High => high,
    };
    corners.iter().for_each(|c| places[*c as usize][axis] = at[axis]);
}

/// The turn, size and move that bring places nearest to where others are.
struct Fit {
    from: Vec2,
    to: Vec2,
    turn: Vec2,
}
impl Fit {
    fn new(pairs: &[(Vec2, Vec2)]) -> Option<Fit> {
        let count = pairs.len() as f32;
        let (from, to) = pairs.iter().fold((Vec2::ZERO, Vec2::ZERO), |a, p| (a.0 + p.0 / count, a.1 + p.1 / count));
        let size: f32 = pairs.iter().map(|p| (p.0 - from).length_squared()).sum();
        let turn: Vec2 = pairs.iter().map(|(a, b)| Vec2::new((*a - from).dot(*b - to), (*a - from).perp_dot(*b - to))).sum();
        (size > 1e-12).then(|| Fit { from, to, turn: turn / size })
    }
    fn place(&self, p: Vec2) -> Vec2 {
        self.to + self.turn.rotate(p - self.from)
    }
}

impl Mesh {
    /// Brings corners of one point together, in their middle.
    pub fn weld_uv(&self, places: &mut [Vec2], corners: &BTreeSet<u32>) {
        let mut at: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        corners.iter().for_each(|c| at.entry(self.corner_point(*c)).or_default().push(*c));
        for corners in at.values() {
            let middle = corners.iter().map(|c| places[*c as usize]).sum::<Vec2>() / corners.len() as f32;
            corners.iter().for_each(|c| places[*c as usize] = middle);
        }
    }
    /// Brings the islands on the other side of the chosen corners to the one that has most of these, turned and scaled to
    /// fit it. Answers how many came.
    pub fn stitch(&self, places: &mut [Vec2], corners: &BTreeSet<u32>) -> usize {
        let islands = self.uv_islands(places);
        let island_of: HashMap<u32, usize> = islands.iter().enumerate().flat_map(|(i, faces)| faces.iter().map(move |f| (*f, i))).collect();
        let home = |c: &u32| island_of[&self.topology().corner_face[*c as usize]];
        let mut chosen = vec![0; islands.len()];
        corners.iter().for_each(|c| chosen[home(c)] += 1);
        let Some(base) = (0..islands.len()).max_by_key(|i| (chosen[*i], std::cmp::Reverse(*i))) else { return 0 };
        let wanted: BTreeMap<u32, Vec2> =
            corners.iter().filter(|c| home(c) == base).map(|c| (self.corner_point(*c), places[*c as usize])).collect();
        let mut came = 0;
        for (_, island) in islands.iter().enumerate().filter(|(i, _)| *i != base) {
            let own: Vec<usize> = island.iter().flat_map(|f| self.corners(*f)).collect();
            let shared: Vec<(usize, Vec2)> = own.iter().filter_map(|c| Some((*c, *wanted.get(&self.corner_point(*c as u32))?))).collect();
            let pairs: Vec<(Vec2, Vec2)> = shared.iter().map(|(c, to)| (places[*c], *to)).collect();
            let Some(fit) = Fit::new(&pairs) else { continue };
            own.iter().for_each(|c| places[*c] = fit.place(places[*c]));
            shared.iter().for_each(|(c, to)| places[*c] = *to);
            came += 1;
        }
        came
    }
    /// Puts each row of chosen corners on the line between its two ends, as far apart as on the mesh. Answers how many
    /// rows there are; rings and branching rows are none.
    pub fn straighten(&self, places: &mut [Vec2], corners: &BTreeSet<u32>) -> usize {
        let spots = self.uv_spots(places);
        let mut links: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for c in corners {
            let (a, b) = (spots.of[*c as usize], self.next_corner(*c));
            if corners.contains(&b) {
                let b = spots.of[b as usize];
                links.entry(a).or_default().insert(b);
                links.entry(b).or_default().insert(a);
            }
        }
        let point = |spot: u32| self.point(self.corner_point(spots.corners[spot as usize][0]));
        let mut done: BTreeSet<u32> = BTreeSet::new();
        let mut rows = 0;
        for end in links.iter().filter(|(_, beside)| beside.len() == 1).map(|(spot, _)| *spot) {
            if !done.insert(end) {
                continue;
            }
            let mut row = vec![end];
            while let Some(next) = links[&row[row.len() - 1]].iter().copied().find(|n| !row.contains(n)) {
                row.push(next);
                if links[&next].len() != 2 {
                    break;
                }
            }
            let last = row[row.len() - 1];
            if links[&last].len() != 1 || row.len() < 3 {
                continue;
            }
            done.insert(last);
            let mut far = vec![0.0];
            row.windows(2).for_each(|w| far.push(far[far.len() - 1] + point(w[0]).distance(point(w[1]))));
            let whole = far[far.len() - 1].max(1e-9);
            let ends = [end, last].map(|s| places[spots.corners[s as usize][0] as usize]);
            for (spot, far) in row.iter().zip(far) {
                let at = ends[0].lerp(ends[1], far / whole);
                spots.corners[*spot as usize].iter().for_each(|c| places[*c as usize] = at);
            }
            rows += 1;
        }
        rows
    }
    /// Lets the chosen corners settle between their neighbours, so that the map stretches less. Borders and pins stay.
    pub fn relax_uv(&self, places: &mut [Vec2], corners: &BTreeSet<u32>, times: u32) {
        let spots = self.uv_spots(places);
        let Spots { of, corners: all } = &spots;
        let faces: BTreeSet<u32> = corners.iter().map(|c| self.topology().corner_face[*c as usize]).collect();
        // Every face around a spot counts, chosen or not.
        let faces: BTreeSet<u32> = self
            .corners_of(&faces)
            .iter()
            .flat_map(|c| &all[of[*c as usize] as usize])
            .map(|c| self.topology().corner_face[*c as usize])
            .collect();
        let mut links: BTreeMap<u32, BTreeMap<u32, f32>> = BTreeMap::new();
        let mut uses: HashMap<(u32, u32), u32> = HashMap::new();
        for face in &faces {
            for c in self.corners(*face) {
                let (a, b) = (of[c], of[self.next_corner(c as u32) as usize]);
                *uses.entry((a.min(b), a.max(b))).or_default() += 1;
            }
            for t in self.cut_face(*face) {
                for k in 0..3 {
                    let [c, x, y] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
                    let p = |c: u32| self.point(self.corner_point(c));
                    let (to_x, to_y) = (p(x) - p(c), p(y) - p(c));
                    let half = (to_x.angle_between(to_y) / 2.0).tan().clamp(0.0, 50.0);
                    for (other, way) in [(x, to_x), (y, to_y)] {
                        *links.entry(of[c as usize]).or_default().entry(of[other as usize]).or_default() += half / way.length().max(1e-6);
                    }
                }
            }
        }
        let border: BTreeSet<u32> = uses.iter().filter(|(_, n)| **n == 1).flat_map(|((a, b), _)| [*a, *b]).collect();
        let pinned = self.layer(PINNED, "");
        let is_free = |spot: &u32| {
            !border.contains(spot)
                && all[*spot as usize].iter().any(|c| corners.contains(c))
                && !all[*spot as usize].iter().any(|c| pinned.is_some_and(|p| p[*c as usize]))
        };
        let free: Vec<u32> = links.keys().copied().filter(is_free).collect();
        let mut at: Vec<Vec2> = all.iter().map(|c| places[c[0] as usize]).collect();
        for _ in 0..times {
            for spot in &free {
                let (sum, total) = links[spot]
                    .iter()
                    .filter(|l| l.1.is_finite())
                    .fold((Vec2::ZERO, 0.0), |s, (n, w)| (s.0 + at[*n as usize] * *w, s.1 + w));
                if total > 1e-9 {
                    at[*spot as usize] = sum / total;
                }
            }
        }
        free.iter().for_each(|spot| all[*spot as usize].iter().for_each(|c| places[*c as usize] = at[*spot as usize]));
    }
    /// Lays islands on top of each other, middle on middle: they share that part of the picture.
    pub fn stack(&self, places: &mut [Vec2], islands: &[Vec<u32>]) {
        let corners = |island: &Vec<u32>| island.iter().flat_map(|f| self.corners(*f)).collect::<Vec<_>>();
        let middle = |places: &[Vec2], corners: &[usize]| bounds(corners.iter().map(|c| places[*c])).map(|(a, b)| (a + b) / 2.0);
        let Some(to) = islands.first().and_then(|i| middle(places, &corners(i))) else { return };
        for corners in islands.iter().skip(1).map(corners) {
            let by = to - middle(places, &corners).unwrap_or(to);
            corners.into_iter().for_each(|c| places[c] += by);
        }
    }
}
