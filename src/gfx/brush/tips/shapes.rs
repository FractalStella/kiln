//! The tips and grains drawn for the brush packs (`packs`), each worked out from noise and simple shapes. A tip made to
//! follow the line runs along x: what is spread over y becomes the streaks of the stroke.
use super::{fbm, hash, vnoise};
use std::f32::consts::{PI, TAU};

/// 1 inside a shape whose edge is at `d` 1, fading over the last `w` before it.
fn edge(d: f32, w: f32) -> f32 {
    ((1.0 - d) / w).clamp(0.0, 1.0)
}
/// 1 on a line `half` wide each side, fading over `soft` more; `d` is the distance from its middle.
fn line(d: f32, half: f32, soft: f32) -> f32 {
    (1.0 - (d.abs() - half) / soft).clamp(0.0, 1.0)
}
/// `n` places spread over the tip at random: number, x, y (each -`spread` to `spread`), and a random number for its size.
fn places(n: i32, spread: f32, seed: u32) -> impl Iterator<Item = (i32, f32, f32, f32)> {
    let at = move |k, which| (hash(k, which, seed) * 2.0 - 1.0) * spread;
    (0..n).map(move |k| (k, at(k, 1), at(k, 2), hash(k, 3, seed)))
}
fn turned(x: f32, y: f32, angle: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    (x * c + y * s, -x * s + y * c)
}
/// Distances to the nearest and second nearest of points scattered one per cell, `cells` cells across, and the
/// nearest one's own random number. Repeats every `cells` cells, so it can tile.
fn cells(x: f32, y: f32, per: i32, seed: u32) -> (f32, f32, f32) {
    let (ci, cj) = (x.floor() as i32, y.floor() as i32);
    let (mut near, mut next, mut id) = (9.0f32, 9.0f32, 0.0);
    for j in cj - 1..=cj + 1 {
        for i in ci - 1..=ci + 1 {
            let (a, b) = (i.rem_euclid(per), j.rem_euclid(per));
            let (px, py) = (i as f32 + 0.15 + 0.7 * hash(a, b, seed), j as f32 + 0.15 + 0.7 * hash(a, b, seed + 1));
            let d = (x - px).hypot(y - py);
            if d < near {
                (next, near, id) = (near, d, hash(a, b, seed + 2));
            } else {
                next = next.min(d);
            }
        }
    }
    (near, next, id)
}
/// Below 1 inside a heart that fills the tip.
fn heart(u: f32, v: f32) -> f32 {
    let (x, y) = (u.abs() * 1.12, -v * 1.1 + 0.12);
    // Two round lobes on a point: the classic curve x² + (y - |x|^0.7)² = 1, squeezed to the tip.
    let lift = y - x.powf(0.72) * 0.62 + 0.16;
    (x * x + lift * lift * 1.25).sqrt() * 1.12
}
/// How strongly the hair at `v` of a tip `hairs` hairs wide marks, 0 to 1: some are missing, some faint.
fn hair(v: f32, hairs: f32, seed: u32) -> f32 {
    let at = (v + 1.0) * 0.5 * hairs;
    let k = at.floor() as i32;
    let own = (hash(k, 7, seed) * 1.5 - 0.3).clamp(0.0, 1.0);
    own * line(at - k as f32 - 0.5, 0.28, 0.3)
}

/// A pack tip at (u, v) in -1..1, r from the middle; None for any other name.
pub fn tip(name: &str, u: f32, v: f32, r: f32) -> Option<f32> {
    Some(match name {
        "Heart" => edge(heart(u, v), 0.05),
        // The outline of a heart with a smaller one inside it, joined by scrolls.
        "Lace heart" => {
            let d = heart(u, v);
            let scroll = (d * 9.0 + (v.atan2(u) * 6.0).sin() * 1.6).sin();
            let rims = line(d - 0.9, 0.05, 0.03).max(line(d - 0.42, 0.03, 0.03));
            rims.max(if d < 0.9 { ((scroll - 0.45) * 5.0).clamp(0.0, 1.0) } else { 0.0 })
        }
        // Fronds that curl over at the top, with grass at their foot.
        "Fern" => {
            let mut m: f32 = 0.0;
            for (k, x, _, tall) in places(7, 0.75, 301) {
                let (side, rise) = (if k % 2 == 0 { 1.0 } else { -1.0 }, 0.8 + tall * 0.9);
                let t = (0.95 - v) / rise;
                if (0.0..=1.0).contains(&t) {
                    m = m.max(line(u - x - side * 0.12 * t * t, 0.022 * (1.1 - t), 0.012));
                }
                // The curl: a spiral of one and a half turns on the end of the stem.
                let (cx, cy) = (x + side * 0.24, 0.95 - rise);
                let (dx, dy) = ((u - cx) * side, v - cy);
                let turn = (dy.atan2(dx) + PI) / TAU;
                let far = dx.hypot(dy);
                let wound = (far / 0.12 * 1.4 - turn).rem_euclid(1.0);
                if far < 0.125 {
                    m = m.max(line(wound - 0.5, 0.2, 0.15) * edge(far / 0.13, 0.1));
                }
            }
            for (_, x, lean, tall) in places(16, 0.85, 305) {
                let t = (0.95 - v) / (0.2 + tall * 0.5);
                if (0.0..=1.0).contains(&t) {
                    m = m.max(line(u - x - lean * 0.2 * t * t, 0.025 * (1.0 - t), 0.012) * 0.8);
                }
            }
            m
        }
        // One leaf with three pointed lobes and a stalk.
        "Ivy leaf" => {
            let mut m = 0.0f32;
            for (a, long, wide) in [(0.0, 1.3, 0.36), (-1.05, 1.0, 0.3), (1.05, 1.0, 0.3), (-2.2, 0.45, 0.28), (2.2, 0.45, 0.28)] {
                // Each lobe runs up from the foot of the leaf, widest a third of the way along.
                let (across, back) = turned(u, v - 0.35, a);
                let t = -back / long;
                if (0.0..1.0).contains(&t) {
                    let half = wide * (t * PI).sin().powf(0.8) * (1.25 - 0.7 * t);
                    m = m.max(edge(across.abs() / half.max(1e-3), 0.1) - line(across, 0.004, 0.018) * 0.5);
                }
            }
            m.max(edge(u.hypot(v - 0.35) / 0.14, 0.2)).max(line(u - 0.1 * (v - 0.35), 0.025, 0.02) * (0.35..0.95).contains(&v) as u8 as f32)
        }
        "Petal" => {
            let t = (u + 1.0) * 0.5;
            let wide = 0.52 * (t * PI).sin().max(0.0).powf(0.75) * (0.55 + 0.6 * t);
            let notch = edge((u - 0.98).hypot(v) / 0.16, 0.3);
            (edge(v.abs() / wide.max(1e-3), 0.12) * (0.75 + 0.25 * t) - notch).max(0.0)
        }
        // A see-through disc with a strong rim.
        "Bubble" => (edge(r, 0.03) * 0.2).max(line(r - 0.93, 0.025, 0.035)),
        // A soap bubble of small dots, open in the middle.
        "Dotted ring" => {
            let a = v.atan2(u) / TAU * 64.0;
            let k = a.floor();
            let wob = 0.88 + 0.08 * hash(k as i32, 1, 311);
            let d = ((a - k - 0.5) / 64.0 * TAU * wob).hypot(r - wob);
            edge(d / (0.012 + 0.03 * hash(k as i32, 2, 311)), 0.4)
        }
        // A star of eight thin rays with a glow in the middle.
        "Sparkle" => {
            let ray = |x: f32, y: f32, long: f32| {
                let t = (1.0 - x.abs() / long).max(0.0);
                (1.0 - y.abs() / (0.055 * t * t + 0.004)).clamp(0.0, 1.0) * t.powf(0.4)
            };
            let (p, q) = turned(u, v, PI / 4.0);
            let glow = (1.0 - r / 0.3).max(0.0).powf(1.5);
            ray(u, v, 1.0).max(ray(v, u, 1.0)).max(ray(p, q, 0.6)).max(ray(q, p, 0.6)).max(glow)
        }
        // Long, flat ripples, thick in the middle and pointed at the ends.
        "Ripples" => {
            let mut m: f32 = 0.0;
            for (_, x, y, long) in places(26, 1.0, 321) {
                let half = 0.2 + long * 0.45;
                let t = (u - x * 0.6) / half;
                if t.abs() < 1.0 {
                    let mid = y * 0.92 + (u * 5.0 + x * 9.0).sin() * 0.012;
                    m = m.max(line(v - mid, 0.03 * (1.0 - t * t), 0.012) * (0.55 + 0.45 * long));
                }
            }
            m * edge(u.abs(), 0.2)
        }
        // Cracks: the walls between cells, broken up.
        "Crackle" => {
            let (x, y) = (u * 3.4 + fbm(u * 4.0, v * 4.0, 64, 331, 3), v * 3.4 + fbm(u * 4.0 + 9.0, v * 4.0, 64, 332, 3));
            let (near, next, _) = cells(x + 8.0, y + 8.0, 64, 333);
            let part = (fbm(u * 2.0 + 3.0, v * 2.0, 64, 336, 3) * 3.6 - 0.9).clamp(0.0, 1.0);
            (1.0 - (next - near) / 0.2).clamp(0.0, 1.0).powf(0.7) * part * edge(r, 0.35)
        }
        // Rounded scales packed side by side.
        "Scales" => {
            let (near, next, own) = cells((u + 1.0) * 3.6, (v + 1.0) * 4.6, 64, 341);
            ((next - near - 0.13) * 9.0).clamp(0.0, 1.0) * (0.75 + 0.25 * own) * edge(r, 0.25)
        }
        // Five strands of hair with bare gaps between them.
        "Strands" => {
            [(-0.82, 0.1), (-0.42, 0.17), (-0.02, 0.14), (0.38, 0.19), (0.84, 0.09)]
                .iter()
                .fold(0.0f32, |m, &(y, w): &(f32, f32)| m.max(edge((u * 0.35 + (y * 7.0).sin() * 0.05).hypot(v - y) / w, 0.3)))
        }
        // A row of fine prongs across the stroke.
        "Comb" => {
            let at = (v + 1.0) * 6.0;
            let k = at.floor();
            edge((u * 6.0).hypot(at - k - 0.5) / 0.32, 0.4) * (0.6 + 0.4 * hash(k as i32, 1, 351))
        }
        // The end of a flat brush: a narrow strip of hairs, some missing.
        "Flat hairs" => {
            let ragged = 0.22 + 0.1 * vnoise((v + 1.0) * 14.0, 0.0, 64, 361);
            hair(v, 34.0, 362).max(0.12) * edge(u.abs() / ragged, 0.4) * edge(v.abs(), 0.04)
        }
        // The end of a full round brush: hairs packed in a disc, thinner at the rim.
        "Round hairs" => {
            let (near, _, own) = cells((u + 1.0) * 11.0, (v + 1.0) * 11.0, 64, 371);
            let gone = (own < 0.25 + 0.5 * r * r) as u8 as f32;
            edge(near / (0.32 + 0.25 * own), 0.5) * (1.0 - gone) * edge(r, 0.08)
        }
        // Dry scratches running along the stroke.
        "Scratches" => {
            let f = fbm((u + 1.0) * 2.5, (v + 1.0) * 26.0, 256, 381, 3);
            let ends = edge(u.abs() + (vnoise((v + 1.0) * 20.0, 3.0, 64, 384) - 0.5) * 0.5, 0.2);
            ((f - 0.46) * 5.5).clamp(0.0, 1.0) * ends * edge(v.abs(), 0.08)
        }
        // Loose chunks of rock and dirt, from big to dust.
        "Debris" => {
            let mut m: f32 = 0.0;
            for (k, x, y, size) in places(34, 0.85, 391) {
                let big = 0.025 + size.powi(3) * 0.17;
                let a = (v - y).atan2(u - x);
                let rim = 0.75 + 0.35 * vnoise((a / TAU + 0.5) * 7.0, k as f32, 7, 392);
                m = m.max(edge((u - x).hypot(v - y) / (big * rim), 0.15));
            }
            m * edge(r, 0.05)
        }
        // A round of stone with holes worn through it.
        "Pitted" => {
            let rim = r + (fbm(u * 2.5 + 3.0, v * 2.5, 64, 401, 3) - 0.5) * 0.5;
            edge(rim, 0.12) * ((fbm(u * 16.0, v * 16.0, 256, 402, 3) - 0.41) * 7.0).clamp(0.0, 1.0)
        }
        // A square block with a worn face and crumbled sides.
        "Worn square" => {
            let d = (u.abs().max(v.abs()) + (fbm(u * 7.0, v * 7.0, 64, 411, 3) - 0.5) * 0.12) * 1.04;
            edge(d, 0.05) * ((fbm(u * 24.0, v * 24.0, 256, 412, 2) - 0.2) * 3.0).clamp(0.25, 1.0)
        }
        // A cluster of ragged-edged dabs pressed from the side of a stick.
        "Broken chalk" => {
            let mut m: f32 = 0.0;
            for (k, x, y, size) in places(20, 0.72, 421) {
                let (p, q) = turned(u - x, v - y, -0.35 + 0.3 * hash(k, 5, 421));
                m = m.max(edge(p.hypot(q * 2.0) / (0.12 + size * 0.22) + (fbm(u * 12.0, v * 12.0, 64, 422, 2) - 0.5) * 0.7, 0.2));
            }
            m
        }
        // Rings, bars and hooks, like cut-out machine parts.
        "Machine parts" => {
            let ring = line((u + 0.3).hypot(v + 0.3) - 0.36, 0.09, 0.02) * (v.atan2(u) < 2.4) as u8 as f32;
            let small = line((u - 0.45).hypot(v - 0.4) - 0.2, 0.07, 0.02);
            let (p, q) = turned(u - 0.25, v + 0.2, 0.5);
            let bar = edge((p.abs() / 0.6).max(q.abs() / 0.09), 0.1);
            let hook = line((u + 0.15).hypot(v - 0.55) - 0.28, 0.06, 0.02) * (v > 0.5) as u8 as f32;
            ring.max(small).max(bar).max(hook)
        }
        // Thick rounded limbs melted together.
        "Blobs" => {
            let limb = |x: f32, y: f32, a: f32, long: f32, wide: f32| {
                let (p, q) = turned(u - x, v - y, a);
                ((p.abs() - long).max(0.0).hypot(q) / wide).powi(-3)
            };
            let sum = limb(-0.35, -0.2, 0.7, 0.35, 0.2) + limb(0.3, 0.1, -0.5, 0.4, 0.17) + limb(0.0, 0.5, 0.1, 0.35, 0.16);
            ((sum - 1.0) * 6.0).clamp(0.0, 1.0)
        }
        // Curved spikes thrown out from one side.
        "Claws" => {
            let mut m: f32 = 0.0;
            for k in 0..6 {
                let (a, long) = (k as f32 * 0.62 - 1.6 + hash(k, 1, 431) * 0.3, 1.0 + 0.55 * hash(k, 2, 431));
                let (p, q) = turned(u + 0.45, v, a);
                let t = p / long;
                if (0.0..1.0).contains(&t) {
                    m = m.max(line(q - 0.28 * t * t, 0.16 * (1.0 - t), 0.015));
                }
            }
            m.max(edge((u + 0.45).hypot(v) / 0.24, 0.08))
        }
        // Thin branches with thorns.
        "Spines" => {
            let mut m: f32 = 0.0;
            for k in 0..9 {
                let a = k as f32 / 9.0 * TAU + hash(k, 1, 441);
                let (p, q) = turned(u, v, a);
                let t = p / (0.6 + 0.35 * hash(k, 2, 441));
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                let bend = 0.12 * (t * 7.0 + k as f32).sin() * t;
                m = m.max(line(q - bend, 0.03 * (1.0 - t), 0.01));
                // Thorns leave the branch at regular steps, to both sides in turn.
                let step = (t * 5.0).floor();
                let along = t * 5.0 - step;
                let side = if step as i32 % 2 == 0 { 1.0 } else { -1.0 };
                m = m.max(line((q - bend) * side - along * 0.16, 0.018 * (1.0 - along), 0.01));
            }
            m
        }
        // A dried puddle: pale inside, dark where the pigment ran to its ragged rim.
        "Bloom" => {
            let d = r * 1.22 + (fbm(u * 2.2 + 5.0, v * 2.2, 64, 451, 5) - 0.5) * 0.8;
            let inside = edge(d, 0.05);
            let cloud = 0.25 + 0.45 * fbm(u * 3.0, v * 3.0 + 4.0, 64, 452, 5);
            inside * (cloud + line(d - 0.93, 0.02, 0.09) * 0.55)
        }
        // Loops of a fine pen, one over the other.
        "Scribble" => {
            let mut m: f32 = 0.0;
            for (k, x, y, size) in places(18, 0.6, 461) {
                let (p, q) = turned(u - x, v - y, k as f32 * 1.3);
                let d = p.hypot(q * (1.5 + size)) - 0.14 - 0.2 * size;
                m = m.max(line(d, 0.008, 0.014) * (0.4 + 0.6 * hash(k, 4, 461)) * (p > -0.2) as u8 as f32);
            }
            m
        }
        // A few round drops, no two the same size.
        "Drops" => {
            places(9, 0.78, 471).fold(0.0f32, |m, (_, x, y, size)| m.max(edge((u - x).hypot(v - y) / (0.03 + size.powi(2) * 0.15), 0.25)))
        }
        // Soft round lights of different strength, overlapping.
        "Dapples" => places(12, 0.62, 481)
            .fold(0.0f32, |m, (k, x, y, size)| m.max(edge((u - x).hypot(v - y) / (0.12 + size * 0.24), 0.45) * (0.4 + 0.6 * hash(k, 4, 481)))),
        // Parallel strokes of a pen, thin at both ends.
        "Hatch lines" => {
            let at = (v + 1.0) * 4.0;
            let k = at.floor() as i32;
            let long = 0.8 + 0.18 * hash(k, 1, 491);
            let t = (u + 0.1 * (hash(k, 2, 491) - 0.5)) / long;
            line(at - k as f32 - 0.5, 0.16 * (1.0 - t * t).max(0.0), 0.08) * (t.abs() < 1.0) as u8 as f32
        }
        // A slope of bare rock: streaks falling away from a ridge to both sides.
        "Ridge" => {
            let side = if u < 0.0 { 1.0 } else { -1.0 };
            let (p, q) = turned(u, v, -side * 0.62);
            let streaks = fbm(p * 1.6 + 7.0, q * 11.0 + side * 5.0, 64, 501, 4);
            let under = ((v + 0.85 - u.abs() * 0.75) * 4.0).clamp(0.0, 1.0);
            ((streaks - 0.42) * 4.0).clamp(0.0, 1.0) * under * edge(r, 0.45)
        }
        _ => return None,
    })
}

/// A pack grain at (u, v) in 0..1, tiling both ways; None for any other name.
pub fn grain(name: &str, u: f32, v: f32) -> Option<f32> {
    Some(match name {
        // Round dots in slanted rows, full in the middle and falling off evenly, so depth and contrast set their size.
        "Screentone" => {
            let (x, y) = ((u + v) * 16.0, (u - v) * 16.0);
            1.0 - (x - x.round()).hypot(y - y.round()) * 1.42
        }
        // The same in straight rows.
        "Halftone" => {
            let (x, y) = (u * 24.0, v * 24.0);
            1.0 - (x - x.round()).hypot(y - y.round()) * 1.42
        }
        // Big soft patches, as where a wash dried unevenly.
        "Blotches" => ((fbm(u * 6.0, v * 6.0, 6, 511, 6) - 0.28) * 2.3).clamp(0.0, 1.0),
        // Paper that was crumpled and laid flat again.
        "Creases" => {
            let bend = fbm(u * 8.0, v * 8.0, 8, 521, 3) * 1.6;
            let (near, next, own) = cells(u * 7.0 + bend, v * 7.0 + bend, 7, 522);
            ((next - near) * 1.8).clamp(0.0, 1.0) * 0.6 + own * 0.25 + fbm(u * 32.0, v * 32.0, 32, 525, 3) * 0.35 - 0.1
        }
        // Rounded scales, higher in the middle.
        "Scale skin" => {
            let (near, next, own) = cells(u * 12.0, v * 12.0, 12, 541);
            ((next - near) * 2.4).clamp(0.0, 1.0) * (0.8 + 0.2 * own)
        }
        // Long fibres running across, as in sawn wood.
        "Wood" => ((fbm(u * 4.0, v * 64.0, 4, 531, 3) - 0.3) * 2.4).clamp(0.0, 1.0),
        _ => return None,
    })
}
