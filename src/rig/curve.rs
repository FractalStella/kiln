//! Animation curves: Bezier segments between keys (Blender-style handles), automatic smooth tangents and easing presets.
use super::{Ease, Hnd, Key};

/// Smooth ("auto") handles of key `i`: tangent from the neighbours, flat at extremes and at the ends. Returns (incoming, outgoing) offsets (seconds, value).
pub fn auto_handles(keys: &[Key], i: usize) -> ([f32; 2], [f32; 2]) {
    let k = &keys[i]; let prev = if i > 0 { keys.get(i - 1) } else { None }; let next = keys.get(i + 1);
    let m = match (prev, next) {
        (Some(p), Some(n)) if (k.v - p.v) * (n.v - k.v) > 0.0 && n.t > p.t => (n.v - p.v) / (n.t - p.t),
        _ => 0.0,
    };
    let hl = prev.map_or([0.0; 2], |p| { let d = (k.t - p.t) / 3.0; [-d, -m * d] });
    let hr = next.map_or([0.0; 2], |n| { let d = (n.t - k.t) / 3.0; [d, m * d] });
    (hl, hr)
}
/// Effective handles of key `i` (auto-computed or the stored free ones), x already clamped into the neighbouring segments.
pub fn handles(keys: &[Key], i: usize) -> ([f32; 2], [f32; 2]) {
    let k = &keys[i]; let (mut hl, mut hr) = if k.ht == Hnd::Auto { auto_handles(keys, i) } else { (k.hl, k.hr) };
    let dp = if i > 0 { k.t - keys[i - 1].t } else { 0.0 }; let dn = keys.get(i + 1).map_or(0.0, |n| n.t - k.t);
    hl[0] = hl[0].clamp(-dp, 0.0); hr[0] = hr[0].clamp(0.0, dn); (hl, hr)
}
/// Value at time `t` of the Bezier segment from key `i` to key `i + 1`.
pub fn bezier_seg(keys: &[Key], i: usize, t: f32) -> f32 {
    let (a, b) = (&keys[i], &keys[i + 1]); let dt = b.t - a.t; if dt <= 1e-9 { return b.v; }
    let (_, hr) = handles(keys, i); let (hl, _) = handles(keys, i + 1);
    let (x1, x2) = (a.t + hr[0], b.t + hl[0]); let (y1, y2) = (a.v + hr[1], b.v + hl[1]);
    let bx = |s: f32| { let u = 1.0 - s; u * u * u * a.t + 3.0 * u * u * s * x1 + 3.0 * u * s * s * x2 + s * s * s * b.t };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..28 { let mid = 0.5 * (lo + hi); if bx(mid) < t { lo = mid } else { hi = mid } }
    let s = 0.5 * (lo + hi); let u = 1.0 - s;
    u * u * u * a.v + 3.0 * u * u * s * y1 + 3.0 * u * s * s * y2 + s * s * s * b.v
}
/// Reverse a segment's easing (for mirrored / ping-pong copies).
pub fn reverse_ease(e: Ease) -> Ease { match e { Ease::In => Ease::Out, Ease::Out => Ease::In, o => o } }

/// CSS-style normalised cubic-bezier presets: (x1, y1, x2, y2).
pub const PRESETS: &[(&str, [f32; 4])] = &[
    ("Ease in", [0.42, 0.0, 1.0, 1.0]), ("Ease out", [0.0, 0.0, 0.58, 1.0]), ("Ease in-out", [0.42, 0.0, 0.58, 1.0]), ("Back (overshoot)", [0.34, 1.56, 0.64, 1.0]),
];
/// Apply a normalised cubic-bezier to the segment leaving key `i` (both end keys become Free Bezier keys).
pub fn apply_cubic(keys: &mut [Key], i: usize, c: [f32; 4]) {
    if i + 1 >= keys.len() { return; }
    let (dt, dv) = (keys[i + 1].t - keys[i].t, keys[i + 1].v - keys[i].v);
    let (_, hr0) = handles(keys, i); let (hl1, _) = handles(keys, i + 1); let _ = (hr0, hl1);
    let cur_hl = handles(keys, i).0; let cur_hr1 = handles(keys, i + 1).1;
    keys[i].e = Ease::Bezier; keys[i].ht = Hnd::Free; keys[i].hl = cur_hl; keys[i].hr = [c[0] * dt, c[1] * dv];
    keys[i + 1].ht = Hnd::Free; keys[i + 1].hr = cur_hr1; keys[i + 1].hl = [(c[2] - 1.0) * dt, (c[3] - 1.0) * dv];
    if keys[i + 1].e != Ease::Bezier { keys[i + 1].hr = [0.0; 2]; }
}
/// Bouncing / elastic motion is not a single cubic: replace the segment leaving key `i` by extra smooth keys sampling the motion. Returns the number of keys added.
pub fn apply_motion(keys: &mut Vec<Key>, i: usize, bounce: bool) -> usize {
    if i + 1 >= keys.len() { return 0; }
    let (a, b) = (keys[i].clone(), keys[i + 1].clone()); let dt = b.t - a.t; if dt < 0.05 { return 0; }
    let f = |u: f32| -> f32 { if bounce { bounce_out(u) } else { elastic_out(u) } };
    let n = if bounce { 14 } else { 16 }; let mut add = vec![];
    for k in 1..n { let u = k as f32 / n as f32; add.push(Key { t: a.t + dt * u, v: a.v + (b.v - a.v) * f(u), e: Ease::Bezier, hl: [0.0; 2], hr: [0.0; 2], ht: Hnd::Auto }); }
    keys[i].e = Ease::Bezier; keys[i].ht = Hnd::Auto;
    let at = i + 1; for (j, k) in add.iter().enumerate() { keys.insert(at + j, k.clone()); }
    // the original end key keeps its own handles; its incoming handle follows the last sample
    n - 1
}
pub fn bounce_out(x: f32) -> f32 {
    let (n1, d1) = (7.5625, 2.75);
    if x < 1.0 / d1 { n1 * x * x } else if x < 2.0 / d1 { let x = x - 1.5 / d1; n1 * x * x + 0.75 } else if x < 2.5 / d1 { let x = x - 2.25 / d1; n1 * x * x + 0.9375 } else { let x = x - 2.625 / d1; n1 * x * x + 0.984375 }
}
pub fn elastic_out(x: f32) -> f32 { if x <= 0.0 { 0.0 } else if x >= 1.0 { 1.0 } else { 2f32.powf(-10.0 * x) * ((x * 10.0 - 0.75) * (std::f32::consts::TAU / 3.0)).sin() + 1.0 } }

#[cfg(test)]
mod tests {
    use super::*; use crate::rig::*;
    fn ks() -> Vec<Key> { vec![Key::new(0.0, 0.0, Ease::Bezier), Key::new(1.0, 10.0, Ease::Bezier), Key::new(2.0, 0.0, Ease::Bezier)] }
    #[test] fn auto_is_flat_at_extremes_and_hits_keys() {
        let k = ks(); assert!((sample_keys(&k, 1.0, 0.0) - 10.0).abs() < 1e-3); assert!((sample_keys(&k, 0.0, 0.0)).abs() < 1e-3);
        let (hl, hr) = auto_handles(&k, 1); assert!(hl[1].abs() < 1e-6 && hr[1].abs() < 1e-6, "peak must be flat: {hl:?} {hr:?}");
        let mid = sample_keys(&k, 0.5, 0.0); assert!(mid > 0.0 && mid < 10.0);
    }
    #[test] fn monotone_data_stays_monotone() {
        let k = vec![Key::new(0.0, 0.0, Ease::Bezier), Key::new(1.0, 1.0, Ease::Bezier), Key::new(2.0, 5.0, Ease::Bezier)];
        let mut last = -1.0; for i in 0..=200 { let v = sample_keys(&k, i as f32 / 100.0, 0.0); assert!(v >= last - 1e-4); last = v; }
    }
    #[test] fn free_handles_overshoot_and_old_keys_deserialize() {
        let mut k = vec![Key::new(0.0, 0.0, Ease::Bezier), Key::new(1.0, 1.0, Ease::Linear)]; apply_cubic(&mut k, 0, [0.34, 1.56, 0.64, 1.0]);
        let m = (0..=100).map(|i| sample_keys(&k, i as f32 / 100.0, 0.0)).fold(0.0f32, f32::max); assert!(m > 1.02, "back preset should overshoot, max {m}");
        let old: Key = serde_json::from_str(r#"{"t":0.5,"v":2.0,"e":"Smooth"}"#).unwrap(); assert_eq!(old.e, Ease::Smooth); assert_eq!(old.ht, Hnd::Auto);
    }
    #[test] fn bounce_and_elastic_end_on_target() {
        for b in [true, false] { let mut k = vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(1.0, 1.0, Ease::Linear)]; let n = apply_motion(&mut k, 0, b); assert!(n > 5);
            assert!((sample_keys(&k, 1.0, 0.0) - 1.0).abs() < 1e-4); assert!(k.windows(2).all(|w| w[0].t < w[1].t)); }
    }
    #[test] fn linear_bezier_equals_linear_when_handles_on_chord() {
        let mut k = vec![Key::new(0.0, 0.0, Ease::Bezier), Key::new(1.0, 3.0, Ease::Linear)]; k[0].ht = Hnd::Free; k[0].hr = [1.0 / 3.0, 1.0]; k[1].ht = Hnd::Free; k[1].hl = [-1.0 / 3.0, -1.0];
        for i in 0..=10 { let t = i as f32 / 10.0; assert!((sample_keys(&k, t, 0.0) - 3.0 * t).abs() < 1e-3); }
    }
}
