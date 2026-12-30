//! Many equations with few unknowns each, as near to right as can be: least squares, solved directly. Slow ways that come
//! nearer step by step need thousands of steps for a surface with many points.
use rayon::prelude::*;

/// Parts of the unknowns this small are not split any further.
const SMALL: usize = 48;
/// Holds unknowns in place that no equation says anything about, as a share of the largest weight.
const LOOSE: f64 = 1e-13;

/// One equation: some unknowns, and what each is multiplied by.
pub struct Row {
    pub at: [usize; 6],
    pub by: [f64; 6],
    pub len: usize,
}
impl Row {
    pub fn dot(&self, x: &[f64]) -> f64 {
        (0..self.len).map(|k| self.by[k] * x[self.at[k]]).sum()
    }
}

/// The equations, made ready so that they can be solved for one set of answers after another.
pub struct Solver {
    rows: Vec<Row>,
    /// The unknown at each place of the order that they are solved in.
    order: Vec<usize>,
    diagonal: Vec<f64>,
    /// Below the diagonal, column by column.
    start: Vec<usize>,
    at: Vec<u32>,
    by: Vec<f64>,
}
impl Solver {
    /// `block`: unknowns that belong together, such as the two of a place, stand side by side in groups of this many.
    pub fn new(rows: Vec<Row>, unknowns: usize, block: usize) -> Solver {
        let order: Vec<usize> = spread(&beside(&rows, unknowns, block)).into_iter().flat_map(|b| b * block..(b + 1) * block).collect();
        let mut place = vec![0; unknowns];
        order.iter().enumerate().for_each(|(i, of)| place[*of] = i);

        // The upper half of the rows times themselves, column by column.
        let mut cells: Vec<(u32, u32, f64)> = Vec::with_capacity(rows.len() * 21 + unknowns);
        for row in &rows {
            for i in 0..row.len {
                for k in 0..=i {
                    let (a, b) = (place[row.at[i]] as u32, place[row.at[k]] as u32);
                    cells.push((a.max(b), a.min(b), row.by[i] * row.by[k]));
                }
            }
        }
        let most = cells.iter().filter(|c| c.0 == c.1).map(|c| c.2).fold(0.0, f64::max).max(f64::MIN_POSITIVE);
        cells.extend((0..unknowns as u32).map(|i| (i, i, most * LOOSE)));
        cells.par_sort_unstable_by_key(|c| (c.0, c.1));
        cells.dedup_by(|new, sum| {
            let is_same = (new.0, new.1) == (sum.0, sum.1);
            if is_same {
                sum.2 += new.2;
            }
            is_same
        });
        let columns: Vec<&[(u32, u32, f64)]> = cells.chunk_by(|a, b| a.0 == b.0).collect();
        Solver::split(rows, order, &columns)
    }
    /// Splits the matrix into a triangle, a diagonal and the same triangle, one row after the other.
    fn split(rows: Vec<Row>, order: Vec<usize>, columns: &[&[(u32, u32, f64)]]) -> Solver {
        const NONE: usize = usize::MAX;
        let n = order.len();
        // Which column each one passes its entries on to, and how many entries each gets.
        let (mut parent, mut seen, mut count) = (vec![NONE; n], vec![NONE; n], vec![0; n]);
        for (k, column) in columns.iter().enumerate() {
            seen[k] = k;
            for (_, i, _) in *column {
                let mut i = *i as usize;
                while seen[i] != k {
                    if parent[i] == NONE {
                        parent[i] = k;
                    }
                    count[i] += 1;
                    seen[i] = k;
                    i = parent[i];
                }
            }
        }
        let mut start = vec![0; n + 1];
        (0..n).for_each(|i| start[i + 1] = start[i] + count[i]);
        let (mut at, mut by) = (vec![0u32; start[n]], vec![0.0; start[n]]);
        let mut end: Vec<usize> = start[..n].to_vec();
        let (mut diagonal, mut sums, mut path, mut stack) = (vec![0.0; n], vec![0.0; n], vec![0; n], vec![]);
        seen.fill(NONE);
        for (k, column) in columns.iter().enumerate() {
            seen[k] = k;
            // The columns that this row has entries in, in an order in which each comes after those it takes from.
            let mut top = n;
            for (_, i, value) in *column {
                let mut i = *i as usize;
                sums[i] += value;
                while seen[i] != k {
                    stack.push(i);
                    seen[i] = k;
                    i = parent[i];
                }
                while let Some(i) = stack.pop() {
                    top -= 1;
                    path[top] = i;
                }
            }
            let mut own = std::mem::take(&mut sums[k]);
            for &i in &path[top..] {
                let sum = std::mem::take(&mut sums[i]);
                let range = start[i]..end[i];
                for (j, value) in at[range.clone()].iter().zip(&by[range]) {
                    sums[*j as usize] -= value * sum;
                }
                let value = sum / diagonal[i];
                own -= value * sum;
                (at[end[i]], by[end[i]]) = (k as u32, value);
                end[i] += 1;
            }
            diagonal[k] = own.max(f64::MIN_POSITIVE);
        }
        Solver { rows, order, diagonal, start, at, by }
    }
    /// Moves `x` to where the equations come as near to `answers` as can be. What none of them mentions stays.
    pub fn solve(&self, answers: &[f64], x: &mut [f64]) {
        let mut sums = vec![0.0; x.len()];
        for (row, answer) in self.rows.iter().zip(answers) {
            let left = answer - row.dot(x);
            (0..row.len).for_each(|k| sums[row.at[k]] += row.by[k] * left);
        }
        let mut step: Vec<f64> = self.order.iter().map(|i| sums[*i]).collect();
        let column = |i: usize| {
            let range = self.start[i]..self.start[i + 1];
            self.at[range.clone()].iter().map(|j| *j as usize).zip(&self.by[range])
        };
        for i in 0..step.len() {
            let own = step[i];
            column(i).for_each(|(j, by)| step[j] -= by * own);
        }
        step.iter_mut().zip(&self.diagonal).for_each(|(s, d)| *s /= d);
        for i in (0..step.len()).rev() {
            step[i] -= column(i).map(|(j, by)| by * step[j]).sum::<f64>();
        }
        self.order.iter().zip(step).for_each(|(i, s)| x[*i] += s);
    }
}

/// The blocks of unknowns that share an equation with each block.
fn beside(rows: &[Row], unknowns: usize, block: usize) -> Vec<Vec<u32>> {
    let mut beside = vec![vec![]; unknowns / block];
    for row in rows {
        let blocks = || row.at[..row.len].iter().map(|i| i / block);
        for a in blocks() {
            beside[a].extend(blocks().filter(|b| *b != a).map(|b| b as u32));
        }
    }
    beside.par_iter_mut().for_each(|all| {
        all.sort_unstable();
        all.dedup();
    });
    beside
}
/// An order that keeps the split matrix small: cuts everything in two along a short line, over and over, and takes the
/// line after both halves.
fn spread(beside: &[Vec<u32>]) -> Vec<usize> {
    const NOWHERE: u32 = u32::MAX;
    /// Everything of `part` that hangs together with `from`, in rings around it.
    fn rings(beside: &[Vec<u32>], part: &mut [u32], now: u32, from: usize) -> Vec<Vec<usize>> {
        // Each is taken out of its part when it is reached, and put back by the caller.
        let mut rings = vec![vec![from]];
        part[from] = NOWHERE;
        loop {
            let mut next = vec![];
            for i in rings.last().into_iter().flatten() {
                for j in &beside[*i] {
                    if part[*j as usize] == now {
                        part[*j as usize] = NOWHERE;
                        next.push(*j as usize);
                    }
                }
            }
            if next.is_empty() {
                return rings;
            }
            rings.push(next);
        }
    }
    let mut part = vec![0; beside.len()];
    let mut parts = 1;
    // Filled from the end: a line stands behind all that it cuts apart.
    let mut order = Vec::with_capacity(beside.len());
    let mut waiting: Vec<Vec<usize>> = vec![(0..beside.len()).collect()];
    while let Some(all) = waiting.pop() {
        let Some(&first) = all.first() else { continue };
        let now = part[first];
        if all.len() <= SMALL {
            order.extend(all);
            continue;
        }
        // From a far end the rings are short.
        let mut from = first;
        let mut found = vec![];
        for _ in 0..3 {
            found = rings(beside, &mut part, now, from);
            found.iter().flatten().for_each(|i| part[*i] = now);
            from = found.last().map_or(first, |ring| ring[0]);
        }
        let reached: usize = found.iter().map(Vec::len).sum();
        if reached < all.len() {
            found.iter().flatten().for_each(|i| part[*i] = parts);
            waiting.push(all.into_iter().filter(|i| part[*i] == now).collect());
            waiting.push(found.into_iter().flatten().collect());
            parts += 1;
            continue;
        }
        // The shortest ring with a fair share on either side.
        let mut before = 0;
        let mut best = None;
        for (i, ring) in found.iter().enumerate() {
            let is_fair = before * 10 >= all.len() * 3 && (before + ring.len()) * 10 <= all.len() * 7;
            if is_fair && best.is_none_or(|(_, len)| ring.len() < len) {
                best = Some((i, ring.len()));
            }
            before += ring.len();
        }
        let Some((cut, _)) = best else {
            order.extend(all);
            continue;
        };
        order.extend(&found[cut]);
        found[cut].iter().for_each(|i| part[*i] = NOWHERE);
        let far = found.split_off(cut + 1);
        far.iter().flatten().for_each(|i| part[*i] = parts);
        parts += 1;
        found.pop();
        waiting.extend([found, far].map(|half| half.into_iter().flatten().collect()));
    }
    order.reverse();
    order
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/gfx3d/solve/tests.rs"]
mod tests;
