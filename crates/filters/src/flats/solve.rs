//! Chooses a colour for every region: the cheapest choice overall, then no holes.
use super::cut::Net;
use super::graph::Graph;
use super::{BACKGROUND, NONE, Stop};

/// How many times every colour is offered again. It nearly always settles sooner.
const ROUNDS: usize = 4;
/// Openings with more room than this join two background places. A pocket is what is closed off from the outside.
const LEAK: f32 = 5.0;
/// A pocket is a hole in a shape when colour makes up at least this share of its border (by cost or by length), and it is
/// no wider than this share of the shape.
const SURROUNDED: f64 = 0.55;
const HOLE: f64 = 0.55;
/// With hardly anything but colour around it, a pocket may be nearly as wide as the shape and still be a hole.
const ENCLOSED: f64 = 0.99;
const WIDE_HOLE: f64 = 0.9;
/// Filling a hole can close off the next one: this many times over.
const HOLE_ROUNDS: usize = 3;

/// Two regions side by side: what it costs when only one is background, and when they are two colours.
struct Pair {
    a: usize,
    b: usize,
    out: f64,
    between: f64,
}

impl Pair {
    /// What it costs when the two have these colours.
    fn cost(&self, a: u8, b: u8) -> f64 {
        match (a, b) {
            _ if a == b => 0.0,
            (BACKGROUND, _) | (_, BACKGROUND) => self.out,
            _ => self.between,
        }
    }
}

/// What it costs region `r` to be `colour`: a stroke is an order.
fn cost_of(g: &Graph, r: usize, colour: u8) -> f64 {
    const NEVER: f64 = 1e7;
    match g.mark[r] {
        NONE if colour == BACKGROUND => g.as_background[r],
        NONE => g.as_colour[r],
        m if m == colour => 0.0,
        _ => NEVER,
    }
}

/// The colour of every region: 0 = background, 1.. = the colours of the strokes.
pub(super) fn choose(g: &Graph, stop: Stop) -> Option<Vec<u8>> {
    // The background never costs more than half a border between colours, so a sliver of it never pays between two.
    let borders = g.borders.iter().map(|b| Pair { a: b.a, b: b.b, out: b.cost_out, between: b.cost.min(2.0 * b.cost_out) });
    let pulls = g.pulls.iter().map(|(a, b, pull)| Pair { a: *a, b: *b, out: *pull, between: *pull });
    let pairs: Vec<Pair> = borders.chain(pulls).collect();
    let total = |chosen: &[u8]| {
        let alone: f64 = chosen.iter().enumerate().map(|(r, c)| cost_of(g, r, *c)).sum();
        alone + pairs.iter().map(|p| p.cost(chosen[p.a], chosen[p.b])).sum::<f64>()
    };
    let mut chosen: Vec<u8> = g.mark.iter().map(|m| if *m == NONE { BACKGROUND } else { *m }).collect();
    let mut least = total(&chosen);
    let mut net = Net::new(g.count, pairs.iter().map(|p| (p.a, p.b)));
    // Offer every colour in turn, then again only the colours that have lost or gained ground, or a neighbour of it,
    // since they were last offered: nothing changed for the others.
    let mut open = vec![true; g.colours + 1];
    for colour in (BACKGROUND..=g.colours as u8).cycle().take(ROUNDS * (g.colours + 1)) {
        if stop() {
            return None;
        }
        if !std::mem::take(&mut open[colour as usize]) {
            continue;
        }
        let next = offer(g, &mut net, &pairs, &chosen, colour);
        let cost = total(&next);
        if cost < least - 1e-6 {
            for p in pairs.iter().filter(|p| chosen[p.a] != next[p.a] || chosen[p.b] != next[p.b]) {
                [chosen[p.a], chosen[p.b], next[p.a], next[p.b]].iter().for_each(|c| open[*c as usize] = true);
            }
            open[colour as usize] = false;
            (chosen, least) = (next, cost);
        }
    }
    fill_holes(g, &mut chosen);
    Some(chosen)
}

/// The cheapest result when every region may keep its colour or take `colour` (alpha expansion: Boykov, Veksler and
/// Zabih, "Fast Approximate Energy Minimization via Graph Cuts", 2001).
fn offer(g: &Graph, net: &mut Net, pairs: &[Pair], chosen: &[u8], colour: u8) -> Vec<u8> {
    let keep: Vec<f64> = (0..g.count).map(|r| cost_of(g, r, chosen[r])).collect();
    let mut take: Vec<f64> = (0..g.count).map(|r| cost_of(g, r, colour)).collect();
    let mut widths = vec![];
    for p in pairs {
        let (a, b) = (chosen[p.a], chosen[p.b]);
        let (both_keep, a_keeps, b_keeps) = (p.cost(a, b), p.cost(a, colour), p.cost(colour, b));
        take[p.a] += b_keeps - both_keep;
        take[p.b] -= b_keeps;
        widths.push((a_keeps + b_keeps - both_keep).max(0.0));
    }
    let alone = keep.iter().zip(&take).flat_map(|(keep, take)| [take - keep.min(*take), keep - keep.min(*take)]);
    let kept = net.cut(widths.into_iter().chain(alone));
    kept.iter().zip(chosen).map(|(keeps, c)| if *keeps { *c } else { colour }).collect()
}

/// Background closed off by lines, with mostly colour around it, takes that colour. A background stroke in it keeps it.
fn fill_holes(g: &Graph, chosen: &mut [u8]) {
    let outside = g.count;
    for _ in 0..HOLE_ROUNDS {
        let place = background_places(g, chosen);
        // For each place, how much of its border each colour has: by cost and by length. 0 is the outside.
        let colours = g.colours + 1;
        let mut by_cost = vec![0.0; (g.count + 1) * colours];
        let mut by_length = by_cost.clone();
        for b in &g.borders {
            let (pa, pb) = (place[b.a], place[b.b]);
            // Two pockets side by side say nothing about each other.
            if pa == pb || (pa.is_some() && pb.is_some() && pa != place[outside] && pb != place[outside]) {
                continue;
            }
            for (p, other) in [(pa, b.b), (pb, b.a)] {
                if let Some(p) = p {
                    by_cost[p * colours + chosen[other] as usize] += b.cost;
                    by_length[p * colours + chosen[other] as usize] += b.length;
                }
            }
        }
        let mut widest = vec![0.0f32; g.count + 1];
        let mut kept = vec![false; g.count + 1];
        for r in 0..g.count {
            if let Some(p) = place[r] {
                widest[p] = widest[p].max(g.room[r]);
                kept[p] |= g.mark[r] == BACKGROUND;
            }
        }
        let fill: Vec<Option<u8>> = (0..=g.count)
            .map(|p| {
                let (cost, length) = (&by_cost[p * colours..][..colours], &by_length[p * colours..][..colours]);
                let (all_cost, all_length) = (cost.iter().sum::<f64>(), length.iter().sum::<f64>());
                if all_cost <= 0.0 || kept[p] || place[outside] == Some(p) {
                    return None;
                }
                let share = |c: usize| cost[c] / all_cost + length[c] / all_length;
                let best = (1..colours).max_by(|a, b| share(*a).total_cmp(&share(*b)))?;
                let around = (1.0 - cost[0] / all_cost).max(1.0 - length[0] / all_length);
                let most = if around > ENCLOSED { WIDE_HOLE } else { HOLE };
                (around > SURROUNDED && (widest[p] as f64) < most * g.shape[best]).then_some(best as u8)
            })
            .collect();
        let mut any = false;
        for r in 0..g.count {
            if let Some(c) = place[r].and_then(|p| fill[p]) {
                chosen[r] = c;
                any = true;
            }
        }
        if !any {
            break;
        }
    }
}

/// The background places, joined where there is an opening: the place of every region (`None` for a coloured one), and
/// last the place of the outside.
fn background_places(g: &Graph, chosen: &[u8]) -> Vec<Option<usize>> {
    let empty = |r: usize| r == g.count || chosen[r] == BACKGROUND;
    let mut near = vec![vec![]; g.count + 1];
    let openings = g.borders.iter().map(|b| (b.a, b.b, b.opening)).chain(g.rims.iter().map(|(r, d)| (*r, g.count, *d)));
    for (a, b, _) in openings.filter(|(a, b, d)| *d > LEAK && empty(*a) && empty(*b)) {
        near[a].push(b);
        near[b].push(a);
    }
    let mut place = vec![None; g.count + 1];
    for start in 0..=g.count {
        if !empty(start) || place[start].is_some() {
            continue;
        }
        place[start] = Some(start);
        let mut open = vec![start];
        while let Some(r) = open.pop() {
            for n in &near[r] {
                if place[*n].is_none() {
                    place[*n] = Some(start);
                    open.push(*n);
                }
            }
        }
    }
    place
}
