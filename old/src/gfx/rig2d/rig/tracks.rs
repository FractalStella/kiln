// Keys that follow when what they move gets another place or parent.
use super::*;

/// Moves a node's keys into another parent's space: `m` takes a point of the old space to the new one, `base` is where
/// the node rests. (A bone's keys: `keys_to_parent`.)
pub fn rebase_track(tr: &mut Track, m: &Aff, base: &Xf) {
    if !tr.animates_trs() {
        return;
    }
    // Only another origin: the rest of the keys stay as they are, and nothing gets keys it did not have.
    if m[..4].iter().zip(&IDENT[..4]).all(|(a, b)| (a - b).abs() < 1e-6) {
        shift_position(tr, [m[4], m[5]]);
        return;
    }
    let mut times: Vec<f32> = tr.x.iter().chain(&tr.y).chain(&tr.rot).chain(&tr.sx).chain(&tr.sy).map(|k| k.t).collect();
    times.sort_by(|a, b| a.total_cmp(b));
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    // All read before any is written: a channel without keys gets its first one here.
    let was: Vec<Xf> = times
        .iter()
        .map(|t| Xf {
            x: sample_keys(&tr.x, *t, base.x),
            y: sample_keys(&tr.y, *t, base.y),
            rot: sample_keys(&tr.rot, *t, base.rot),
            sx: sample_keys(&tr.sx, *t, base.sx),
            sy: sample_keys(&tr.sy, *t, base.sy),
            ..*base
        })
        .collect();
    for (t, xf) in times.into_iter().zip(was) {
        let d = decompose(&mul(m, &trs(xf.x, xf.y, xf.rot, xf.sx, xf.sy)));
        // The angle nearest to the old one, so that whole turns stay.
        let turn = (d.rot - xf.rot + 540.0).rem_euclid(360.0) - 180.0;
        set_key(&mut tr.x, t, d.x);
        set_key(&mut tr.y, t, d.y);
        set_key(&mut tr.rot, t, xf.rot + turn);
        set_key(&mut tr.sx, t, d.sx);
        set_key(&mut tr.sy, t, d.sy);
    }
}

/// Moves a bone's keys into another parent's space: `m` takes a point of the old space to the new one, `base` is where
/// it rests, and `turn` is what the change adds to its angle. (A node's keys: `rebase_track`, which also
/// mirrors.)
pub fn keys_to_parent(tr: &mut Track, m: &Aff, base: V2, turn: f32) {
    if !tr.x.is_empty() || !tr.y.is_empty() {
        let mut times: Vec<f32> = tr.x.iter().chain(tr.y.iter()).map(|k| k.t).collect();
        times.sort_by(|p, q| p.total_cmp(q));
        times.dedup_by(|p, q| (*p - *q).abs() < 1e-4);
        let points: Vec<(f32, V2)> =
            times.iter().map(|t| (*t, apply(m, sample_keys(&tr.x, *t, base[0]), sample_keys(&tr.y, *t, base[1])))).collect();
        for (t, p) in points {
            set_key(&mut tr.x, t, p[0]);
            set_key(&mut tr.y, t, p[1]);
        }
    }
    for k in &mut tr.rot {
        k.v += turn;
    }
}

/// Shifts a node's or bone's position keys.
pub fn shift_position(tr: &mut Track, by: V2) {
    for k in &mut tr.x {
        k.v += by[0];
    }
    for k in &mut tr.y {
        k.v += by[1];
    }
}
